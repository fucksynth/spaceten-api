# Общие правила api spaceten

Документация собрана 09.12.2026 и сверена 15.12 и 16.12.2026 с текущим кодом сайта (сейчас `index-CpyIroyc.js` и его части), публичными GET без входа и тем, что делают наши программы. Новое и исправленное помечено датой 15.12 или 16.12. Источники:

1. **Код сайта** — минифицированный JavaScript SPA (React), 19 файлов: `index-*.js`, `profile-*`, `messenger-*`, `community-*`, `legacy-community-*`, `people-*`, `reporting-*`, `qr-login-*`, `profile-theme-*` и др. Все вызовы обёртки запросов и хуков данных выписаны по коду.
2. **Живые ответы сервера** — только GET-запросы из вошедшей сессии тестового аккаунта (около 50 запросов). POST/PUT/PATCH/DELETE на живой сайт не отправлялись, `/auth/login|register|password|2fa|qr|account/delete` не вызывались.

В каждом описании стоит пометка:

- **[живой ответ]** — форма ответа снята с настоящего ответа сервера 09.12.2026;
- **[из кода]** — описано только по коду сайта (тела запросов точные, ответ — по тому, какие поля читает сайт);
- **[из наших программ]** — подтверждено тем, что наши программы (spaceten studio, spaceten web desktop) этим пользуются.

Данные других людей в примерах заменены на `<user_id>`, `"имя"` и т. п.

## Оглавление

| Файл | Что внутри |
|---|---|
| [auth.md](auth.md) | вход, выход, `/auth/me`, капча, регистрация, сброс пароля, аккаунт, сессии, 2FA, QR-вход, удаление аккаунта |
| [people-profile.md](people-profile.md) | люди, поиск, профиль, `PATCH /me/profile`, ссылки, картинки темы |
| [chat.md](chat.md) | мессенджер: беседы, сообщения, настройки беседы, кандидаты, оба WebSocket |
| [entries-blog-bulletins-forum.md](entries-blog-bulletins-forum.md) | публикации: блог, бюллетени, форум; категории; подписка на блог |
| [comments-reactions-marks.md](comments-reactions-marks.md) | комментарии к профилям и публикациям, закрепление, реакции, лайки/избранное |
| [layouts.md](layouts.md) | каталог готовых оформлений (layouts), теги |
| [notifications.md](notifications.md) | счётчики, ленты уведомлений, отметка «просмотрено/прочитано», настройки |
| [friends-relationships-blocks-favorites.md](friends-relationships-blocks-favorites.md) | друзья и заявки, «отношения», блокировки, избранные люди |
| [media.md](media.md) | загрузка картинок, статус обработки, выдача картинок |
| [ads.md](ads.md) | баннеры в лентах блогов и бюллетеней (с 16.12) |
| [reports.md](reports.md) | жалобы и обращения в поддержку, проверка статуса дела |
| [site-limits.md](site-limits.md) | что пропускает и что вырезает отрисовка HTML/CSS профиля, лимиты полей |
| [frontend.md](frontend.md) | маршруты сайта, режим `?embed=app`, полезные DOM-классы и события |

## Базовый адрес

```
https://144.31.192.138/api/v1
```

