use crate::{Error, FieldError, Result, Session};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fmt;
use std::io::Read;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Where the site lives.
pub const DEFAULT_SITE: &str = "https://144.31.192.138";

/// No json answer comes anywhere near this.
const MAX_JSON: usize = 32 << 20;
/// Uploads stop at 10 MiB and the server only makes them smaller.
const MAX_PICTURE: usize = 20 << 20;

/// An http method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    /// The name in capitals.
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }
}

type OnSession = Arc<dyn Fn(Option<&Session>) + Send + Sync>;

/// Sets up a [`Client`].
pub struct ClientBuilder {
    site: String,
    session: Option<Session>,
    user_agent: String,
    timeout: Duration,
    connect_timeout: Duration,
    roots: Vec<Vec<u8>>,
    env_proxy: bool,
    checks: bool,
    on_session: Option<OnSession>,
}

impl ClientBuilder {
    /// Another address for the site, like `https://example.org` or `http://127.0.0.1:8080` for a test server.
    /// Plain http works for this computer only, otherwise the session would travel in the open.
    pub fn site(mut self, url: &str) -> Self {
        self.site = url.to_owned();
        self
    }

    /// Start signed in, with a session you saved earlier.
    pub fn session(mut self, s: Session) -> Self {
        self.session = Some(s);
        self
    }

    /// Called whenever the server changes the session (sign-in, refresh, sign-out), so you can save it.
    /// `None` means there's nothing left to save. Runs on the thread that made the request.
    /// [`Client::set_session`] and [`Client::clear_session`] don't trigger it.
    pub fn on_session_change(mut self, f: impl Fn(Option<&Session>) + Send + Sync + 'static) -> Self {
        self.on_session = Some(Arc::new(f));
        self
    }

    /// How your program introduces itself. Be honest here.
    pub fn user_agent(mut self, s: &str) -> Self {
        self.user_agent = s.to_owned();
        self
    }

    /// How long the server may stay silent before we give up, 30 s if you don't say. A slow upload that keeps moving
    /// isn't cut off.
    pub fn timeout(mut self, d: Duration) -> Self {
        self.timeout = d;
        self
    }

    /// How long connecting may take, 10 s if you don't say.
    pub fn connect_timeout(mut self, d: Duration) -> Self {
        self.connect_timeout = d;
        self
    }

    /// Trust one more root certificate, in pem form. The site has an ordinary let's encrypt certificate, so this
    /// is only for a computer whose own list of roots is out of date.
    pub fn add_root_certificate_pem(mut self, pem: &[u8]) -> Self {
        self.roots.push(pem.to_vec());
        self
    }

    /// Use the proxy from `HTTPS_PROXY` and friends. Off by default. The sockets always connect directly.
    pub fn proxy_from_env(mut self, on: bool) -> Self {
        self.env_proxy = on;
        self
    }

    /// Check the site's known limits before sending, on by default. Turn it off if the site raised a limit and
    /// this crate hasn't caught up.
    pub fn check_limits(mut self, on: bool) -> Self {
        self.checks = on;
        self
    }

    /// Done.
    pub fn build(self) -> Result<Client> {
        let site = check_site(&self.site)?;
        if self.user_agent.is_empty() || !self.user_agent.bytes().all(|b| b == b' ' || b.is_ascii_graphic()) {
            return Err(Error::invalid("user_agent", "plain ascii only"));
        }
        let mut tls = native_tls::TlsConnector::builder();
        for pem in &self.roots {
            let cert = native_tls::Certificate::from_pem(pem);
            tls.add_root_certificate(cert.map_err(|e| Error::invalid("root certificate", e.to_string()))?);
        }
        let tls = tls.build().map_err(|e| Error::Network(format!("no tls here: {e}")))?;
        let agent = ureq::AgentBuilder::new()
            .tls_connector(Arc::new(tls.clone()))
            .try_proxy_from_env(self.env_proxy)
            .timeout_connect(self.connect_timeout)
            // not ureq's overall timeout: that one overrides the connect timeout
            .timeout_read(self.timeout)
            .timeout_write(self.timeout)
            .user_agent(&self.user_agent)
            // the api never redirects. following one could carry the cookie somewhere else
            .redirects(0)
            .build();
        Ok(Client(Arc::new(Inner {
            agent,
            tls,
            site,
            user_agent: self.user_agent,
            connect_timeout: self.connect_timeout,
            checks: self.checks,
            jar: Mutex::new(Jar { session: self.session.unwrap_or_default(), owner: 0 }),
            on_session: self.on_session,
        })))
    }
}

