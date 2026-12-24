//! The client itself: headers, the session, errors, tolerance.

mod common;
use common::*;
use serde_json::json;
use spaceten_api::*;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[test]
fn headers() {
    let s = Server::start();
    let site = s.client();
    s.will(ok(json!([])));
    site.chat().conversations().unwrap();
    let r = s.last();
    assert_eq!(r.headers["cookie"], COOKIE);
    assert!(r.headers["user-agent"].starts_with("spaceten-api/"));
    assert!(!r.headers.contains_key("x-spaceten-request"), "only writes carry it");

    s.will(empty());
    site.me().add_friend(&"u1".into()).unwrap();
    let r = s.last();
    assert_eq!(r.headers["x-spaceten-request"], "1");
    assert_eq!(r.headers["origin"], s.url);
    assert!(!r.headers.contains_key("content-type"));

    s.will(ok(json!([])));
    s.guest().people().list(&PeopleQuery::new()).unwrap();
    assert!(!s.last().headers.contains_key("cookie"));
}

#[test]
fn session_follows_the_server() {
    let s = Server::start();
    let saved: Arc<Mutex<Vec<Option<String>>>> = Default::default();
    let keep = saved.clone();
    let site = Client::builder()
        .site(&s.url)
        .on_session_change(move |x| keep.lock().unwrap().push(x.map(Session::expose_cookie_header)))
        .build()
        .unwrap();
    assert!(site.session().is_none());

    let cap = json!({ "id": "c1", "image": "data:image/png;base64,Zm9v" });
    s.will(ok(cap)).will(ok(json!({ "ticket": "t1" })));
    let cap = site.auth().captcha().unwrap();
    assert_eq!(cap.picture(), Some(("image/png", b"foo".to_vec())));
    let Login::CodeNeeded(t) = site.auth().login("a@b.example", &"pw".into(), cap.answer(" xyz ")).unwrap() else {
        panic!()
    };
    let want = json!({ "email": "a@b.example", "password": "pw", "captcha_id": "c1", "captcha": "xyz" });
    assert_eq!(s.last().json(), want);

    let me = json!({ "id": "u1", "username": "me", "role": "member" });
    s.will(ok(me.clone()).header("Set-Cookie", "sid=fresh; Path=/; HttpOnly; Max-Age=2592000"));
    assert_eq!(site.auth().login_code(&t, "123456").unwrap().id, "u1".into());
    assert_eq!(s.last().json(), json!({ "ticket": "t1", "code": "123456" }));
    assert_eq!(site.session().unwrap().expose_cookie_header(), "sid=fresh");

    // restored elsewhere
    let other = Client::builder().site(&s.url).session(site.session().unwrap()).build().unwrap();
    s.will(ok(me));
    other.auth().me().unwrap();
    assert_eq!(s.last().headers["cookie"], "sid=fresh");

    s.will(empty());
    site.auth().logout().unwrap();
    assert!(site.session().is_none());
    assert_eq!(*saved.lock().unwrap(), [Some("sid=fresh".to_owned()), None]);
}

#[test]
fn logout_without_a_connection_keeps_the_session() {
    let s = Server::start();
    s.will(reply(502, json!({})));
    let site = s.client();
    assert!(site.auth().logout().is_err());
    assert!(site.has_session());
}

