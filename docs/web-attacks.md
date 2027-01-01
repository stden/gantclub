**English** | [Eesti](et/web-attacks.md) | [Русский](ru/web-attacks.md)

# Complete Web Attacks Encyclopedia (38 Classes Mapped to GANT Club)

This reference catalogs **all 38 major web application, protocol, browser, infrastructure, supply-chain, and AI/MCP attack classes**, aligned with **OWASP Top 10:2021**, **OWASP API Security Top 10:2023**, and **MITRE CWE**. Every entry specifies mechanics, impact, detection/testing methods, defenses, and GANT Club's verified implementation status.

---

## Category 1: Injection Attacks (8)

### 1. SQL Injection (Classic, Blind, Time-Based, Second-Order)
- **Mapping**: OWASP A03:2021 · CWE-89
- **How it works**: Untrusted input is concatenated into SQL statements (`SELECT ... WHERE slug = '` + input + `'`), letting attackers alter query syntax via boolean conditions, `UNION SELECT`, time delays (`pg_sleep`), or stored payloads triggered later.
- **Impact**: Full PostgreSQL database read/write/delete, credential/PII theft, admin privilege tampering.
- **How to detect & test**: Code search for formatted SQL strings; negative tests with quotes, `' OR 1=1--`, `'; SELECT pg_sleep(5)--`; SAST taint tracking (CodeQL / Clippy).
- **Defense & GANT Club status**: Every runtime query in [store.rs](../backend/src/store.rs) and member storage uses `sqlx::query("... $1 ...")` typed bindings; role integrity is additionally locked by `CHECK (role IN ('member', 'admin'))` in [db.rs](../backend/src/db.rs). Schema initialization executes static DDL constants (`sqlx::AssertSqlSafe`), never user strings.

### 2. Cross-Site Scripting (Reflected, Stored, DOM-Based, Mutation XSS)
- **Mapping**: OWASP A03:2021 · CWE-79
- **How it works**: Attacker injects executable JS into HTML attributes, DOM sinks (`innerHTML`, `insertAdjacentHTML`, `document.write`), `javascript:` URLs, `{@html}` blocks, or HTML parser mutations (mXSS).
- **Impact**: Session/API impersonation in browser origin, admin UI takeover, stealthy form exfiltration.
- **How to detect & test**: [eslint.config.js](../eslint.config.js) (`svelte/no-at-html-tags`, `no-script-url`, `no-restricted-syntax`), [check-security.mjs](../scripts/check-security.mjs) source + build audit, Playwright `console`/`pageerror` tests, E2E test in [test_member_admin.py](../tests/e2e/test_member_admin.py) inserting `<b>Дизайнер</b>` and verifying zero `<b>` DOM nodes.
- **Defense & GANT Club status**: Svelte text auto-escaping + strict production CSP (`script-src 'self'; object-src 'none'; require-trusted-types-for 'script'; trusted-types default svelte-trusted-html`) + `externalize-bootstrap.mjs` + `dara_sanitize::validate_safe_href`.

### 3. Server-Side Template Injection (SSTI)
- **Mapping**: OWASP A03:2021 · CWE-1336
- **How it works**: User input enters a dynamic template engine string (Jinja2, Handlebars, EJS) at runtime, allowing `{{7*7}}` or code-execution gadget evaluation on the server.
- **Impact**: Full Remote Code Execution (RCE) on the application host.
- **How to detect & test**: Verify no server template engine evaluates untrusted user strings; fuzz text fields with `{{7*7}}`, `${7*7}`.
- **Defense & GANT Club status**: Production serves precompiled Svelte static HTML via Caddy with zero runtime template evaluation; the Rust backend returns JSON (`serde_json::Json`) and serves fixed static admin files.

### 4. OS Command & Argument Injection
- **Mapping**: OWASP A03:2021 · CWE-78 / CWE-88
- **How it works**: Untrusted input reaches shell interpreters (`sh -c`) or CLI flags (`--output=...`), allowing command chaining (`;`, `|`, `&&`, `$()`) or flag abuse.
- **Impact**: Arbitrary OS command execution under the service account.
- **How to detect & test**: Ruff `S603`/`S607`, Bandit `B404`/`B603`, grep for `std::process::Command` and `child_process`.
- **Defense & GANT Club status**: Backend avoids passing user strings to shells; static build spawns `node scripts/atomic-build.mjs` via fixed `Command` args (no `sh -c`); uploaded image filenames are rewritten to strictly `[a-z0-9-]` + `.webp`.

