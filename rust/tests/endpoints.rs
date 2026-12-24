//! Every documented endpoint once: the right method, path, parameters and body.

mod common;
use common::*;
use serde_json::{Value, json};
use spaceten_api::staff::*;
use spaceten_api::*;

/// All endpoints in the docs, as of 15.12.2026. `*` stands for one piece of the path.
const DOCUMENTED: &str = "
GET /auth/me
GET /auth/captcha
POST /auth/login
POST /auth/login/factor
POST /auth/register
POST /auth/register/confirm
POST /auth/logout
POST /auth/password/reset
POST /auth/password/reset/confirm
GET /auth/account
PATCH /auth/account
POST /auth/account/confirm
GET /auth/sessions
DELETE /auth/sessions/*
POST /auth/2fa/setup
POST /auth/2fa/enable
POST /auth/2fa/backup-codes
POST /auth/2fa/disable
POST /auth/qr
POST /auth/qr/consume
POST /auth/account/delete
POST /auth/account/delete/confirm
GET /people
GET /people/*
GET /people/*/friends
PATCH /me/profile
PUT /me/links
DELETE /me/links/*
PUT /me/profile/theme-media/*
DELETE /me/profile/theme-media/*
GET /chat/conversations
POST /chat/conversations
DELETE /chat/conversations/*
GET /chat/candidates
GET /chat/conversations/*/messages
POST /chat/conversations/*/messages
PATCH /chat/conversations/*/messages/*
PATCH /chat/conversations/*/preferences
GET /entries
GET /entries/*
POST /entries
PATCH /entries/*
DELETE /entries/*
GET /categories/*
GET /people/*/blog-subscription
PUT /people/*/blog-subscription
DELETE /people/*/blog-subscription
GET /people/*/comments
GET /entries/*/comments
POST /people/*/comments
POST /entries/*/comments
GET /comments/*
PATCH /comments/*
DELETE /comments/*
PUT /entries/*/comments/*/pin
DELETE /entries/*/comments/*/pin
PATCH /comments/*/reaction
PUT /entries/*/marks/*
DELETE /entries/*/marks/*
GET /layout-tags
GET /notifications/summary
GET /notifications
POST /notifications/ack
GET /notifications/settings
PUT /notifications/settings
GET /me/requests
PUT /me/friends/*
DELETE /me/friends/*
GET /me/favorites
PUT /me/favorites/*
DELETE /me/favorites/*
GET /me/blocks
PUT /me/blocks/*
DELETE /me/blocks/*
GET /me/relationships
POST /me/relationships
PUT /me/relationships/*
DELETE /me/relationships/*
POST /media
GET /media/*/status
GET /media/*
GET /media/blocked-avatar/*
POST /reports
POST /reports/status
GET /support/donations
GET /staff/stats
GET /staff/stats/activity
GET /staff/users
PATCH /staff/users/*/role
PATCH /staff/users/*/verification
PATCH /staff/users/*/support-badge
GET /staff/reports
PATCH /staff/reports/*/resolved
PATCH /staff/reports/*/dismissed
GET /staff/moderation/accounts
GET /staff/moderation/sanctions
POST /staff/moderation/accounts/*/sanctions
PATCH /staff/moderation/accounts/*/sanctions/*/revoke
GET /staff/moderation/accounts/*/permissions
PATCH /staff/moderation/accounts/*/permissions
GET /staff/networks
GET /staff/networks/lookup
GET /staff/users/*/networks
GET /staff/users/*/network-sessions
PUT /staff/networks/*/block
DELETE /staff/networks/*/block
PATCH /staff/networks/*/review
POST /staff/networks/*/batches
PATCH /staff/networks/batches/*/lift
GET /staff/networks/policy
PATCH /staff/networks/policy
GET /staff/registration
PATCH /staff/registration
GET /staff/publication-limits
PATCH /staff/publication-limits
GET /staff/edit-windows
PATCH /staff/edit-windows
GET /staff/content-pins
PUT /staff/content-pins
DELETE /staff/content-pins/*
GET /staff/categories/*
POST /staff/categories/*
PATCH /staff/categories/*/*
GET /staff/audit
GET /staff/apps
POST /staff/apps
PUT /staff/apps/*
POST /staff/apps/*/rotate
DELETE /staff/apps/*/key
GET /staff/apps/*/icon
";

struct Try {
    s: Server,
    site: Client,
}

impl Try {
    /// Queues the answer, makes the call, compares what arrived.
    fn go<T>(
        &self,
        answer: impl Into<Option<Value>>,
        want: &str,
        body: Value,
        f: impl FnOnce(&Client) -> Result<T>,
    ) -> T {
        self.s.will(answer.into().map_or_else(empty, ok));
        let got = f(&self.site).unwrap_or_else(|e| panic!("{want}: {e}"));
        let r = self.s.last();
        assert_eq!(r.line(), want);
        assert_eq!(r.json(), body, "{want}");
        got
    }

    fn get<T>(&self, answer: Value, want: &str, f: impl FnOnce(&Client) -> Result<T>) -> T {
        self.go(answer, &format!("GET {want}"), Value::Null, f)
    }
}

fn captcha() -> CaptchaAnswer {
    serde_json::from_value::<Captcha>(json!({ "id": "cid", "image": "" })).unwrap().answer("abc")
}

