[English](../web-attacks.md) | **Eesti** | [Русский](../ru/web-attacks.md)

# Kõigi veebirünnakute entsüklopeedia (38 ründeklassi ja GANT Clubi kaitse)

See juhend koondab **kõik 38 peamist veebirakenduste, brauserite, protokollide, taristu, tarneahela ja AI/MCP ründeklassi** vastavuses **OWASP Top 10:2021**, **OWASP API Security Top 10:2023**, **OWASP LLM Top 10** ja **MITRE CWE** standarditega ning kaardistab igaühe GANT Clubi kaitsemeetmetega.

---

## Kategooria 1. Süsterünnakud (Injection — 8 klassi)

1. **SQL-süst (Classic, Blind, Time-Based, Second-Order · CWE-89)** — kasutaja sisendi liitmine SQL-sõnesse. **GANT Club**: kõik päringud ([store.rs](../../backend/src/store.rs)) kasutavad parameetrilisi `sqlx::query("... $1 ...")` sidumisi ning rollide piirangut `CHECK (role IN ('member', 'admin'))` ([db.rs](../../backend/src/db.rs)).
2. **XSS — Reflected, Stored, DOM, mXSS (CWE-79)** — skripti käivitamine HTML-i, DOM-neelude (`innerHTML`), `javascript:` URI või `{@html}` kaudu. **GANT Club**: Svelte automaatkodeerimine, range CSP (`script-src 'self'; require-trusted-types-for 'script'`), [externalize-bootstrap.mjs](../../scripts/externalize-bootstrap.mjs), ESLint reeglid, [check-security.mjs](../../scripts/check-security.mjs) ja E2E kontroll [test_member_admin.py](../../tests/e2e/test_member_admin.py).
3. **SSTI — Serveripoolne mallisüst (CWE-1336)** — käiduaegne mallikeele hindamine. **GANT Club**: tootmises puudub Node.js ja dünaamiline serverimallide renderdamine; Caddy teenindab staatilist HTML-i ja Rust tagastab ainult `Json`.
4. **OS-i käsu- ja argumendisüst (CWE-78 / CWE-88)** — kestakäskude (`sh -c`) manipuleerimine. **GANT Club**: väline käivitamine ei anna kasutajateksti kestale; üleslaaditavate failide nimed puhastatakse `[a-z0-9-]` kuju peale. Kontrollivad Ruff `S603`/`S607` ja Bandit `B404`/`B603`.
5. **XXE ja XML-pomm / Billion Laughs (CWE-611 / CWE-776)** — pahatahtlikud XML DTD-d. **GANT Club**: välis-XML-i ei parsita; `sitemap.xml` ja `rss.xml` genereeritakse `escapeXml` abil; E2E parser keelab `<!DOCTYPE`/`<!ENTITY` ([test_public_site.py](../../tests/e2e/test_public_site.py), Ruff `S314`, Bandit `B314`).
6. **CRLF / HTTP Response Splitting & Email/ICS päisesüst (CWE-93 / CWE-113)** — `\r\n` süst päistesse. **GANT Club**: `http::HeaderValue::from_str` keelab CR/LF-i, `lettre` koostab e-kirju turvaliselt, `.ics` ekspordid kodeeritakse `escapeIcsText`/`push_escaped_ics` abil.
7. **JSON-LD / `<script>` väljamurdesüst (CWE-79)** — `</script>` sisestamine JSON-LD plokki. **GANT Club**: `serializeJsonLd` ([site.ts](../../src/lib/site.ts)) asendab iga `<` märgiga `\u003c`.
8. **LDAP, NoSQL, GraphQL ja logisüst (CWE-90 / CWE-943 / CWE-117)** — struktuurioperaatorid või võltsitud logiread. **GANT Club**: tugevalt tüübitud Rust `serde` struktuurid ja struktureeritud `tracing` logimine ilma LDAP/NoSQL/GraphQL-ita.

---

## Kategooria 2. Autentimine, sessioonid ja OAuth (6 klassi)

