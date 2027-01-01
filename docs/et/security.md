[English](../security.md) | **Eesti** | [Русский](../ru/security.md)

# GANT Clubi turvajuhend ja tööprotseduurid

See juhend kirjeldab `gantclub.ee` süvakaitse arhitektuuri, tootmiskeskkonna HTTP-turvapäiseid, kõiki seadistatud turvalintereid ja -skannereid ning samm-sammulisi tööjuhendeid (arendaja kontrollnimekiri, ehituse kontroll, tootmisaudit, võtmete vahetamine ja intsidentidele reageerimine). Kõigi teadaolevate veebirünnakute täieliku loetelu leiad lehelt [Veebirünnakute entsüklopeedia](web-attacks.md).

---

## 1. Süvakaitse arhitektuur (Defense-in-Depth)

Avalik staatiline veebisait on täielikult eraldatud privilegeeritud serverirakendusest: tootmises ei tööta Node.js-i serveriprotsessi ega serveripoolseid malle.

| Kiht | Tehnoloogia / kaitsemeede | Kontrollitud teostus repositooriumis |
| --- | --- | --- |
| Avalik veebisait | Eelgenereeritud staatiline HTML/CSS/JS otse Caddy (`file_server`) kaudu ilma Node.js-i käitusajata | [atomic-build.mjs](../../scripts/atomic-build.mjs), [externalize-bootstrap.mjs](../../scripts/externalize-bootstrap.mjs) |
| Käivitusskript ja Trusted Types | Eraldab SvelteKiti inline-käivitusskripti välisesse räsitud faili `/_app/immutable/entry/boot.<hash>.js`, registreerib `trusted-types default` poliitika ja katkestab ehituse, kui HTML-i jääb mõni käivitatav inline-`<script>` | [externalize-bootstrap.mjs](../../scripts/externalize-bootstrap.mjs) |
| Rakendusserver | Üks **Rusti** binaarfail (`gantclub-backend`), kuulab ainult loopback-aadressil `127.0.0.1` (port env kaudu), `#![forbid(unsafe_code)]`, `[lints.rust] unsafe_code = "forbid"`, Clippy `-D warnings` | [lib.rs](../../backend/src/lib.rs), [Cargo.toml](../../backend/Cargo.toml) |
| DoS-i ja päringusuuruse piirangud | Ülemaailmne keha suuruspiirang `DefaultBodyLimit::max(12 * 1024 * 1024)` (12 MiB), `catch_panic_layer()`, liikmeportaali JSON-i piirang `16 KiB` (`parse_body`), piltide üleslaadimise piirang `8 MiB` (`MAX_UPLOAD_BYTES`) | [lib.rs](../../backend/src/lib.rs), [member/http.rs](../../backend/src/member/http.rs), [store.rs](../../backend/src/store.rs) |
| Andmebaas | PostgreSQL `sqlx` (`tls-rustls`) kaudu, ainult parameetrilised päringud (`$1`, `$2`, ...), rollipiirang andmebaasis `CHECK (role IN ('member', 'admin'))` | [db.rs](../../backend/src/db.rs), [store.rs](../../backend/src/store.rs) |
| Paroolid ja konstantse ajaga võrdlus | `scrypt` (`N=16384, r=8, p=1`), `subtle::ConstantTimeEq` räsidele ja HMAC-allkirjadele, SHA-256 konstantse ajaga kasutajanime kontroll (`constant_time_eq_str`) | [auth.rs](../../backend/src/auth.rs) |
| Administraatori sessioonid | HMAC-SHA256 allkirjastatud `gant_admin_session` (kehtivus `7` päeva), küpsise lipud `HttpOnly; Path=/; SameSite=Strict; Secure`, `Cache-Control: no-store` | [admin_http.rs](../../backend/src/admin_http.rs), [auth.rs](../../backend/src/auth.rs) |
| Liikmete sessioonid ja privaatsus | Juhuslikud läbipaistmatud sessiooni- ja voovõtmed (`HttpOnly; SameSite=Lax; Path=/; Secure`), päised `Cache-Control: private, no-store`, `X-Robots-Tag: noindex, nofollow`, `Referrer-Policy: no-referrer` | [member/http.rs](../../backend/src/member/http.rs) |
| CSRF-kaitse | Haldusmuudatused nõuavad päist `X-Requested-With: gant-admin` ja `Origin` kontrolli `allowed_origins` vastu; liikmeportaali POST-päringud nõuavad täpset `Origin == svc.origin` ja `Content-Type: application/json` | [admin_http.rs](../../backend/src/admin_http.rs), [member/http.rs](../../backend/src/member/http.rs) |
| Päringusageduse piiramine | `dara-rate-limit::KeyedRateLimiter`: admini ebaõnnestunud sisselogimised max `10` korda `15` min jooksul IP kohta; liikmeportaali POST-päringud max `30` korda `10` min jooksul IP kohta | [auth.rs](../../backend/src/auth.rs), [member/http.rs](../../backend/src/member/http.rs) |
| OAuth 2.0 / OIDC | Krüptograafiline `state` seotud `HttpOnly` vooküpsisega, `nonce` kontroll ID-tokenis, PKCE `code_verifier`, JWKS RSA-allkirja ning `iss`/`aud`/`exp` kontroll (Google, Telegram, Facebook) | [oauth.rs](../../backend/src/member/oauth.rs), [member/http.rs](../../backend/src/member/http.rs) |
| Rollipõhine ligipääs (RBAC) | `require_auth_and_csrf` `/api/admin/*` otspunktides; `svc.is_admin(&member)` `/api/member/admin/*` ja rollivahetuste otspunktides koos enda rolli alandamise keeluga | [admin_http.rs](../../backend/src/admin_http.rs), [member/http.rs](../../backend/src/member/http.rs) |
| MCP API autoriseerimine | Streamable HTTP JSON-RPC 2.0 (`/api/mcp`): avalik lugemine ja `Authorization: Bearer <MCP_ADMIN_TOKEN>` kirjutamiseks ning mustandite (`status: "draft"`) lugemiseks | [mcp.rs](../../backend/src/mcp.rs) |
| Sisendi, URL-ide ja failide puhastus | `dara_sanitize::validate_safe_href` linkidel; ainult JPEG/PNG/WebP/AVIF kuni 8 MiB ja WebP ümberkodeerimine; `preview_image` lubab vaid `[a-z0-9-.].webp` ja keelab `..` | [models.rs](../../backend/src/models.rs), [store.rs](../../backend/src/store.rs), [admin_http.rs](../../backend/src/admin_http.rs) |
| Väljundi kodeerimine | `serializeJsonLd` asendab `<` -> `\u003c`; XML/RSS/Sitemap kodeerib olemid (`escapeXml`); `.ics` failid kodeerivad erisümbolid; välislingid kasutavad `rel="noopener noreferrer"` | [site.ts](../../src/lib/site.ts), [ai-feeds.ts](../../src/lib/ai-feeds.ts), [calendar.ts](../../src/lib/calendar.ts) |
| Liikmelisuse reeglite formaalne tõestus | **Rattle** + **AnTT** tõestavad `ticket_in_stock` ja `subscription_flags` korrektsuse kogu `i64` ulatuses `i128` aritmeetikaga ületäitumise vastu | [availability.rs](../../backend/src/member/availability.rs), [Lib.antt](../../backend/proofs/Lib.antt) |

