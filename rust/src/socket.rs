//! The two websockets. Each runs on its own thread, reconnects on its own and hands over updates on a channel.

use crate::{Client, ConversationId, Counts, Error, MessageId, Result};
use native_tls::TlsStream;
use serde_json::Value;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::client::IntoClientRequest;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::{HandshakeError, Message as Frame, WebSocket};

/// How often the thread looks up from reading to see if there's something to send or it should stop.
const TICK: Duration = Duration::from_millis(100);
/// The site repeats "typing" at most this often.
const TYPING_EVERY: Duration = Duration::from_millis(1800);
/// And takes it back after this much silence.
const TYPING_IDLE: Duration = Duration::from_millis(2800);

/// Timing of a socket. The defaults are the site's own, there's rarely a reason to touch them.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SocketOptions {
    /// How often to ping.
    pub ping: Duration,
    /// Nothing from the server for this long means the connection is dead.
    pub silence: Duration,
    /// The first wait before reconnecting. Doubles each time, give or take 20 %.
    pub retry_min: Duration,
    /// The longest wait.
    pub retry_max: Duration,
}

impl SocketOptions {
    fn new(ping: u64) -> Self {
        SocketOptions {
            ping: Duration::from_secs(ping),
            silence: Duration::from_secs((ping * 2 + 3).max(27)),
            retry_min: Duration::from_millis(350),
            retry_max: Duration::from_secs(12),
        }
    }

    /// For the inbox: a ping every 18 s.
    pub fn inbox() -> Self {
        Self::new(18)
    }

    /// For a conversation: a ping every 8 s.
    pub fn conversation() -> Self {
        Self::new(8)
    }
}

/// Why a socket stopped for good. Everything else is a reason to reconnect.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SocketEnd {
    /// The server turned the connection down with this http status. Without a valid session it's 403.
    Refused(u16),
    /// The conversation isn't open to you, close code 1008.
    Unavailable,
    /// The client switched to another session.
    SessionChanged,
}

/// News from the inbox socket.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum InboxUpdate {
    /// Connected.
    Up,
    /// Lost the connection, reconnecting.
    Down,
    /// Something moved.
    Changed {
        /// The state of your inbox, opaque.
        revision: String,
        /// The conversation list is different now, read it again. On the first update this is always true.
        conversations: bool,
        /// The counters. If they're missing, ask [`summary`](crate::NotificationsApi::summary).
        counts: Option<Counts>,
    },
    /// A packet this version doesn't know.
    Unknown(Value),
    /// The end, no more updates after this one.
    End(SocketEnd),
}

/// News from a conversation.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ChatUpdate {
    /// Connected.
    Up,
    /// Lost the connection, reconnecting. It continues from the last event it knows of.
    Down,
    /// A message is gone, for you or for both. Take it off the screen.
    Removed(MessageId),
    /// Something else happened: a new message, an edit, a reaction, a cleared history. The server doesn't say
    /// what's in it, so read the messages again.
    Changed {
        /// What the server called it, like `message.edit`.
        kind: String,
        /// The message it's about, if it said.
        message_id: Option<MessageId>,
    },
    /// The other person started or stopped typing.
    Typing(bool),
    /// A packet this version doesn't know.
    Unknown(Value),
    /// The end, no more updates after this one.
    End(SocketEnd),
}

impl ChatUpdate {
    /// The site throws away everything it has and reads the conversation anew after these, because old messages
    /// may look different now.
    pub fn needs_full_reload(&self) -> bool {
        let big = ["message.edit", "conversation.preferences", "conversation.clear"];
        matches!(self, ChatUpdate::Changed { kind, .. } if big.contains(&kind.as_str()))
    }
}

/// Counters and "something changed in your chats". Drop it to close.
#[derive(Debug)]
pub struct InboxSocket {
    rx: Receiver<InboxUpdate>,
    _line: Line,
}

/// One conversation, live. Drop it to close.
#[derive(Debug)]
pub struct ConversationSocket {
    rx: Receiver<ChatUpdate>,
    say: Sender<bool>,
    line: Line,
}