9. **Credential Stuffing & Brute Force (CWE-307)** — paroolide või e-posti koodide automatiseeritud proovimine. **GANT Club**: `KeyedRateLimiter` (admin max `10` katset / `15` min IP kohta; liikmeportaal `30` POST-päringut / `10` min).
10. **Sessiooni kaaperdamine, fikseerimine ja taasesitus (CWE-384 / CWE-613)** — küpsiste vargus või vana sessiooni korduskasutus. **GANT Club**: `HttpOnly; Secure; SameSite=Strict/Lax`; OAuth loob uue sessiooni ja tühistab eelmise (`logout`).
11. **JWT võltsimine (`alg: none`, võtmesegadus, puuduvad claimid · CWE-347)** — allkirjastamata või vale algoritmiga tokenid. **GANT Club**: `jsonwebtoken` kontrollib JWKS asümmeetrilisi võtmeid, `iss`, `aud`, `exp` ja `nonce` välju ([oauth/tests.rs](../../backend/src/member/oauth/tests.rs)).
12. **OAuth 2.0 / OIDC rünnakud (`redirect_uri`, `state`, PKCE, Mix-Up, `nonce` · CWE-352 / CWE-601)** — tagasikutse võltsimine. **GANT Club**: krüptograafiline `state`, `nonce`, PKCE `code_verifier`, seotud `HttpOnly` vooküpsisega ja ühekordselt tarbitav `take_oauth_flow` ([oauth.rs](../../backend/src/member/oauth.rs)).
13. **Parooliräsi murdmine ja ajastuse kõrvakanalid (CWE-916 / CWE-208)** — nõrgad räsid ja mittekonsantse ajaga võrdlus. **GANT Club**: unikaalse soolaga `scrypt` (`N=16384, r=8, p=1`), `subtle::ConstantTimeEq` ja SHA-256 põhine `constant_time_eq_str` ([auth.rs](../../backend/src/auth.rs)).
14. **Kontode loendamine (Account Enumeration) & OTP kuritarvitamine (CWE-204 / CWE-640)** — registreeritud e-postide tuvastamine veateadete kaudu. **GANT Club**: ühtlane veateade sisselogimisel, konstantse ajaga kontroll ja e-posti koodide sageduspiirang.

---

## Kategooria 3. Juurdepääsukontroll ja äriloogika (4 klassi)

15. **IDOR / BOLA (CWE-639)** — teiste liikmete kirjete või mustandite lugemine ID/slugi muutmisel. **GANT Club**: liikmepäringud on seotud sessiooniomanikuga; MCP mustandid nõuavad Bearer-tokenit; liikmenimekiri nõuab `admin` rolli.
16. **Vertikaalne õiguste ülendamine & Mass Assignment (CWE-285 / CWE-915)** — `"role":"admin"` lisamine profiilivormile. **GANT Club**: profiilipäring lubab ainult valitud väljad; admin-otspunktid kontrollivad `svc.is_admin(&member)` ning enese rollialandus on blokeeritud.
17. **Võidujooksutingimused / TOCTOU (CWE-362)** — paralleelsed kirjutused ja korduvad tokentarbimised. **GANT Club**: optimistlik lukustus `If-Match` kaudu (`409 Conflict` testitud [test_admin_editor.py](../../tests/e2e/test_admin_editor.py)), PostgreSQL tehingud ja atomaarne `take_oauth_flow`.
18. **Äriloogika kuritarvitamine & täisarvude ületäitumine (CWE-840 / CWE-190)** — negatiivsed kogused või `i64::MAX` ületäitumine. **GANT Club**: `ticket_in_stock` ja `subscription_flags` failis [availability.rs](../../backend/src/member/availability.rs) kasutavad `i128` laiendust ning on matemaatiliselt tõestatud **Rattle + AnTT** abil.

---

## Kategooria 4. Brauseri- ja päritoluülesed rünnakud (8 klassi)

