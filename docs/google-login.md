**English** | [Eesti](et/google-login.md) | [Русский](ru/google-login.md)

# Connecting Google (Gmail) Login for Club Members

This guide explains how to configure Google OAuth 2.0 / OpenID Connect so GANT Club members can register and sign in with Gmail on the [member account page](https://gantclub.ee/account/). For the full overview of applications, email verification, and Fienta payments, see [Sign-in, email, and Fienta setup](membership.md).

## How Gmail Sign-In Works in GANT Club

- `https://gantclub.ee/account/` shows the button **«Зарегистрироваться через Google (Gmail)»** (in the current site account UI).
- Sign-in uses **OpenID Connect + OAuth 2.0** with **PKCE** (`code_challenge_method=S256`), `state`, and `nonce`.
- The backend verifies the ID token signature using Google's public JWKS (`https://www.googleapis.com/oauth2/v3/certs`, cached for 1 hour) and checks the issuer (`https://accounts.google.com` or `accounts.google.com`).
- Only basic, non-sensitive scopes are requested: `openid`, `email`, and `profile`. No Google app verification audit is required.
- When `email_verified` is true and the normalized email ends with `@gmail.com` or `@googlemail.com`, the member signs in immediately without an email OTP code; name and email populate automatically and the email field is locked.
- Google accounts on third-party domains (not `@gmail.com` or `@googlemail.com`) still require the club's one-time email verification code via SMTP configured in `.env.members`.

Google endpoints used by the backend:

- Authorization URL: `https://accounts.google.com/o/oauth2/v2/auth`
- Token URL: `https://oauth2.googleapis.com/token`
- JWKS URL: `https://www.googleapis.com/oauth2/v3/certs`
- Club redirect URI: `https://gantclub.ee/api/member/auth/google/callback`

## Step 1. Create a Google Cloud Project

1. Open [Google Cloud Console](https://console.cloud.google.com/) signed in with the club administrator account.
2. Create a new project (for example, **`GANT Club`**) or select the existing club project.

## Step 2. Configure Google Auth Platform (OAuth Consent Screen)

1. Go to **Google Auth Platform → Overview / Branding** (in the legacy UI: **APIs & Services → OAuth consent screen**).
2. Fill in the app details:
   - **App name**: `GANT Club`
   - **User support email**: `discussiongant@gmail.com`
   - **Authorized domain**: `gantclub.ee`
   - **Application home page**: `https://gantclub.ee/`
   - **Developer contact email**: club administrator email
3. Under **Audience**, select **External** so any club member with a Google account can sign in.
4. Under **Data Access / Scopes**, add the basic scopes:
   - `openid`
   - `email`
   - `profile`
5. Publish the app (**Publish app** → **In production**). While the app stays in Testing mode, only manually added test users can sign in.

## Step 3. Create an OAuth 2.0 Client ID

1. Go to **Google Auth Platform → Clients → Create client** (in the legacy UI: **APIs & Services → Credentials → Create Credentials → OAuth client ID**).
2. Choose **Web application** and enter a name such as `GANT Club Web`.
3. Under **Authorized JavaScript origins**, add:
   ```text
   https://gantclub.ee
   ```
4. Under **Authorized redirect URIs**, add the exact URL without a trailing slash:
   ```text
   https://gantclub.ee/api/member/auth/google/callback
   ```
   For local development, you may also add:
   ```text
   http://localhost:5173/api/member/auth/google/callback
   ```
5. Save the client and copy the **Client ID** and **Client secret**.

## Step 4. Configure `.env.members` on the Server

Create `.env.members` from `.env.members.example` with permissions `0600`. Never commit this file to Git or expose these values to the Vite frontend build.

```dotenv
MEMBER_ORIGIN=https://gantclub.ee
GOOGLE_CLIENT_ID=<your-client-id>.apps.googleusercontent.com
GOOGLE_CLIENT_SECRET=<your-client-secret>
```

For Google accounts on third-party domains, also configure SMTP (`SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_FROM`) in `.env.members`.

Restart the backend (no static site rebuild is needed):

```bash
systemctl restart gantclub-admin.service
systemctl is-active gantclub-admin.service
```

## Step 5. Verify the Integration

1. Verify that the backend advertises the Google provider:
   ```bash
   curl -fsS https://gantclub.ee/api/member/session
   ```
   The JSON response must include `"google"` inside `"providers"`.
2. Open `https://gantclub.ee/account/` in an incognito browser window.
3. Click **«Зарегистрироваться через Google (Gmail)»** and sign in with a regular `@gmail.com` account that has no developer role in Google Cloud.
4. Confirm that the member dashboard opens, name and email populate automatically, and the email field is locked.

## Troubleshooting

| Error / Symptom | Cause | Fix |
| --- | --- | --- |
| `Error 400: redirect_uri_mismatch` | Redirect URI does not match the registered Google Cloud client | Ensure **Authorized redirect URIs** contains exactly `https://gantclub.ee/api/member/auth/google/callback` (HTTPS, correct domain, no trailing slash), and `MEMBER_ORIGIN=https://gantclub.ee` has no trailing slash. |
| `Error 403: access_denied` | App is still in **Testing** mode | In Google Auth Platform, switch the app to **In production** (**Publish app**). |
| Google button is missing on `/account/` | `GOOGLE_CLIENT_ID` or `GOOGLE_CLIENT_SECRET` is unset, or the service was not restarted | Check both variables in `.env.members`, verify mode `0600`, run `systemctl restart gantclub-admin.service`, and check `curl -fsS https://gantclub.ee/api/member/session`. |
| `invalid_client` | Wrong Client ID or Client secret, or extra whitespace/newlines | Re-copy the credentials from Google Cloud Console into `.env.members` and restart `gantclub-admin.service`. |
| Email OTP requested after Google sign-in | The Google account uses a third-party domain (not `@gmail.com` / `@googlemail.com`) or `email_verified` is false | This is expected behavior. Confirm SMTP settings in `.env.members` so members receive the one-time verification code. |
