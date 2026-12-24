//! Things that take more than one request: uploads, paging, checks before sending.

mod common;
use common::*;
use serde_json::{Value, json};
use spaceten_api::*;
use std::time::{Duration, SystemTime};

const GIF: &[u8] = b"GIF89a....";

fn quick() -> Patience {
    Patience { tries: 4, first: Duration::from_millis(1), then: Duration::from_millis(1) }
}

#[test]
fn upload_waits_until_ready() {
    let s = Server::start();
    let site = s.client();
    s.will(ok(json!({ "id": "m1" })));
    let id = site.media().upload_only(GIF).unwrap();
    let r = s.last();
    let kind = &r.headers["content-type"];
    let mark = kind.strip_prefix("multipart/form-data; boundary=").unwrap();
    let mut want = format!("--{mark}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"picture.gif\"\r\nContent-Type: image/gif\r\n\r\n").into_bytes();
    want.extend(GIF);
    want.extend(format!("\r\n--{mark}--\r\n").bytes());
    assert_eq!(r.body, want);

    // a word we don't know means "not yet", and so does a hiccup
    s.will(ok(json!({ "id": "m1", "state": "pending" })))
        .will(reply(503, json!({})))
        .will(ok(json!({ "id": "m1", "state": "polishing" })))
        .will(ok(json!({ "id": "m1", "state": "ready" })));
    site.media().wait(&id, &quick()).unwrap();

    s.will(ok(json!({ "id": "m1", "state": "rejected" })));
    assert!(matches!(site.media().wait(&id, &quick()), Err(Error::MediaRejected(_))));

    s.will(reply(404, json!({ "detail": "Image not found." })));
    assert_eq!(site.media().wait(&id, &quick()).unwrap_err().status(), Some(404));

    for _ in 0..4 {
        s.will(ok(json!({ "id": "m1", "state": "pending" })));
    }
    assert!(matches!(site.media().wait(&id, &quick()), Err(Error::MediaPending(i)) if i == id));
    assert_eq!(s.left(), 0);

    assert!(matches!(site.media().upload_only(b"hello"), Err(Error::Invalid { .. })));
    assert!(matches!(site.media().upload_only(&[GIF, &vec![0; 10 << 20]].concat()), Err(Error::Invalid { .. })));
}

#[test]
fn a_page_instead_of_a_picture() {
    let s = Server::start();
    s.will(ok(json!({})));
    assert!(matches!(s.guest().media().get(&"m1".into()), Err(Error::Parse { .. })));
}

fn entries(range: std::ops::Range<u32>) -> Value {
    range.map(|i| json!({ "id": format!("e{i}") })).collect()
}

#[test]
fn posts_page_by_page() {
    let s = Server::start();
    // someone posted in between, so the last one of page 1 is also the first of page 2
    s.will(ok(entries(0..20))).will(ok(entries(19..39))).will(ok(entries(39..42)));
    let ids: Vec<_> =
        s.guest().entries().iter(&EntriesQuery::new(EntryKind::Blog)).map(|e| e.unwrap().id.to_string()).collect();
    assert_eq!(ids, (0..42).map(|i| format!("e{i}")).collect::<Vec<_>>());
    assert_eq!(s.seen().len(), 3);
    assert!(s.last().path.contains("page=3"));

    // lazy
    s.will(ok(entries(0..20)));
    assert_eq!(s.guest().entries().iter(&EntriesQuery::new(EntryKind::Blog)).take(5).count(), 5);
    assert_eq!(s.seen().len(), 4);

    // an error ends it
    s.will(ok(entries(0..20))).will(reply(500, json!({})));
    let all: Vec<_> = s.guest().entries().iter(&EntriesQuery::new(EntryKind::Blog)).collect();
    assert_eq!(all.len(), 21);
    assert!(all[20].is_err());

    // the server stops giving out pages after 1000
    s.will(ok(entries(0..20)));
    assert_eq!(s.guest().entries().iter(&EntriesQuery::new(EntryKind::Blog).page(1000)).count(), 20);
    assert_eq!(s.left(), 0);
}

#[test]
fn people_page_by_page() {
    let s = Server::start();
    s.will(ok(entries(0..2))).will(ok(entries(2..3)));
    assert_eq!(s.guest().people().iter(&PeopleQuery::new().limit(2)).count(), 3);
    assert_eq!(s.last().line(), "GET /people?page=2&limit=2");
}