fn check_site(url: &str) -> Result<String> {
    let bad = |why: &str| Error::invalid("site", why);
    let url = url.trim_end_matches('/');
    let (scheme, host) = url.split_once("://").ok_or_else(|| bad("expected https://host"))?;
    if host.is_empty() || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b)) {
        return Err(bad("just the address, without a path, a login or parameters"));
    }
    let name = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    match scheme {
        "https" => Ok(url.to_owned()),
        "http" if matches!(name, "127.0.0.1" | "::1" | "localhost") => Ok(url.to_owned()),
        "http" => Err(bad("plain http is only for this computer, the session would travel in the open")),
        _ => Err(bad("expected https://")),
    }
}

/// Talks to the site. A cheap handle: clones share the session and the connections.
#[derive(Clone)]
pub struct Client(pub(crate) Arc<Inner>);

pub(crate) struct Inner {
    agent: ureq::Agent,
    pub(crate) tls: native_tls::TlsConnector,
    pub(crate) site: String,
    pub(crate) user_agent: String,
    pub(crate) connect_timeout: Duration,
    checks: bool,
    jar: Mutex<Jar>,
    on_session: Option<OnSession>,
}

struct Jar {
    session: Session,
    /// Goes up when the program swaps the session. An answer to an older request then can't write its cookie
    /// into the new account.
    owner: u64,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let has = self.has_session();
        f.debug_struct("Client").field("site", &self.0.site).field("has_session", &has).finish_non_exhaustive()
    }
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let has = self.session.is_some();
        f.debug_struct("ClientBuilder").field("site", &self.site).field("has_session", &has).finish_non_exhaustive()
    }
}

impl Client {
    /// A client for the real site, not signed in.
    pub fn new() -> Result<Self> {
        Self::builder().build()
    }

    /// For everything that isn't the default.
    pub fn builder() -> ClientBuilder {
        ClientBuilder {
            site: DEFAULT_SITE.to_owned(),
            session: None,
            user_agent: concat!("spaceten-api/", env!("CARGO_PKG_VERSION")).to_owned(),
            timeout: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(10),
            roots: vec![],
            env_proxy: false,
            checks: true,
            on_session: None,
        }
    }

    /// The address this client talks to.
    pub fn site(&self) -> &str {
        &self.0.site
    }

    fn jar(&self) -> MutexGuard<'_, Jar> {
        // nothing panics while holding it, and a half-written jar can't happen either way
        self.0.jar.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The session as it is now, to save it. `None` if there isn't one.
    pub fn session(&self) -> Option<Session> {
        Some(self.jar().session.clone()).filter(|s| !s.is_empty())
    }

    /// Is there a session at all. Whether the server still accepts it, only [`Auth::me`](crate::Auth::me) tells.
    pub fn has_session(&self) -> bool {
        !self.jar().session.is_empty()
    }

    /// Switch to another account. Open sockets of the previous one close.
    pub fn set_session(&self, s: Session) {
        let mut jar = self.jar();
        jar.session = s;
        jar.owner += 1;
    }

    /// Forget the session here. It stays valid on the server, [`Auth::logout`](crate::Auth::logout) ends it.
    pub fn clear_session(&self) {
        self.set_session(Session::default());
    }

    /// The cookie header, and a number that says whose it is.
    pub(crate) fn cookie(&self) -> (Option<String>, u64) {
        let jar = self.jar();
        ((!jar.session.is_empty()).then(|| jar.session.expose_cookie_header()), jar.owner)
    }

    pub(crate) fn owner(&self) -> u64 {
        self.jar().owner
    }