### 5. XML External Entity (XXE) & XML Bomb (Billion Laughs)
- **Mapping**: OWASP A05:2021 · CWE-611 / CWE-776
- **How it works**: An XML parser resolves `<!ENTITY ... SYSTEM "file:///etc/passwd">` or exponentially expanding nested entities.
- **Impact**: Local file disclosure, SSRF, or memory/CPU DoS.
- **How to detect & test**: Ruff `S314` / Bandit `B314` / `B405` on Python XML parsing; submit `<!DOCTYPE>` entities in XML endpoints.
- **Defense & GANT Club status**: GANT Club generates static XML (`sitemap.xml`, `rss.xml`) via safe `escapeXml` serialization in [sitemap.ts](../src/lib/sitemap.ts) and [ai-feeds.ts](../src/lib/ai-feeds.ts) without accepting untrusted XML uploads; E2E sitemap parser in [test_public_site.py](../tests/e2e/test_public_site.py) explicitly rejects `<!DOCTYPE`/`<!ENTITY`.

### 6. CRLF / HTTP Response Splitting & Email / ICS Header Injection
- **Mapping**: OWASP A03:2021 · CWE-93 / CWE-113
- **How it works**: Raw `\r\n` sequences inside redirect targets, cookies, SMTP subjects/recipients, or `.ics` calendar fields inject arbitrary headers or calendar lines.
- **Impact**: Cache poisoning, cookie injection, arbitrary SMTP BCC phishing, forged calendar invites.
- **How to detect & test**: Fuzz headers/email/event titles with `%0d%0aSet-Cookie: ...`; unit-test newline escaping.
- **Defense & GANT Club status**: `http::HeaderValue::from_str` rejects CR/LF characters by construction in Rust Axum handlers; email OTP uses typed `lettre` builders; `.ics` exports escape `\r`/`\n`/`,`/`;`` via `escapeIcsText` ([calendar.ts](../src/lib/calendar.ts)) and `push_escaped_ics` ([models.rs](../backend/src/models.rs)).

### 7. JSON-LD & Inline `<script>` Breakout Injection
- **Mapping**: OWASP A03:2021 · CWE-79
- **How it works**: Inserting `</script><script>alert(1)</script>` inside embedded JSON-LD metadata closes the enclosing `<script type="application/ld+json">` tag in HTML5 parsers.
- **Impact**: Stored XSS executing despite valid JSON syntax.
- **How to detect & test**: Seed strings containing `</script><img onerror=...>` into event titles/descriptions and inspect rendered HTML.
- **Defense & GANT Club status**: `serializeJsonLd` ([site.ts](../src/lib/site.ts)) replaces every `<` with `\u003c`; ESLint enforces explicit justification comment above the sole `{@html}` in `PageMeta.svelte`; strict CSP further blocks inline script execution.

### 8. LDAP, NoSQL, GraphQL & Log Injection
- **Mapping**: OWASP A03:2021 · CWE-90 / CWE-943 / CWE-117
- **How it works**: Injecting operator objects (`{"$ne": null}`), LDAP filters, overly deep GraphQL queries, or fake log lines (`\nINFO login ok`).
- **Impact**: Auth bypass, DoS, forged audit trails / SIEM log corruption.
- **How to detect & test**: Submit nested JSON objects where scalars are expected; inspect structured logging fields.
- **Defense & GANT Club status**: GANT Club uses strict Rust `serde` typed structs, no LDAP/Mongo/GraphQL endpoints, and structured `tracing` fields.

---

## Category 2: Authentication, Session & OAuth Attacks (6)

### 9. Credential Stuffing & Brute Force
- **Mapping**: OWASP A07:2021 · CWE-307
- **How it works**: Automated login bursts trying common passwords, leaked password lists, or 6-digit email OTP brute forcing.
- **Impact**: Admin or member account takeover.
- **How to detect & test**: Automate repeated invalid `/api/admin/login` and `/api/member/email/verify` requests and confirm HTTP 429 lockout triggers.
- **Defense & GANT Club status**: `KeyedRateLimiter` in [auth.rs](../backend/src/auth.rs) (`10` failed admin attempts / `15` min per IP) and [member/http.rs](../backend/src/member/http.rs) (`30` POSTs / `10` min per IP), plus email verification throttling and scrypt KDF slow-down.

### 10. Session Hijacking, Fixation & Replay
- **Mapping**: OWASP A07:2021 · CWE-384 / CWE-613
- **How it works**: Stealing cookies over HTTP or JS (`document.cookie`), forcing a pre-chosen session ID prior to login (fixation), or reusing logged-out tokens.
- **Impact**: Silent impersonation of admin or member accounts.
- **How to detect & test**: Inspect `Set-Cookie` flags in Playwright/curl; test old cookie after logout or OAuth callback.
- **Defense & GANT Club status**: Both `gant_admin_session` (`SameSite=Strict`) and member cookies (`SameSite=Lax`) set `HttpOnly` and `Secure` over HTTPS; HMAC session expiry is enforced server-side; OAuth login generates a fresh `new_token` and revokes the prior session (`logout`).

### 11. JWT & Token Forgery (`alg: none`, Key Confusion, Missing Claims)
- **Mapping**: OWASP A07:2021 · CWE-347
- **How it works**: Attacker submits unsigned `{"alg":"none"}` JWTs, switches `RS256` to `HS256` using public RSA keys, or supplies tokens minted for another `aud`/`iss`.
- **Impact**: Complete authentication bypass / arbitrary user impersonation.
- **How to detect & test**: Automated tests in [oauth/tests.rs](../backend/src/member/oauth/tests.rs) sending tampered signatures, mismatched `nonce`, wrong `iss`, expired `exp`, wrong JWKS endpoints.
- **Defense & GANT Club status**: `jsonwebtoken` verifies asymmetric JWKS keys with explicit algorithm allowlists, `iss`, `aud`, `exp`, and `nonce`; admin tokens use server-only HMAC-SHA256 verified with `subtle::ConstantTimeEq`.

### 12. OAuth 2.0 / OIDC Attacks (`redirect_uri`, `state`, PKCE, Mix-Up, `nonce` Replay)
- **Mapping**: OWASP A07:2021 · CWE-352 / CWE-601
- **How it works**: Tampered `redirect_uri` leaks `code`; missing `state` enables login CSRF; missing PKCE allows code interception; provider mix-up or missing `nonce` replays ID tokens across flows.
- **Impact**: Account takeover or unwanted account linking.
- **How to detect & test**: Replay callback URLs with modified `state`, missing `flow` cookie, reused `code`, or cross-provider JWKS/issuer mismatch.
- **Defense & GANT Club status**: [oauth.rs](../backend/src/member/oauth.rs) and [member/http.rs](../backend/src/member/http.rs) generate cryptographic `state`, `nonce`, and PKCE `code_verifier`, bind them to an `HttpOnly` `flow` cookie, and atomically consume (`take_oauth_flow`) one-time state on callback.

### 13. Password Hash Cracking & Timing Side-Channels
- **Mapping**: OWASP A02:2021 · CWE-916 / CWE-208
- **How it works**: Fast unsalted hashes (MD5/SHA-1) crack offline on GPUs; non-constant-time `==` leaks signature bytes or valid usernames via microsecond timing differences.
- **Impact**: Offline password recovery or secret signature forging byte-by-byte.
- **How to detect & test**: Inspect KDF parameters and comparison primitives in auth code.
- **Defense & GANT Club status**: Password hashing uses memory-hard `scrypt` (`N=16384, r=8, p=1`) with unique per-password salts; both hash and HMAC checks use `subtle::ConstantTimeEq`, and usernames compare via length-hiding SHA-256 `constant_time_eq_str` ([auth.rs](../backend/src/auth.rs)).

### 14. Account Enumeration & OTP / Reset Abuse
- **Mapping**: OWASP A07:2021 · CWE-204 / CWE-640
- **How it works**: Distinct HTTP codes/messages ("user not found" vs "wrong password") reveal registered emails; unlimited OTP requests spam inboxes or allow 6-digit brute force.
- **Impact**: Member email harvesting, spam abuse, unauthorized account access.
- **How to detect & test**: Compare response body/status on registered vs unregistered login attempts; fuzz email start/verify endpoints.
- **Defense & GANT Club status**: Admin login always returns generic `"Неверный логин или пароль."`; rate limiters cap OTP sends and verification attempts.

---

## Category 3: Access Control & Business Logic Attacks (4)

### 15. IDOR / BOLA (Insecure Direct Object Reference / Broken Object Level Authorization)
- **Mapping**: OWASP A01:2021 · API1:2023 · CWE-639
- **How it works**: Changing numeric IDs, slugs, or filenames (`?id=42` -> `?id=43`) accesses another user's private record or unpublished draft.
- **Impact**: Unauthorized member PII exposure or tampering.
- **How to detect & test**: Authenticate as a normal `member` and request admin endpoints or sibling member data; verify `/api/mcp` draft access fails without Bearer auth ([test_articles_mcp.py](../tests/e2e/test_articles_mcp.py)).
- **Defense & GANT Club status**: Member profile/session endpoints scope strictly to the caller's DB session token; draft articles require MCP Bearer auth; member directory requires explicit `admin` role.

### 16. Vertical Privilege Escalation / BFLA & Mass Assignment
- **Mapping**: OWASP A01:2021 · API5:2023 · CWE-285 / CWE-915
- **How it works**: A regular `member` calls admin routes, or includes `"role": "admin"` inside profile update JSON (`POST /api/member/profile`) hoping the backend blindly overwrites DB columns.
- **Impact**: Full admin takeover by any registered club member.
- **How to detect & test**: Send `"role":"admin"` in `POST /api/member/profile`; call `/api/member/admin/members` or `/api/member/admin/role` with a standard member cookie.
- **Defense & GANT Club status**: `POST /api/member/profile` maps strictly whitelisted profile fields only; admin routes verify `svc.is_admin(&member)`, DB enforces `CHECK (role IN ('member', 'admin'))`, and admins cannot demote themselves accidentally.

### 17. Race Conditions & TOCTOU (Time-of-Check to Time-of-Use)
- **Mapping**: OWASP A04:2021 · CWE-362
- **How it works**: Concurrent requests slip between reading an object's state and writing it, overwriting someone else's edits ("lost update") or consuming single-use tokens twice.
- **Impact**: Event/article data corruption or double-use of OAuth flows.
- **How to detect & test**: Tested directly by `test_slug_warning_overnight_end_time_and_409_conflict_protection` in [test_admin_editor.py](../tests/e2e/test_admin_editor.py) (optimistic locking `409 Conflict` via `If-Match`).
- **Defense & GANT Club status**: Store mutations enforce `If-Match` version checks; `take_oauth_flow` atomically deletes state on first consumption; PostgreSQL transactions wrap multi-table writes (`tx.commit()`).

### 18. Business Logic Abuse, Negative Quantities & Integer Overflow
- **Mapping**: OWASP A04:2021 · CWE-840 / CWE-190
- **How it works**: Supplying negative counts, triggering signed integer wrap-around (`sold + pending` overflowing `i64::MAX`), or abusing boundary timestamps for expired subscriptions.
- **Impact**: Bypassing ticket caps, claiming expired renewals/access.
- **How to detect & test**: Boundary unit tests around `-1`, `i64::MAX`, `period_end == now`, `period_end == now + 604800`, and formal verification.
- **Defense & GANT Club status**: [availability.rs](../backend/src/member/availability.rs) widens to `i128` (`ticket_in_stock` and `subscription_flags`) and carries formal **Rattle** / **AnTT** mathematical proofs (`npm run test:rattle`) covering the entire `i64` range.

---

## Category 4: Browser, Client-Side & Cross-Origin Attacks (8)

### 19. Cross-Site Request Forgery (CSRF)
- **Mapping**: OWASP A01:2021 · CWE-352
- **How it works**: A malicious third-party webpage submits a hidden `<form>` or `fetch(..., { credentials: 'include' })` causing the victim's browser to attach session cookies to state-changing actions.
- **Impact**: Unauthorized edits, deletions, logouts, or role changes performed under victim's identity.
- **How to detect & test**: Replay POST/PUT/DELETE with session cookie but missing `Origin`, foreign `Origin`, missing `X-Requested-With: gant-admin`, or `text/plain` content-type.
- **Defense & GANT Club status**: Layered defense: `SameSite=Strict` (`gant_admin_session`), `Origin` allowlist + custom header `X-Requested-With: gant-admin` in [admin_http.rs](../backend/src/admin_http.rs), and `SameSite=Lax` + exact `Origin` + `Content-Type: application/json` preflight requirement in [member/http.rs](../backend/src/member/http.rs).

### 20. Clickjacking & UI Redressing
- **Mapping**: OWASP A04:2021 · CWE-1021
- **How it works**: Attacker frames target site inside a transparent `<iframe>` beneath fake buttons to trick users into clicking sensitive controls.
- **Impact**: Unintended logins, deletions, or approvals.
- **How to detect & test**: Inspect `X-Frame-Options` and CSP `frame-ancestors` in `npm run security:headers` and E2E test for `/admin/`.
- **Defense & GANT Club status**: Public pages enforce `X-Frame-Options: SAMEORIGIN` and `frame-ancestors 'self'`; `/admin/` enforces `frame-ancestors 'none'`.

### 21. CORS Misconfiguration, XS-Leaks & Cross-Origin Isolation
- **Mapping**: OWASP A05:2021 · CWE-942
- **How it works**: Reflecting arbitrary `Origin` with `Access-Control-Allow-Credentials: true` lets any website read authenticated API responses; missing COOP/CORP enables cross-origin resource probing and Spectre timing leaks.
- **Impact**: Authenticated data exfiltration by malicious websites.
- **How to detect & test**: Send `Origin: https://evil.example` and verify no permissive ACAO + ACAC headers are returned; inspect `COOP`/`CORP`/`Origin-Agent-Cluster`.
- **Defense & GANT Club status**: Production sets `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Resource-Policy: same-site`, `Origin-Agent-Cluster: ?1`, and serves APIs same-origin without wildcard credentialed CORS.

