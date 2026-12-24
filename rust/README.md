# spaceten-api

[ english | [русский](README-RU.md) ]

a rust client for [spaceten](https://144.31.192.138/). typed requests and responses, both websockets,
picture uploads, paging. it's not official, the site never published docs, so we wrote down what it does and built on
that.

```rust
use spaceten_api::{Client, EntriesQuery, EntryKind};

let site = Client::new()?;
for post in site.entries().iter(&EntriesQuery::new(EntryKind::Blog)).take(30) {
    println!("{}", post?.title);
}
```

## what's in it

- **130 http endpoints and 2 websockets**: sign-in, profiles, chats, blogs, bulletins, the forum, layouts, comments,
  notifications, friends, uploads, reports, the mod panel
- no dedicated methods for ads or the reports summary yet
- **blocking**, with a handful of dependencies: ureq, native-tls, tungstenite, serde. got async? run it on your
  runtime's blocking pool. `Client` is `Send + Sync` and cheap to clone
- **one error type**: no connection, not signed in, captcha needed, rate limit, the site said no (with its own words),
  weird answer, over the limit
- **doesn't fall over when the site changes**: unknown fields are fine, unknown enum values stay readable, and
  `Client::call` reaches endpoints we haven't met yet
- **checks lengths before sending**, counting the way the site does
- **sockets** ping, reconnect and pick up where they left off

## your session

it's yours. you hand it over, you get it back with `client.session()`, you keep it somewhere safe. the crate never
writes it to disk, never logs it and hides it in `Debug`. it won't go over plain http either, except to your own
computer.

## captcha

some things want one: signing in, new posts, forum replies. you get the picture, a person types it in, you pass it on.
there's nothing here to solve it with and there won't be.

## certificate

the site sits on a bare ip but its certificate is a normal let's encrypt one, so it's checked as usual. it changes
every few days, so don't pin it. old computer that doesn't know the root? `add_root_certificate_pem`. there's no
"trust anything" switch.

## how sure we are

each method says it in its docs:

- **live**: we saw the server's real answer
- **in use**: our own programs call it, so the request works. the answer wasn't written down
- **site code**: read out of the site's javascript, never called by us. the whole mod panel is like that

## try it

```
cargo run --example browse -- someone
cargo run --example sign_in
cargo test        # offline, against a little server on your own machine
cargo doc --open
```

on windows with the bare gnu toolchain and no mingw, newer `schannel` and `getrandom` want an assembler.
`Cargo.lock` and `.cargo/config.toml` here already deal with that. in your own project copy that config and run
`cargo update -p native-tls --precise 0.2.14` and `cargo update -p schannel --precise 0.1.27`.

## be nice

the site is small. use `.pause()` when you read a lot, put an honest name into `user_agent`, and use
`people().visit()` only when a person really opened the profile, it bumps their view counter.

mit