    /// Keeps the session in step with the server's `Set-Cookie`.
    fn eat(&self, lines: &[&str], owner: u64) {
        let now = {
            let mut jar = self.jar();
            if jar.owner != owner {
                return;
            }
            let mut changed = false;
            for l in lines {
                changed |= jar.session.apply(l);
            }
            if !changed {
                return;
            }
            jar.session.clone()
        };
        self.tell(&now);
    }

    fn tell(&self, s: &Session) {
        if let Some(f) = &self.0.on_session {
            f((!s.is_empty()).then_some(s));
        }
    }

    /// The server has ended the session.
    pub(crate) fn session_over(&self) {
        let had = self.has_session();
        self.clear_session();
        if had {
            self.tell(&Session::default());
        }
    }

    /// Runs a limit check, unless they're turned off.
    pub(crate) fn check(&self, f: impl FnOnce() -> Result<()>) -> Result<()> {
        if self.0.checks { f() } else { Ok(()) }
    }

    /// Any request to the api, for endpoints this crate doesn't know yet. `path` starts after `/api/v1` and
    /// isn't escaped for you, `query` is. An empty answer comes back as `Null`.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), spaceten_api::Error> {
    /// use spaceten_api::{Client, Method};
    /// let tags = Client::new()?.call(Method::Get, "/layout-tags", &[], None)?;
    /// # Ok(()) }
    /// ```
    pub fn call(&self, method: Method, path: &str, query: &[(&str, &str)], body: Option<&Value>) -> Result<Value> {
        let odd = |c: char| !c.is_ascii_graphic() || "?#\\".contains(c);
        if !path.starts_with('/') || path.contains(odd) || path.split('/').any(dots) {
            return Err(Error::invalid("path", "expected something like /people/someone, parameters go into query"));
        }
        let mut r = Request::new(method, path.to_owned());
        r.query = query.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        r.body = body.map_or(Body::None, |b| Body::Json(b.clone()));
        let (endpoint, bytes) = self.answer(&r)?;
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&bytes).map_err(|e| unreadable(endpoint, &e))
    }

    /// Sends it and hands back the answer if the status is fine.
    fn send(&self, r: &Request) -> Result<ureq::Response> {
        let mut url = format!("{}/api/v1{}", self.0.site, r.path);
        for (i, (k, v)) in r.query.iter().enumerate() {
            url += if i == 0 { "?" } else { "&" };
            url += &format!("{}={}", escape(k), escape(v));
        }
        let (cookie, owner) = self.cookie();
        let mut q = self.0.agent.request(r.method.as_str(), &url).set("Accept", "application/json");
        if let Some(c) = &cookie {
            q = q.set("Cookie", c);
        }
        if r.method != Method::Get {
            // the site's guard against forged requests, plus what a browser sends on its own
            q = q.set("X-SpaceTen-Request", "1").set("Origin", &self.0.site);
            q = q.set("Referer", &format!("{}/", self.0.site));
        }
        let got = match &r.body {
            Body::None => q.call(),
            Body::Json(v) => q.set("Content-Type", "application/json").send_bytes(v.to_string().as_bytes()),
            Body::Raw { kind, bytes } => q.set("Content-Type", kind).send_bytes(bytes),
        };
        let res = match got {
            Ok(res) | Err(ureq::Error::Status(_, res)) => res,
            Err(ureq::Error::Transport(t)) => {
                // without the url: it has search words and ids in it
                let source = std::error::Error::source(&t).map(|s| s.to_string());
                let why = source.or_else(|| t.message().map(String::from));
                return Err(Error::Network(why.map_or_else(|| t.kind().to_string(), |w| format!("{}: {w}", t.kind()))));
            }
        };
        self.eat(&res.all("set-cookie"), owner);
        if (200..300).contains(&res.status()) { Ok(res) } else { Err(refusal(r, res)) }
    }

    fn answer(&self, r: &Request) -> Result<(String, Vec<u8>)> {
        let endpoint = r.name();
        let bytes = read(self.send(r)?, MAX_JSON, &endpoint)?;
        Ok((endpoint, bytes))
    }

    /// For answers we have a type for.
    pub(crate) fn json<T: DeserializeOwned>(&self, r: Request) -> Result<T> {
        let (endpoint, bytes) = self.answer(&r)?;
        let v: Value = serde_json::from_slice(&bytes).map_err(|e| unreadable(endpoint.clone(), &e))?;
        typed(v, endpoint)
    }

    /// For answers nobody has written down: whatever we can make of it, or nothing.
    pub(crate) fn maybe<T: DeserializeOwned>(&self, r: Request) -> Result<Option<T>> {
        let (endpoint, bytes) = self.answer(&r)?;
        Ok(serde_json::from_slice::<Value>(&bytes).ok().and_then(|v| typed(v, endpoint).ok()))
    }

    /// Whatever json came, `null`s and all. `Null` if it wasn't any.
    pub(crate) fn value(&self, r: Request) -> Result<Value> {
        Ok(serde_json::from_slice(&self.answer(&r)?.1).unwrap_or_default())
    }

    /// For answers nobody needs.
    pub(crate) fn done(&self, r: Request) -> Result<()> {
        self.answer(&r).map(drop)
    }

    /// A picture: its type and bytes.
    pub(crate) fn picture(&self, r: Request) -> Result<(String, Vec<u8>)> {
        let endpoint = r.name();
        let res = self.send(&r)?;
        let kind = res.content_type().to_owned();
        if !kind.starts_with("image/") {
            return Err(Error::Parse { endpoint, message: format!("expected a picture, got {kind}") });
        }
        Ok((kind, read(res, MAX_PICTURE, &endpoint)?))
    }
}

