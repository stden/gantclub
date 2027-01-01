[English](../google-login.md) | [Eesti](../et/google-login.md) | **Русский**

# Подключение входа через Google (Gmail) для членов клуба

Эта инструкция описывает настройку Google OAuth 2.0 / OpenID Connect, чтобы участники GANT Club могли входить и регистрироваться через Gmail на странице [Личного кабинета](https://gantclub.ee/account/). Общая схема анкет, почты и оплаты описана в [настройке входа, почты и Fienta](membership.md).

## Как работает вход через Gmail в GANT Club

- На странице `https://gantclub.ee/account/` отображается кнопка **«Зарегистрироваться через Google (Gmail)»**.
- Вход реализован по протоколу **OpenID Connect + OAuth 2.0** с защитой **PKCE** (`code_challenge_method=S256`), параметрами `state` и `nonce`.
- Сервер проверяет подпись ID-токена через публичные ключи Google JWKS (`https://www.googleapis.com/oauth2/v3/certs`, кеш 1 час) и поле `iss` (`https://accounts.google.com` или `accounts.google.com`).
- Используются только базовые нечувствительные области доступа (**scopes**): `openid`, `email`, `profile`. Дополнительная верификация приложения в Google не требуется.
- Если `email_verified` истинно и адрес оканчивается на `@gmail.com` или `@googlemail.com`, участник входит сразу без кода подтверждения по почте; имя и email заполняются автоматически, адрес email блокируется от редактирования.
- Если используется учётная запись Google на стороннем домене (не `@gmail.com` / `@googlemail.com`), сайт дополнительно запрашивает одноразовый код подтверждения по почте через SMTP из `.env.members`.

Используемые адреса Google:

- Authorization URL: `https://accounts.google.com/o/oauth2/v2/auth`
- Token URL: `https://oauth2.googleapis.com/token`
- JWKS URL: `https://www.googleapis.com/oauth2/v3/certs`
- Redirect URI клуба: `https://gantclub.ee/api/member/auth/google/callback`

## Шаг 1. Создайте проект в Google Cloud Console

1. Откройте [Google Cloud Console](https://console.cloud.google.com/) под учётной записью администратора клуба.
2. Создайте новый проект (например, **`GANT Club`**) или выберите существующий проект клуба.

## Шаг 2. Настройте Google Auth Platform (OAuth consent screen)

1. Перейдите в **Google Auth Platform → Overview / Branding** (в старом интерфейсе — **APIs & Services → OAuth consent screen**).
2. Заполните основные сведения о приложении:
   - **App name**: `GANT Club`
   - **User support email**: `discussiongant@gmail.com`
   - **Authorized domain**: `gantclub.ee`
   - **Application home page**: `https://gantclub.ee/`
   - **Developer contact email**: рабочий email администратора клуба
3. В разделе **Audience** выберите **External**, чтобы входить могли любые члены клуба с аккаунтами Google.
4. В разделе **Data Access / Scopes** добавьте базовые области доступа:
   - `openid`
   - `email`
   - `profile`
5. Опубликуйте приложение (**Publish app** → статус **In production**). Пока приложение остаётся в режиме Testing, входить смогут только вручную добавленные тестовые аккаунты.

## Шаг 3. Создайте OAuth 2.0 Client ID

1. Перейдите в **Google Auth Platform → Clients → Create client** (в старом интерфейсе — **APIs & Services → Credentials → Create Credentials → OAuth client ID**).
2. Выберите тип приложения **Web application** и задайте имя, например `GANT Club Web`.
3. В поле **Authorized JavaScript origins** укажите:
   ```text
   https://gantclub.ee
   ```
4. В поле **Authorized redirect URIs** укажите точный адрес без завершающего слеша:
   ```text
   https://gantclub.ee/api/member/auth/google/callback
   ```
   Для локальной разработки можно дополнительно добавить:
   ```text
   http://localhost:5173/api/member/auth/google/callback
   ```
5. Сохраните клиент и скопируйте **Client ID** и **Client secret**.

## Шаг 4. Добавьте ключи в `.env.members` на сервере

Создайте `.env.members` из шаблона `.env.members.example` с правами `0600`. Никогда не добавляйте этот файл в Git и не передавайте эти переменные во фронтенд-сборку Vite.

```dotenv
MEMBER_ORIGIN=https://gantclub.ee
GOOGLE_CLIENT_ID=<ваш-client-id>.apps.googleusercontent.com
GOOGLE_CLIENT_SECRET=<ваш-client-secret>
```

Для входа с аккаунтов Google на сторонних доменах также должны быть настроены переменные SMTP (`SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_FROM`) в `.env.members`.

Перезапустите backend (пересборка статического сайта не требуется):

```bash
systemctl restart gantclub-admin.service
systemctl is-active gantclub-admin.service
```

## Шаг 5. Проверьте подключение

1. Проверьте, что backend видит провайдер Google:
   ```bash
   curl -fsS https://gantclub.ee/api/member/session
   ```
   В ответе JSON в массиве `"providers"` должно присутствовать значение `"google"`.
2. Откройте `https://gantclub.ee/account/` в режиме инкогнито.
3. Нажмите **«Зарегистрироваться через Google (Gmail)»** и войдите через обычный аккаунт `@gmail.com` без роли разработчика в Google Cloud.
4. Убедитесь, что открылся личный кабинет, имя и почта заполнились автоматически, а поле email заблокировано от изменений.

## Частые ошибки и их решение

| Ошибка / симптом | Причина | Решение |
| --- | --- | --- |
| `Error 400: redirect_uri_mismatch` | URL возврата не совпадает с зарегистрированным в Google Cloud | Проверьте, что в **Authorized redirect URIs** указано ровно `https://gantclub.ee/api/member/auth/google/callback` (HTTPS, правильный домен, без завершающего слеша), и что `MEMBER_ORIGIN=https://gantclub.ee` без слеша в конце. |
| `Error 403: access_denied` | Приложение осталось в режиме **Testing** | В Google Auth Platform переведите приложение в статус **In production** (**Publish app**). |
| Кнопка входа через Google отсутствует на `/account/` | Не заданы `GOOGLE_CLIENT_ID` или `GOOGLE_CLIENT_SECRET`, либо сервис не перезапущен | Проверьте обе переменные в `.env.members`, права `0600`, выполните `systemctl restart gantclub-admin.service` и проверьте `curl -fsS https://gantclub.ee/api/member/session`. |
| `invalid_client` | Неверный Client ID или Client secret, либо лишние пробелы/переносы строк | Повторно скопируйте значения из Google Cloud Console в `.env.members` и перезапустите `gantclub-admin.service`. |
| После входа через Google запрашивается код по email | Используется аккаунт Google на стороннем домене (не `@gmail.com` / `@googlemail.com`) или `email_verified` не подтверждён | Это штатное поведение. Убедитесь, что в `.env.members` настроены SMTP-параметры, чтобы участник получил одноразовый код подтверждения. |