#[test]
fn history_goes_back() {
    let s = Server::start();
    let m = |p: i64| json!({ "id": format!("m{p}"), "position": p });
    s.will(ok(json!({ "messages": [m(5), m(6)], "next_before": 5 })))
        .will(ok(json!({ "messages": [m(3), m(4)], "next_before": 3 })))
        // a cursor that doesn't move must not loop
        .will(ok(json!({ "messages": [m(2)], "next_before": 3 })));
    let got: Vec<_> = s.client().chat().history(&"c1".into()).map(|m| m.unwrap().position).collect();
    assert_eq!(got, [6, 5, 4, 3, 2]);
    let asked: Vec<_> = s.seen().iter().map(|r| r.path.clone()).collect();
    assert_eq!(asked, ["", "?before=5", "?before=3"].map(|q| format!("/chat/conversations/c1/messages{q}")));
}

#[test]
fn the_other_walks() {
    let s = Server::start();
    let site = s.client();
    let c = |i: u32| json!({ "id": format!("k{i}") });
    let t = |i: u32, replies: Value| json!({ "root": c(i), "replies": replies, "reply_count": 3 });
    let on = CommentsOn::entry(&"e1".into());

    s.will(ok(json!({ "threads": [t(1, json!([]))], "has_more": true })))
        .will(ok(json!({ "threads": [t(2, json!([]))], "has_more": false })));
    assert_eq!(site.comments().threads_iter(&on).count(), 2);

    s.will(ok(json!({ "threads": [t(1, json!([c(2), c(3)]))], "has_more": true })))
        .will(ok(json!({ "threads": [t(1, json!([c(4)]))], "has_more": false })));
    assert_eq!(site.comments().replies(&on, &"k1".into()).count(), 3);
    assert_eq!(s.last().path, "/entries/e1/comments?threaded=true&thread_id=k1&page=2");

    s.will(ok(json!({ "items": [{ "id": 9 }], "next_before": "9" })))
        .will(ok(json!({ "items": [{ "id": "8" }], "next_before": null })));
    assert_eq!(site.notifications().iter(&NotificationCategory::Activity).count(), 2);
    assert_eq!(s.last().path, "/notifications?category=activity&before=9");

    s.will(ok(json!({ "items": [c(1)], "has_more": true }))).will(ok(json!({ "items": [], "has_more": true })));
    assert_eq!(site.me().friend_requests_iter(Direction::Outgoing).count(), 1);
    assert_eq!(s.left(), 0);
}

#[test]
fn notifications_stop_when_a_cursor_comes_back() {
    let s = Server::start();
    for (id, cursor) in [("9", "a"), ("8", "b"), ("7", "a"), ("6", "c")] {
        s.will(ok(json!({ "items": [{"id": id}], "next_before": cursor })));
    }
    let ids: Vec<_> = s
        .client()
        .notifications()
        .iter(&NotificationCategory::Activity)
        .take(4)
        .map(|item| item.unwrap().id.to_string())
        .collect();
    assert_eq!(ids, ["9", "8", "7"]);
    assert_eq!(s.seen().len(), 3);
}

#[test]
fn last_numbered_page_does_not_wrap() {
    let s = Server::start();
    let site = Client::builder().site(&s.url).check_limits(false).build().unwrap();
    s.will(ok(entries(0..20))).will(ok(entries(0..2)));
    let posts = EntriesQuery::new(EntryKind::Blog).page(u32::MAX);
    assert_eq!(site.entries().iter(&posts).collect::<Result<Vec<_>>>().unwrap().len(), 20);
    let people = PeopleQuery::new().limit(2).page(u32::MAX);
    assert_eq!(site.people().iter(&people).collect::<Result<Vec<_>>>().unwrap().len(), 2);
    assert_eq!(s.seen().len(), 2);
}

#[test]
fn many_notifications_go_in_parts() {
    let s = Server::start();
    s.will(empty()).will(empty()).will(empty());
    let ids: Vec<NotificationId> = (0..250).map(|i| i.to_string().into()).collect();
    s.client().notifications().mark_seen(&ids).unwrap();
    let sizes: Vec<_> = s.seen().iter().map(|r| r.json()["ids"].as_array().unwrap().len()).collect();
    assert_eq!(sizes, [100, 100, 50]);
    s.client().notifications().mark_seen(&[]).unwrap();
    assert_eq!(s.seen().len(), 3);
}