fn read(res: ureq::Response, max: usize, endpoint: &str) -> Result<Vec<u8>> {
    let mut b = vec![];
    res.into_reader().take(max as u64 + 1).read_to_end(&mut b).map_err(|e| Error::Network(e.to_string()))?;
    if b.len() > max {
        return Err(Error::Parse { endpoint: endpoint.to_owned(), message: "the answer is way too big".into() });
    }
    Ok(b)
}

pub(crate) fn typed<T: DeserializeOwned>(mut v: Value, endpoint: String) -> Result<T> {
    drop_nulls(&mut v);
    serde_json::from_value(v).map_err(|e| unreadable(endpoint, &e))
}

/// serde's messages quote the text that didn't fit. It can be private (a message, an e-mail, a key), so it's cut out.
fn unreadable(endpoint: String, e: &serde_json::Error) -> Error {
    use serde_json::error::Category;
    let message = match e.classify() {
        Category::Data => {
            let m = e.to_string();
            match (m.find("string \""), m.rfind("\", expected")) {
                (Some(a), Some(b)) if a < b => format!("{}{}", &m[..a + 6], &m[b + 1..]),
                _ => m,
            }
        }
        _ => format!("not json (line {}, column {})", e.line(), e.column()),
    };
    Error::Parse { endpoint, message }
}

/// To us `null` and "not there" are the same thing.
fn drop_nulls(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|_, v| !v.is_null());
            m.values_mut().for_each(drop_nulls);
        }
        Value::Array(a) => {
            a.retain(|v| !v.is_null());
            a.iter_mut().for_each(drop_nulls);
        }
        _ => {}
    }
}

/// Turns an error answer into an [`Error`].
fn refusal(r: &Request, res: ureq::Response) -> Error {
    let status = res.status();
    let retry_after = res.header("retry-after").and_then(|value| {
        let s = value.trim();
        if s.bytes().all(|b| b.is_ascii_digit()) {
            return s.parse().ok().map(Duration::from_secs);
        }
        let when = crate::time::http_date(s)?;
        Some(when.duration_since(std::time::SystemTime::now()).unwrap_or_default())
    });
    let mut body = vec![];
    let _ = res.into_reader().take(1 << 20).read_to_end(&mut body);
    let j: Value = serde_json::from_slice(&body).unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut fields = vec![];
    let detail = match &j["detail"] {
        Value::Array(a) => {
            for x in a {
                let place = x["loc"].as_array().into_iter().flatten();
                let place = place.map(|p| p.as_str().map_or_else(|| p.to_string(), String::from));
                let location = place.collect::<Vec<_>>().join(".");
                fields.push(FieldError { location, message: text(&x["msg"]), kind: text(&x["type"]) });
            }
            fields.iter().map(|f| f.message.as_str()).collect::<Vec<_>>().join(" ")
        }
        d => text(d),
    };
    // while signing in, 401 is about the password or the code, not about a session that ran out
    let entry = ["/auth/login", "/auth/register", "/auth/qr/consume", "/auth/password/"];
    let signing_in = entry.iter().any(|p| r.path.starts_with(p));
    if detail.to_ascii_lowercase().contains("captcha") {
        Error::CaptchaNeeded { detail }
    } else if status == 429 {
        Error::RateLimited { detail, retry_after }
    } else if status == 401 && !signing_in {
        Error::NotLoggedIn { detail }
    } else {
        Error::Status { status, detail, fields }
    }
}