---

## 2. Tootmiskeskkonna HTTP-turvapäised

Avalik domeen `https://gantclub.ee` jõustab ranged brauseripõhised isolatsioonipäised, mida kontrollib `npm run security:headers` ([check-security.mjs](../../scripts/check-security.mjs)):

| Päis | Väärtus tootmises | Kaitstud ohud |
| --- | --- | --- |
| `Strict-Transport-Security` | `max-age=63072000; includeSubDomains; preload` | SSL Stripping, HTTP-le taandamine, esmaühenduse MitM |
| `Content-Security-Policy` | `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self' data:; img-src 'self' data: https://tile.openstreetmap.org; connect-src 'self'; base-uri 'self'; form-action 'self'; frame-ancestors 'self'; object-src 'none'; require-trusted-types-for 'script'; trusted-types default svelte-trusted-html; upgrade-insecure-requests` | Stored/Reflected/DOM XSS, inline-`<script>` süst, Clickjacking, `<base>` ja vormide ülevõtmine, ebaturvalised DOM-neelud (Trusted Types) |
| `Content-Security-Policy` (`/admin/`) | Eraldi range poliitika: `frame-ancestors 'none'` ja `X-Robots-Tag: noindex, nofollow` | Admin-liidese raamimine `<iframe>` kaudu ja otsimootorite indekseerimine |
| `X-Content-Type-Options` | `nosniff` | MIME-nuuskimine ja mitteskriptiliste failide käivitamine |
| `X-Frame-Options` | `SAMEORIGIN` (`/admin/` kaustas `frame-ancestors 'none'`) | Clickjacking vanemates brauserites |
| `Referrer-Policy` | `strict-origin-when-cross-origin` (`no-referrer` liikmete API-s) | Tundlike URL-teede või OAuth olekuparameetrite lekkimine |
| `Permissions-Policy` | `accelerometer=(), camera=(), display-capture=(), fullscreen=(self), geolocation=(), gyroscope=(), magnetometer=(), microphone=(), payment=(), serial=(), usb=()` | Kaamera, mikrofoni, asukoha ja riistvaraandurite väärkasutus |
| `Cross-Origin-Opener-Policy` | `same-origin` | `window.opener` kaudu rünnakud ja Spectre-isolatsioon |
| `Cross-Origin-Resource-Policy` | `same-site` | Ressursside volitamata manustamine välistelt saitidelt |
| `Cross-Origin-Embedder-Policy` | `unsafe-none` | Ühilduvus OpenStreetMap kaardipaanidega (`https://tile.openstreetmap.org`) |
| `Origin-Agent-Cluster` | `?1` | Päritolu eraldamine eraldi brauseriprotsessi |
| `X-Permitted-Cross-Domain-Policies` | `none` | Flash/PDF domeenidevaheliste poliitikate blokeerimine |
| `X-XSS-Protection` | `0` | Aegunud brauseri XSS-filtri (XS-Leak riski) väljalülitamine |
| `Cache-Control` | `no-cache, no-store, must-revalidate` (API/admin `private, no-store` / `no-store`) | Tundlike vastuste vahemällu salvestamine |