fn with_captcha(mut v: Value) -> Value {
    v["captcha_id"] = "cid".into();
    v["captcha"] = "abc".into();
    v
}

#[test]
fn all_of_them() {
    let s = Server::start();
    let t = Try { site: s.client(), s: s.clone() };
    auth(&t);
    people(&t);
    me(&t);
    chat(&t);
    posts(&t);
    comments(&t);
    notifications(&t);
    the_rest(&t);
    staff(&t);
    assert_eq!(s.left(), 0);

    // exact matches first, so /staff/networks/policy doesn't count as /staff/networks/*
    let documented: Vec<&str> = DOCUMENTED.trim().lines().collect();
    let mut missing: std::collections::BTreeSet<&str> = documented.iter().copied().collect();
    for r in s.seen() {
        let line = format!("{} {}", r.method, r.path.split('?').next().unwrap());
        let parts: Vec<&str> = line.split('/').collect();
        let fits = |d: &&&str| {
            let want: Vec<&str> = d.split('/').collect();
            want.len() == parts.len() && want.iter().zip(&parts).all(|(w, p)| *w == "*" || w == p)
        };
        let best = documented.iter().filter(fits).min_by_key(|d| d.matches('*').count());
        missing.remove(*best.unwrap_or_else(|| panic!("not in the docs: {line}")));
    }
    assert!(missing.is_empty(), "never called: {missing:#?}");
    assert_eq!(documented.len(), 130);
}

fn auth(t: &Try) {
    let who = json!({ "id": "u1", "username": "me", "display_name": "Me", "role": "moderator", "verified": true, "support_badge": false, "session_id": "s1" });
    let me = t.get(who.clone(), "/auth/me", |c| c.auth().me());
    assert_eq!((me.role, me.session_id), (Role::Moderator, Some("s1".into())));
    t.get(json!({ "id": "c", "image": "data:," }), "/auth/captcha", |c| c.auth().captcha());

    let body = with_captcha(json!({ "email": "e", "password": "p" }));
    let l = t.go(json!({ "ticket": "tk" }), "POST /auth/login", body, |c| c.auth().login("e", &"p".into(), captcha()));
    let Login::CodeNeeded(ticket) = l else { panic!() };
    let code = json!({ "ticket": "tk", "code": "1" });
    t.go(who.clone(), "POST /auth/login/factor", code.clone(), |c| c.auth().login_code(&ticket, "1"));

    let new =
        Registration { email: "e".into(), password: "p".into(), display_name: "N".into(), username: None, agree: true };
    let body =
        with_captcha(json!({ "email": "e", "password": "p", "display_name": "N", "username": null, "agree": true }));
    let l = t.go(who.clone(), "POST /auth/register", body, |c| c.auth().register(&new, captcha()));
    assert!(matches!(l, Login::Done(m) if m.username == "me"));
    t.go(who.clone(), "POST /auth/register/confirm", code.clone(), |c| c.auth().register_code(&ticket, "1"));

    let body = with_captcha(json!({ "email": "e" }));
    t.go(json!({ "ticket": "tk" }), "POST /auth/password/reset", body, |c| c.auth().reset_password("e", captcha()));
    let body = json!({ "ticket": "tk", "code": "1", "new_password": "n", "factor": "2" });
    t.go(None, "POST /auth/password/reset/confirm", body, |c| {
        c.auth().reset_password_code(&ticket, "1", &"n".into(), Some(&"2".into()))
    });

    let a = json!({ "email": "e", "username": "me", "language": "en", "private": false, "comment_policy": "none", "message_policy": "friends", "show_presence": false, "email_verified": true, "email_verified_by_policy": false, "two_factor_enabled": false });
    let a = t.get(a, "/auth/account", |c| c.auth().account());
    assert_eq!(a.message_policy, Policy::Friends);
    let body = json!({ "current_password": "p", "new_password": null, "email": null, "username": "nick", "display_name": null, "verify_email": false, "factor": null });
    let up = AccountUpdate { current_password: "p".into(), username: Some("nick".into()), ..Default::default() };
    let c = t.go(json!({ "ticket": "tk", "x": 1 }), "PATCH /auth/account", body, |c| c.auth().update_account(&up));
    let AccountChange::CodeNeeded(at) = c else { panic!() };
    t.go(None, "POST /auth/account/confirm", json!({ "ticket": "tk", "x": 1, "code": "9" }), |c| {
        c.auth().confirm_account(&at, "9")
    });

    let list = json!([{ "id": "s1", "device": "d", "client_type": "web", "created_at": "2026-12-09T09:54:28.587493+00:00", "expires_at": "2027-01-08T09:54:28.587493+00:00", "current": true }]);
    assert!(t.get(list, "/auth/sessions", |c| c.auth().sessions())[0].current);
    t.go(None, "DELETE /auth/sessions/s2", Value::Null, |c| c.auth().end_session(&"s2".into()));

    let proof = json!({ "current_password": "p", "factor": null });
    let setup = json!({ "ticket": "tk", "secret": "s", "image": "i" });
    let setup = t.go(setup, "POST /auth/2fa/setup", proof.clone(), |c| c.auth().set_up_two_factor(&"p".into()));
    let codes = json!({ "backup_codes": ["a", "b"] });
    let got = t.go(codes.clone(), "POST /auth/2fa/enable", code.clone(), |c| c.auth().enable_two_factor(&setup, "1"));
    assert_eq!(got.len(), 2);
    t.go(codes, "POST /auth/2fa/backup-codes", proof.clone(), |c| c.auth().new_backup_codes(&"p".into(), None));
    t.go(None, "POST /auth/2fa/disable", proof.clone(), |c| c.auth().disable_two_factor(&"p".into(), None));

    t.go(json!({ "image": "i" }), "POST /auth/qr", json!({ "factor": null }), |c| c.auth().make_qr(None));
    let token = "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789_-abcde";
    let link = format!(" https://144.31.192.138/qr-login#{token} ");
    t.go(who, "POST /auth/qr/consume", json!({ "token": token }), |c| c.auth().login_qr(&link.into()));
    assert!(matches!(t.site.auth().login_qr(&"hello".into()), Err(Error::Invalid { .. })));

    let tk = t.go(json!({ "ticket": "tk" }), "POST /auth/account/delete", proof, |c| {
        c.auth().delete_account(&"p".into(), None)
    });
    t.go(None, "POST /auth/account/delete/confirm", code, |c| c.auth().delete_account_forever(tk, "1"));
    assert!(!t.site.has_session());
    t.go(None, "POST /auth/logout", Value::Null, |c| c.auth().logout());
}

