# Infrastructure: host, server, nginx and TLS

All data below was collected on **2026-12-17** from public sources: `ipinfo.io`, RIPE RDAP, HTTP/TLS handshakes, response headers and the U1 Host website.

## 1. IP address and ownership

| Field | Value |
|---|---|
| IP | `144.31.192.138` |
| PTR / hostname | `vm1430230.hosted-by.u1host.com` |
| City / region | Frankfurt am Main, Hesse, Germany |
| Coordinates | 50.1153, 8.6823 |
| Postal code | 60313 |
| Timezone | Europe/Berlin |
| ASN | `AS213877` |
| Organisation | `U1 DIGITAL SERVICES LTD` |

### RIPE RDAP record

| Field | Value |
|---|---|
| Handle | `144.31.192.0 - 144.31.192.255` |
| Name | `u1host-fra` |
| Type | `ASSIGNED PA` |
| Country | `DE` |
| Parent block | `144.31.192.0 - 144.31.193.255` |
| Registration / last changed | `2025-08-31T20:53:43Z` |
| Registrant (mnt) | `netshield-mnt` |
| Registrant (org) | `ORG-UA522-RIPE` — `u1host ltd`, 71-75 Shelton Street, WC2H 9JQ London, England |
| Admin / tech / abuse | `UA17912-RIPE` — `u1host`, `abuse@u1host.com` |

The prefix name `u1host-fra` confirms the Frankfurt location of this specific `/24`.

## 2. U1 Host (hosting provider)

Website: <https://u1host.com/ru> (also `/en`, `/de`, `/es`).  
Client area: <https://my.u1host.com/>. Wiki: <https://wiki.u1host.com/>.  
Telegram: <https://t.me/u1host>. Support e-mail: `support@u1host.com`.

### General facts

- **Virtualisation:** KVM (full isolation, own kernel).
- **Hardware:** AMD Ryzen 9 5950X and AMD Ryzen 9 7950X3D, NVMe SSD.
- **Locations:** Germany, Netherlands, Finland.
- **Deployment time:** up to 60 seconds (may take longer with extra software).
- **Anti-DDoS:** free, included in every plan.
- **Support:** 24/7 via ticket system, e-mail and Telegram.
- **Traffic:** plan-dependent monthly limits; overage 150 ₽ per 1 TB.
- **Payment:** bank cards and cryptocurrency.
- **Refund:** full refund within 48 hours if the service does not meet expectations.
- **Trial:** free 24-hour server with full root access via support (subject to availability).
- **Discounts:** 3 months −5%, 6 months −10%, 12 months −15%.
- **Upgrade:** possible at any time from the client area without data loss.
- **Servers per account:** unlimited.
- **Custom ISO:** up to 5 GB.

### Operating systems

- Debian 11 (Bullseye), 12 (Bookworm)
- Ubuntu 20.04 (Focal), 22.04 (Jammy), 24.04 (Noble)
- Windows 10, 11, Server 2016, Server 2019, Server 2022 (not available on PROMO and single-core `5950X-1` / `7950X-1` configurations)
- AlmaLinux 8, 9
- CentOS Stream 9
- FreeBSD 13, 14
- Oracle Linux 8, 9
- Custom ISO up to 5 GB

### Promo tariff

| Plan | Country | vCPU | RAM | Disk | Network | Price | Traffic | Pricelist ID |
|---|---|---|---|---|---|---|---|---|
| `DE-PROMO` | Germany | 1 | 1 GB | 10 GB | 100 Mbps | 249 ₽/month | 1 TB/month | 408 |
| `NL-PROMO` | Netherlands | 1 | 1 GB | 10 GB | 100 Mbps | 249 ₽/month | 1 TB/month | 684 |
| `FI-PROMO` | Finland | 1 | 1 GB | 10 GB | 100 Mbps | 249 ₽/month | 1 TB/month | 702 |

### AMD Ryzen 9 5950X plans

