//! Both websockets against a server on this computer.

mod common;
use common::COOKIE;
use serde_json::{Value, json};
use spaceten_api::*;
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::protocol::CloseFrame;
use tungstenite::{Message as Frame, WebSocket};

type Ws = WebSocket<TcpStream>;

/// Runs `talk` for every connection, with its number. Gives back what the handshakes asked for.
fn serve(talk: impl Fn(usize, &mut Ws) + Send + 'static) -> (Client, Receiver<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for (n, c) in l.incoming().flatten().enumerate() {
            c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            #[allow(clippy::result_large_err)]
            let hello = |r: &Request, a: Response| -> Result<Response, ErrorResponse> {
                let h = |k| r.headers().get(k).map(|v| v.to_str().unwrap().to_owned()).unwrap_or_default();
                assert!(h("origin").starts_with("http://127.0.0.1:"));
                assert!(h("user-agent").starts_with("spaceten-api/"));
                if h("cookie") != COOKIE {
                    return Err(Response::builder().status(403).body(None).unwrap());
                }
                tx.send(r.uri().to_string()).unwrap();
                Ok(a)
            };
            if let Ok(mut ws) = tungstenite::accept_hdr(c, hello) {
                talk(n, &mut ws);
                let _ = ws.close(None);
                let _ = ws.flush();
            }
        }
    });
    let s = Session::from_cookie_header(COOKIE).unwrap();
    (Client::builder().site(&url).session(s).build().unwrap(), rx)
}

fn say(ws: &mut Ws, v: Value) {
    ws.send(Frame::text(v.to_string())).unwrap();
}

fn hear(ws: &mut Ws) -> Value {
    match ws.read().unwrap() {
        Frame::Text(t) => serde_json::from_str(t.as_str()).unwrap(),
        f => panic!("{f:?}"),
    }
}

fn quick(mut o: SocketOptions) -> SocketOptions {
    o.retry_min = Duration::from_millis(5);
    o.retry_max = Duration::from_millis(20);
    o
}

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn the_defaults_are_the_sites() {
    let (i, c) = (SocketOptions::inbox(), SocketOptions::conversation());
    assert_eq!((i.ping.as_secs(), i.silence.as_secs()), (18, 39));
    assert_eq!((c.ping.as_secs(), c.silence.as_secs()), (8, 27));
    assert_eq!((c.retry_min.as_millis(), c.retry_max.as_secs()), (350, 12));
}

#[test]
fn inbox() {
    let (site, asked) = serve(|n, ws| {
        if n == 0 {
            say(ws, json!({ "type": "inbox", "revision": "1:2:3", "counts": { "messages": 4, "new": 1 } }));
            say(ws, json!({ "type": "inbox", "revision": "1:2:4" }));
            say(ws, json!({ "type": "inbox", "revision": "1:3:4", "counts": { "messages": null } }));
            say(ws, json!({ "type": "confetti", "x": 1 }));
        } else {
            say(ws, json!({ "type": "inbox", "revision": "1:3:5" }));
            let _ = ws.read();
        }
    });
    let sock = site.inbox_socket(quick(SocketOptions::inbox())).unwrap();
    let mut got = vec![];
    while got.len() < 8 {
        got.push(sock.recv_timeout(WAIT).unwrap());
    }
    let brief: Vec<_> = got
        .iter()
        .map(|u| match u {
            InboxUpdate::Up => "up".into(),
            InboxUpdate::Down => "down".into(),
            InboxUpdate::Changed { revision, conversations, counts } => {
                format!("{revision} {conversations} {:?}", counts.as_ref().map(|c| c.messages))
            }
            InboxUpdate::Unknown(v) => v["type"].to_string(),
            u => format!("{u:?}"),
        })
        .collect();
    let want = [
        "up",
        "1:2:3 true Some(4)",
        "1:2:4 false None",
        "1:3:4 true Some(0)",
        "\"confetti\"",
        "down",
        "up",
        "1:3:5 false None",
    ];
    assert_eq!(brief, want);
    assert_eq!(asked.recv().unwrap(), "/api/v1/chat/ws?summary=true");
}