fn person() -> Value {
    json!({ "id": "u2", "username": "kit", "display_name": "Kit", "verified": false, "support_badge": false, "avatar_id": "m1", "online": true, "new_field": [1] })
}

fn people(t: &Try) {
    let q = PeopleQuery::new().view(PeopleView::Online).search("a b").page(2).limit(48);
    let l = t.get(json!([person()]), "/people?view=online&q=a%20b&page=2&limit=48", |c| c.people().list(&q));
    assert_eq!(l[0].extra["new_field"], json!([1]));
    t.get(json!([]), "/people", |c| c.people().list(&PeopleQuery::new()));

    let p = json!({
        "id": "u2", "username": "kit", "display_name": "Kit", "verification_reason": null, "created_at": "2026-12-09T09:48:01.519512+00:00",
        "comment_policy": "everyone", "friendship": "incoming", "views_count": 2, "early_app_user": true, "sensitive_content": true,
        "theme_media": ["m1"], "links": [{ "id": "l1", "label": "GitHub", "url": "https://github.com/x" }],
        "relationships": [{ "id": "r1", "label": "Rival", "username": "max", "display_name": "Max", "avatar_id": null, "verified": false, "support_badge": false }]
    });
    let p = t.get(p, "/people/kit", |c| c.people().get("kit"));
    assert_eq!((p.friendship, p.early_app_user, p.sensitive_content), (Some(Friendship::Incoming), true, true));
    assert_eq!(p.relationships[0].label, "Rival");
    t.get(person(), "/people/u2?count_view=true", |c| c.people().visit(&p.id));
    t.get(json!([person()]), "/people/u2/friends", |c| c.people().friends(&p.id));
    t.get(json!([]), "/people/u2/friends?q=x", |c| c.people().search_friends("u2", "x"));
    let b = t.get(json!({ "subscribers": 3, "subscribed": true }), "/people/u2/blog-subscription", |c| {
        c.people().blog_subscription(&p.id)
    });
    assert_eq!((b.subscribers, b.subscribed), (3, true));
    t.go(None, "PUT /people/u2/blog-subscription", Value::Null, |c| c.people().subscribe_to_blog(&p.id));
    t.go(None, "DELETE /people/u2/blog-subscription", Value::Null, |c| c.people().unsubscribe_from_blog(&p.id));
}

fn me(t: &Try) {
    let up = ProfileUpdate::new().mood("m").remove_avatar().private(true).comment_policy(Policy::Nobody);
    let body = json!({ "mood": "m", "avatar_id": null, "private": true, "comment_policy": "none" });
    t.go(person(), "PATCH /me/profile", body, |c| c.me().update_profile(&up));
    let l = [NewLink { label: "x".into(), url: "https://x.example".into() }];
    t.go(None, "PUT /me/links", json!({ "links": [{ "label": "x", "url": "https://x.example" }] }), |c| {
        c.me().set_links(&l)
    });
    t.go(None, "DELETE /me/links/l1", Value::Null, |c| c.me().remove_link(&"l1".into()));
    t.go(None, "PUT /me/profile/theme-media/m1", Value::Null, |c| c.me().add_theme_picture(&"m1".into()));
    t.go(None, "DELETE /me/profile/theme-media/m1", Value::Null, |c| c.me().remove_theme_picture(&"m1".into()));

    let r = json!({ "items": [{ "id": "u2", "username": "kit", "requester_id": "u2", "created_at": "2026-12-09T10:05:40+00:00" }], "total": 1, "page": 1, "has_more": false });
    let r = t.get(r, "/me/requests?direction=incoming&page=1", |c| c.me().friend_requests(Direction::Incoming, 1));
    let u = &r.items[0].id;
    t.go(None, "PUT /me/friends/u2", Value::Null, |c| c.me().add_friend(u));
    t.go(None, "DELETE /me/friends/u2", Value::Null, |c| c.me().remove_friend(u));
    t.get(json!([person()]), "/me/favorites", |c| c.me().favorites());
    t.go(None, "PUT /me/favorites/u2", Value::Null, |c| c.me().add_favorite(u));
    t.go(None, "DELETE /me/favorites/u2", Value::Null, |c| c.me().remove_favorite(u));
    t.get(json!([person()]), "/me/blocks", |c| c.me().blocks());
    t.go(None, "PUT /me/blocks/u2", Value::Null, |c| c.me().block(u));
    t.go(None, "DELETE /me/blocks/u2", Value::Null, |c| c.me().unblock(u));
    let r = t.get(
        json!([{ "id": "r1", "label": "Rival", "accepted": false, "recipient_id": "u1" }]),
        "/me/relationships",
        |c| c.me().relationships(),
    );
    assert_eq!(r[0].recipient_id, Some("u1".into()));
    t.go(None, "POST /me/relationships", json!({ "user_id": "u2", "label": "Rival" }), |c| {
        c.me().request_relationship(u, "Rival")
    });
    t.go(None, "PUT /me/relationships/r1", Value::Null, |c| c.me().accept_relationship(&r[0].id));
    t.go(None, "DELETE /me/relationships/r1", Value::Null, |c| c.me().end_relationship(&r[0].id));
}