enum Body {
    None,
    Json(Value),
    Raw { kind: String, bytes: Vec<u8> },
}

pub(crate) struct Request {
    method: Method,
    path: String,
    query: Vec<(String, String)>,
    body: Body,
}

impl Request {
    fn new(method: Method, path: String) -> Self {
        Request { method, path, query: vec![], body: Body::None }
    }

    /// `to(Get, "/people/{}/friends", &[id])`, every piece gets escaped.
    pub fn to(method: Method, template: &str, pieces: &[&str]) -> Result<Self> {
        let mut path = String::new();
        let mut pieces = pieces.iter();
        for (i, part) in template.split("{}").enumerate() {
            if i > 0 {
                let p = pieces.next().copied().unwrap_or_default();
                // an empty id or a pair of dots would turn this into a different endpoint
                if p.is_empty() || dots(p) {
                    return Err(Error::invalid("id", "empty or made of dots"));
                }
                path += &escape(p);
            }
            path += part;
        }
        debug_assert!(pieces.next().is_none(), "too many pieces for {template}");
        Ok(Self::new(method, path))
    }

    pub fn get(template: &str, pieces: &[&str]) -> Result<Self> {
        Self::to(Method::Get, template, pieces)
    }

    pub fn query(mut self, k: &str, v: impl ToString) -> Self {
        self.query.push((k.to_owned(), v.to_string()));
        self
    }

    /// Only if there's a value.
    pub fn query_opt(self, k: &str, v: Option<impl ToString>) -> Self {
        match v {
            Some(v) => self.query(k, v),
            None => self,
        }
    }

    /// `true` if set, nothing otherwise, the way the site does it.
    pub fn flag(self, k: &str, on: bool) -> Self {
        if on { self.query(k, "true") } else { self }
    }

    pub fn body(mut self, v: Value) -> Self {
        self.body = Body::Json(v);
        self
    }

    pub fn raw(mut self, kind: String, bytes: Vec<u8>) -> Self {
        self.body = Body::Raw { kind, bytes };
        self
    }

    fn name(&self) -> String {
        format!("{} {}", self.method.as_str(), self.path)
    }
}

/// `.` and `..` in any spelling, they'd climb to another path.
fn dots(p: &str) -> bool {
    let p = p.to_ascii_lowercase().replace("%2e", ".");
    p == "." || p == ".."
}

/// Like `encodeURIComponent`, a little stricter.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        let p = |t: &str, a: &[&str]| Request::get(t, a).map(|r| r.path);
        assert_eq!(p("/people/{}/friends", &["a/b?c=é"]).unwrap(), "/people/a%2Fb%3Fc%3D%C3%A9/friends");
        for bad in ["", ".", "..", "%2e%2E"] {
            assert!(p("/people/{}", &[bad]).is_err(), "{bad}");
        }
    }

    #[test]
    fn sites() {
        assert_eq!(check_site("https://144.31.192.138/").unwrap(), "https://144.31.192.138");
        assert!(check_site("http://127.0.0.1:80").is_ok() && check_site("http://[::1]:80").is_ok());
        let bad = [
            "",
            "144.31.192.138",
            "http://144.31.192.138",
            "http://127.0.0.1.example.org",
            "https://a@b",
            "https://x/api",
            "ftp://127.0.0.1",
            "http://localhost@evil.example",
        ];
        for bad in bad {
            assert!(check_site(bad).is_err(), "{bad}");
        }
    }
}