#[test]
fn conversation_continues_where_it_stopped() {
    let (site, asked) = serve(|n, ws| match n {
        0 => {
            say(
                ws,
                json!({ "type": "events", "cursor": 12, "events": [
                { "kind": "message.delete", "message_id": "m1" },
                { "kind": "message.edit", "message_id": "m2" },
                { "kind": "message.create" },
            ] }),
            );
            say(ws, json!({ "type": "events", "cursor": 11, "events": [] }));
            say(ws, json!({ "type": "typing", "active": true }));
        }
        _ => {
            let no = CloseFrame { code: 1008.into(), reason: "".into() };
            ws.close(Some(no)).unwrap();
            while ws.read().is_ok() {}
        }
    });
    let sock = site.conversation_socket(&"c1".into(), Some(10), quick(SocketOptions::conversation())).unwrap();
    let got: Vec<_> = sock.iter().collect();
    let changed =
        |kind: &str, id: Option<&str>| ChatUpdate::Changed { kind: kind.into(), message_id: id.map(Into::into) };
    let want = [
        ChatUpdate::Up,
        ChatUpdate::Removed("m1".into()),
        changed("message.edit", Some("m2")),
        changed("message.create", None),
        ChatUpdate::Typing(true),
        ChatUpdate::Down,
        ChatUpdate::Up,
        ChatUpdate::Down,
        ChatUpdate::End(SocketEnd::Unavailable),
    ];
    assert_eq!(got, want);
    assert!(got[2].needs_full_reload() && !got[3].needs_full_reload());
    assert_eq!(sock.cursor(), Some(12));
    assert_eq!(asked.recv().unwrap(), "/api/v1/chat/ws/c1?typing=true&after=10");
    assert_eq!(asked.recv().unwrap(), "/api/v1/chat/ws/c1?typing=true&after=12");
}

#[test]
fn pings_and_typing() {
    let (tx, rx) = channel();
    let (site, _asked) = serve(move |_, ws| {
        assert_eq!(hear(ws), json!({ "type": "ping" }), "typing has to wait until the server is listening");
        say(ws, json!({ "type": "typing", "active": false }));
        loop {
            let v = hear(ws);
            if v["type"] == "typing" {
                tx.send(v["active"].as_bool().unwrap()).unwrap();
                if v["active"] == false {
                    return;
                }
            }
        }
    });
    let mut o = quick(SocketOptions::conversation());
    o.ping = Duration::from_millis(50);
    let sock = site.conversation_socket(&"c1".into(), None, o).unwrap();
    sock.typing(true);
    sock.typing(true);
    assert!(rx.recv_timeout(WAIT).unwrap());
    sock.typing(false);
    assert!(!rx.recv_timeout(WAIT).unwrap());
}

#[test]
fn a_dead_connection_is_noticed() {
    let (site, asked) = serve(|n, ws| {
        if n == 0 {
            std::thread::sleep(Duration::from_millis(600));
        } else {
            let _ = ws.read();
        }
    });
    let mut o = quick(SocketOptions::inbox());
    o.silence = Duration::from_millis(150);
    let t = Instant::now();
    let sock = site.inbox_socket(o).unwrap();
    assert_eq!(sock.recv_timeout(WAIT), Ok(InboxUpdate::Up));
    assert_eq!(sock.recv_timeout(WAIT), Ok(InboxUpdate::Down));
    assert!(t.elapsed() < Duration::from_millis(550), "{:?}", t.elapsed());
    assert_eq!(asked.iter().take(2).count(), 2);
}

#[test]
fn the_end() {
    // not signed in
    let (site, _a) = serve(|_, _| {});
    let guest = Client::builder().site(site.site()).build().unwrap();
    let sock = guest.inbox_socket(quick(SocketOptions::inbox())).unwrap();
    assert_eq!(sock.iter().collect::<Vec<_>>(), [InboxUpdate::End(SocketEnd::Refused(403))]);

    // another account
    let (site, _a) = serve(|_, ws| while ws.read().is_ok() {});
    let sock = site.inbox_socket(quick(SocketOptions::inbox())).unwrap();
    assert_eq!(sock.recv(), Some(InboxUpdate::Up));
    site.set_session(Session::from_cookie_header("sid=other").unwrap());
    let rest: Vec<_> = sock.iter().collect();
    assert_eq!(rest, [InboxUpdate::Down, InboxUpdate::End(SocketEnd::SessionChanged)]);

    // dropped: the server sees a proper goodbye
    let (tx, rx) = channel();
    let (site, _a) = serve(move |_, ws| tx.send(matches!(ws.read(), Ok(Frame::Close(_)))).unwrap());
    let sock = site.inbox_socket(quick(SocketOptions::inbox())).unwrap();
    assert_eq!(sock.recv(), Some(InboxUpdate::Up));
    drop(sock);
    assert!(rx.recv_timeout(WAIT).unwrap());

    assert!(site.conversation_socket(&"../x".into(), None, SocketOptions::conversation()).is_err());
}