- Сертификат **обычный, от Let's Encrypt, выписан на сам IP-адрес** (в SAN — `IP Address:144.31.192.138`, поле subject пустое, издатель `YE2`), живёт около 6 дней и постоянно перевыпускается. Проверка по системным корням проходит без исключений **[живой ответ 15.12]**; наши программы (native, studio) ходят через `native-tls`, то есть с обычной проверкой Windows **[из наших программ]**. Отключать проверку не нужно, закреплять отпечаток нельзя — сменится через несколько дней. Раньше здесь было написано «самоподписанный» — это ошибка.
- Сервер: nginx перед FastAPI-подобным бэкендом (ошибки валидации в формате pydantic, см. ниже).
- Все ответы — `application/json` (кроме картинок: `/media/{id}`, `/ads/banners/{id}`), заголовок `Cache-Control: private, no-store` на JSON-ответах **[живой ответ]**; исключение — `/ads/playlist/*` (`public, max-age=20, s-maxage=30`) **[живой ответ 16.12]**.
- Готового описания OpenAPI сайт не отдаёт: `/api/v1/openapi.json` → `404`, а `/openapi.json` — это обычная страница сайта, а не схема **[живой ответ 16.12]**.
- Идентификаторы людей, публикаций, комментариев, бесед, картинок — UUID (`3f2504e0-4f89-41d3-9a0c-0305e82c3301`). Идентификаторы уведомлений — строки с числом (`"138490"`).
- Время — ISO 8601 с часовым поясом UTC и микросекундами: `"2026-12-09T10:05:40.278982+00:00"`.
- Там, где в пути стоит `{id}` человека, часто подходит и **username**: `/people/nova`, `/people/nova/friends`, `/people/nova/comments` — проверено. Но **не везде**: `/people/{id}/blog-subscription`, а также параметры `author` и `category` у `/entries` принимают только UUID, с ником — `422 uuid_parsing` **[живой ответ 15.12]**. Сайт сам кодирует его через `encodeURIComponent`.

## Авторизация

- Вход — сессионная cookie, которую ставит сервер на `POST /auth/login` (см. [auth.md](auth.md)). Она HttpOnly: из JS страницы её не видно и не нужно — достаточно `credentials: "same-origin"` (так делает сам сайт).
- Программе вне браузера нужна та же cookie. Наши программы поэтому работают внутри страницы сайта (WebView / CDP) и делают `fetch` оттуда.
- Без входа: `GET /auth/me` → `401 {"detail":"Sign in to continue."}`; `GET /chat/conversations` → `401` с тем же текстом **[живой ответ]**.
- Без входа доступны публичные чтения: `GET /people/{username}` (полный публичный профиль, включая `html_css_code`), `GET /entries?...` и др. **[живой ответ]** (spaceten studio читает чужие профили именно так, без cookie **[из наших программ]**).
- Сессия живёт 30 дней (`expires_at` в `/auth/sessions` = создание + 30 суток) **[живой ответ]**.

## Обязательные заголовки

Так делает собственная обёртка сайта `De(path, method="GET", body, signal)` в `index-*.js`:

```js
async function request(path, method = "GET", body, signal) {
  const h = new Headers();
  if (method !== "GET") h.set("X-SpaceTen-Request", "1");        // на КАЖДЫЙ не-GET
  if (inProfileEditorEmbed()) h.set("X-SpaceTen-Profile-Editor", "1");
  if (body && !(body instanceof FormData)) h.set("Content-Type", "application/json");
  const r = await fetch("/api/v1" + path, {
    method, credentials: "same-origin", headers: h, signal,
    body: body instanceof FormData ? body : body ? JSON.stringify(body) : undefined,
  });
  if (!r.ok) {
    const j = await r.json().catch(() => ({}));
    const msg = typeof j.detail === "string" ? j.detail
      : Array.isArray(j.detail) ? j.detail.map(x => x.msg).join(" ") : "";
    throw Object.assign(new Error(msg || `Unable to complete this request (${r.status}).`), { status: r.status });
  }
  return r.status === 204 ? undefined : r.json();
}
```

| Заголовок | Когда | Зачем |
|---|---|---|
| `X-SpaceTen-Request: 1` | любой POST/PUT/PATCH/DELETE | защита от CSRF; без него не-GET, по всей видимости, отклоняется (на живом сайте не проверяли) |
| `Content-Type: application/json` | тело — JSON | |
| (нет Content-Type) | тело — `FormData` | браузер сам ставит `multipart/form-data; boundary=…` |
| `X-SpaceTen-Profile-Editor: 1` | страница `/edit_profile`, `/edit_photo`, `/edit_status`, `/edit_links` открыта с `?embed=app` | помечает запросы из встроенного редактора профиля (приложение) |
| `Origin: https://144.31.192.138` (и `Referer`) | не-GET и WebSocket из программы вне браузера | браузер шлёт их сам; spaceten native ставит руками, и с ними запись работает **[из наших программ]** |

