**English** | [Eesti](et/membership.md) | [Русский](ru/membership.md)

# GANT Club Applications and Membership

The [application form](https://gantclub.ee/account/) is open to everyone. In the [admin panel](https://gantclub.ee/admin/), click «Анкеты» to view contact details, last update date, email verification status, membership status, and period end date. Tickets for individual events are still purchased via links on the schedule.

## What Works Without Keys

The form collects first and last name, phone number, Telegram handle, email, field of work, and one social profile link. The handle and link are optional. Email processing trims surrounding whitespace and lowercases the address. The email address cannot be changed inside the form.

While SMTP is not configured, after submission the site displays a personal code once. The member saves it and reopens the form via «Войти в кабинет» using their email and code. That session only allows editing their own application. Only a hash of the code is stored in the database; administrators cannot view the code itself. Resubmitting with the same email does not overwrite the first application.

Once SMTP is configured, a member with a personal code should first open their form using that code and click «Подтвердить email». This migrates their details into a verified account. Signing in with a verified email without the old application code creates a clean account so someone else's submission cannot be exposed to the mailbox owner. The old code and application session stop working. After email is enabled, new applications are saved once the email verification code is confirmed.

## Server Setup

Settings live in `.env.members` and are loaded when `gantclub-admin.service` starts. On a fresh installation, copy `.env.members.example` and restrict permissions to `0600` owned by the service user. Service environment variables take precedence. Wrap values containing `#` or spaces in quotes. Never commit secrets to Git or pass them into client-side Vite variables.

1. Keep `MEMBER_ORIGIN=https://gantclub.ee` with no trailing slash.
2. Set `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, and `SMTP_FROM` for a mailbox allowed to send mail. Port 465 uses implicit TLS, while port 587 requires STARTTLS ([SMTP settings](https://nodemailer.com/smtp)). A six-digit code stays valid for 10 minutes in the same browser, with up to five attempts. Each address is limited to six sends per hour, at least one minute apart.
3. Configure external sign-in apps from the table below and set up Fienta.
4. Restart the service after editing the file. Rebuilding the static site is not required for key changes.

```bash
systemctl restart gantclub-admin.service
systemctl is-active gantclub-admin.service
curl -fsS https://gantclub.ee/api/member/session
```

An unauthenticated response contains an empty profile. `providers` lists configured sign-in methods. `emailEnabled` indicates SMTP settings are present; verify actual delivery with a separate sign-in test. `billingEnabled` turns on only when a membership card is on sale at the club price. `billingSync` indicates whether order verification access is configured. `billingError` reports an error during the Fienta check.

## Sign In with External Providers

[Step-by-step Google (Gmail) login setup guide](google-login.md).

| Provider | Settings | Exact Redirect URI |
| --- | --- | --- |
| [Google](https://developers.google.com/identity/openid-connect/openid-connect) | OAuth client type Web application, `GOOGLE_CLIENT_ID`, and `GOOGLE_CLIENT_SECRET` | `https://gantclub.ee/api/member/auth/google/callback` |
| [Facebook Login](https://developers.facebook.com/docs/facebook-login/guides/advanced/manual-flow/) | Web, Valid OAuth Redirect URIs, `FACEBOOK_CLIENT_ID`, and `FACEBOOK_CLIENT_SECRET` | `https://gantclub.ee/api/member/auth/facebook/callback` |
| [Telegram](https://core.telegram.org/bots/telegram-login) | In @BotFather open the club bot → Login Widget. Add the domain and redirect URI in Allowed URLs. Use `TELEGRAM_CLIENT_ID` and `TELEGRAM_CLIENT_SECRET` | `https://gantclub.ee/api/member/auth/telegram/callback` |

In [Google Cloud](https://console.cloud.google.com/auth/clients), open the client and add the URL from the table to **Authorized redirect URIs**, keeping existing addresses. If Google returns `redirect_uri_mismatch`, confirm that the URL matches exactly including protocol, domain, path, and no trailing slash.

A verified Gmail signs in immediately. For a new Telegram, Facebook, or third-party Google address, the site requests email verification. The same verified email opens a single account and subscription. After initial linking, subsequent sign-ins match by provider identifier. Test sign-in with a regular account that has no app developer role.

## Payments via Fienta

The new annual membership costs **45 €** for 12 calendar months and includes all GANT Club events, including parties, with priority seating at club meetings. Renewal is manual; there are no automatic charges. Existing verified 20 € orders retain their original six-month periods.

### Enabling Payments

1. In the [existing Fienta card event](https://fienta.com/ru/vecher-kluba-gant-179523), publish a distinct ticket type priced at 45 € with the stated 12-month, all-events (including parties) terms. The existing card page described one month as of 22 December 2026; correct the published description before enabling the annual offer. Do not repurpose the old ticket ID or silently reinterpret earlier purchases at 45 €; reconcile those separately against the original terms.
2. Keep the existing event and `FIENTA_TICKET_TYPE_ID` for historical order verification. Set `FIENTA_ANNUAL_TICKET_TYPE_ID` to the new distinct ticket ID only after checking the published terms. The ticket type ID can be taken from a [sharing link](https://fienta.com/help/organisers/sharing-event-page) via the `ticket` parameter. Leaving the annual ID blank or equal to the old ID disables site checkout without disabling legacy order verification.

```dotenv
FIENTA_EVENT_URL=https://fienta.com/ru/vecher-kluba-gant-179523
FIENTA_EVENT_ID=179523
FIENTA_TICKET_TYPE_ID=592550
FIENTA_ANNUAL_TICKET_TYPE_ID=
FIENTA_API_KEY=
```

3. For automatic payment verification, create an [organizer API key](https://fienta.com/help/api) in Fienta under Settings → Integration with read access to the event, ticket types, and orders. Put it into `FIENTA_API_KEY` on the server and restart the service. Do not paste secrets into chat. Do not enable the new ID until a club administrator has verified the Fienta offer and the process for member admission to all events.
4. Open the account page in an unauthenticated browser. When the price matches, «Оплатить на Fienta» appears. Verify that checkout selects one annual club card for 45 € with the agreed terms. Payment completes on Fienta. Test status verification with a paid order using a verified member email.

### How Purchases Are Recorded

A guest can go straight to checkout and enter the same email on Fienta as in the form. If a signed-in member clicks the button, the site pre-fills their email into the Fienta link while keeping all other fields in the club database. The link itself does not confirm payment.

Without an organizer API key, the site reads price and availability from the public page and rechecks on checkout. If the page structure changes and verification fails, checkout from the dashboard pauses. Members receive email confirmation from Fienta, and administrators verify orders manually in Fienta.

With an organizer API key, the site fetches card and order data via the Fienta API and matches orders by buyer email. Status appears in the dashboard after the member verifies their email. Only [completed orders](https://fienta.com/help/organisers/order-statuses) for a single card at full price without refund are counted. Donations and tickets for other events do not count.

A verified new annual ticket adds 12 calendar months in Tallinn time; verified legacy 20 € purchases add their original six months. Remaining days are preserved on renewal. In a verified account with order sync enabled, the renewal button appears seven days before expiration. After purchasing, return to the dashboard and click «Проверить оплату». The server caches order checks in memory for up to 30 seconds. Manual rechecks hit the API at most once every five seconds.

## Storage and Verification

### Automatic Event Sync from Fienta

The Rust backend can automatically pull public events from Fienta's Public Events API into PostgreSQL and trigger an atomic static rebuild when changes occur. Configure `.env.members`:

```dotenv
FIENTA_ORGANIZER_ID=25435
FIENTA_SYNC_INTERVAL_SECS=900
FIENTA_SYNC_EXCLUDE_IDS=178210
```

- `FIENTA_ORGANIZER_ID` enables sync (from `https://fienta.com/o/<id>`).
- `FIENTA_SYNC_INTERVAL_SECS` sets the background interval in seconds (default `900` = 15 min; `0` disables the timer while keeping manual sync).
- The configured membership card (`FIENTA_EVENT_ID`), IDs in `FIENTA_SYNC_EXCLUDE_IDS`, donations, VIP cards, and entries longer than 14 days are skipped automatically.
- Existing events preserve manually curated copy, end times, speakers, and covers; only ticket offers, missing translations/covers, and changed start dates/statuses update.
- Administrators can check status or trigger an immediate sync in `/admin/` via **«Синхр. Fienta»** (`GET` / `POST /api/admin/fienta-sync`).

Members, applications, sessions, and login codes are stored in PostgreSQL (`DATABASE_URL`). The service runs as a dedicated system user. Use `pg_dump` for backups. Before switching events or ticket types, review active cards first: automatic verification covers the configured event and the legacy and annual ticket IDs within that event.

For local development, use a separate copy of the project with `MEMBER_ORIGIN=http://localhost:5173`. Run the Rust server with `cargo run --manifest-path backend/Cargo.toml` (or `npm run admin`, bound to loopback via env) and `npm run dev` in another terminal. Vite proxies `/api/member/*` requests to the local backend. On the production host, the backend port is occupied by the live service. Caddy proxies the same prefix to the local backend while preserving the `Origin` header. A separate admin session is required for `/api/admin/members`.

`npm run check`, `npm run test:coverage`, and `cargo test --manifest-path backend/Cargo.toml` verify types, frontend unit tests, and the Rust server. `tests/e2e/test_member_form.py` mocks requests in the browser; `tests/e2e/test_member_admin.py` launches an isolated temporary editor. For manual checks on the production domain, use your own accounts and keep the annual membership price in mind.