#[test]
fn secrets_stay_out_of_debug() {
    let s = Server::start();
    let site = s.client();
    assert!(!format!("{site:?}").contains("topsecret"));
    let b = Client::builder().session(Session::from_cookie_header(COOKIE).unwrap());
    assert!(!format!("{b:?}").contains("topsecret"));

    s.will(ok(json!({ "email": "topsecret", "comment_policy": "none" })));
    let a = site.auth().account().unwrap();
    assert!(!format!("{a:?}").contains("topsecret"));
    assert_eq!((a.email.expose(), a.comment_policy), ("topsecret", Policy::Nobody));

    s.will(ok(json!({ "ticket": "topsecret", "email": null })));
    let up = AccountUpdate { current_password: "topsecret".into(), ..Default::default() };
    assert!(!format!("{up:?}").contains("topsecret"));
    let c = site.auth().update_account(&up).unwrap();
    assert!(!format!("{c:?}").contains("topsecret"));
    let AccountChange::CodeNeeded(t) = c else { panic!() };
    s.will(ok(json!({ "username": "new" })));
    assert_eq!(site.auth().confirm_account(&t, "1").unwrap().username.as_deref(), Some("new"));
    assert_eq!(
        s.last().json(),
        json!({ "ticket": "topsecret", "email": null, "code": "1" }),
        "everything goes back as it came"
    );
}

#[test]
fn errors() {
    let s = Server::start();
    let site = s.client();
    let get = |r: Reply| {
        s.will(r);
        site.people().get("x").unwrap_err()
    };

    assert!(
        matches!(get(reply(401, json!({ "detail": "Sign in to continue." }))), Error::NotLoggedIn { detail } if detail == "Sign in to continue.")
    );

    let e = get(reply(404, json!({ "detail": "Profile not found." })));
    assert_eq!((e.status(), e.to_string().as_str(), e.is_temporary()), (Some(404), "Profile not found. (404)", false));

    let e = get(reply(
        422,
        json!({ "detail": [{ "loc": ["query", "limit"], "msg": "Too big", "type": "less_than_equal" }, { "loc": ["body", 0], "msg": "Bad" }] }),
    ));
    let Error::Status { status: 422, detail, fields } = e else { panic!("{e:?}") };
    assert_eq!(detail, "Too big Bad");
    assert_eq!(
        (fields[0].location.as_str(), fields[0].kind.as_str(), fields[1].location.as_str()),
        ("query.limit", "less_than_equal", "body.0")
    );

    let e = get(reply(429, json!({ "detail": "Slow down." })).header("Retry-After", "7"));
    assert!(matches!(e, Error::RateLimited { retry_after: Some(d), .. } if d == Duration::from_secs(7)));

    let e = get(reply(429, json!({})).header("Retry-After", "Thu, 01 Jan 1970 00:00:00 GMT"));
    assert!(matches!(e, Error::RateLimited { retry_after: Some(Duration::ZERO), .. }));
    let e = get(reply(429, json!({})).header("Retry-After", "later"));
    assert!(matches!(e, Error::RateLimited { retry_after: None, .. }));

    for status in [400, 403, 422] {
        assert!(matches!(
            get(reply(status, json!({ "detail": "Complete the CAPTCHA." }))),
            Error::CaptchaNeeded { .. }
        ));
    }

    // a proxy's html page
    let e = get(reply(502, json!(null)).header("Content-Type", "text/html").raw(b"<h1>bad gateway</h1>"));
    assert!(matches!(&e, Error::Status { status: 502, detail, .. } if detail.is_empty()) && e.is_temporary());

    // a redirect is not followed, the cookie stays home
    assert_eq!(get(reply(302, json!(null)).header("Location", "http://127.0.0.1:9/")).status(), Some(302));

    // nobody home. some systems refuse at once, some keep quiet, then the connect timeout has to end it
    let t = std::time::Instant::now();
    let gone =
        Client::builder().site("http://127.0.0.1:9").connect_timeout(Duration::from_millis(500)).build().unwrap();
    assert!(matches!(gone.people().get("x"), Err(Error::Network(m)) if !m.contains("/people")));
    assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());

    // someone's home but says nothing
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let mute = Client::builder().site(&url).timeout(Duration::from_millis(300)).build().unwrap();
    assert!(matches!(mute.people().get("x"), Err(Error::Network(_))));
    assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
}