fn field<T: std::fmt::Debug>(r: Result<T>) -> &'static str {
    match r {
        Err(Error::Invalid { field, .. }) => field,
        r => panic!("{r:?}"),
    }
}

#[test]
fn limits_are_checked_before_sending() {
    let s = Server::start();
    let c = s.client();
    let ids = |n: usize| (0..n).map(|i| MediaId::from(i.to_string())).collect::<Vec<_>>();
    let k = CategoryId::from("k1");

    assert_eq!(field(c.chat().send(&"c".into(), &OutgoingMessage::text(" \n"))), "body");
    assert_eq!(field(c.chat().send(&"c".into(), &OutgoingMessage::text(&"x".repeat(8001)))), "body");
    assert_eq!(field(c.chat().send(&"c".into(), &OutgoingMessage::pictures(ids(5)))), "media");
    assert_eq!(field(c.comments().post(&CommentsOn::profile("x"), &NewComment::new(&"\n".repeat(400)), None)), "body");
    assert_eq!(field(c.me().update_profile(&ProfileUpdate::new())), "profile");
    assert_eq!(field(c.me().update_profile(&ProfileUpdate::new().mood(&"x".repeat(61)))), "mood");
    assert_eq!(field(c.me().request_relationship(&"u".into(), &"x".repeat(36))), "label");
    assert_eq!(field(c.me().set_links(&[NewLink { label: "x".into(), url: "javascript:alert(1)".into() }])), "url");
    assert_eq!(field(c.people().list(&PeopleQuery::new().limit(49))), "limit");
    assert_eq!(field(c.people().list(&PeopleQuery::new().search(&"x".repeat(81)))), "q");
    assert_eq!(field(c.entries().list(&EntriesQuery::new(EntryKind::Blog).page(0))), "page");
    assert_eq!(
        field(c.auth().update_account(&AccountUpdate { new_password: Some("short".into()), ..Default::default() })),
        "new_password"
    );

    assert_eq!(field(c.entries().create(&Draft::blog("", "x"), None)), "title");
    assert_eq!(field(c.entries().create(&Draft::bulletin("x", ""), None)), "body");
    assert_eq!(field(c.entries().create(&Draft::forum(&k, "x", "y").media(ids(1)), None)), "media");
    assert_eq!(field(c.entries().create(&Draft::blog("x", "y").lifespan(Lifespan::Day), None)), "lifespan");
    assert_eq!(field(c.entries().create(&Draft::layout("x", "y").tags((0..13).map(|i| i.to_string())), None)), "tags");
    assert!(matches!(c.entries().create(&Draft::blog("x", "y"), None), Err(Error::CaptchaNeeded { .. })));
    assert!(!Draft::layout("x", "y").needs_captcha());

    let ban = staff::NewSanction { kind: staff::SanctionKind::Temporary, reason: "x".into(), hours: None };
    assert_eq!(field(c.staff().sanction(&"u".into(), &ban)), "hours");
    assert_eq!(s.seen().len(), 0, "nothing may reach the server");

    // the site raised a limit, the program can go ahead
    let free = Client::builder().site(&s.url).check_limits(false).build().unwrap();
    s.will(ok(json!({ "id": "c" })));
    free.me().update_profile(&ProfileUpdate::new().mood(&"x".repeat(61))).unwrap();
}

#[test]
fn half_an_hour_to_edit() {
    let e: Entry =
        serde_json::from_value(json!({ "id": "e", "editable_until": "2026-12-09T10:50:11.554382+00:00" })).unwrap();
    let at = e.editable_until.as_ref().unwrap().to_system_time().unwrap();
    assert!(e.is_editable_at(at - Duration::from_secs(1)) && !e.is_editable_at(at));
    let e: Entry = serde_json::from_value(json!({ "id": "e", "pinned_until": "2026-12-09T10:50:11+00:00" })).unwrap();
    assert!(e.is_editable_at(SystemTime::now()), "no limit at all");
    assert!(e.is_pinned(at - Duration::from_secs(60)) && !e.is_pinned(at));
    assert_eq!(field(Draft::edit(&e)), "body");
}