fn chat(t: &Try) {
    let l = json!([{ "id": "c1", "other_id": "u2", "display_name": "Kit", "username": "kit", "avatar_id": null, "status": "hi", "unread": 2, "muted": false, "pinned": true, "from_them": 9, "version": 12 }]);
    let l = t.get(l, "/chat/conversations", |c| c.chat().conversations());
    assert_eq!((l[0].from_them, l[0].version.clone(), l[0].status.as_str()), (9, Some(json!(12)), "hi"));
    let c1 = &l[0].id;
    t.go(json!({ "id": "c1" }), "POST /chat/conversations", json!({ "user_id": "u2" }), |c| {
        c.chat().open(&"u2".into())
    });
    t.get(json!([person()]), "/chat/candidates?view=new", |c| c.chat().candidates(CandidatesView::default()));

    let page = json!({
        "conversation": { "other_id": "u2", "can_send": false },
        "messages": [{
            "id": "m1", "client_id": "cc", "position": 41, "sender_id": "u2", "body": "", "media": ["p1"], "reply_to": "m0",
            "reply_preview": { "sender_id": "u1", "position": 40, "body": "x", "media_id": null, "deleted": false },
            "reactions": [{ "account_id": "u1", "reaction": "❤️" }], "pinned": false, "read": true, "created_at": "2026-12-09T10:05:40+00:00",
            "edited_at": null, "deleted_at": null
        }],
        "cursor": 123, "next_before": null
    });
    let p = t.get(page.clone(), "/chat/conversations/c1/messages", |c| c.chat().messages(c1));
    assert!(!p.conversation.may_send() && p.pins.is_none() && p.next_before.is_none());
    assert_eq!(
        (p.cursor, p.messages[0].media.len(), p.messages[0].reactions[0].reaction.as_str()),
        (Some(123), 1, "❤️")
    );
    let m1 = &p.messages[0].id;
    t.get(page.clone(), "/chat/conversations/c1/messages?before=42", |c| c.chat().messages_before(c1, 42));
    t.get(page, "/chat/conversations/c1/messages?q=%D1%8F", |c| c.chat().search(c1, "я"));

    let m = OutgoingMessage::text("hey").reply_to(m1).with_pictures(["p1".into()]);
    let body = json!({ "client_id": m.client_id(), "body": "hey", "reply_to": "m1", "media": ["p1"] });
    let sent = t.go(json!({ "id": "m9", "position": 5 }), "POST /chat/conversations/c1/messages", body.clone(), |c| {
        c.chat().send(c1, &m)
    });
    assert_eq!(sent.unwrap().position, 5);
    // an answer in some other shape isn't a failure, and a repeat carries the same id
    assert!(
        t.go(json!({ "ok": true }), "POST /chat/conversations/c1/messages", body, |c| c.chat().send(c1, &m)).is_none()
    );
    let p = OutgoingMessage::pictures(["p1".into()]);
    let body = json!({ "client_id": p.client_id(), "body": "", "reply_to": null, "media": ["p1"] });
    t.go(None, "POST /chat/conversations/c1/messages", body, |c| c.chat().send(c1, &p));

    let at = "PATCH /chat/conversations/c1/messages/m1";
    t.go(None, at, json!({ "action": "edit", "body": "x" }), |c| c.chat().edit_message(c1, m1, "x"));
    t.go(None, at, json!({ "action": "hide" }), |c| c.chat().hide_message(c1, m1));
    t.go(None, at, json!({ "action": "delete" }), |c| c.chat().delete_message(c1, m1));
    t.go(None, at, json!({ "action": "pin", "pinned": true }), |c| c.chat().pin_message(c1, m1, true));
    t.go(None, at, json!({ "action": "react", "reaction": "🔥" }), |c| c.chat().react(c1, m1, Some(REACTIONS[5])));
    t.go(None, at, json!({ "action": "react", "reaction": null }), |c| c.chat().react(c1, m1, None));
    let at = "PATCH /chat/conversations/c1/preferences";
    t.go(None, at, json!({ "read_through": 41 }), |c| c.chat().mark_read(c1, 41));
    t.go(None, at, json!({ "pinned": true }), |c| c.chat().pin(c1, true));
    t.go(None, at, json!({ "muted": false }), |c| c.chat().mute(c1, false));
    t.go(None, at, json!({ "clear": true }), |c| c.chat().clear(c1));
    t.go(None, "DELETE /chat/conversations/c1", Value::Null, |c| c.chat().delete_for_both(c1));
}