#[test]
fn wrong_password_is_not_a_lost_session() {
    let s = Server::start();
    let cap = || serde_json::from_value::<Captcha>(json!({ "id": "c", "image": "" })).unwrap().answer("x");
    s.will(reply(401, json!({ "detail": "Wrong e-mail or password." })));
    let e = s.guest().auth().login("a", &"b".into(), cap()).unwrap_err();
    assert!(matches!(e, Error::Status { status: 401, .. }));
}

#[test]
fn parse_errors_say_where_but_not_what() {
    let s = Server::start();
    let site = s.client();
    s.will(ok(json!({ "messages": [{ "id": "m1", "position": "topsecret \" x", "body": "hi" }] })));
    let e = site.chat().messages(&"c1".into()).unwrap_err();
    let Error::Parse { endpoint, message } = &e else { panic!("{e:?}") };
    assert_eq!(endpoint, "GET /chat/conversations/c1/messages");
    assert!(message.contains("expected i64") && !message.contains("topsecret"), "{message}");

    s.will(ok(json!({ "username": "no id" })));
    assert!(site.auth().me().unwrap_err().to_string().contains("missing field `id`"));

    s.will(ok(json!(null)).raw(b"<html>"));
    assert!(site.auth().me().unwrap_err().to_string().contains("not json"));
}

#[test]
fn the_server_may_change() {
    let s = Server::start();
    let site = s.client();
    s.will(ok(json!({
        "id": 7, "username": null, "status": null, "friendship": "best_friends", "comment_policy": "mutuals",
        "shoe_size": 43, "theme_media": null, "links": [{ "id": "l1", "label": "x", "url": "y", "color": "red" }],
    })));
    let p = site.people().get("x").unwrap();
    assert_eq!(p.id, "7".into());
    assert_eq!(p.username, "");
    assert_eq!(p.friendship, Some(Friendship::Other("best_friends".into())));
    assert_eq!(p.comment_policy.as_str(), "mutuals");
    assert_eq!(p.extra["shoe_size"], 43);
    assert_eq!(p.links.len(), 1);
    assert_eq!(serde_json::to_value(&p).unwrap()["friendship"], "best_friends", "survives being saved");
}

#[test]
fn an_old_answer_cannot_touch_a_new_session() {
    // the request is answered only after the program has switched accounts
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let slow = Client::builder()
        .site(&format!("http://{}", l.local_addr().unwrap()))
        .session(Session::from_cookie_header("sid=a").unwrap())
        .build()
        .unwrap();
    let t = std::thread::spawn({
        let slow = slow.clone();
        move || slow.me().add_friend(&"u1".into())
    });
    let (mut c, _) = l.accept().unwrap();
    slow.set_session(Session::from_cookie_header("sid=b").unwrap());
    use std::io::{Read, Write};
    let _ = c.read(&mut [0; 4096]).unwrap();
    c.write_all(b"HTTP/1.1 204 X\r\nSet-Cookie: sid=a2\r\nConnection: close\r\n\r\n").unwrap();
    t.join().unwrap().unwrap();
    assert_eq!(slow.session().unwrap().expose_cookie_header(), "sid=b");
}

#[test]
fn raw_calls() {
    let s = Server::start();
    let site = s.client();
    s.will(ok(json!({ "a": null })));
    assert_eq!(site.call(Method::Get, "/new/thing", &[("q", "a b&c")], None).unwrap(), json!({ "a": null }));
    assert_eq!(s.last().line(), "GET /new/thing?q=a%20b%26c");
    s.will(empty());
    assert!(site.call(Method::Delete, "/new/thing", &[], None).unwrap().is_null());
    for bad in ["new", "/a?b", "/a/../b", "/a/%2e%2E/b", "/a b", "/a#b"] {
        assert!(matches!(site.call(Method::Get, bad, &[], None), Err(Error::Invalid { .. })), "{bad}");
    }
    assert!(matches!(site.people().get(".."), Err(Error::Invalid { .. })));
}