/// Tells the thread to stop when it goes away.
#[derive(Debug)]
struct Line {
    stop: Arc<AtomicBool>,
    cursor: Arc<Mutex<Option<i64>>>,
}

impl Drop for Line {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

macro_rules! receiving {
    ($t:ident, $u:ident) => {
        impl $t {
            /// Waits for the next update. `None` after the end.
            pub fn recv(&self) -> Option<$u> {
                self.rx.recv().ok()
            }

            /// Waits, but not longer than this. The error tells a timeout from the end.
            pub fn recv_timeout(&self, d: Duration) -> Result<$u, RecvTimeoutError> {
                self.rx.recv_timeout(d)
            }

            /// Takes an update if there's one right now.
            pub fn try_recv(&self) -> Result<$u, TryRecvError> {
                self.rx.try_recv()
            }

            /// Goes through updates as they come, until the end.
            pub fn iter(&self) -> impl Iterator<Item = $u> + '_ {
                self.rx.iter()
            }
        }
    };
}

receiving!(InboxSocket, InboxUpdate);
receiving!(ConversationSocket, ChatUpdate);

impl ConversationSocket {
    /// Say that you're typing: call it with `true` on every keystroke, with `false` when the field is empty or the
    /// message is sent. Repeats are held back, and after 2.8 s without a call it's taken back on its own.
    pub fn typing(&self, on: bool) {
        // nobody listens after the end, and that's fine
        let _ = self.say.send(on);
    }