### 22. Reverse Tabnabbing
- **Mapping**: OWASP A05:2021 · CWE-1022
- **How it works**: An external page opened via `<a target="_blank">` without `rel="noopener"` accesses `window.opener.location` to silently redirect the original tab to a phishing login page.
- **Impact**: Phishing credential theft immediately after clicking external event links.
- **How to detect & test**: ESLint `svelte/no-target-blank` ([eslint.config.js](../eslint.config.js)) and `auditHtmlContent` ([check-security.mjs](../scripts/check-security.mjs)).
- **Defense & GANT Club status**: All external `target="_blank"` anchors across Svelte routes, components, and admin HTML carry `rel="noopener noreferrer"` (or `rel="noopener"`).

### 23. Open Redirect
- **Mapping**: OWASP A01:2021 · CWE-601
- **How it works**: Parameters like `?next=https://evil.com` or OAuth redirect callbacks trick browsers on `https://gantclub.ee/...` into forwarding users to phishing sites.
- **Impact**: Trusted-domain phishing, OAuth token leakage via `Referer`.
- **How to detect & test**: Test callback/query parameters with external hosts (`//evil.com`, `https://evil.com`).
- **Defense & GANT Club status**: `redirect_resp` ([member/http.rs](../backend/src/member/http.rs)) constructs strictly relative `/account/...` locations; outbound Fienta/social links pass sanitization (`validate_safe_href` / tracker stripping).

