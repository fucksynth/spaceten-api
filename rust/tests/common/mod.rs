//! A tiny http server on this computer. It answers from a queue and remembers what it was asked.
#![allow(dead_code)]

use serde_json::Value;
use spaceten_api::{Client, Session};
use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

pub const COOKIE: &str = "sid=topsecret";

#[derive(Debug, Clone)]
pub struct Seen {
    pub method: String,
    /// With the parameters, without `/api/v1`.
    pub path: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl Seen {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }
    pub fn line(&self) -> String {
        format!("{} {}", self.method, self.path)
    }
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub fn reply(status: u16, body: Value) -> Reply {
    Reply { status, headers: vec![("Content-Type".into(), "application/json".into())], body: body.to_string().into() }
}

pub fn ok(body: Value) -> Reply {
    reply(200, body)
}

pub fn empty() -> Reply {
    Reply { status: 204, headers: vec![], body: vec![] }
}

impl Reply {
    pub fn header(mut self, k: &str, v: &str) -> Self {
        self.headers.retain(|h| k == "Set-Cookie" || !h.0.eq_ignore_ascii_case(k));
        self.headers.push((k.into(), v.into()));
        self
    }
    pub fn raw(mut self, b: &[u8]) -> Self {
        self.body = b.to_vec();
        self
    }
}

#[derive(Clone)]
pub struct Server {
    pub url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    next: Arc<Mutex<VecDeque<Reply>>>,
}

impl Server {
    pub fn start() -> Self {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let s = Server {
            url: format!("http://{}", l.local_addr().unwrap()),
            seen: Default::default(),
            next: Default::default(),
        };
        let me = s.clone();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let me = me.clone();
                std::thread::spawn(move || me.serve(c));
            }
        });
        s
    }

    fn serve(&self, c: TcpStream) -> Option<()> {
        let mut r = BufReader::new(c.try_clone().ok()?);
        let mut line = String::new();
        r.read_line(&mut line).ok()?;
        let mut p = line.split_whitespace();
        let (method, path) = (p.next()?.to_owned(), p.next()?.to_owned());
        let mut headers = BTreeMap::new();
        loop {
            let mut h = String::new();
            r.read_line(&mut h).ok()?;
            let Some((k, v)) = h.trim().split_once(':') else { break };
            headers.insert(k.to_ascii_lowercase(), v.trim().to_owned());
        }
        let len = headers.get("content-length").and_then(|n| n.parse().ok()).unwrap_or(0);
        let mut body = vec![0; len];
        r.read_exact(&mut body).ok()?;
        let path = path.strip_prefix("/api/v1").expect("everything lives under /api/v1").to_owned();
        self.seen.lock().unwrap().push(Seen { method, path, headers, body });
        let a = self
            .next
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| reply(500, serde_json::json!({ "detail": "nothing queued" })));
        let mut out = format!("HTTP/1.1 {} X\r\nConnection: close\r\n", a.status);
        if a.status != 204 {
            out += &format!("Content-Length: {}\r\n", a.body.len());
        }
        for (k, v) in &a.headers {
            out += &format!("{k}: {v}\r\n");
        }
        // in one piece, or windows sits on the second one for a while
        let out = [out.as_bytes(), b"\r\n", &a.body].concat();
        let mut c = c;
        c.write_all(&out).ok()
    }

    pub fn will(&self, r: Reply) -> &Self {
        self.next.lock().unwrap().push_back(r);
        self
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    pub fn last(&self) -> Seen {
        self.seen().pop().expect("nobody asked anything")
    }

    pub fn left(&self) -> usize {
        self.next.lock().unwrap().len()
    }

    pub fn client(&self) -> Client {
        let s = Session::from_cookie_header(COOKIE).unwrap();
        Client::builder().site(&self.url).session(s).build().unwrap()
    }

    pub fn guest(&self) -> Client {
        Client::builder().site(&self.url).build().unwrap()
    }
}