    /// Number of the last event seen. A later socket can continue from it.
    pub fn cursor(&self) -> Option<i64> {
        *self.line.cursor.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Client {
    /// Opens the inbox socket. *Source: in use.*
    ///
    /// ```no_run
    /// # fn go(site: spaceten_api::Client) -> Result<(), spaceten_api::Error> {
    /// use spaceten_api::{InboxUpdate, SocketOptions};
    /// for update in site.inbox_socket(SocketOptions::inbox())?.iter() {
    ///     if let InboxUpdate::Changed { counts: Some(c), .. } = update {
    ///         println!("{} unread", c.messages);
    ///     }
    /// }
    /// # Ok(()) }
    /// ```
    pub fn inbox_socket(&self, options: SocketOptions) -> Result<InboxSocket> {
        let (tx, rx) = channel();
        let mut last: Option<String> = None;
        let line = self.start("/chat/ws?summary=true".into(), None, options, None, move |p| {
            let u = match p {
                News::Up => InboxUpdate::Up,
                News::Down => InboxUpdate::Down,
                News::End(e) => InboxUpdate::End(e),
                News::Packet(v) if v["type"] == "inbox" => {
                    let revision = v["revision"].as_str().map_or_else(|| v["revision"].to_string(), String::from);
                    let conversations = last.as_deref().is_none_or(|l| head(l) != head(&revision));
                    last = Some(revision.clone());
                    // counts we can't read are as good as none
                    let counts = v.get("counts").filter(|c| c.is_object());
                    let counts = counts.and_then(|c| crate::http::typed(c.clone(), String::new()).ok());
                    InboxUpdate::Changed { revision, conversations, counts }
                }
                News::Packet(v) => InboxUpdate::Unknown(v),
            };
            tx.send(u).is_ok()
        })?;
        Ok(InboxSocket { rx, _line: line })
    }

    /// Opens the socket of one conversation. `after` is the [`cursor`](crate::MessagePage::cursor) that came with
    /// the messages you have, so you get exactly what happened since. *Source: in use.*
    pub fn conversation_socket(
        &self,
        id: &ConversationId,
        after: Option<i64>,
        options: SocketOptions,
    ) -> Result<ConversationSocket> {
        // the id goes into the address, so nothing but id characters
        if id.as_str().is_empty() || !id.as_str().bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(Error::invalid("conversation", "not an id"));
        }
        let (tx, rx) = channel();
        let (say, heard) = channel();
        let path = format!("/chat/ws/{id}?typing=true");
        let line = self.start(path, after, options, Some(heard), move |p| {
            let u = match p {
                News::Up => ChatUpdate::Up,
                News::Down => ChatUpdate::Down,
                News::End(e) => ChatUpdate::End(e),
                News::Packet(v) if v["type"] == "typing" => ChatUpdate::Typing(v["active"] == true),
                News::Packet(v) if v["type"] == "events" => {
                    return v["events"].as_array().into_iter().flatten().all(|e| tx.send(event(e)).is_ok());
                }
                News::Packet(v) => ChatUpdate::Unknown(v),
            };
            tx.send(u).is_ok()
        })?;
        Ok(ConversationSocket { rx, say, line })
    }

    fn start(
        &self,
        path: String,
        after: Option<i64>,
        options: SocketOptions,
        heard: Option<Receiver<bool>>,
        tell: impl FnMut(News) -> bool + Send + 'static,
    ) -> Result<Line> {
        let stop = Arc::new(AtomicBool::new(false));
        let cursor = Arc::new(Mutex::new(after));
        let owner = self.owner();
        let link = Link {
            client: self.clone(),
            path,
            options,
            stop: stop.clone(),
            cursor: cursor.clone(),
            heard,
            owner,
            tell,
        };
        std::thread::Builder::new()
            .name("spaceten socket".into())
            .spawn(move || link.run())
            .map_err(|e| Error::Network(format!("no thread for the socket: {e}")))?;
        Ok(Line { stop, cursor })
    }
}

fn event(e: &Value) -> ChatUpdate {
    let kind = e["kind"].as_str().unwrap_or_default().to_owned();
    let message_id = e["message_id"].as_str().map(MessageId::from);
    match (kind.as_str(), message_id) {
        ("message.hide" | "message.delete", Some(id)) => ChatUpdate::Removed(id),
        (_, message_id) => ChatUpdate::Changed { kind, message_id },
    }
}

/// The first two pieces of a revision. When they change, the conversation list did.
fn head(revision: &str) -> (Option<&str>, Option<&str>) {
    let mut p = revision.split(':');
    (p.next(), p.next())
}

enum News {
    Up,
    Down,
    Packet(Value),
    End(SocketEnd),
}

enum Broken {
    /// Come back later.
    Lost,
    /// Don't.
    For(SocketEnd),
    /// We were told to stop.
    Stopped,
}

struct Link<F> {
    client: Client,
    path: String,
    options: SocketOptions,
    stop: Arc<AtomicBool>,
    cursor: Arc<Mutex<Option<i64>>>,
    heard: Option<Receiver<bool>>,
    owner: u64,
    tell: F,
}

impl<F: FnMut(News) -> bool> Link<F> {
    fn run(mut self) {
        let mut wait = self.options.retry_min;
        loop {
            let mut talked = false;
            let end = match self.connect() {
                Ok(mut ws) => {
                    if !(self.tell)(News::Up) {
                        return;
                    }
                    let end = self.pump(&mut ws, &mut talked);
                    let _ = ws.close(None);
                    let _ = ws.flush();
                    if !matches!(end, Broken::Stopped) && !(self.tell)(News::Down) {
                        return;
                    }
                    end
                }
                Err(e) => e,
            };
            match end {
                Broken::Stopped => return,
                Broken::For(e) => {
                    (self.tell)(News::End(e));
                    return;
                }
                Broken::Lost => {}
            }
            // only a connection that worked earns a quick comeback. a server that hangs up at once gets its peace
            if talked {
                wait = self.options.retry_min;
            }
            let until = Instant::now() + wait.mul_f64(0.8 + random() as f64 / u64::MAX as f64 * 0.4);
            while let Some(left) = until.checked_duration_since(Instant::now()) {
                if self.stop.load(Relaxed) {
                    return;
                }
                std::thread::sleep(left.min(TICK));
            }
            wait = (wait * 2).min(self.options.retry_max);
        }
    }

    /// Has anything happened that ends this for good.
    fn over(&self) -> Option<Broken> {
        if self.stop.load(Relaxed) {
            Some(Broken::Stopped)
        } else if self.client.owner() != self.owner {
            Some(Broken::For(SocketEnd::SessionChanged))
        } else {
            None
        }
    }