- Ответ `204` — пустой (так сайт обрабатывает, например, удаления). Многие изменения возвращают обновлённый объект.

## Формат ошибок

**[живой ответ]** Ошибки — JSON с полем `detail`:

```json
{"detail": "Profile not found."}
```

Ошибка валидации параметров (422) — массив в стиле pydantic:

```json
{"detail": [{"loc": ["query", "limit"], "msg": "Input should be less than or equal to 48", "type": "less_than_equal"}]}
```

Реальные примеры:

| Запрос | Код | detail |
|---|---|---|
| `GET /auth/me` без cookie | 401 | `"Sign in to continue."` |
| `GET /comments/{id}`, `GET /media/{id}/status`, `GET /entries` с `friends_only` / `subscribed_only` / `mark` без cookie | 401 | `"Sign in to continue."` (проверка входа идёт раньше проверки параметров) |
| `GET /entries/{id}?kind=<не тот тип>` | 404 | `"Post not found."` |
| `GET /categories/<неизвестный раздел>` | 404 | `"Area not found."` |
| `GET /entries?page=1001`, `GET /people?page=1001` | 422 | `"Input should be less than or equal to 1000"` |
| `GET /people?q=<81 символ>` | 422 | `"String should have at most 80 characters"` |
| `GET /auth/login` (не тот метод) | 405 | `"Method Not Allowed"` |
| ответ на форуме без капчи | — | `"Complete the CAPTCHA."` |
| `GET /people/no-such-user` | 404 | `"Profile not found."` |
| `GET /media/{чужой id}/status` | 404 | `"Image not found."` |
| `GET /people?limit=abc` | 422 | `int_parsing`, `"Input should be a valid integer…"` |
| `GET /people?limit=100` | 422 | `"Input should be less than or equal to 48"` |
| `GET /entries?compact=true` (без kind) | 422 | `loc:["query","kind"]`, `"Field required"` |
| `GET /entries?kind=blog&page=0` | 422 | `"Input should be greater than or equal to 1"` |
| `GET /notifications?category=xyz` | 422 | `"Input should be 'friends', 'relationships' or 'activity'"` |
| `GET /ads/playlist/forum` | 422 | `"Input should be 'blog' or 'bulletin'"` |
| `GET /me/requests?direction=x` | 422 | `"Input should be 'incoming' or 'outgoing'"` |

Коды, на которые сайт реагирует особо **[из кода]**: `401/403` на `/auth/me` — «не вошёл»; `401, 403, 404, 410` — данные сразу выбрасываются из кэша; `409` в правах модератора — «данные устарели, перечитать».

## Пагинация

Единого стиля нет, их три:

1. **`page` (1…1000, больше — `422` от сервера **[живой ответ 15.12]**) + фиксированный размер.** `/entries` — всегда 20 штук на страницу, `limit` игнорируется (`limit=2` и `limit=100` вернули по 20) **[живой ответ]**. Признак «есть ещё» сайт определяет как `длина == 20`. `/people` — `page` + `limit` (по умолчанию 24, максимум 48) **[живой ответ]**. У `/people/{id}/friends` и плоских комментариев страниц нет, `limit` игнорируется, приходит весь список **[живой ответ 15.12]**.
2. **`page` + ответ-обёртка `{items, total, page, has_more}`** — `/me/requests` **[живой ответ]**; комментарии `?threaded=true&page=N` → `{threads, has_more, total}` **[живой ответ]**.
3. **Курсор `before`** — уведомления (`next_before` в ответе, следующий запрос `&before=<next_before>`) и сообщения чата (`?before=<position>`, `next_before`) **[живой ответ / из кода]**.

## Лимиты

