# spaceten api

[ english | [русский](README-RU.md) ]

docs for the api behind [spaceten](https://144.31.192.138/). there are no official ones, so we wrote down what
it can do ourselves: from the site's code, from real answers and from what our own apps use. checked on
16 december 2026.

**the pages themselves are in russian for now.** paths, fields and code are the same in any language, and a
translator handles the rest.

## where to start

```js
// reading a profile needs no login (node, not some other web page)
const p = await fetch("https://144.31.192.138/api/v1/people/nick").then(r => r.json());
console.log(p.display_name, p.status);
```

```js
// changing things works from the site's page while you're logged in
await fetch("/api/v1/me/profile", {
  method: "PATCH",
  credentials: "same-origin",
  headers: { "Content-Type": "application/json", "X-SpaceTen-Request": "1" },
  body: JSON.stringify({ status: "reading the docs" }),
});
```

three things everybody trips over:

- every request that changes something needs the `X-SpaceTen-Request: 1` header
- `?count_view=true` on a profile bumps its view counter. only use it when a person really opened the profile
- login, new posts and forum replies want a captcha. a person types it, there's nothing here about getting around it

## what's where

| file | what's inside |
| --- | --- |
| [general](docs/general.md) | the basics: address, headers, errors, paging, limits, every endpoint in one table |
| [auth](docs/auth.md) | login, captcha, signup, account, sessions, 2fa, qr login |
| [people-profile](docs/people-profile.md) | people, search, the profile and its fields |
| [chat](docs/chat.md) | conversations, messages and both websockets |
| [entries-blog-bulletins-forum](docs/entries-blog-bulletins-forum.md) | blogs, bulletins, the forum, sections, subscriptions |
| [comments-reactions-marks](docs/comments-reactions-marks.md) | comments, reactions, likes, favorites |
| [layouts](docs/layouts.md) | layouts and tags |
| [notifications](docs/notifications.md) | notifications and counters |
| [friends-relationships-blocks-favorites](docs/friends-relationships-blocks-favorites.md) | friends, requests, relationships, blocks |
| [media](docs/media.md) | uploading and serving pictures |
| [ads](docs/ads.md) | the banners in blog and bulletin lists |
| [reports](docs/reports.md) | reports |
| [site-limits](docs/site-limits.md) | what html and css a profile may have, field lengths |
| [frontend](docs/frontend.md) | the site's page addresses, classes and events |
| [examples-curl](docs/examples-curl.md) | copy-paste curl commands with real outputs (checked 17 dec) |
| [infrastructure](infrastructure.md) | the server behind the site: ip, hosting, nginx, tls, headers, caching |
| [postman](postman/README.md) | postman collection: 89 requests in 9 folders, ready to import |

## how sure we are

every bit has a mark on it:

- **живой ответ** (live answer): we saw a real answer from the server
- **из наших программ** (from our apps): we use it and it works
- **из кода** (from the code): read in the site's code, never called it ourselves

the site changes without a warning. found something that's off? open an issue or a pull request.
moderator endpoints aren't in here.

## tools

- **postman**: import [`postman/Spaceten API.postman_collection.json`](postman/Spaceten%20API.postman_collection.json).
  public requests work right away; for the rest paste your session cookie into the `cookie` variable —
  the collection adds `Origin` and `X-SpaceTen-Request` on its own.
- **curl**: [`docs/examples-curl.md`](docs/examples-curl.md) has tested commands for public reads, errors,
  login with a cookie jar, uploads and the websocket handshake.

## the server behind it

[`infrastructure.md`](infrastructure.md): the ip belongs to a u1host kvm vps in frankfurt, nginx in front,
a short-lived let's encrypt certificate issued for the bare ip, the full list of security headers and cache
rules. checked 17 dec 2026.

## be nice

it's a small site on one server. don't hammer it: pause between requests and don't scrape people's profiles in bulk.

## who runs on this

- [spaceten web desktop](https://github.com/fucksynth/spaceten-web-desktop), a client for windows
- [spaceten for iphone](https://github.com/fucksynth/spaceten-ios)
- [spaceten studio](https://github.com/fucksynth/spaceten-studio), a theme editor for your profile

this is a fan project, the people behind spaceten have nothing to do with it. [mit](LICENSE)