    fn connect(&self) -> Result<WebSocket<Pipe>, Broken> {
        let lost = |_| Broken::Lost;
        let c = &self.client.0;
        let (secure, addr) = match c.site.split_once("://") {
            Some(("http", a)) => (false, a),
            Some((_, a)) => (true, a),
            None => return Err(Broken::Lost),
        };
        let mut url = format!("{}://{addr}/api/v1{}", if secure { "wss" } else { "ws" }, self.path);
        if let Some(n) = *self.cursor.lock().unwrap_or_else(|e| e.into_inner()) {
            url += &format!("&after={n}");
        }
        let mut req = url.into_client_request().map_err(|_| Broken::Lost)?;
        let (cookie, owner) = self.client.cookie();
        if owner != self.owner {
            return Err(Broken::For(SocketEnd::SessionChanged));
        }
        for (k, v) in [("Origin", Some(&c.site)), ("User-Agent", Some(&c.user_agent)), ("Cookie", cookie.as_ref())] {
            if let Some(v) = v.and_then(|v| v.parse().ok()) {
                req.headers_mut().insert(k, v);
            }
        }
        // the port may be missing, and a v6 address has colons of its own
        let bare = addr.rsplit_once(':').is_none_or(|(_, p)| p.ends_with(']'));
        let full = if bare { format!("{addr}:{}", if secure { 443 } else { 80 }) } else { addr.to_owned() };
        let host = full.rsplit_once(':').map_or("", |(h, _)| h).trim_matches(['[', ']']);
        let mut tcp = None;
        for a in full.to_socket_addrs().map_err(lost)? {
            tcp = TcpStream::connect_timeout(&a, c.connect_timeout).ok();
            if tcp.is_some() {
                break;
            }
        }
        let tcp = tcp.ok_or(Broken::Lost)?;
        let _ = tcp.set_nodelay(true);
        tcp.set_read_timeout(Some(c.connect_timeout)).map_err(lost)?;
        tcp.set_write_timeout(Some(c.connect_timeout)).map_err(lost)?;
        let pipe = if secure {
            Pipe::Tls(Box::new(c.tls.connect(host, tcp).map_err(|_| Broken::Lost)?))
        } else {
            Pipe::Plain(tcp)
        };
        let config = WebSocketConfig::default().max_message_size(Some(4 << 20));
        match tungstenite::client::client_with_config(req, pipe, Some(config)) {
            Ok((ws, _)) => {
                ws.get_ref().tcp().set_read_timeout(Some(TICK)).map_err(lost)?;
                Ok(ws)
            }
            Err(HandshakeError::Failure(tungstenite::Error::Http(r)))
                if matches!(r.status().as_u16(), 401 | 403 | 404) =>
            {
                Err(Broken::For(SocketEnd::Refused(r.status().as_u16())))
            }
            Err(_) => Err(Broken::Lost),
        }
    }