- **Заголовков rate-limit сервер не присылает** (нет `RateLimit-*`, `X-RateLimit-*`, `Retry-After` ни на одном из ~50 GET-запросов) **[живой ответ]**. Ответ `429` есть только в коде загрузчика картинок: при `429` или `5xx` картинка перезапрашивается через 1,5–2 с **[из кода]**.
- Есть **серверные лимиты публикаций**: «не больше N штук за M минут на аккаунт» отдельно для blog / bulletin / forum / layout / comment (комментарии и ответы делят один лимит) — настраиваются админом **[из кода]**.
- Есть **окно редактирования**: автор может править блог/бюллетень/комментарий только до `editable_until` (по умолчанию видно 30 минут после создания) **[живой ответ]**.
- Длины полей — см. [site-limits.md](site-limits.md#лимиты-полей).
- Клиентские паузы, которые соблюдает сам сайт **[из кода]**: `/notifications/summary` — не чаще раза в 1,5 с и раз в 60 с при видимой вкладке; `/auth/me` — повторно не раньше чем через 60 с; ping в WebSocket — 18 с (сводка) и 8 с (беседа); переподключение WebSocket — от 350 мс с удвоением до 12 с.
- Кэш сайта (для понимания, как часто сайт сам ходит за данными) **[из кода]**: `/categories/*`, `/layout-tags`, `/donations/*` — 60 с; `/chat/*`, `/notifications/*`, `/me/*` — 8 с; остальное — 25 с; `/auth/*`, `/chat/conversations/*` не кэшируются после ухода со страницы.

## WebSocket

Два сокета, оба на том же хосте, `wss://144.31.192.138/api/v1/...`, авторизация той же cookie. Подробно — [chat.md](chat.md#websocket).

| Адрес | Пакеты от сервера | От клиента |
|---|---|---|
| `/api/v1/chat/ws?summary=true` | `{"type":"inbox","revision":"…","counts":{…}}` | `{"type":"ping"}` каждые 18 с |
| `/api/v1/chat/ws/{conversation_id}?typing=true[&after=<cursor>]` | `{"type":"events","cursor":N,"events":[…]}`, `{"type":"typing","active":bool}` | `{"type":"ping"}` каждые 8 с, `{"type":"typing","active":bool}` |

- Если от сервера ничего не приходило дольше `max(27 с, 2×интервал пинга + 3 с)` — сайт сам закрывает сокет и переподключается.
- Код закрытия `1008` — беседа недоступна, переподключаться не нужно.
- Без входа рукопожатие получает `403 Forbidden` с пустым телом **[живой ответ 15.12]** — это «не вошёл», а не обрыв связи.
- Ответ на любой пакет, который не парсится как JSON, сайт считает поломкой и закрывает сокет.

## Как сайт обновляет данные после изменений

Полезно, чтобы своя программа не показывала устаревшее **[из кода]**. После успешного не-GET сайт сбрасывает кэш:

- `PATCH /comments/{id}/reaction` — подставляет `{reactions, my_reaction}` из ответа во все списки комментариев;
- `POST /auth/logout`, `POST /auth/account/delete/confirm` — сбрасывает всё;
- `/me/blocks/*`, `DELETE /me/friends/*` — перечитывает всё про людей, публикации, `me`, чат;
- `PATCH /me/profile` — ответ (обновлённый профиль, с `id`) подмешивается во все закэшированные `/people/{…}` этого человека;
- любые `/entries…`, `/comments…`, `…/comments` — перечитывает ленты публикаций, `/layout-tags` и комментарии;
- `PUT/DELETE /people/{id}/blog-subscription` — меняет счётчик подписчиков на месте и перечитывает ленты `subscribed_only=true`;
- `PATCH /chat/conversations/{id}/preferences` без `read_through` и `POST /chat/conversations` — перечитывает список бесед.

## Общий пример: чтение и запись из страницы сайта

```js
// чтение (GET без лишних заголовков)
const me = await fetch("/api/v1/auth/me", { credentials: "same-origin" }).then(r => r.json());

// запись: JSON + X-SpaceTen-Request
const r = await fetch("/api/v1/me/profile", {
  method: "PATCH",
  credentials: "same-origin",
  headers: { "Content-Type": "application/json", "X-SpaceTen-Request": "1" },
  body: JSON.stringify({ mood: "спокойное" }),
});
if (!r.ok) throw new Error((await r.json().catch(() => ({}))).detail);
```

## На что обратить внимание

- `GET /people/{id}?count_view=true` **увеличивает счётчик просмотров** (`views_count`). Сайт добавляет этот параметр, когда открывают чужой профиль. Для ботов/превью параметр не ставить.
- `GET /notifications?...` сам по себе ничего не отмечает — сайт отдельно шлёт `POST /notifications/ack` со `state:"seen"`. Свои программы могут читать ленту, не «съедая» уведомления.
- Сайт сам отмечает сообщения прочитанными (`PATCH …/preferences {read_through}`) только когда вкладка видима. Программа, которая просто читает `GET …/messages`, прочитанным ничего не помечает (по коду сайта отметка — отдельный запрос; на сервере не проверяли).
- Публичный `GET /people/{username}` без входа отдаёт полный `html_css_code` любого открытого профиля.
- В ответе `/auth/account` есть e-mail владельца — не логировать.
- Проверка URL на клиенте пропускает в CSS `data:image/svg+xml` (см. [site-limits.md](site-limits.md)), хотя тег `<svg>` вырезается.
- Между 09.12 и 15.12 сайт заметно поменялся: появились разделы бюллетеней, картинки в блогах, `sensitive_content`, полное удаление беседы; капча теперь и при создании темы форума. Перед новой программой стоит сверить код сайта ещё раз.
- К 16.12 добавились оформление текста в блогах и бюллетенях ([entries-blog-bulletins-forum.md](entries-blog-bulletins-forum.md#оформление-текста)) и баннеры ([ads.md](ads.md)). Старые адреса, параметры и сокеты не изменились.

## Перепроверено 17.12.2026

Живые запросы без входа (полные команды и ответы — в [examples-curl.md](examples-curl.md)):

- `GET /auth/me` → `401 {"detail":"Sign in to continue."}`;
- `POST /entries` с `X-SpaceTen-Request: 1`, но без `Origin` → `403 {"detail":"Request origin could not be verified."}`; с `Origin: https://144.31.192.138` и без cookie → `401 {"detail":"Sign in to continue."}`;
- `GET /people?limit=100` → `422`, `Input should be less than or equal to 48`;
- `GET /people?limit=2` → массив из двух карточек, `cache-control: private, no-store`, все заголовки безопасности на месте (см. [infrastructure.md](../infrastructure.md));
- `GET /layout-tags` → 24 тега, верхние: `layout` 30, `dark` 21, `2000s` 19, `black` 19, `minimal` 15;
- `GET /ads/playlist/blog` → один баннер (`Krianse VPN`, 468×60, `animated: false`, `ends_at` 2026-12-20);
- `GET /support/donations` → `USDT/TON`, `options`: `GRAM/TON` и `USDT/TRC20`;
- `GET /auth/captcha` → `{id, image}` (PNG 128×37 в data URL);
- `GET /media/{id}` → `200`, `Content-Type: image/webp`, 108 880 байт; уменьшенных вариантов по-прежнему нет.

Новое в репозитории: [examples-curl.md](examples-curl.md) (команды curl), [postman/](../postman/README.md) (коллекция на 89 запросов), [infrastructure.md](../infrastructure.md) (хостинг, nginx, TLS, заголовки).

## Прочее

### GET /support/donations

**[живой ответ]** Адреса для пожертвований (блок «Support SpaceTen»). Ответ: `{ asset, network, address, image, options: [{ asset, network, address, image }] }`, где `image` — QR в `data:image/png;base64,…`. Сайт показывает только `GRAM`/`TON` с адресом из 48 символов `[A-Za-z0-9_-]` и `USDT`/`TRC20` с адресом `T…` (34 символа); перед копированием адреса перечитывает список и предупреждает, если адрес сменился.

## Указатель эндпоинтов

Ж — подтверждено живым ответом, К — только из кода, П — используется нашими программами.

| Метод и путь | | Файл |
|---|---|---|
| GET /auth/me | Ж П | auth |
| GET /auth/captcha | Ж П | auth |
| POST /auth/login, /auth/login/factor | К П | auth |
| POST /auth/register, /auth/register/confirm | К | auth |
| POST /auth/logout | К П | auth |
| POST /auth/password/reset, /auth/password/reset/confirm | К | auth |
| GET /auth/account | Ж | auth |
| PATCH /auth/account, POST /auth/account/confirm | К | auth |
| GET /auth/sessions | Ж | auth |
| DELETE /auth/sessions/{id} | К П | auth |
| POST /auth/2fa/setup, /enable, /backup-codes, /disable | К | auth |
| POST /auth/qr, /auth/qr/consume | К П | auth |
| POST /auth/account/delete, /auth/account/delete/confirm | К | auth |
| GET /people | Ж П | people-profile |
| GET /people/{id} | Ж П | people-profile |
| GET /people/{id}/friends | Ж П | people-profile |
| PATCH /me/profile | К П | people-profile |
| PUT /me/links, DELETE /me/links/{id} | К | people-profile |
| PUT/DELETE /me/profile/theme-media/{media_id} | К | people-profile |
| GET /chat/conversations | Ж П | chat |
| POST /chat/conversations | К П | chat |
| DELETE /chat/conversations/{id} | К | chat |
| GET /chat/candidates | Ж П | chat |
| GET /chat/conversations/{id}/messages | К П | chat |
| POST /chat/conversations/{id}/messages | К П | chat |
| PATCH /chat/conversations/{id}/messages/{mid} | К П | chat |
| PATCH /chat/conversations/{id}/preferences | К П | chat |
| POST /chat/conversations/{id}/clear | был 09.12, 15.12 в коде уже нет | chat |
| WS /chat/ws?summary=true | К П | chat |
| WS /chat/ws/{id}?typing=true | К П | chat |
| GET /entries | Ж П | entries |
| GET /entries/{id} | Ж П | entries |
| POST /entries, DELETE /entries/{id} | К П | entries |
| PATCH /entries/{id} | К | entries |
| GET /categories/{kind} | Ж П | entries |
| GET /people/{id}/blog-subscription | Ж П | entries |
| PUT/DELETE /people/{id}/blog-subscription | К П | entries |
| GET /people/{id}/comments, GET /entries/{id}/comments | Ж П | comments |
| POST /people/{id}/comments, POST /entries/{id}/comments | К П | comments |
| GET /comments/{id} | К (без входа — живой 401) | comments |
| PATCH /comments/{id}, DELETE /comments/{id} | К | comments |
| PUT/DELETE /entries/{id}/comments/{cid}/pin | К | comments |
| PATCH /comments/{id}/reaction | К П | comments |
| PUT/DELETE /entries/{id}/marks/{like\|favorite} | К П | comments |
| GET /layout-tags | Ж | layouts |
| GET /notifications/summary | Ж П | notifications |
| GET /notifications | Ж П | notifications |
| POST /notifications/ack | К П | notifications |
| GET /notifications/settings | Ж | notifications |
| PUT /notifications/settings | К П | notifications |
| GET /me/requests | Ж | friends |
| PUT/DELETE /me/friends/{id} | К П | friends |
| GET /me/favorites | Ж | friends |
| PUT/DELETE /me/favorites/{id} | К П | friends |
| GET /me/blocks | Ж | friends |
| PUT/DELETE /me/blocks/{id} | К | friends |
| GET /me/relationships | Ж | friends |
| POST /me/relationships, PUT/DELETE /me/relationships/{id} | К | friends |
| POST /media | К П | media |
| GET /media/{id}/status | Ж (404 на чужой, 401 без входа) П | media |
| GET /media/{id} | Ж П | media |
| GET /media/blocked-avatar/{user_id} | Ж (404) | media |
| GET /ads/playlist/{placement} | Ж (пустой список) | ads |
| GET /ads/banners/{id}, POST /ads/events | К | ads |
| POST /reports, POST /reports/status | К | reports |
| GET /support/donations | Ж | README |
