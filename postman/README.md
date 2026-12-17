# Spaceten API — Postman collection

`Spaceten API.postman_collection.json` is a Postman Collection v2.1 with **9 folders and 89 requests** covering every documented endpoint: auth, people/profile, entries, chat, notifications, friends, media, ads, reports.

## Import

1. Open Postman → **Import** → choose `Spaceten API.postman_collection.json`.
2. The collection variable `baseUrl` is preset to `https://144.31.192.138/api/v1`.

## Public requests (no login)

These work right after import: `GET /people`, `GET /people/{username}`, `GET /entries`, `GET /categories/{kind}`, `GET /layout-tags`, `GET /ads/playlist/{placement}`, `GET /support/donations`, `GET /auth/captcha`, `GET /auth/me` (shows the 401 error).

## Authenticated requests

The API uses an HttpOnly session cookie and rejects non-GET requests that do not come from the site's origin. The collection handles the second part itself: a collection-level **Pre-request script** adds `Origin: https://144.31.192.138` and `Referer` to every non-GET request, and sends `Cookie` if the `cookie` variable is filled.

To authenticate:

1. Sign in on `https://144.31.192.138/` in a browser.
2. Open DevTools → Application → Cookies → `https://144.31.192.138` and copy the session cookie as `name=value`.
3. In Postman open the collection → **Variables** → paste it into `cookie`.
4. Send `Auth → Current user`; it should return your profile instead of `401`.

Alternative: use the `Auth → Login` request (needs a solved captcha from `Auth → Get captcha`; the captcha id is saved to the `captcha_id` variable automatically, the text has to be typed by a person). Postman stores the returned cookie in its cookie jar.

## Variables

| Variable | Used by |
|---|---|
| `baseUrl` | every request |
| `username`, `user_id` | profile, friends, favorites, blocks, relationships, blog subscription |
| `entry_id`, `comment_id` | entries, comments, marks, reports |
| `conversation_id`, `message_id` | chat |
| `media_id`, `link_id`, `session_id` | media, links, sessions |
| `relationship_id`, `banner_id`, `banner_token` | relationships, ads |
| `kind`, `placement`, `mark` | feed / categories / ads / marks |
| `captcha_id` | filled by `Auth → Get captcha` test script |
| `ticket`, `case_code` | two-step auth flows, report status |
| `cookie` | session cookie for authenticated requests |

## Notes

- `Media → Upload image` is a placeholder: in Postman choose **Body → form-data**, field `file` (type File) and pick an image. Do not set `Content-Type` manually.
- `POST /entries` and `POST /entries/{id}/comments` on the forum need a captcha (`captcha_id` + `captcha`). Other comment endpoints do not.
- Two WebSocket endpoints (`/chat/ws?summary=true`, `/chat/ws/{id}?typing=true`) are documented in [docs/chat.md](../docs/chat.md); Postman's HTTP requests cannot open them.
- Nothing in this collection sends a request until you press Send. Some requests mutate data (delete account, delete conversation, block a user) — read the description before running them on a real account.

## Running from the command line

```bash
# install once
npm install -g newman

# run one folder against the live site
newman run "Spaceten API.postman_collection.json" --folder "Ads" --env-var "baseUrl=https://144.31.192.138/api/v1"
```

Read-only folders (`People & Profile`, `Entries`, `Ads`, `Reports & Support`) contain only GET requests, except the write requests listed inside them — check before running a whole folder.