    fn pump(&mut self, ws: &mut WebSocket<Pipe>, talked: &mut bool) -> Broken {
        let (mut heard_at, mut pinged) = (Instant::now(), Instant::now());
        let mut typing = Typing::default();
        loop {
            if let Some(end) = self.over() {
                return end;
            }
            if heard_at.elapsed() > self.options.silence {
                return Broken::Lost;
            }
            let mut out = vec![];
            if pinged.elapsed() >= self.options.ping {
                pinged = Instant::now();
                out.push(r#"{"type":"ping"}"#.to_owned());
            }
            while let Some(Ok(on)) = self.heard.as_ref().map(|h| h.try_recv()) {
                typing.call(on, Instant::now());
            }
            out.extend(typing.due(Instant::now()).map(|on| format!(r#"{{"type":"typing","active":{on}}}"#)));
            for m in out {
                if ws.send(Frame::text(m)).is_err() {
                    return Broken::Lost;
                }
            }
            match ws.read() {
                Ok(Frame::Text(t)) => {
                    heard_at = Instant::now();
                    *talked = true;
                    // not json means something's off, the site hangs up too
                    let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { return Broken::Lost };
                    if let ("events", Some(n)) = (v["type"].as_str().unwrap_or_default(), v["cursor"].as_i64()) {
                        let mut c = self.cursor.lock().unwrap_or_else(|e| e.into_inner());
                        *c = Some(c.map_or(n, |c| c.max(n)));
                    }
                    // the first "typing" from the server means it listens to ours
                    typing.open |= v["type"] == "typing";
                    if !(self.tell)(News::Packet(v)) {
                        return Broken::Stopped;
                    }
                }
                Ok(Frame::Close(f)) => {
                    let banned = f.is_some_and(|f| f.code == CloseCode::Policy);
                    return if banned { Broken::For(SocketEnd::Unavailable) } else { Broken::Lost };
                }
                Ok(_) => heard_at = Instant::now(),
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => return Broken::Lost,
            }
        }
    }
}

/// When to tell the server about typing, given when the program says so.
#[derive(Default)]
struct Typing {
    open: bool,
    last_call: Option<Instant>,
    want: bool,
    sent: Option<Instant>,
}

impl Typing {
    fn call(&mut self, on: bool, now: Instant) {
        self.want = on;
        self.last_call = Some(now);
    }

    fn due(&mut self, now: Instant) -> Option<bool> {
        if !self.open {
            return None;
        }
        if self.want && self.last_call.is_none_or(|t| now.duration_since(t) >= TYPING_IDLE) {
            self.want = false;
        }
        match (self.want, self.sent) {
            (true, Some(t)) if now.duration_since(t) < TYPING_EVERY => None,
            // still the same keystroke we already told about
            (true, Some(t)) if self.last_call.is_some_and(|c| c <= t) => None,
            (true, _) => {
                self.sent = Some(now);
                Some(true)
            }
            (false, Some(_)) => {
                self.sent = None;
                Some(false)
            }
            (false, None) => None,
        }
    }
}

/// A plain or an encrypted connection.
enum Pipe {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
}

impl Pipe {
    fn tcp(&self) -> &TcpStream {
        match self {
            Pipe::Plain(s) => s,
            Pipe::Tls(s) => s.get_ref(),
        }
    }
}

impl Read for Pipe {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Pipe::Plain(s) => s.read(b),
            Pipe::Tls(s) => s.read(b),
        }
    }
}

impl Write for Pipe {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        match self {
            Pipe::Plain(s) => s.write(b),
            Pipe::Tls(s) => s.write(b),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Pipe::Plain(s) => s.flush(),
            Pipe::Tls(s) => s.flush(),
        }
    }
}

/// Good enough for jitter and for ids that only have to be different. Not for secrets.
pub(crate) fn random() -> u64 {
    // every RandomState starts from the system's randomness and is different from the last one
    RandomState::new().build_hasher().finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revisions() {
        assert_eq!(head("12:34:56"), head("12:34:99"));
        assert_ne!(head("12:34:56"), head("12:35:56"));
        assert_ne!(head(""), head("12"));
    }

    #[test]
    fn typing_is_held_back() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut t = Typing::default();
        t.call(true, at(0));
        assert_eq!(t.due(at(0)), None, "the server isn't listening yet");
        t.open = true;
        assert_eq!(t.due(at(100)), Some(true));
        t.call(true, at(500));
        assert_eq!(t.due(at(500)), None, "too soon");
        assert_eq!(t.due(at(1900)), Some(true));
        assert_eq!(t.due(at(3200)), None);
        assert_eq!(t.due(at(3300)), Some(false), "2.8 s without a keystroke");
        assert_eq!(t.due(at(3400)), None);
        t.call(true, at(4000));
        assert_eq!(t.due(at(4000)), Some(true));
        t.call(false, at(4010));
        assert_eq!(t.due(at(4010)), Some(false));
    }

    #[test]
    fn random_differs() {
        let all: std::collections::HashSet<u64> = (0..100).map(|_| random()).collect();
        assert_eq!(all.len(), 100);
    }
}
