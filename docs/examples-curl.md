# curl examples (live-tested)

All commands below were run on **2026-12-17** against `https://144.31.192.138`. Outputs are real, shortened where marked `…`. On Windows use `curl.exe` (PowerShell aliases `curl` to `Invoke-WebRequest`); on macOS/Linux plain `curl` works.

Base URL:

```bash
BASE=https://144.31.192.138/api/v1
```

---

## Public reads — no login needed

### People list

```bash
curl -s "$BASE/people?limit=2"
```

```json
[
  {
    "id": "c94bd6a8-3192-4df6-8b88-ae033f45b2ab",
    "username": "Witness",
    "display_name": "BabadzakiSan",
    "verified": false,
    "support_badge": false,
    "created_at": "2026-12-17T15:58:43.771286+00:00",
    "avatar_id": null,
    "status": "",
    "online": true
  }
]
```

Useful parameters: `view=all|new|online`, `q=<search>`, `page=1…1000`, `limit=1…48` (default 24).

### Profile by username

```bash
curl -s "$BASE/people/nova"
```

Returns the full profile object including `html_css_code`, `friendship`, `can_comment`, `links`, `theme_media`. Do **not** add `count_view=true` unless a real person opened the profile — it bumps `views_count`.

### Publication feed

```bash
curl -s "$BASE/entries?kind=blog&compact=true&page=1"
curl -s "$BASE/entries?kind=layout&compact=true&view=popular&page=1"
curl -s "$BASE/entries?kind=forum&compact=true&page=1"
```

`kind` is required (`blog`, `bulletin`, `forum`, `layout`). Each page returns 20 items; `limit` is ignored. Add `author=<user_id>` (UUID only) to get one person's posts, `tag=<tag>` for layouts, `mark=favorite` for favorites (needs login).

### Single entry

```bash
curl -s "$BASE/entries/<entry_id>?kind=blog"
```

### Categories, layout tags

```bash
curl -s "$BASE/categories/blog"
curl -s "$BASE/categories/forum"
curl -s "$BASE/layout-tags"
```

Layout tags, live:

```json
[{"label":"layout","count":30},{"label":"dark","count":21},{"label":"2000s","count":19},{"label":"black","count":19},{"label":"minimal","count":15}]
```

### Ads playlist

```bash
curl -s "$BASE/ads/playlist/blog"
```

```json
[
  {
    "id": "980d1995-59cb-4e28-82a1-4991a1675c7b",
    "title": "Krianse VPN",
    "target_url": "https://vpn.krianse.com/register?ref=ads_01_web&utm_source=ads&utm_medium=paid&utm_campaign=ads_01",
    "ends_at": "2026-12-20T18:17:11.223674+00:00",
    "banner": {
      "width": 468,
      "height": 60,
      "animated": false,
      "id": "1df52891-633a-4e10-a42f-02f97aedb3c3",
      "token": "4dac11eb…"
    }
  }
]
```

Unlike the rest of the API, this response is cacheable: `Cache-Control: public, max-age=20, s-maxage=30`. `placement` is `blog` or `bulletin`; anything else returns `422`.

### Donation addresses

```bash
curl -s "$BASE/support/donations"
```

```json
{
  "asset": "USDT",
  "network": "TON",
  "address": "UQCeUE_1OEM9ZB_FQupCQFp2IWIuBb1ruWHGVdrrloBu4RQD",
  "image": "data:image/png;base64,…",
  "options": [
    { "asset": "GRAM", "network": "TON", "address": "UQCeUE_…", "image": "data:image/png;base64,…" },
    { "asset": "USDT", "network": "TRC20", "address": "TBjKi7N62PfgrobmZE7FE46yLjy8eKeWW9", "image": "data:image/png;base64,…" }
  ]
}
```

### Captcha

```bash
curl -s "$BASE/auth/captcha"
```

```json
{ "id": "a789f00b-ea68-434b-a646-7db5f8e9fb14", "image": "data:image/png;base64,iVBORw0KGgo…" }
```

The image is a 128×37 PNG data URL. A captcha is one-time; save `id` for the next request.

### Image

```bash
curl -s -o avatar.webp "$BASE/media/341e0a50-a2e8-4f14-a737-801feec45268"
```

Response headers: `Content-Type: image/webp`, `Cache-Control: private, max-age=60, must-revalidate`, `ETag: "<media_id>"`, `Vary: Cookie, Authorization`. Images are always served in full size — `?w=`, `?size=`, `?thumbnail=` are ignored, there is no thumbnail endpoint.

---

## Errors — what they look like live

### Not signed in

```bash
curl -s -w "\nHTTP %{http_code}\n" "$BASE/auth/me"
```

```
{"detail":"Sign in to continue."}
HTTP 401
```

### POST without origin (CSRF check)

```bash
curl -s -w "\nHTTP %{http_code}\n" -X POST "$BASE/entries" \
  -H "Content-Type: application/json" -H "X-SpaceTen-Request: 1" -d "{}"
```