fn posts(t: &Try) {
    let e = json!({
        "id": "e1", "author_id": "u2", "kind": "bulletin", "title": "T", "visibility": "link_only", "category_id": "k1", "body": "B",
        "created_at": "2026-12-09T10:20:11.554382+00:00", "expires_at": "2026-12-14T10:20:11.554382+00:00", "editable_until": null,
        "allow_comments": false, "my_marks": ["like", "superlike"], "media": [], "tags": [], "likes": 3
    });
    let q = EntriesQuery::new(EntryKind::Blog);
    let l = t.get(json!([e]), "/entries?kind=blog&compact=true&page=1&view=recent", |c| c.entries().list(&q));
    assert_eq!(l[0].my_marks, [Mark::Like, Mark::Other("superlike".into())]);
    let q = EntriesQuery::new(EntryKind::Forum)
        .popular()
        .full()
        .page(3)
        .author(&"u2".into())
        .category(&"k1".into())
        .tag("x y")
        .marked(Mark::Favorite)
        .closed()
        .subscribed()
        .friends();
    let want = "/entries?kind=forum&page=3&view=popular&author=u2&category=k1&tag=x%20y&mark=favorite&closed=true&subscribed_only=true&friends_only=true";
    t.get(json!([]), want, |c| c.entries().list(&q));
    let e = t.get(e, "/entries/e1", |c| c.entries().get(&"e1".into()));

    let d = Draft::blog("T", "").theme_css("a{}").media(["m1".into()]).visibility(Visibility::Favorites);
    let body = json!({ "kind": "blog", "title": "T", "body": "", "visibility": "favorites", "allow_comments": true, "theme_css": "a{}", "category_id": null, "media": ["m1"] });
    let made =
        t.go(json!({ "id": "e9" }), "POST /entries", with_captcha(body), |c| c.entries().create(&d, Some(captcha())));
    assert_eq!(made.id, "e9".into());
    let d = Draft::forum(&"k1".into(), "T", "B");
    let body = json!({ "kind": "forum", "title": "T", "body": "B", "visibility": "public", "category_id": "k1" });
    t.go(json!({ "id": "e9" }), "POST /entries", with_captcha(body), |c| c.entries().create(&d, Some(captcha())));
    let d = Draft::layout("T", "B").tags([" Dark", "dark", "", "2000s"]);
    let body = json!({ "kind": "layout", "title": "T", "body": "B", "visibility": "public", "allow_comments": true, "media": [], "tags": ["dark", "2000s"] });
    t.go(json!({ "id": "e9" }), "POST /entries", body, |c| c.entries().create(&d, None));

    // an edit keeps everything that was there, down to how long the bulletin lives
    let d = Draft::edit(&e).unwrap().title("new");
    let body = json!({ "title": "new", "body": "B", "visibility": "link_only", "allow_comments": false, "category_id": "k1", "lifespan": 5 });
    t.go(None, "PATCH /entries/e1", body, |c| c.entries().update(&e.id, &d));
    t.go(None, "DELETE /entries/e1", Value::Null, |c| c.entries().delete(&e.id));
    t.go(None, "PUT /entries/e1/marks/like", Value::Null, |c| c.entries().mark(&e.id, &Mark::Like));
    t.go(None, "DELETE /entries/e1/marks/favorite", Value::Null, |c| c.entries().unmark(&e.id, &Mark::Favorite));

    let k = json!([{ "id": "k1", "slug": "general", "name": "General", "description": "", "group_name": "SpaceTen", "archived": false, "topics_count": 307 }]);
    let k =
        t.get(k, "/categories/bulletin?include_archived=true", |c| c.entries().categories(&EntryKind::Bulletin, true));
    assert_eq!(k[0].group_name, "SpaceTen");
    assert_eq!(
        t.get(json!([{ "label": "dark", "count": 19 }]), "/layout-tags", |c| c.entries().layout_tags())[0].count,
        19
    );
}