### 24. Prototype Pollution & DOM Clobbering
- **Mapping**: OWASP A03:2021 · CWE-1321
- **How it works**: Merging untrusted JSON keys like `__proto__`, `constructor`, or `prototype` corrupts `Object.prototype` in JS; named HTML elements (`<form id="config">`) shadow `window` globals.
- **Impact**: Security check bypass, DOM XSS, or application crashes.
- **How to detect & test**: ESLint forbids `no-proto` and `no-extend-native`; scan JS merges for unsafe recursive assignment.
- **Defense & GANT Club status**: Production site is static Svelte components + Rust server deserializing into strongly typed structs (`serde` ignores prototype semantics entirely).

### 25. Third-Party Script Compromise, Magecart & Missing SRI
- **Mapping**: OWASP A08:2021 · CWE-829
- **How it works**: Attackers compromise external CDNs (fonts, scripts, analytics) to inject card skimmers or spyware into visitor browsers.
- **Impact**: Mass visitor script execution and credential/data theft.
- **How to detect & test**: Inspect `script-src`, `font-src`, and network requests in Playwright (`test_public_site.py`).
- **Defense & GANT Club status**: All JS and `@fontsource` fonts are self-hosted and bundled (`script-src 'self'`, `font-src 'self' data:`); zero third-party `<script>` tags exist; external payment happens strictly on Fienta.