| Plan | vCPU | RAM | Disk | Network | Monthly price | Daily price | Pricelist ID (DE / NL / FI) |
|---|---|---|---|---|---|---|---|
| `*-5950X-1` | 1 | 2 GB | 30 GB | 1 Gbps | 429 ₽ | 28 ₽ | 421 / 593 / 715 |
| `*-5950X-2` | 2 | 4 GB | 60 GB | 1 Gbps | 649 ₽ | 42 ₽ | 434 / 606 / 728 |
| `*-5950X-3` | 4 | 8 GB | 120 GB | 1 Gbps | 1 229 ₽ | 79 ₽ | 447 / 619 / 741 |
| `*-5950X-4` | 6 | 10 GB | 150 GB | 1 Gbps | 1 329 ₽ | 86 ₽ | 460 / 632 / 754 |
| `*-5950X-5` | 8 | 16 GB | 240 GB | 1 Gbps | 2 299 ₽ | 148 ₽ | 486 / 645 / 767 |
| `*-5950X-6` | 16 | 32 GB | 480 GB | 1 Gbps | 4 719 ₽ | 304 ₽ | 499 / 671 / 780 |

Traffic limit for these plans: **32 TB/month**; overage 150 ₽ per 1 TB.

### AMD Ryzen 9 7950X3D plans

| Plan | vCPU | RAM | Disk | Network | Monthly price | Daily price | Pricelist ID (DE / NL / FI) |
|---|---|---|---|---|---|---|---|
| `*-7950X3D-1` | 1 | 2 GB | 30 GB | 1 Gbps | 469 ₽ | 32 ₽ | 202 / 512 / 793 |
| `*-7950X3D-2` | 2 | 4 GB | 60 GB | 1 Gbps | 939 ₽ | 61 ₽ | 215 / 528 / 806 |
| `*-7950X3D-3` | 3 | 6 GB | 90 GB | 1 Gbps | 1 379 ₽ | 92 ₽ | 228 / 541 / 819 |
| `*-7950X3D-4` | 4 | 8 GB | 120 GB | 1 Gbps | 1 899 ₽ | 122 ₽ | 241 / 554 / 832 |
| `*-7950X3D-5` | 8 | 16 GB | 240 GB | 1 Gbps | 3 799 ₽ | 237 ₽ | 254 / 567 / 845 |
| `*-7950X3D-6` | 16 | 32 GB | 500 GB | 1 Gbps | 7 579 ₽ | 483 ₽ | 176 / 580 / 858 |