19. **CSRF (CWE-352)** — pahatahtlikud päringud teistelt saitidelt. **GANT Club**: `SameSite=Strict` + `X-Requested-With: gant-admin` + `Origin` nimekiri ([admin_http.rs](../../backend/src/admin_http.rs)); liikme-API nõuab täpset `Origin` ja `Content-Type: application/json` ([member/http.rs](../../backend/src/member/http.rs)).
20. **Clickjacking (CWE-1021)** — lehe peitmine läbipaistvasse `<iframe>`-i. **GANT Club**: `X-Frame-Options: SAMEORIGIN` ja `frame-ancestors 'self'` (haldusliideses `frame-ancestors 'none'`).
21. **CORS-i vead, XS-Leaks ja päritolu isolatsioon (CWE-942)** — liiga avatud `Access-Control-Allow-Origin`. **GANT Club**: `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Resource-Policy: same-site`, `Origin-Agent-Cluster: ?1`, ilma wildcard-CORSita API-s.
22. **Reverse Tabnabbing (CWE-1022)** — `window.opener` kaudu vahelehe ümbersuunamine. **GANT Club**: kõik `target="_blank"` lingid kasutavad `rel="noopener noreferrer"` (või `rel="noopener"`), jõustatud ESLinti ja [check-security.mjs](../../scripts/check-security.mjs) kaudu.
23. **Avatud ümbersuunamine / Open Redirect (CWE-601)** — `?next=https://evil.com`. **GANT Club**: `redirect_resp` koostab ainult suhtelisi `/account/...` asukohti; välislingid läbivad `validate_safe_href`.
24. **Prototype Pollution & DOM Clobbering (CWE-1321)** — `__proto__` süst JSON-i kaudu. **GANT Club**: ESLint keelab `no-proto` ja `no-extend-native`, serveris töötab Rust `serde` range tüübisüsteem.
25. **Kolmanda osapoole skriptide kompromiteerimine / Magecart (CWE-829)** — välise CDN-i kaudu skriptide muutmine. **GANT Club**: kogu JS ja `@fontsource` fondid on omamajutatud (`script-src 'self'`, `font-src 'self' data:`), maksmine toimub Fientas.
26. **MIME-nuuskimine (CWE-430)** — tekstifailide käivitamine skriptina. **GANT Club**: ülemaailmne `X-Content-Type-Options: nosniff` ning `.webp` piltide serveerimine `image/webp` tüübiga.

---

## Kategooria 5. Serveri-, võrgu- ja protokollirünnakud (8 klassi)

27. **SSRF, pilve metaandmed ja DNS Rebinding (CWE-918)** — serveripoolsed päringud sisemistele IP-dele (`127.0.0.1`, `169.254.169.254`). **GANT Club**: server suhtleb ainult kinnitatud HTTPS-otspunktidega (Google/Facebook/Telegram OAuth, Fienta API, IndexNow).
28. **Path Traversal & Zip Slip (CWE-22)** — `../../.env.admin` teede kaudu faililugemine. **GANT Club**: `preview_image` lubab ainult `[a-z0-9-.].webp` ja blokeerib `..`.
29. **Piiranguta failide üleslaadimine & SVG XSS (CWE-434)** — skriptidega SVG või hiigelfailide üleslaadimine. **GANT Club**: nõuab admini sessiooni + CSRF-i, piirang `8 MiB`, ainult JPEG/PNG/WebP/AVIF (SVG keelatud), ümberkodeerimine WebP-ks ([store.rs](../../backend/src/store.rs)).
30. **HTTP Request Smuggling & Host päise süst (CWE-444 / CWE-644)** — proksi ja taustaserveri sünkroonivead. **GANT Club**: range Caddy + Hyper/Axum parser ja fikseeritud `MEMBER_ORIGIN`.
31. **Veebivahemälu mürgitamine & pettus (Web Cache Poisoning/Deception · CWE-525)** — tundlike vastuste salvestamine CDN-is. **GANT Club**: API-d seavad `private, no-store` / `no-store`; avalik HTML saadab `cdn-cache-control: no-store`.
32. **DoS / DDoS, Slowloris, ReDoS ja suured päringupommid (CWE-400 / CWE-1333)** — mälu/CPU kurnamine. **GANT Club**: lineaaraja Rust `regex` (ReDoS-ivaba), `12 MiB` ülempiir, `16 KiB` liikme JSON-i piirang, `KeyedRateLimiter`, `8s` välispäringu aegumised ja `catch_panic_layer()`.
33. **MitM, SSL Stripping & TLS taandamine (CWE-319 / CWE-757)** — krüpteerimata liikluse pealtkuulamine. **GANT Club**: HSTS `max-age=63072000; includeSubDomains; preload`, `upgrade-insecure-requests`, `Secure` küpsised ja puhas `rustls`.
34. **DNS-i võltsimine, alamdomeenide ülevõtmine ja e-posti võltsimine SPF/DKIM/DMARC (CWE-290)** — rippuvad kirjed ja võltskirjad. **GANT Club**: kanooniline 308 ümbersuunamine ja TLS SMTP autentimine (`lettre`).

