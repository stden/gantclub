[English](../google-login.md) | **Eesti** | [Русский](../ru/google-login.md)

# Google'i (Gmaili) sisselogimise ühendamine klubi liikmetele

See juhend kirjeldab Google OAuth 2.0 / OpenID Connect seadistamist, et GANT Clubi liikmed saaksid [liikmekonto lehel](https://gantclub.ee/account/) Gmailiga registreeruda ja sisse logida. Üldine ülevaade ankeetidest, e-posti kinnitamisest ja Fienta maksetest on [sisselogimise, e-posti ja Fienta seadistamise juhendis](membership.md).

## Kuidas Gmaili sisselogimine GANT Clubis töötab

- Lehel `https://gantclub.ee/account/` kuvatakse nupp **«Зарегистрироваться через Google (Gmail)»** (praeguses veebilehe kasutajaliideses).
- Sisselogimine kasutab protokolli **OpenID Connect + OAuth 2.0** koos **PKCE** kaitsega (`code_challenge_method=S256`) ning parameetritega `state` ja `nonce`.
- Backend kontrollib ID-tokeni allkirja Google'i avalike JWKS-võtmete abil (`https://www.googleapis.com/oauth2/v3/certs`, vahemälus 1 tund) ja väljaandjat `iss` (`https://accounts.google.com` või `accounts.google.com`).
- Kasutatakse ainult põhilisi mittetundlikke õigusi (**scopes**): `openid`, `email`, `profile`. Google'i täiendav rakenduse verifitseerimine ei ole vajalik.
- Kui `email_verified` on tõene ja normaliseeritud e-posti aadress lõpeb domeeniga `@gmail.com` või `@googlemail.com`, pääseb liige sisse kohe ilma e-posti kinnituskoodita; nimi ja e-post täidetakse automaatselt ning e-posti väli lukustatakse.
- Kolmanda osapoole domeeniga Google'i kontode puhul (mitte `@gmail.com` ega `@googlemail.com`) küsib leht endiselt ühekordset kinnituskoodi e-posti teel failis `.env.members` seadistatud SMTP kaudu.

Kasutatavad Google'i aadressid:

- Authorization URL: `https://accounts.google.com/o/oauth2/v2/auth`
- Token URL: `https://oauth2.googleapis.com/token`
- JWKS URL: `https://www.googleapis.com/oauth2/v3/certs`
- Klubi suunamisaadress (Redirect URI): `https://gantclub.ee/api/member/auth/google/callback`

## Samm 1. Loo projekt Google Cloud Console'is

1. Ava [Google Cloud Console](https://console.cloud.google.com/) klubi administraatori kontoga.
2. Loo uus projekt (näiteks **`GANT Club`**) või vali klubi olemasolev projekt.

## Samm 2. Seadista Google Auth Platform (OAuth consent screen)

1. Ava **Google Auth Platform → Overview / Branding** (vanemas vaates: **APIs & Services → OAuth consent screen**).
2. Täida rakenduse andmed:
   - **App name**: `GANT Club`
   - **User support email**: `discussiongant@gmail.com`
   - **Authorized domain**: `gantclub.ee`
   - **Application home page**: `https://gantclub.ee/`
   - **Developer contact email**: klubi administraatori e-posti aadress
3. Jaotises **Audience** vali **External**, et kõik Google'i kontoga klubi liikmed saaksid sisse logida.
4. Jaotises **Data Access / Scopes** lisa põhilised õigused:
   - `openid`
   - `email`
   - `profile`
5. Avalda rakendus (**Publish app** → staatus **In production**). Kuni rakendus on režiimis Testing, saavad sisse logida ainult käsitsi lisatud testkasutajad.

## Samm 3. Loo OAuth 2.0 Client ID

1. Ava **Google Auth Platform → Clients → Create client** (vanemas vaates: **APIs & Services → Credentials → Create Credentials → OAuth client ID**).
2. Vali rakenduse tüübiks **Web application** ja sisesta nimi, näiteks `GANT Club Web`.
3. Väljale **Authorized JavaScript origins** lisa:
   ```text
   https://gantclub.ee
   ```
4. Väljale **Authorized redirect URIs** lisa täpne aadress ilma lõpukaldkriipsuta:
   ```text
   https://gantclub.ee/api/member/auth/google/callback
   ```
   Kohaliku arenduse jaoks võid lisaks määrata:
   ```text
   http://localhost:5173/api/member/auth/google/callback
   ```
5. Salvesta klient ning kopeeri **Client ID** ja **Client secret**.

## Samm 4. Lisa võtmed serveris faili `.env.members`

Loo `.env.members` mallist `.env.members.example` õigustega `0600`. Ära lisa seda faili Giti ega edasta neid muutujaid Vite frontendi ehitusse.

```dotenv
MEMBER_ORIGIN=https://gantclub.ee
GOOGLE_CLIENT_ID=<teie-client-id>.apps.googleusercontent.com
GOOGLE_CLIENT_SECRET=<teie-client-secret>
```

Kolmanda osapoole domeenidega Google'i kontode jaoks seadista `.env.members` failis ka SMTP muutujad (`SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_FROM`).

Taaskäivita backend (staatilise lehe uuesti ehitamine ei ole vajalik):

```bash
systemctl restart gantclub-admin.service
systemctl is-active gantclub-admin.service
```

## Samm 5. Kontrolli ühendust

1. Kontrolli, et backend näitab Google'i teenusepakkujat:
   ```bash
   curl -fsS https://gantclub.ee/api/member/session
   ```
   JSON-vastuses peab massiivis `"providers"` sisalduma `"google"`.
2. Ava `https://gantclub.ee/account/` inkognito aknas.
3. Klõpsa **«Зарегистрироваться через Google (Gmail)»** ja logi sisse tavalise `@gmail.com` kontoga, millel puudub arendaja roll Google Cloudis.
4. Veendu, et liikmekonto avaneb, nimi ja e-post täidetakse automaatselt ning e-posti väli on lukustatud.

## Levinumad vead ja lahendused

| Viga / sümptom | Põhjus | Lahendus |
| --- | --- | --- |
| `Error 400: redirect_uri_mismatch` | Tagasisuunamise URL ei ühti Google Cloudis registreeritud aadressiga | Veendu, et **Authorized redirect URIs** sisaldab täpselt `https://gantclub.ee/api/member/auth/google/callback` (HTTPS, õige domeen, ilma lõpukaldkriipsuta) ja `MEMBER_ORIGIN=https://gantclub.ee` on samuti ilma lõpukaldkriipsuta. |
| `Error 403: access_denied` | Rakendus on endiselt režiimis **Testing** | Lülita rakendus Google Auth Platformis olekusse **In production** (**Publish app**). |
| Google'i nupp puudub lehel `/account/` | `GOOGLE_CLIENT_ID` või `GOOGLE_CLIENT_SECRET` on määramata või teenus jäi taaskäivitamata | Kontrolli mõlemat muutujat failis `.env.members`, õigusi `0600`, käivita `systemctl restart gantclub-admin.service` ja kontrolli `curl -fsS https://gantclub.ee/api/member/session`. |
| `invalid_client` | Vale Client ID või Client secret või liigsed tühikud/reavahetused | Kopeeri väärtused Google Cloud Console'ist uuesti faili `.env.members` ja taaskäivita `gantclub-admin.service`. |
| Pärast Google'iga sisselogimist küsitakse e-posti koodi | Kasutatakse kolmanda osapoole domeeniga Google'i kontot (mitte `@gmail.com` / `@googlemail.com`) või `email_verified` ei ole kinnitatud | See on ootuspärane käitumine. Veendu, et `.env.members` sisaldab töötavaid SMTP seadeid ühekordse kinnituskoodi saatmiseks. |
