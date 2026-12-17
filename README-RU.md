# spaceten api

[ [english](README.md) | русский ]

документация к api сайта [spaceten](https://144.31.192.138/). официальной нет, так что мы сами записали, что
он умеет: по коду сайта, по живым ответам и по тому, чем пользуются наши программы. сверено 16.12.2026.

## с чего начать

```js
// прочитать профиль можно без входа (node, не из чужой страницы)
const p = await fetch("https://144.31.192.138/api/v1/people/nick").then(r => r.json());
console.log(p.display_name, p.status);
```

```js
// менять что-то — со страницы сайта, где ты вошёл
await fetch("/api/v1/me/profile", {
  method: "PATCH",
  credentials: "same-origin",
  headers: { "Content-Type": "application/json", "X-SpaceTen-Request": "1" },
  body: JSON.stringify({ status: "читаю доки" }),
});
```

три вещи, на которых все спотыкаются:

- на каждый запрос, который что-то меняет, нужен заголовок `X-SpaceTen-Request: 1`
- `?count_view=true` у профиля крутит счётчик просмотров. ставь его, только если человек правда открыл профиль
- вход, новые записи и ответы на форуме просят капчу. её вводит человек, обходить её тут не учим

## что где

| файл | что внутри |
| --- | --- |
| [general](docs/general.md) | общие правила: адрес, заголовки, ошибки, страницы, лимиты, все адреса списком |
| [auth](docs/auth.md) | вход, капча, регистрация, аккаунт, сессии, 2fa, вход по qr |
| [people-profile](docs/people-profile.md) | люди, поиск, профиль и его поля |
| [chat](docs/chat.md) | беседы, сообщения и оба вебсокета |
| [entries-blog-bulletins-forum](docs/entries-blog-bulletins-forum.md) | блоги, бюллетени, форум, разделы, подписки |
| [comments-reactions-marks](docs/comments-reactions-marks.md) | комментарии, реакции, лайки, избранное |
| [layouts](docs/layouts.md) | лейауты и теги |
| [notifications](docs/notifications.md) | уведомления и счётчики |
| [friends-relationships-blocks-favorites](docs/friends-relationships-blocks-favorites.md) | друзья, заявки, отношения, чёрный список |
| [media](docs/media.md) | загрузка и выдача картинок |
| [ads](docs/ads.md) | баннеры в лентах блогов и бюллетеней |
| [reports](docs/reports.md) | жалобы |
| [site-limits](docs/site-limits.md) | что можно в html и css профиля, длины полей |
| [frontend](docs/frontend.md) | адреса страниц сайта, классы и события |
| [examples-curl](docs/examples-curl.md) | готовые команды curl с настоящими ответами (проверено 17.12) |
| [infrastructure](infrastructure.md) | сервер за сайтом: ip, хостинг, nginx, tls, заголовки, кэширование |
| [postman](postman/README.md) | коллекция postman: 89 запросов в 9 папках, можно сразу импортировать |

## насколько этому верить

у каждого места стоит пометка:

- **живой ответ**: видели настоящий ответ сервера
- **из наших программ**: мы этим пользуемся, работает
- **из кода**: вычитали в коде сайта, сами не вызывали

сайт меняется без предупреждения. нашёл, что не сходится, — кидай issue или pull request.
адреса для модераторов мы сюда не кладём.

## инструменты

- **postman**: импортируй [`postman/Spaceten API.postman_collection.json`](postman/Spaceten%20API.postman_collection.json).
  публичные запросы работают сразу; для остальных вставь cookie сессии в переменную `cookie` —
  `Origin` и `X-SpaceTen-Request` коллекция добавляет сама.
- **curl**: в [`docs/examples-curl.md`](docs/examples-curl.md) проверенные команды для публичных чтений,
  ошибок, входа через cookie-jar, загрузки картинок и рукопожатия websocket.

## сервер за сайтом

[`infrastructure.md`](infrastructure.md): ip принадлежит kvm-vps у u1host во франкфурте, спереди nginx,
короткоживущий сертификат let's encrypt на голый ip, полный список заголовков безопасности и правила
кэширования. проверено 17.12.2026.

## по-человечески

сайт маленький и живёт на одном сервере. не долби его: делай паузы между запросами и не собирай чужие
профили пачками.

## кто на этом работает

- [spaceten web desktop](https://github.com/fucksynth/spaceten-web-desktop), клиент для windows
- [spaceten для iphone](https://github.com/fucksynth/spaceten-ios)
- [spaceten studio](https://github.com/fucksynth/spaceten-studio), редактор тем для профиля

это фанатский проект, к создателям spaceten он отношения не имеет. лицензия — [mit](LICENSE)