fn comments(t: &Try) {
    let c1 = json!({ "id": "k1", "author_id": "u2", "parent_id": null, "body": "x", "reactions": { "❤️": 2 }, "my_reaction": "❤️", "editable_until": "2026-12-09T00:37:44.685557+00:00" });
    let on = CommentsOn::profile("kit");
    let post = CommentsOn::entry(&"e1".into());
    assert_eq!(t.get(json!([c1]), "/people/kit/comments", |c| c.comments().all(&on))[0].reactions["❤️"], 2);
    let threads =
        json!({ "threads": [{ "root": c1, "replies": [c1], "reply_count": 5 }], "has_more": true, "total": 28 });
    let p = t.get(threads.clone(), "/entries/e1/comments?threaded=true&page=2", |c| c.comments().threads(&post, 2));
    assert_eq!((p.total, p.threads[0].reply_count, p.has_more), (28, 5, true));
    let root = &p.threads[0].root.id;
    t.get(threads.clone(), "/people/kit/comments?threaded=true&page=1&profile_preview=true", |c| {
        c.comments().preview(&on)
    });
    t.get(threads, "/entries/e1/comments?threaded=true&thread_id=k1&page=1", |c| c.comments().thread(&post, root, 1));
    t.get(c1.clone(), "/comments/k1", |c| c.comments().get(root));

    let n = NewComment::new("hey").reply_to(root);
    let body = json!({ "body": "hey", "media": [], "parent_id": "k1" });
    t.go(c1.clone(), "POST /people/kit/comments", body.clone(), |c| c.comments().post(&on, &n, None));
    t.go(None, "POST /entries/e1/comments", with_captcha(body), |c| c.comments().post(&post, &n, Some(captcha())));
    t.go(None, "PATCH /comments/k1", json!({ "body": "y" }), |c| c.comments().edit(root, "y", None));
    t.go(None, "PATCH /comments/k1", json!({ "body": "y", "media": [] }), |c| c.comments().edit(root, "y", Some(&[])));
    t.go(None, "DELETE /comments/k1", Value::Null, |c| c.comments().delete(root));
    t.go(None, "PUT /entries/e1/comments/k1/pin", Value::Null, |c| c.comments().pin(&"e1".into(), root));
    t.go(None, "DELETE /entries/e1/comments/k1/pin", Value::Null, |c| c.comments().unpin(&"e1".into(), root));
    let r = t.go(
        json!({ "reactions": { "🔥": 1 }, "my_reaction": null }),
        "PATCH /comments/k1/reaction",
        json!({ "reaction": null }),
        |c| c.comments().react(root, None),
    );
    assert_eq!(r.my_reaction, None);
}

fn notifications(t: &Try) {
    let c = t.get(
        json!({ "messages": 1, "friends": 2, "relationships": 0, "activity": 4 }),
        "/notifications/summary",
        |c| c.notifications().summary(),
    );
    assert_eq!((c.messages, c.activity), (1, 4));
    let n = json!({ "items": [
        { "id": "138490", "category": "friends", "kind": "friend.request", "path": "/requests", "created_at": "2026-12-09T10:05:40.278982+00:00" },
        { "id": "138491", "category": "activity", "kind": "blog.liked", "path": "/blog/e1" }
    ], "next_before": "138490" });
    let tab = NotificationCategory::Friends;
    let n = t.get(n, "/notifications?category=friends&before=9", |c| c.notifications().list(&tab, Some(&"9".into())));
    assert_eq!(n.items[0].kind, NotificationKind::FriendRequest);
    assert_eq!(n.items[1].about(), Some(("blog", "liked")));
    let ids = [n.items[0].id.clone()];
    t.go(None, "POST /notifications/ack", json!({ "ids": ["138490"], "state": "seen" }), |c| {
        c.notifications().mark_seen(&ids)
    });
    t.go(None, "POST /notifications/ack", json!({ "ids": ["138490"], "state": "read" }), |c| {
        c.notifications().mark_read(&ids)
    });
    let all = json!({ "messages": true, "friends": true, "relationships": true, "activity": false, "previews": true });
    let mut x = t.get(all, "/notifications/settings", |c| c.notifications().settings());
    x.activity = true;
    let all = json!({ "messages": true, "friends": true, "relationships": true, "activity": true, "previews": true });
    t.go(None, "PUT /notifications/settings", all, |c| c.notifications().set_settings(&x));
}

fn the_rest(t: &Try) {
    let png = [0x89, b'P', b'N', b'G', 1, 2, 3];
    t.s.will(ok(json!({ "id": "m1" })));
    assert_eq!(t.site.media().upload_only(&png).unwrap(), "m1".into());
    assert_eq!(t.s.last().line(), "POST /media");
    let s = t.get(json!({ "id": "m1", "state": "pending" }), "/media/m1/status", |c| c.media().status(&"m1".into()));
    assert_eq!(s.state, MediaState::Pending);
    for (path, f) in [("GET /media/m1", true), ("GET /media/blocked-avatar/u2", false)] {
        t.s.will(empty().header("Content-Type", "image/webp").raw(b"pic"));
        t.s.will(ok(json!(null)).header("Content-Type", "image/webp").raw(b"pic"));
        // the first answer is a 204 without a picture in it, still no crash
        let _ = t.site.media().get(&"m0".into());
        let p = if f { t.site.media().get(&"m1".into()) } else { t.site.media().blocked_avatar(&"u2".into()) }.unwrap();
        assert_eq!((p.content_type.as_str(), p.bytes.as_slice()), ("image/webp", &b"pic"[..]));
        assert_eq!(t.s.last().line(), path);
    }

    let mut r = NewReport::new(ReportCategory::Rules, "spam").about(ReportTarget::Avatar("u2".into()));
    r.good_faith = true;
    let body = json!({ "category": "rules", "reason": "spam", "account_id": "u2", "profile_target": "avatar", "content_url": null, "contact_email": null, "full_name": null, "country": null, "good_faith": true, "related_case": null });
    let got = t.go(json!({ "case_code": "cc" }), "POST /reports", body, |c| c.reports().send(&r, None));
    let p = t.go(
        json!({ "status": "resolved", "decision_note": "ok" }),
        "POST /reports/status",
        json!({ "case_code": "cc" }),
        |c| c.reports().status(&got.case_code),
    );
    assert_eq!((p.status, p.decision_note.as_deref()), (ReportStatus::Resolved, Some("ok")));

    let d = json!({ "asset": "USDT", "network": "TON", "address": "A", "image": "i", "options": [{ "asset": "USDT", "network": "TRC20", "address": "B", "image": "i" }] });
    let d = t.get(d, "/support/donations", |c| c.donations());
    assert_eq!((d.main.address.as_str(), d.options[0].network.as_str()), ("A", "TRC20"));
}