---

## 3. Turvalinterid ja -skannerid

```bash
# Kõik saadaolevad kohalikud turvakontrollid:
npm run security

# Range režiim (nõuab kõiki skannereid) + tootmise päiste kontroll:
npm run security -- --strict --headers https://gantclub.ee

# Ainult lähtekoodi staatiline turvakontroll:
npm run security:static

# Lähtekoodi + staatilise ehituse (build/) kontroll:
npm run security:build

# Ainult avalike HTTPS-päiste kontroll:
npm run security:headers

# Sõltuvuste haavatavused ja litsentsid (npm + cargo-audit + cargo-deny):
npm run security:audit
```

| Tööriist | Konfiguratsioon | Kontrollitav ala | Kohalik käsk | CI töövoog |
| --- | --- | --- | --- | --- |
| Kohandatud turvaskanner | [scripts/check-security.mjs](../../scripts/check-security.mjs), [tests/security.test.ts](../../tests/security.test.ts) | `forbid(unsafe_code)`, `.gitignore`, töövoogude `permissions:`, DOM-neelud (`eval`, `innerHTML`, `{@html}`), `build/` puhtus, live HTTPS-päised | `npm run security:build` / `npm run security:headers` | `Security` & `CI` |
| ESLint turvareeglid | [eslint.config.js](../../eslint.config.js) | `no-eval`, `no-implied-eval`, `no-new-func`, `no-script-url`, `document.write`, `innerHTML`/`outerHTML`, `svelte/no-at-html-tags`, `svelte/no-target-blank` | `npm run lint` | `Lint` & `Security` |
| `npm audit` | [package-lock.json](../../package-lock.json) | Teadaolevad haavatavused JS/TS sõltuvustes; CI kasutab `npm ci --ignore-scripts` | `npm audit --audit-level=moderate` | `Security` (`node-security`) |
| `cargo-audit` | [backend/Cargo.lock](../../backend/Cargo.lock) | RustSec haavatavuste andmebaas (390+ paketti) | `cargo audit --file backend/Cargo.lock` | `Security` (`rust-security`) |
| `cargo-deny` | [backend/deny.toml](../../backend/deny.toml) | Haavatavused, SPDX litsentsid, OpenSSL keeld (ainult `rustls`), `*`-versioonide ja allikate kontroll | `cargo deny --manifest-path backend/Cargo.toml check` | `Security` (`rust-security`) |
| Rust Clippy | [backend/Cargo.toml](../../backend/Cargo.toml) | `#![forbid(unsafe_code)]`, `-D warnings`, `dbg!`/`todo!` keeld | `cargo clippy --locked --manifest-path backend/Cargo.toml --all-targets -- -D warnings` | `CI` (`rust`) |
| Gitleaks | [.gitleaks.toml](../../.gitleaks.toml) | Täielik Giti ajalugu ja töökataloog, sh kohandatud reeglid (`SESSION_SECRET`, `MCP_ADMIN_TOKEN`, `FIENTA_API_KEY`, DB URL) | `gitleaks git --config .gitleaks.toml --redact --no-banner && gitleaks dir --config .gitleaks.toml --redact --no-banner .` | `Security` (`secrets`) |
| Ruff (`S`, `B`, `I`) | [ruff.toml](../../ruff.toml) | Python SAST (`S*`), veareeglid (`B*`) E2E-testides | `ruff check tests/e2e` | `Lint` & `Security` |
| Bandit | [.bandit.yaml](../../.bandit.yaml) | Python AST turvaanalüüs (`subprocess`, URL skeemid, XML-i parsimine) | `bandit -c .bandit.yaml -q -r tests/e2e` | `Lint` & `Security` |
| ShellCheck | `scripts/*.sh` | Bash-skriptide süsti- ja tsiteerimiskontroll | `shellcheck scripts/*.sh` | `Lint` & `Security` |
| `actionlint` + `yamllint` | [.yamllint.yml](../../.yamllint.yml) | GitHub Actions väljendite, lubade ja YAML-i kontroll | `actionlint && yamllint --strict .github` | `Lint` (`workflows`) |
| GitHub CodeQL | [.github/workflows/security.yml](../../.github/workflows/security.yml) | Semantiline andmevoo analüüs keeltele `actions`, `javascript-typescript`, `python` | Automaatselt GitHub Actionsis | `Security` (`codeql`) |