---

## Kategooria 6. Tarneahel, saladused, CI/CD ja AI/MCP (4 klassi)

35. **Tarkvara tarneahela rünnakud (CWE-1357)** — pahatahtlikud paketid või `postinstall`-skriptid. **GANT Club**: `package-lock.json`, `Cargo.lock`, `--locked`, `npm ci --ignore-scripts`, `cargo audit`, `npm audit` ja `cargo-deny` allikapiirangud [backend/deny.toml](../../backend/deny.toml).
36. **Saladuste ja isikuandmete leke (CWE-200 / CWE-798)** — `.env` failid, Giti ajalugu või virnajäljed. **GANT Club**: Gitleaks ([.gitleaks.toml](../../.gitleaks.toml)), `.gitignore` kontrollid, puhtad veateated ja ehituse failide kontroll `auditBuildDir`.
37. **CI/CD töövoo mürgitamine & GitHub Actions süst (CWE-94)** — ülemäärased load või ebaturvaline `${{ ... }}`. **GANT Club**: `permissions: contents: read` kõikides töövoogudes, `actionlint`, `yamllint`, `shellcheck` ja CodeQL (`actions`).
38. **AI Prompt Injection & MCP tööriistade väärkasutus (OWASP LLM01/06/08)** — volitamata kirjutamine `/api/mcp` kaudu. **GANT Club**: avalik lugemine on eraldatud `Authorization: Bearer <MCP_ADMIN_TOKEN>` kirjutustööriistadest ja mustanditest; kõik MCP-kirjed läbivad täieliku mudelipuhastuse.

---

## Ülevaade kaitsemeetmetest ja skanneritest

| Rünnakute rühm | Peamine käitusaja kaitse | Staatiline kontroll ja skannerid | Automaatsed testid |
| --- | --- | --- | --- |
| 1–8 (Süsted) | `sqlx` `$1`, CSP + Trusted Types, `serializeJsonLd`, `dara-sanitize` | ESLint, `check-security.mjs`, Ruff `S`, Bandit, CodeQL, Clippy | `tests/security.test.ts`, `tests/articles.test.ts`, `test_member_admin.py` |
| 9–14 (Autentimine, OAuth) | `scrypt`, `ConstantTimeEq`, `HttpOnly/Secure/SameSite`, PKCE/JWKS, `KeyedRateLimiter` | Clippy, Bandit, CodeQL | `auth.rs`, `oauth/tests.rs`, `test_member_form.py` |
| 15–18 (IDOR, RBAC, loogika) | `is_admin()`, DB `CHECK`, `If-Match` `409`, `i128` + Rattle tõestused | Rattle + AnTT, Clippy `-D warnings` | `test_admin_editor.py`, `test_member_admin.py`, `availability.rs` |
| 19–26 (CSRF, brauser, CORS) | `Origin` + `X-Requested-With`, `frame-ancestors`, COOP/CORP, `noopener`, `nosniff` | `eslint-plugin-svelte`, `check-security.mjs --headers --build` | `tests/security.test.ts`, `test_event_meta_links.py`, `test_public_site.py` |
| 27–34 (SSRF, failid, DoS, TLS) | Fikseeritud HTTPS URL-id, `.webp` filter, 12M/8M/16K piirangud, HSTS preload, `rustls` | `cargo-deny` (`openssl` keeld), `check-security.mjs` | `store.rs`, `npm run security:headers` |
| 35–38 (Tarneahel, CI, MCP) | Lukufailid, `--locked`, `permissions: read`, MCP Bearer + puhastus | `gitleaks`, `cargo-audit`, `cargo-deny`, `npm audit`, `actionlint`, `yamllint`, CodeQL | `tests/security.test.ts`, `test_articles_mcp.py`, `Security` töövoog |