### 26. MIME Sniffing & Content-Type Confusion
- **Mapping**: OWASP A05:2021 · CWE-430
- **How it works**: Without `X-Content-Type-Options: nosniff`, browsers guess MIME types and execute disguised `.txt` or image files containing `<script>` tags.
- **Impact**: XSS from benign uploads or text responses.
- **How to detect & test**: Verify `X-Content-Type-Options: nosniff` in `npm run security:headers` and explicit `Content-Type` on backend responses.
- **Defense & GANT Club status**: Global `X-Content-Type-Options: nosniff` header; `preview_image` exclusively serves `.webp` with `image/webp`.

---

## Category 5: Server-Side, Network & Protocol Attacks (8)

### 27. Server-Side Request Forgery (SSRF), Cloud Metadata & DNS Rebinding
- **Mapping**: OWASP A10:2021 · CWE-918
- **How it works**: Server fetches an attacker-supplied URL, pivoting into `127.0.0.1`, LAN services, or cloud metadata (`169.254.169.254`).
- **Impact**: Internal port scanning, IAM/cloud secret theft.
- **How to detect & test**: Inspect every outbound `reqwest` / `http-client` call; ensure no user-supplied arbitrary URL is fetched by the server.
- **Defense & GANT Club status**: Backend makes outbound HTTP calls strictly to pinned hardcoded HTTPS endpoints: OAuth providers (`oauth2.googleapis.com`, `graph.facebook.com`, `oauth.telegram.org`) in [oauth.rs](../backend/src/member/oauth.rs), Fienta organizer/public APIs in [fienta.rs](../backend/src/member/fienta.rs) / [fienta_sync.rs](../backend/src/fienta_sync.rs), and `api.indexnow.org` in [indexnow.mjs](../scripts/indexnow.mjs).