fn staff(t: &Try) {
    let u: UserId = "u2".into();
    let why = || json!({ "reason": "spam" });
    t.go(None, "DELETE /entries/e1", why(), |c| c.staff().remove_entry(&"e1".into(), "spam"));
    t.go(None, "DELETE /comments/k1", why(), |c| c.staff().remove_comment(&"k1".into(), "spam"));
    let s =
        t.get(json!({ "accounts": { "total": 5 }, "reports": { "open": 1 } }), "/staff/stats", |c| c.staff().stats());
    assert_eq!(s.accounts["total"], 5);
    t.get(json!([{ "day": "2026-12-15", "posts": 3 }]), "/staff/stats/activity?days=14", |c| c.staff().activity(14));
    t.get(json!([person()]), "/staff/users?q=k&status=verified&page=1", |c| {
        c.staff().users("k", &UserFilter::Verified, 1)
    });
    t.go(None, "PATCH /staff/users/u2/role", json!({ "role": "support" }), |c| c.staff().set_role(&u, &Role::Support));
    t.go(None, "PATCH /staff/users/u2/verification", json!({ "verified": true, "reason": "r" }), |c| {
        c.staff().set_verified(&u, true, "r")
    });
    t.go(None, "PATCH /staff/users/u2/support-badge", json!({ "support_badge": false }), |c| {
        c.staff().set_support_badge(&u, false)
    });

    let case = json!([{ "id": "r1", "status": "open", "category": "rules", "reason": "x", "reporter": null }]);
    let want = "/staff/reports?queue=support&status=open&target=all&q=&limit=31&offset=0";
    t.get(case, want, |c| c.staff().cases(&CaseQuery::open(ReportQueue::Support)));
    let freeze = NewSanction { kind: SanctionKind::Freeze, reason: "x".into(), hours: None };
    let v = Verdict { note: "done".into(), sanctions: vec![freeze.clone()], remove_content: Some("bad".into()) };
    let sanction = json!({ "kind": "freeze", "reason": "x", "duration_hours": null });
    let body = json!({ "note": "done", "sanctions": [sanction], "remove_content": true, "removal_reason": "bad" });
    t.go(None, "PATCH /staff/reports/r1/resolved", body, |c| {
        c.staff().resolve(&ReportQueue::Moderation, &"r1".into(), &v)
    });
    let body = json!({ "note": "no", "sanctions": [], "remove_content": false, "removal_reason": null });
    t.go(None, "PATCH /staff/reports/r1/dismissed?queue=support", body, |c| {
        c.staff().dismiss(&ReportQueue::Support, &"r1".into(), "no")
    });

    t.get(json!([person()]), "/staff/moderation/accounts?q=kit", |c| c.staff().find_accounts("kit"));
    let x = json!([{ "id": "x1", "account_id": "u2", "kind": "comment", "reason": "x", "expires_at": null }]);
    let want = "/staff/moderation/sanctions?status=active&offset=30&account_id=u2";
    t.get(x.clone(), want, |c| c.staff().sanctions(&SanctionStatus::Active, Some(&u), 30));
    t.go(None, "POST /staff/moderation/accounts/u2/sanctions", sanction.clone(), |c| c.staff().sanction(&u, &freeze));
    t.go(None, "PATCH /staff/moderation/accounts/u2/sanctions/x1/revoke", json!({ "note": "n" }), |c| {
        c.staff().lift_sanction(&u, &"x1".into(), "n")
    });
    let x = t.get(x, "/staff/moderation/accounts/u2/permissions", |c| c.staff().permissions(&u));
    let ch = [PermissionChange { kind: x[0].kind.clone(), expected: Some(x[0].id.clone()), hours: Some(24) }];
    let body = json!({ "reason": "r", "changes": [{ "kind": "comment", "expected_id": "x1", "duration_hours": 24 }] });
    t.go(None, "PATCH /staff/moderation/accounts/u2/permissions", body, |c| c.staff().set_permissions(&u, &ch, "r"));

    t.get(json!([{ "ip": "::1", "matching_count": 5 }]), "/staff/networks?offset=0", |c| c.staff().networks(0));
    let d = json!({ "ip": "::1", "accounts": [], "batches": [{ "id": "b1", "kind": "ban", "active": 2 }], "block": null, "review": { "auto_exempt": true } });
    let d = t.get(d, "/staff/networks/lookup?ip=%3A%3A1&offset=0", |c| c.staff().network("::1", 0));
    assert!(d.block.is_none() && d.review.unwrap().auto_exempt);
    t.get(json!([{ "ip": "::1" }]), "/staff/users/u2/networks?offset=0", |c| c.staff().user_networks(&u, 0));
    t.get(json!([{ "ip": "::1" }]), "/staff/users/u2/network-sessions", |c| c.staff().user_network_sessions(&u));
    t.go(None, "PUT /staff/networks/%3A%3A1/block", why(), |c| c.staff().block_network("::1", "spam"));
    t.go(None, "DELETE /staff/networks/%3A%3A1/block", Value::Null, |c| c.staff().unblock_network("::1"));
    t.go(None, "PATCH /staff/networks/%3A%3A1/review", json!({ "exempt": true }), |c| {
        c.staff().exempt_network("::1", true)
    });
    let n = t.go(json!({ "affected": 6 }), "POST /staff/networks/%3A%3A1/batches", sanction, |c| {
        c.staff().sanction_network("::1", &freeze)
    });
    assert_eq!(n, 6);
    t.go(None, "PATCH /staff/networks/batches/b1/lift", why(), |c| {
        c.staff().lift_network_sanction(&"b1".into(), "spam")
    });
    assert!(t.get(json!({ "automatic_bans": true }), "/staff/networks/policy", |c| c.staff().automatic_bans()));
    t.go(None, "PATCH /staff/networks/policy", json!({ "automatic_bans": false }), |c| {
        c.staff().set_automatic_bans(false)
    });

    assert!(
        !t.get(json!({ "email_code_required": false }), "/staff/registration", |c| c.staff().email_code_required())
    );
    t.go(None, "PATCH /staff/registration", json!({ "email_code_required": true }), |c| {
        c.staff().set_email_code_required(true)
    });
    let l = t.get(json!({ "blog": { "max_count": 3, "window_minutes": 60 } }), "/staff/publication-limits", |c| {
        c.staff().publication_limits()
    });
    assert_eq!(l["blog"].max_count, 3);
    t.go(None, "PATCH /staff/publication-limits", json!({ "blog": { "max_count": 1, "window_minutes": 5 } }), |c| {
        c.staff().set_publication_limits(&[("blog", 1, 5)])
    });
    assert_eq!(t.get(json!({ "blog": 30 }), "/staff/edit-windows", |c| c.staff().edit_windows())["blog"], 30);
    t.go(None, "PATCH /staff/edit-windows", json!({ "comment": 0 }), |c| c.staff().set_edit_windows(&[("comment", 0)]));
    t.get(json!([{ "id": "e1", "kind": "blog", "title": "T" }]), "/staff/content-pins", |c| c.staff().pins());
    t.go(None, "PUT /staff/content-pins", json!({ "link": "/blog/e1", "minutes": 60 }), |c| {
        c.staff().pin("/blog/e1", 60)
    });
    t.go(None, "DELETE /staff/content-pins/e1", Value::Null, |c| c.staff().unpin(&"e1".into()));

    let forum = EntryKind::Forum;
    t.get(json!([{ "id": "k1", "group_order": 2 }]), "/staff/categories/forum", |c| c.staff().categories(&forum));
    let e = CategoryEdit { name: "N".into(), group_name: "G".into(), ..Default::default() };
    let mut body = json!({ "name": "N", "group_name": "G", "description": "", "group_order": 0, "display_order": 0, "archived": false });
    t.go(None, "PATCH /staff/categories/forum/k1", body.clone(), |c| {
        c.staff().update_category(&forum, &"k1".into(), &e)
    });
    body["slug"] = Value::Null;
    t.go(None, "POST /staff/categories/forum", body, |c| c.staff().add_category(&forum, &e, None));
    t.get(json!([{ "what": "ever" }]), "/staff/audit", |c| c.staff().audit());

    let a =
        json!({ "items": [{ "id": "a1", "name": "bot", "scopes": ["people:read", "mail:read"] }], "has_more": false });
    let a = t.get(a, "/staff/apps?page=1", |c| c.staff().apps(1));
    assert_eq!(a.items[0].scopes, [AppScope::PeopleRead, AppScope::Other("mail:read".into())]);
    let e = AppEdit { name: "bot".into(), scopes: vec![AppScope::EntriesRead], ..Default::default() };
    let body = json!({ "name": "bot", "description": "", "allowed_networks": [], "scopes": ["entries:read"] });
    let k =
        t.go(json!({ "key": "topsecret", "name": "bot" }), "POST /staff/apps", body.clone(), |c| c.staff().add_app(&e));
    assert!(!format!("{k:?}").contains("topsecret"));
    let a1 = &a.items[0].id;
    t.go(None, "PUT /staff/apps/a1", body, |c| c.staff().update_app(a1, &e));
    t.go(json!({ "key": "k" }), "POST /staff/apps/a1/rotate", Value::Null, |c| c.staff().rotate_app_key(a1));
    t.go(None, "DELETE /staff/apps/a1/key", Value::Null, |c| c.staff().revoke_app_key(a1));
    t.s.will(ok(json!(null)).header("Content-Type", "image/png").raw(b"pic"));
    assert_eq!(t.site.staff().app_icon(a1).unwrap().bytes, b"pic");
    assert_eq!(t.s.last().line(), "GET /staff/apps/a1/icon");
}