---

### Ametlikud CVE loendid ja haavatavuste sulgemine

Sõltuvuste ja süsteemi kontrollimisel ristkontrolli leide ametlikes andmebaasides ning sea prioriteediks **CISA KEV + EPSS + CVSS + tegelik saavutavus**:

- **CVE.org (MITRE):** https://www.cve.org/
- **NIST NVD:** https://nvd.nist.gov/
- **CISA KEV (aktiivselt ära kasutatud CVE-d):** https://www.cisa.gov/known-exploited-vulnerabilities-catalog
- **FIRST EPSS:** https://www.first.org/epss/
- **MITRE CWE:** https://cwe.mitre.org/
- **ENISA EUVD (EL-i haavatavuste andmebaas):** https://euvd.enisa.europa.eu/
- **CERT-EE / RIA:** https://www.ria.ee/kuberturvalisus
- **OSV.dev:** https://osv.dev/
- **GitHub Advisory Database (GHSA):** https://github.com/advisories
- **RustSec:** https://rustsec.org/advisories/

Täielik 7-kihiline kontrolli- ja sulgemisjuhend (sh `npm audit`, `cargo-audit`, `cargo-deny`, CWE veaparandused, saladuste roteerimine ja regressioonitestid CI-s) asub dokumendis [Põhjalik haavatavuste kontrolli ja CVE sulgemise juhend (RU)](../ru/vulnerability-management-and-cve-guide.md).