### 28. Path Traversal & Zip Slip
- **Mapping**: OWASP A01:2021 · CWE-22
- **How it works**: Inputs like `../../.env.admin` escape expected upload/backup directories when concatenated into filesystem paths.
- **Impact**: Arbitrary file read/overwrite on server host.
- **How to detect & test**: Test `/api/admin/preview-image/..%2f..%2f.env.admin` and invalid backup names in Rust unit tests.
- **Defense & GANT Club status**: `preview_image` in [admin_http.rs](../backend/src/admin_http.rs) restricts bytes solely to `[a-z0-9-.]`, requires `.webp` suffix, and rejects `..`; backup operations look up sanitized rows in PostgreSQL rather than arbitrary filesystem paths.

### 29. Unrestricted File Upload, Polyglots, SVG XSS & ImageMagick Exploits
- **Mapping**: OWASP A04:2021 · CWE-434
- **How it works**: Uploading `.html`/`.svg` with inline JS, massive image bombs, or malformed files exploiting image decoders.
- **Impact**: Stored XSS, disk exhaustion, or decoder RCE/DoS.
- **How to detect & test**: Send `image/svg+xml`, oversized payloads (>8 MiB), or corrupt bytes to `/api/admin/upload-image`.
- **Defense & GANT Club status**: Requires authenticated admin + CSRF, enforces `8 MiB` limit (`MAX_UPLOAD_BYTES`) and `12 MiB` global cap, accepts only JPEG/PNG/WebP/AVIF (explicitly excludes SVG), strips filenames to safe ASCII slugs, and re-encodes outputs cleanly to WebP ([store.rs](../backend/src/store.rs)).

### 30. HTTP Request Smuggling & Host Header Injection
- **Mapping**: OWASP A04:2021 · CWE-444 / CWE-644
- **How it works**: Disagreement over `Content-Length` vs `Transfer-Encoding` between reverse proxy and backend desynchronizes request queues; spoofed `Host` / `X-Forwarded-Host` poisons password reset or redirect links.
- **Impact**: Request hijacking, cache poisoning, OAuth/reset poisoning.
- **How to detect & test**: Inspect `Host` dependency in link generation and proxy parser strictness (Caddy + Hyper/HTTP2).
- **Defense & GANT Club status**: Caddy + Rust `hyper`/`axum` implement strict RFC HTTP/1.1 & HTTP/2 framing; canonical origin is configured explicitly via `MEMBER_ORIGIN=https://gantclub.ee` and fixed `allowed_origins` rather than trusting `Host` headers.

### 31. Web Cache Poisoning & Web Cache Deception
- **Mapping**: OWASP A05:2021 · CWE-525
- **How it works**: Caching unkeyed headers into public responses or tricking CDN into storing private pages under `/account/me.css`.
- **Impact**: Exposing authenticated member data or injecting payloads to all visitors.
- **How to detect & test**: Verify `Cache-Control`, `cdn-cache-control`, `cloudflare-cdn-cache-control` on HTML and APIs.
- **Defense & GANT Club status**: Production HTML currently carries `cache-control: no-cache, no-store, must-revalidate` + `cdn-cache-control: no-store`; member APIs explicitly set `Cache-Control: private, no-store`; admin APIs explicitly set `Cache-Control: no-store`.