Order URL pattern (from the site's `main.js`):

```
https://my.u1host.com?func=register&redirect=startpage%3Dvds%26startform%3Dvds%252Eorder%252Eparam%26pricelist%3D<ID>%26period%3D1%26project%3D3
```

## 3. Web server: nginx

### Observed behaviour

- `Server: nginx` on every response (HTML, API JSON, static files).
- HTTP/1.1 is used by curl; ALPN negotiation with Python `ssl` selects `h2`, so HTTP/2 is available to modern clients.
- Plain HTTP redirects to HTTPS with **`308 Permanent Redirect`**:

```http
HTTP/1.1 308 Permanent Redirect
Server: nginx
Location: https://144.31.192.138/
```

- Static SPA files are served directly by nginx with `Last-Modified`, `ETag` and `Accept-Ranges: bytes`.
- Unknown non-API paths (e.g. `/robots.txt`, `/docs`, `/openapi.json`) return the SPA `index.html` (651 bytes, `Content-Type: text/html`, `Cache-Control: no-cache`), i.e. nginx has an SPA fallback.
- Unknown `/api/*` paths are proxied to the backend and return JSON `404 {"detail":"Not Found"}`.
- `/api/v1/auth/login` with `GET` returns `405` with `allow: POST`; `HEAD`/`OPTIONS` on `/api/v1/people` return `405` with `allow: GET`. This is characteristic of a Starlette/FastAPI backend.
- Static `/assets/*` files are immutable: `Cache-Control: public, max-age=31536000, immutable`, gzip enabled (`Content-Encoding: gzip`, `Vary: Accept-Encoding`).
- `style.css` / `style.mobile.css` are served with `Cache-Control: no-cache`.
- API JSON responses use `cache-control: private, no-store` (exception: `/ads/playlist/*` → `public, max-age=20, s-maxage=30`).
- Media responses use `Cache-Control: private, max-age=60, must-revalidate`, `ETag: "<media_id>"`, `Vary: Cookie, Authorization`.

### Security headers (present on both HTML and API responses)

| Header | Value |
|---|---|
| `X-Content-Type-Options` | `nosniff` |
| `X-Frame-Options` | `DENY` |
| `Referrer-Policy` | `same-origin` |
| `Permissions-Policy` | `camera=(), microphone=(), geolocation=()` |
| `Strict-Transport-Security` | `max-age=31536000` |
| `Content-Security-Policy` | see below |

```
default-src 'self';
script-src 'self';
style-src 'self' 'unsafe-inline' https:;
font-src 'self' https:;
img-src 'self' data: blob: https:;
media-src 'self' blob:;
connect-src 'self';
object-src 'none';
frame-src https://www.youtube-nocookie.com https://open.spotify.com https://www.soundcloud.com
  https://bandcamp.com https://www.mixcloud.com https://embed.music.apple.com
  https://player.vimeo.com https://player.twitch.tv https://clips.twitch.tv
  https://widget.deezer.com https://hearthis.at https://giphy.com
  https://www.iheart.com https://geo.dailymotion.com;
frame-ancestors 'none';
base-uri 'none';
form-action 'self'
```

Consequences:

- the site cannot be embedded in a third-party iframe (`frame-ancestors 'none'` + `X-Frame-Options: DENY`);
- fonts/styles must come from HTTPS (or inline styles);
- media players are allowed only from the listed providers;
- API connections from page scripts are limited to same-origin (`connect-src 'self'`).

## 4. TLS certificate

| Field | Value |
|---|---|
| Issuer | `CN=YE2, O=Let's Encrypt, C=US` |
| Subject | empty |
| SAN | `IP Address:144.31.192.138` (certificate is issued for the bare IP) |
| Valid from | `2026-12-15T14:18:59Z` |
| Valid to | `2026-12-22T06:18:58Z` |
| Signature algorithm | `sha384ECDSA` |
| Serial | `05C55AEF5CB396AF71D0772C495A5ED021EA` |
| Thumbprint | `61FF200734837329010A743A1B2492CE26061F65` |
| Protocol | TLS 1.3 |
| Cipher | `TLS_AES_256_GCM_SHA384` |

Notes:

- The certificate is short-lived (about 7 days) and reissued automatically — do not pin the fingerprint.
- Because the certificate is issued for an IP address, normal hostname verification works only when connecting to `https://144.31.192.138/` directly (or with custom SNI/host settings).
- `curl -k` / `--insecure` was used during probing only because of the IP-based SAN in some clients; standard verification against the IP SAN should pass.

## 5. Application stack

| Layer | Technology |
|---|---|
| Front-end | React SPA, React Router, built with Vite (hashed assets `/assets/index-*.js`, lazy chunks such as `profile-*.js`, `messenger-*.js`, `community-*.js`, `staff-*.js`, `people-*.js`, `reporting-*.js`, `qr-login-*.js`, `profile-theme-*.js`) |
| Backend | FastAPI-like Python service behind nginx (Pydantic validation errors, `{"detail": "..."}` errors, `allow` header on 405) |
| API prefix | `/api/v1` |
| Auth | HttpOnly session cookie (30-day lifetime), CSRF protection via `X-SpaceTen-Request: 1` and Origin check |
| Realtime | WebSocket endpoints under `/api/v1/chat/ws` |
| Media | Images are re-encoded server-side to static WebP |
| Mobile app | Android APK available at `/downloads/spaceten-android.apk`; manifest `/downloads/latest.json` (version `0.2.2.96`, versionCode `10096`, size `5 248 293` bytes, sha256 `6c770a480a07eca976368efb20af89b65558aad435c0d4df0f3fe6bd47c1fce6`) |

## 6. Public static resources observed

| Path | Response |
|---|---|
| `/` | SPA `index.html` (651 bytes) |
| `/style.css` | 16 649 bytes, `text/css` |
| `/style.mobile.css` | 15 056 bytes, `text/css` |
| `/favicon.ico` | 72 406 bytes, `image/x-icon` |
| `/assets/index-CpyIroyc.js` | 352 539 bytes, `application/javascript` |
| `/assets/index-DyeZzM8p.css` | 51 279 bytes, `text/css` |
| `/downloads/latest.json` | Android app manifest |
| `/downloads/spaceten-android.apk` | 5 248 293 bytes |
| `/public/sounds/nav.wav` | 14 562 bytes |
| `/public/sounds/msg-send.wav` | 17 020 bytes |
| `/robots.txt`, `/sitemap.xml`, `/manifest.json`, `/.well-known/*` | SPA fallback (`index.html`, 651 bytes) |

## 7. Caching summary

| Resource | Cache-Control |
|---|---|
| SPA HTML and public root files | `no-cache` |
| Hashed `/assets/*` | `public, max-age=31536000, immutable` |
| API JSON | `private, no-store` |
| `/ads/playlist/*` | `public, max-age=20, s-maxage=30` |
| `/media/{id}` | `private, max-age=60, must-revalidate` |