---

## 4. Tööprotseduurid (Playbookid)

### A. Arendaja kontrollnimekiri enne commiti

1. **Autentimine ja CSRF**: `/api/admin/*` mutatsioonides kasuta `require_auth_and_csrf(..., true)`, liikmehalduses `svc.is_admin(&member)`, MCP kirjutamisel `is_mcp_admin`.
2. **SQL**: ainult parameetrilised `sqlx::query("... $1 ...")` päringud.
3. **XSS**: väldi uusi `{@html}` ja `innerHTML` kasutusi; säilita `serializeJsonLd`, `escapeXml`, `escapeIcsText` ja `rel="noopener noreferrer"`.
4. **URL-id ja failid**: kontrolli `validate_safe_href`, piira üleslaadimised 8 MiB ja pildiformaatidega, väldi `..` teedes.
5. **Saladused**: käivita `gitleaks git --config .gitleaks.toml --redact --no-banner`; ära kunagi lisa `.env*`, `.members/`, `AGENTS.md`, `static/images/events/` ega isiklikke telefoninumbreid.
6. **Skannid ja testid**: `npm run security -- --strict`, `npm run test:coverage` (`100%`), `npm run check`, `cargo llvm-cov`.

### B. Ehituse kontroll enne avaldamist

Ehita isoleeritud ajutises kaustas (`INDEXNOW_DISABLE=1 npm run build`), käivita `node scripts/check-security.mjs --root . --build build` ning veendu käsuga `find build -maxdepth 4 \( -name ".env*" -o -name "*.map" -o -name "AGENTS.md" -o -name ".git" \)`, et ühtegi tundlikku faili ei sattunud väljundisse.

### C. Tootmisserveri audit (`https://gantclub.ee`)

Käivita regulaarselt ja pärast igat Caddy või serveri muudatust:
- `npm run security:headers`
- TLS-sertifikaadi ja HTTP/www ümbersuunamiste kontroll (`curl -sSI http://gantclub.ee`, `openssl s_client`)
- Kontroll, et `/.env`, `/.env.admin`, `/.env.members`, `/.git/HEAD`, `/AGENTS.md` ei tagasta kunagi HTTP 200
- Negatiivsed API-testid: autentimata `/api/admin/events` (401), `/api/member/admin/members` (401/403), `POST /api/member/apply` ilma `Origin` päiseta (403) ning MCP kirjutustööriist ilma `Bearer`-loata (`isError: true`).

### D. Serveri kaitsmine ja võtmete vahetamine

Hoia failid `.env.admin` ja `.env.members` õigustega `0600` (`gantclub:gantclub`), `.members/` õigustega `0700` ja `gantclub-backend` ning PostgreSQL seotud ainult `127.0.0.1` liidesega. Võtmete (`SESSION_SECRET`, `ADMIN_PASSWORD_HASH`, `MCP_ADMIN_TOKEN`, OAuth saladused, `FIENTA_API_KEY`, `SMTP_PASSWORD`) vahetamisel genereeri uued väärtused (`openssl rand -hex 32` / `scripts/set-admin-password.mjs`), taaskäivita `gantclub-admin.service` ja tühista vanad võtmed teenusepakkuja juures.

### E. Turvaintsidendile reageerimine

1. **Tuvasta ja hinda (0–15 min)**: kontrolli Caddy logisid, `journalctl -u gantclub-admin -n 200` ja andmebaasi varukoopiaid.
2. **Piira mõju (15–30 min)**: vajadusel peata `sudo systemctl stop gantclub-admin` — staatiline sait jääb Caddy kaudu kättesaadavaks.
3. **Vaheta kohe kõik võtmed**: uuenda kõik asjassepuutuvad saladused ja tühista aktiivsed sessioonid.
4. **Säilita tõendid** enne logide pööramist, **paranda algpõhjus koos regressioonitestiga**, ehita staatiline sait uuesti (`node scripts/atomic-build.mjs`) ja kinnita taastamine punktiga C.