### 32. DoS / DDoS, Slowloris, ReDoS & Body / Decompression Bombs
- **Mapping**: OWASP A04:2021 · CWE-400 / CWE-1333
- **How it works**: Exhausting threads/RAM with huge JSON bodies, slow sockets, catastrophic backtracking regexes (`(a+)+$`), or compressed archive bombs.
- **Impact**: Service unavailability (503).
- **How to detect & test**: Send >16 KiB to `/api/member/*` (expect `413`), >12 MiB to `/api/*` (expect `413`), burst POSTs (expect `429`), check Rust `regex` crate (linear-time finite automaton guarantees zero ReDoS!).
- **Defense & GANT Club status**: Rust `regex` guarantees linear `O(n)` matching (ReDoS-immune); `DefaultBodyLimit::max(12 MiB)`, `parse_body` 16 KiB member cap, `MAX_UPLOAD_BYTES` 8 MiB, `KeyedRateLimiter`, `catch_panic_layer()`, and HTTP timeouts on outbound `dara-http-client` / Fienta calls (`8s`).

### 33. Man-in-the-Middle (MitM), SSL Stripping & TLS Downgrade
- **Mapping**: OWASP A02:2021 · CWE-319 / CWE-757
- **How it works**: Intercepting plaintext HTTP before redirect or forcing old TLS 1.0/1.1 ciphers.
- **Impact**: Credential, session cookie, and PII interception on public Wi-Fi.
- **How to detect & test**: `npm run security:headers` verifies HSTS `max-age=63072000; includeSubDomains; preload`; check TLS 1.2/1.3 via `openssl s_client`.
- **Defense & GANT Club status**: Mandatory TLS via Caddy, 2-year HSTS with preload, `upgrade-insecure-requests` in CSP, `Secure` cookie flags, and `rustls` everywhere in Rust backend (no OpenSSL).

### 34. DNS Spoofing, Subdomain Takeover & Email Spoofing (SPF/DKIM/DMARC)
- **Mapping**: OWASP A05:2021 · CWE-290
- **How it works**: Dangling `CNAME` records allow third parties to claim orphaned subdomains; absent SPF/DKIM/DMARC allows attackers to forge `@gantclub.ee` emails.
- **Impact**: Brand phishing, trusted-origin cookie scoping abuse.
- **How to detect & test**: Audit DNS records (`dig TXT gantclub.ee`, `dig TXT _dmarc.gantclub.ee`, dangling CNAME checks).
- **Defense & GANT Club status**: Apex `gantclub.ee` + `www` canonical redirect (HTTP 308); member emails send via authenticated TLS SMTP (`lettre`) paired with domain DNS records.

---

## Category 6: Supply Chain, Secrets, CI/CD & AI/MCP Attacks (4)

### 35. Software Supply Chain Attacks (Dependency Confusion, Typosquatting, Malicious `postinstall`)
- **Mapping**: OWASP A06:2021 / A08:2021 · CWE-1357
- **How it works**: Compromised npm/Cargo packages run malicious code during `npm install` (`postinstall`), ship backdoored crates, or swap registry sources.
- **Impact**: CI secret theft, backdoors in server binary or frontend JS.
- **How to detect & test**: `npm audit`, `cargo audit`, `cargo deny --manifest-path backend/Cargo.toml check` (`--locked` + `[sources]` restriction).
- **Defense & GANT Club status**: Committed `package-lock.json` and `backend/Cargo.lock`, `--locked` Cargo builds, `npm ci --ignore-scripts` in Security CI, `[sources]` restricted strictly to crates.io and `github.com/stden/dara.git` pinned by Git revision SHA in [backend/Cargo.toml](../backend/Cargo.toml).

### 36. Secret Leakage & Sensitive Data Exposure (`.env`, `.git`, Error Traces, PII)
- **Mapping**: OWASP A01:2021 / A02:2021 · CWE-200 / CWE-798
- **How it works**: Committing API keys/DB passwords to Git, exposing `.env` / `.git` via web root, leaking stack traces or member emails/phones in logs or public HTML.
- **Impact**: Complete infrastructure and member data breach.
- **How to detect & test**: `gitleaks git`, `gitleaks dir`, `auditBuildDir` checking `.env*`/`*.map`/`.git`, Playbook C HTTP checks (`/.env.admin`, `/.git/HEAD`).
- **Defense & GANT Club status**: [`.gitleaks.toml`](../.gitleaks.toml) in GitHub Actions `Security`, `.gitignore` verified programmatically, error responses sanitized (`MemberError::public_message()`), privacy headers (`no-store`, `noindex`) on all admin/member endpoints, and legal entity / personal contact exclusions enforced in content tests.