```
{"detail":"Request origin could not be verified."}
HTTP 403
```

### POST with origin but no session

```bash
curl -s -w "\nHTTP %{http_code}\n" -X POST "$BASE/entries" \
  -H "Content-Type: application/json" -H "X-SpaceTen-Request: 1" \
  -H "Origin: https://144.31.192.138" -d "{}"
```

```
{"detail":"Sign in to continue."}
HTTP 401
```

### Validation error

```bash
curl -s -w "\nHTTP %{http_code}\n" "$BASE/people?limit=100"
```

```
{"detail":[{"loc":["query","limit"],"msg":"Input should be less than or equal to 48","type":"less_than_equal"}]}
HTTP 422
```

### Wrong method

```bash
curl -s -i -X GET "$BASE/auth/login"
```

`405` with header `allow: POST`.

---

## Authenticated requests

The session is an HttpOnly cookie set by `POST /auth/login`. A script can keep it in a cookie jar:

```bash
# 1. get a captcha, a human types the text
curl -s "$BASE/auth/captcha" -o captcha.json
# open the data URL from captcha.json in a browser, read the text

# 2. sign in (captcha_id from captcha.json, captcha = typed text)
curl -s -c cookies.txt -X POST "$BASE/auth/login" \
  -H "Content-Type: application/json" \
  -H "X-SpaceTen-Request: 1" \
  -H "Origin: https://144.31.192.138" \
  -H "Referer: https://144.31.192.138/" \
  -d '{"email":"you@example.com","password":"…","captcha_id":"<id from captcha.json>","captcha":"<typed text>"}'
```

If the account has 2FA or e-mail confirmation enabled, the response contains `"ticket"` — finish with `POST /auth/login/factor` and `{"ticket":"…","code":"123456"}`.

From now on add `-b cookies.txt` to every request, and for any non-GET also send the origin headers:

```bash
curl -s -b cookies.txt "$BASE/auth/me"
curl -s -b cookies.txt "$BASE/notifications/summary"
```

```bash
# change own status and mood
curl -s -b cookies.txt -X PATCH "$BASE/me/profile" \
  -H "Content-Type: application/json" \
  -H "X-SpaceTen-Request: 1" \
  -H "Origin: https://144.31.192.138" \
  -d '{"status":"reading the docs","mood":"calm"}'
```

```bash
# send a chat message (client_id — any UUID)
curl -s -b cookies.txt -X POST "$BASE/chat/conversations/<conversation_id>/messages" \
  -H "Content-Type: application/json" \
  -H "X-SpaceTen-Request: 1" \
  -H "Origin: https://144.31.192.138" \
  -d '{"client_id":"11111111-1111-4111-8111-111111111111","body":"hello","reply_to":null,"media":[]}'
```

```bash
# log out (revokes the current session)
curl -s -b cookies.txt -X POST "$BASE/auth/logout" \
  -H "X-SpaceTen-Request: 1" -H "Origin: https://144.31.192.138"
```

### Upload an image

`multipart/form-data` with a single field `file` (JPEG/PNG/WebP/GIF, up to 10 MiB). Do not set `Content-Type` manually:

```bash
curl -s -b cookies.txt -X POST "$BASE/media" \
  -H "X-SpaceTen-Request: 1" \
  -H "Origin: https://144.31.192.138" \
  -F "file=@photo.png"
```

Then poll the status until `state` is `ready`:

```bash
curl -s -b cookies.txt "$BASE/media/<media_id>/status"
```

### WebSocket

`curl` cannot hold a WebSocket conversation. To peek at the handshake without a session:

```bash
curl -s -i "$BASE/chat/ws?summary=true" \
  -H "Connection: Upgrade" -H "Upgrade: websocket" \
  -H "Sec-WebSocket-Version: 13" -H "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ=="
```

→ `403 Forbidden`, empty body. With a session cookie use any WebSocket client (`wscat -c "wss://144.31.192.138/api/v1/chat/ws?summary=true" -H "Cookie: …"`); packet format is in [chat.md](chat.md#websocket).

---

## Handy response headers

Every JSON response carries:

```
Server: nginx
Content-Type: application/json
cache-control: private, no-store
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
Referrer-Policy: same-origin
Permissions-Policy: camera=(), microphone=(), geolocation=()
Strict-Transport-Security: max-age=31536000
Content-Security-Policy: default-src 'self'; …; frame-ancestors 'none'; base-uri 'none'; form-action 'self'
```

There are no rate-limit headers (`RateLimit-*`, `X-RateLimit-*`, `Retry-After`). More about the server, TLS and hosting — [infrastructure.md](../infrastructure.md).

## See also

- [Postman collection](../postman/README.md) — the same requests, ready to import.
- [general.md](general.md) — headers, pagination, limits, error format.
- [frontend.md](frontend.md) — `?embed=app` mode and the page side of things.