### 37. CI/CD Pipeline Poisoning & GitHub Actions Expression Injection
- **Mapping**: OWASP A08:2021 · CWE-94
- **How it works**: Pull requests interpolate `${{ github.event.pull_request.title }}` inside unescaped `run:` bash scripts (`pull_request_target`) or abuse overly broad `GITHUB_TOKEN` write permissions.
- **Impact**: Repository write token theft, releasing tampered production artifacts.
- **How to detect & test**: `actionlint`, `yamllint --strict .github`, CodeQL `actions` matrix in [security.yml](../.github/workflows/security.yml), `auditRepository` checking top-level `permissions:`.
- **Defense & GANT Club status**: Every workflow declares minimal `permissions: { contents: read }` (only CodeQL adds `security-events: write` at job scope), `pull_request_target` is never used, and user-controlled metadata is never interpolated into shell commands.

### 38. AI / Prompt Injection & MCP Tool Abuse (`/api/mcp`, `llms.txt`)
- **Mapping**: OWASP LLM Top 10 (LLM01 / LLM06 / LLM08)
- **How it works**: Adversarial event descriptions hijack downstream AI agents reading `llms.txt` / `/api/mcp`, or attackers invoke privileged write tools (`create_article`, `update_event`, `delete_event`) without authorization or inject draft/XSS content via AI tooling.
- **Impact**: Defacement of club schedule/articles, draft leakage, poisoned AI summaries.
- **How to detect & test**: Automated E2E verification in [test_articles_mcp.py](../tests/e2e/test_articles_mcp.py) proving unauthenticated `create_article` returns `isError: true`, plus MCP unit tests in Rust.
- **Defense & GANT Club status**: Strictly separates public read tools from mutating tools (`create_*`, `update_*`, `delete_*`) and article drafts (`status: "draft"`) requiring valid `Authorization: Bearer <MCP_ADMIN_TOKEN>`; every MCP write runs the full `sanitize_event_record` / `sanitize_article_record` validation pipeline before PostgreSQL commit.

---

## Master Defense & Scanner Coverage Matrix

| Attack Category | Primary Runtime Control | Static Linter / Scanner Guarantee | Automated Test Coverage |
| --- | --- | --- | --- |
| 1–8 (Injections: SQLi, XSS, SSTI, Cmd, XXE, CRLF, JSON-LD) | `sqlx` `$1` bindings, CSP + Trusted Types, `externalize-bootstrap.mjs`, `serializeJsonLd`, `dara-sanitize` | ESLint XSS rules, `check-security.mjs`, Ruff `S`, Bandit, CodeQL, Clippy | `tests/security.test.ts`, `tests/articles.test.ts`, `tests/seo.test.ts`, `test_member_admin.py`, `test_public_site.py` |
| 9–14 (Auth, Session, JWT, OAuth, Timing) | `scrypt`, `ConstantTimeEq`, `HttpOnly/Secure/SameSite`, `state`/`nonce`/PKCE/JWKS, `KeyedRateLimiter` | `cargo clippy`, Bandit, CodeQL | `auth.rs` tests, `oauth/tests.rs`, `backend_tests.rs`, `test_member_form.py`, `test_admin_editor.py` |
| 15–18 (IDOR, RBAC, Race, Business Logic) | `is_admin()`, DB `CHECK`, `If-Match` `409`, `take_oauth_flow`, `i128` + Rattle formal proofs | Rattle + AnTT, Clippy `-D warnings` | `test_admin_editor.py`, `test_member_admin.py`, `availability.rs` proofs & unit tests |
| 19–26 (CSRF, Clickjacking, CORS, Tabnabbing, Redirect, Prototype, SRI, MIME) | `Origin` + `X-Requested-With`, `frame-ancestors`, COOP/CORP, `rel="noopener noreferrer"`, `nosniff`, self-hosted JS | `eslint-plugin-svelte`, `no-proto`, `check-security.mjs --headers --build` | `tests/security.test.ts`, `test_event_meta_links.py`, `test_public_site.py` |
| 27–34 (SSRF, Traversal, Uploads, Smuggling, Cache, DoS, MitM, DNS/Email) | Pinned HTTPS endpoints, `.webp` allowlist (`..` blocked), 12M/8M/16K limits, `no-store`, HSTS 2y preload, `rustls` | `cargo-deny` bans `openssl`, `check-security.mjs --headers`, `auditBuildDir` | `store.rs` unit tests, `test_admin_editor.py`, `npm run security:headers` |
| 35–38 (Supply Chain, Secrets, CI/CD, MCP/AI) | `Cargo.lock`/`package-lock.json`, `.env` `0600`, workflow `permissions: read`, MCP Bearer + sanitization | `gitleaks`, `cargo-audit`, `cargo-deny`, `npm audit`, `actionlint`, `yamllint`, `shellcheck`, CodeQL | `tests/security.test.ts`, `test_articles_mcp.py`, `Security` workflow |
