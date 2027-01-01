**English** | [Eesti](et/security.md) | [Русский](ru/security.md)

# GANT Club Security Handbook & Operational Instructions

This handbook documents the complete security architecture, HTTP hardening baseline, automated linters/scanners, and step-by-step operational playbooks for `gantclub.ee`. For a complete taxonomy of all known web attack classes and how each test and control mitigates them, see the [Web Attacks Encyclopedia](web-attacks.md).

---

## 1. Defense-in-Depth Security Architecture

GANT Club separates static public delivery from privileged API execution so an attacker targeting public pages never reaches a Node.js runtime or mutable server template:

| Layer | Technology / Control | Verified Implementation in Repo |
| --- | --- | --- |
| Public web frontend | Prerendered static HTML/CSS/JS served directly by Caddy (`file_server`) — zero Node.js runtime in production | [atomic-build.mjs](../scripts/atomic-build.mjs), [externalize-bootstrap.mjs](../scripts/externalize-bootstrap.mjs) |
| Externalized bootstrap & Trusted Types | Extracts SvelteKit inline boot `<script>` into hashed `/_app/immutable/entry/boot.<hash>.js`, registers `trusted-types default`, fails build if any executable inline `<script>` remains | [externalize-bootstrap.mjs](../scripts/externalize-bootstrap.mjs) |
| Application backend | Single **Rust** binary (`gantclub-backend`) bound only to loopback `127.0.0.1` (port configured via env), `#![forbid(unsafe_code)]`, `[lints.rust] unsafe_code = "forbid"`, Clippy `-D warnings` | [lib.rs](../backend/src/lib.rs), [Cargo.toml](../backend/Cargo.toml) |
| Request safety & DoS caps | Global HTTP payload cap `DefaultBodyLimit::max(12 * 1024 * 1024)` (12 MiB), `catch_panic_layer()`, member JSON limit `16 KiB` (`parse_body`), upload cap `8 MiB` (`MAX_UPLOAD_BYTES`) | [lib.rs](../backend/src/lib.rs), [member/http.rs](../backend/src/member/http.rs), [store.rs](../backend/src/store.rs) |
| Database access | PostgreSQL via `sqlx` (`tls-rustls`), parameterized queries (`$1`, `$2`, ...), constrained roles `CHECK (role IN ('member', 'admin'))` | [db.rs](../backend/src/db.rs), [store.rs](../backend/src/store.rs) |
| Passwords & constant-time compare | Node-compatible `scrypt` (`N=16384, r=8, p=1`), `subtle::ConstantTimeEq` for hashes and HMAC signatures, SHA-256 constant-time username check (`constant_time_eq_str`) | [auth.rs](../backend/src/auth.rs) |
| Admin sessions & cookies | HMAC-SHA256 signed `gant_admin_session` (`7`-day TTL), cookie flags `HttpOnly; Path=/; SameSite=Strict; Secure` (over HTTPS), `Cache-Control: no-store` | [admin_http.rs](../backend/src/admin_http.rs), [auth.rs](../backend/src/auth.rs) |
| Member sessions & privacy headers | Random opaque session/flow tokens (`HttpOnly; SameSite=Lax; Path=/; Secure`), `Cache-Control: private, no-store`, `X-Robots-Tag: noindex, nofollow`, `Referrer-Policy: no-referrer` | [member/http.rs](../backend/src/member/http.rs) |
| CSRF defenses | Admin mutations verify `X-Requested-With: gant-admin` plus `Origin` against `allowed_origins`; member POSTs verify exact `Origin == svc.origin` and `Content-Type: application/json` | [admin_http.rs](../backend/src/admin_http.rs), [member/http.rs](../backend/src/member/http.rs) |
| Brute-force & abuse rate limiting | `dara-rate-limit::KeyedRateLimiter`: admin failed logins limited to `10` per `15` min per client IP; member POSTs limited to `30` per `10` min per IP | [auth.rs](../backend/src/auth.rs), [member/http.rs](../backend/src/member/http.rs) |
| OAuth 2.0 / OIDC | Cryptographic `state` bound to HTTP-only flow cookie, `nonce` check in ID token claims, PKCE `code_verifier`, JWKS RSA signature & issuer validation (Google, Telegram, Facebook) | [oauth.rs](../backend/src/member/oauth.rs), [member/http.rs](../backend/src/member/http.rs) |
| Role-Based Access Control (RBAC) | Explicit `require_auth_and_csrf` on `/api/admin/*`; `svc.is_admin(&member)` on `/api/member/admin/*` and role mutations with self-demotion guard | [admin_http.rs](../backend/src/admin_http.rs), [member/http.rs](../backend/src/member/http.rs) |
| MCP API authentication | Streamable HTTP JSON-RPC 2.0 at `/api/mcp`: public reads vs Bearer-token writes (`MCP_ADMIN_TOKEN`); draft articles blocked without valid Bearer token | [mcp.rs](../backend/src/mcp.rs) |
| Input, URI & image sanitization | `dara_sanitize::validate_safe_href` on links/media; strict MIME allowlist (JPEG/PNG/WebP/AVIF), WebP re-encoding via ImageMagick, `.webp`-only `preview_image` rejecting `..` | [models.rs](../backend/src/models.rs), [store.rs](../backend/src/store.rs), [admin_http.rs](../backend/src/admin_http.rs) |
| Output encoding (XSS / Injection) | JSON-LD escapes `<` -> `\u003c` (`serializeJsonLd`), XML/RSS/Sitemap escapes entities (`escapeXml`), ICS escapes newlines/commas (`escapeIcsText`/`push_escaped_ics`), external links carry `rel="noopener noreferrer"` | [site.ts](../src/lib/site.ts), [ai-feeds.ts](../src/lib/ai-feeds.ts), [calendar.ts](../src/lib/calendar.ts) |
| Formal membership logic verification | **Rattle** + **AnTT** verify `ticket_in_stock` and `subscription_flags` across the full `i64` domain using `i128` widening against overflow/underflow | [availability.rs](../backend/src/member/availability.rs), [Lib.antt](../backend/proofs/Lib.antt) |

---

## 2. Production HTTP Security Headers Baseline

Live production (`https://gantclub.ee`) enforces strict browser isolation and transport headers verified by `npm run security:headers` ([check-security.mjs](../scripts/check-security.mjs)):

| Header | Production Value | Threat Mitigated |
| --- | --- | --- |
| `Strict-Transport-Security` | `max-age=63072000; includeSubDomains; preload` | SSL stripping, HTTP downgrade, MITM on first connection |
| `Content-Security-Policy` | `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self' data:; img-src 'self' data: https://tile.openstreetmap.org; connect-src 'self'; base-uri 'self'; form-action 'self'; frame-ancestors 'self'; object-src 'none'; require-trusted-types-for 'script'; trusted-types default svelte-trusted-html; upgrade-insecure-requests` | Stored/Reflected/DOM XSS, inline `<script>` injection, clickjacking, form hijacking, `<base>` hijacking, Flash/plugin execution |
| `Content-Security-Policy` (`/admin/`) | Strict admin policy with `frame-ancestors 'none'` + `X-Robots-Tag: noindex, nofollow` | Framing/Clickjacking of admin editor, search engine indexing |
| `X-Content-Type-Options` | `nosniff` | MIME type sniffing & script execution from uploaded media/text |
| `X-Frame-Options` | `SAMEORIGIN` (`DENY` / `frame-ancestors 'none'` on admin) | Legacy clickjacking defense |
| `Referrer-Policy` | `strict-origin-when-cross-origin` (`no-referrer` on `/api/member/*`) | Leaking sensitive URL paths, OAuth states, or tokens in `Referer` |
| `Permissions-Policy` | `accelerometer=(), camera=(), display-capture=(), fullscreen=(self), geolocation=(), gyroscope=(), magnetometer=(), microphone=(), payment=(), serial=(), usb=()` | Unauthorized access to camera/mic/GPS/sensors by embedded frames or compromised dependencies |
| `Cross-Origin-Opener-Policy` | `same-origin` | Cross-origin window proxy (`window.opener`) & Spectre side-channels |
| `Cross-Origin-Resource-Policy` | `same-site` | Unauthorized cross-origin asset embedding (`<script>`, `<img>` leaks) |
| `Cross-Origin-Embedder-Policy` | `unsafe-none` | Documented compatibility for OpenStreetMap map tiles (`https://tile.openstreetmap.org`) |
| `Origin-Agent-Cluster` | `?1` | Dedicated browser process/origin agent isolation |
| `X-Permitted-Cross-Domain-Policies` | `none` | Adobe Flash/PDF cross-domain policy abuse |
| `X-XSS-Protection` | `0` | Prevents legacy browser XSS auditor XS-Leaks per OWASP best practice |
| `Cache-Control` | `no-cache, no-store, must-revalidate` (API/admin `private, no-store` / `no-store`) | Caching authenticated responses or PII in shared/CDN caches |

---

## 3. Complete Security Linters & Scanners Matrix

All checks can run locally as one unified command or individually in CI ([security.yml](../.github/workflows/security.yml), [lint.yml](../.github/workflows/lint.yml), [ci.yml](../.github/workflows/ci.yml)).

### Master Runner Commands

```bash
# Run all installed local security checks (warns & skips missing optional binaries):
npm run security

# Strict mode (fails if ANY scanner binary is missing) + live HTTPS header verification:
npm run security -- --strict --headers https://gantclub.ee

# Audit repository static controls only (no network):
npm run security:static

# Audit repository + static build directory (build/):
npm run security:build

# Audit live production HTTPS headers only:
npm run security:headers

# Dependency vulnerability & license/ban audit only (npm + cargo-audit + cargo-deny):
npm run security:audit
```

### Tool-by-Tool Reference

| Tool | Config / Code | Scope | Local Command | CI Workflow & Job |
| --- | --- | --- | --- | --- |
| Custom Static, Build & Header Auditor | [scripts/check-security.mjs](../scripts/check-security.mjs), [tests/security.test.ts](../tests/security.test.ts) | Verifies `#![forbid(unsafe_code)]`, `.gitignore` exclusions, workflow `permissions:`, zero dangerous DOM sinks (`eval`, `innerHTML`, unannotated `{@html`), clean `build/` (zero inline `<script>` / `on*=` / `.env` / `.map`), and HTTPS security headers | `npm run security:build` / `npm run security:headers` | `Security` (`node-security`) & `CI` (`svelte`) |
| ESLint Security Rules | [eslint.config.js](../eslint.config.js) | Forbids `eval()`, implied eval, `new Function()`, `javascript:` URLs, `document.write()`, `.insertAdjacentHTML()`, `.innerHTML`/`.outerHTML` assignment, unescaped `svelte/no-at-html-tags`, unsafe `svelte/no-target-blank`, `__proto__` | `npm run lint` | `Lint` (`frontend`) & `Security` (`node-security`) |
| `npm audit` + `npm ci --ignore-scripts` | [package-lock.json](../package-lock.json) | Scans all JS/TS packages for known CVEs; blocks untrusted lifecycle install scripts in security CI | `npm audit --audit-level=moderate` | `Security` (`node-security`) |
| Rust `cargo-audit` | [backend/Cargo.lock](../backend/Cargo.lock) | Scans all 390+ Rust crates against the live RustSec Advisory Database | `cargo audit --file backend/Cargo.lock` | `Security` (`rust-security`) |
| Rust `cargo-deny` | [backend/deny.toml](../backend/deny.toml) | Enforces RustSec advisories, allowed SPDX licenses, bans `openssl`/`openssl-sys` (requiring pure-Rust `rustls`) & crates.io `*` wildcards, restricts crate sources strictly to crates.io & `github.com/stden/dara.git` | `cargo deny --manifest-path backend/Cargo.toml check` | `Security` (`rust-security`) |
| Rust Compiler + Clippy | [backend/Cargo.toml](../backend/Cargo.toml) | Compiles with `#![forbid(unsafe_code)]`, `-D warnings`, denies `dbg!()`, `todo!()`, `unimplemented!()` | `cargo clippy --locked --manifest-path backend/Cargo.toml --all-targets -- -D warnings` | `CI` (`rust`) |
| Gitleaks | [.gitleaks.toml](../.gitleaks.toml) | Scans full Git history (`gitleaks git`) and workspace (`gitleaks dir`) using default rules + custom GANT Club rules (`SESSION_SECRET`, `MCP_ADMIN_TOKEN`, `FIENTA_API_KEY`, remote PostgreSQL DSNs) | `gitleaks git --config .gitleaks.toml --redact --no-banner && gitleaks dir --config .gitleaks.toml --redact --no-banner .` | `Security` (`secrets`) |
| Ruff (`S`, `B`, `I`) | [ruff.toml](../ruff.toml) | Flake8-bandit (`S*`), bugbear (`B*`), and import hygiene on Python Playwright E2E tests | `ruff check tests/e2e` | `Lint` (`python`) & `Security` (`python-shell-security`) |
| Bandit | [.bandit.yaml](../.bandit.yaml) | Deep Python AST security analysis (`B1xx`–`B7xx`: subprocess, URL schemes, XML parsing, hardcoded secrets) | `bandit -c .bandit.yaml -q -r tests/e2e` | `Lint` (`python`) & `Security` (`python-shell-security`) |
| ShellCheck | `scripts/*.sh` | Static analysis of Bash scripts for unquoted expansion, command injection, and unsafe traps | `shellcheck scripts/*.sh` | `Lint` (`workflows`) & `Security` (`python-shell-security`) |
| `actionlint` + `yamllint` | [.yamllint.yml](../.yamllint.yml) | Validates GitHub Actions expressions, runner syntax, permissions, and YAML strictness | `actionlint && yamllint --strict .github` | `Lint` (`workflows`) |
| GitHub CodeQL | [.github/workflows/security.yml](../.github/workflows/security.yml) | Semantic taint tracking and data-flow SAST across `actions`, `javascript-typescript`, and `python` (weekly + every push/PR to `main`) | Runs automatically on GitHub Actions | `Security` (`codeql`) |

### Local Tool Installation (Linux x86_64)

```bash
# Rust security tools
cargo install cargo-audit cargo-deny --locked

# Gitleaks v8.30.1
GITLEAKS_VERSION=8.30.1
curl -fsSL "https://github.com/gitleaks/gitleaks/releases/download/v${GITLEAKS_VERSION}/gitleaks_${GITLEAKS_VERSION}_linux_x64.tar.gz" \
  | sudo tar -xz -C /usr/local/bin gitleaks

# Python SAST & YAML/Workflow linters
python3 -m pip install ruff==0.17.8 bandit==1.9.4 yamllint==1.38.0
sudo apt-get update && sudo apt-get install -y --no-install-recommends shellcheck
go install github.com/rhysd/actionlint/cmd/actionlint@v1.7.12
```

### Handling Exceptions & Suppressions Safely

- **Never disable a security rule globally** just to make CI green.
- Prefer fixing the root code issue (parameterized SQL, scheme allowlist check, `textContent`, explicit URL encoding).
- Whenever a synthetic security test payload or controlled wrapper is strictly required:
  - **ESLint**: add `// eslint-disable-next-line <rule> -- <exact technical justification>` directly above the line (never file-level disables).
  - **Ruff / Bandit**: validate inputs first (e.g., verify `scheme in ("http", "https")` or reject `<!DOCTYPE`/`<!ENTITY`), then pair exact single-line annotations (`# noqa: S310  # nosec B310`).
  - **Gitleaks**: only allowlist verified *public* non-secrets (such as the public IndexNow verification filename key `8f3c2e7b4a915d60e12c8b4f903a7d1e`) or synthetic unit-test salts scoped strictly to their file path and rule in [.gitleaks.toml](../.gitleaks.toml). Never allowlist a production credential or personal record.
  - **cargo-deny**: only ignore `unmaintained` upstream notices after checking RustSec for exploitability, and document why and when to remove it in [backend/deny.toml](../backend/deny.toml).

---

### Official CVE Catalogs & Vulnerability Remediation Workflow

Always cross-check advisories across authoritative CVE and ecosystem databases, then triage by **CISA KEV + EPSS + CVSS + Reachability**:

- **CVE.org (MITRE):** https://www.cve.org/
- **NIST NVD (CVSS / CPE / patches):** https://nvd.nist.gov/
- **CISA KEV (Actively Exploited):** https://www.cisa.gov/known-exploited-vulnerabilities-catalog
- **FIRST EPSS (30-day Exploit Probability):** https://www.first.org/epss/
- **MITRE CWE:** https://cwe.mitre.org/
- **ENISA EUVD (EU Vulnerability Database):** https://euvd.enisa.europa.eu/
- **OSV.dev:** https://osv.dev/
- **GitHub Advisory Database (GHSA):** https://github.com/advisories
- **RustSec Advisory Database:** https://rustsec.org/advisories/

For the complete 7-layer verification checklist and step-by-step remediation playbooks (dependencies, CWE code fixes, secret rotation, zero-downtime OS/TLS patching, and CI regression gates), see the [Full Vulnerability Auditing & CVE Remediation Guide (RU)](ru/vulnerability-management-and-cve-guide.md).

---

## 4. Step-by-Step Operational Security Playbooks

### Playbook A: Pre-Commit & PR Developer Checklist

Run through all 10 checks before committing any change:

1. **Authentication & Authorization**: Every mutating `/api/admin/*` handler starts with `require_auth_and_csrf(&s, &headers, true)`; every admin member endpoint checks `svc.is_admin(&member)`; every MCP write tool verifies `is_mcp_admin`.
2. **SQL Queries**: Only `sqlx::query("... $1 ...")` bindings; never `format!` user strings into SQL.
3. **XSS & Output Encoding**: No new `{@html}`, `innerHTML`, `eval`, or unescaped JSON-LD/XML/ICS concatenation. Any external `target="_blank"` link has `rel="noopener noreferrer"`.
4. **URL & Redirect Validation**: Every user-supplied URL passes `dara_sanitize::validate_safe_href` or an explicit `https://` allowlist; redirects stay strictly same-origin (`/account/...`).
5. **Uploads & Paths**: Never pass raw filenames or user-supplied paths to filesystem APIs; validate byte limits (`8 MiB`), magic/MIME types, and canonical character sets.
6. **OAuth / Token Integrity**: Keep `state`, `nonce`, PKCE `code_verifier`, and JWKS `iss`/`aud`/`exp` checks intact. Never place OAuth tokens or secrets in logs or URL fragments that leak.
7. **Secrets Check**: Run `git diff --cached` and `gitleaks git --config .gitleaks.toml --redact --no-banner` — zero secrets, zero `.env*`, zero `AGENTS.md`, zero personal phone numbers, zero legal entities.
8. **Dependencies**: Verify `npm run security:audit` cleanly passes after any `Cargo.toml` or `package.json` update.
9. **Static Security Suite**: Run `npm run security -- --strict`.
10. **Coverage & Type Gate**: Keep `npm run test:coverage` at `100.00%` lines/branches/functions and `cargo llvm-cov` passing CI thresholds (`98%` lines, `96%` regions, `99%` functions).

### Playbook B: Pre-Release & Isolated Build Verification

1. Copy sources to a clean staging directory (`mktemp -d`), excluding `.git`, `.env*`, `.members/`, `node_modules`, and `backend/target` (see [Deployment Guide](deployment.md)).
2. Install dependencies cleanly (`npm ci`) and run `INDEXNOW_DISABLE=1 npm run build`.
3. Immediately scan the freshly built directory:
   ```bash
   node scripts/check-security.mjs --root . --build build
   ```
4. Verify zero leaked `.env*`, `*.map`, `.git`, or inline executable `<script>` tags exist in `build/`:
   ```bash
   find build -maxdepth 4 \( -name ".env*" -o -name "*.map" -o -name "AGENTS.md" -o -name ".git" \)
   ```
5. Run Playwright security assertions (`tests/e2e/test_public_site.py`, `tests/e2e/test_member_admin.py`, `tests/e2e/test_articles_mcp.py`) before swapping `/srv/gantclub/build`.

### Playbook C: Live Production Security Audit

Run these read-only / non-destructive checks after every infrastructure, Caddy, or backend release:

1. **Automated header baseline check**:
   ```bash
   npm run security:headers
   ```
2. **Verify HTTP -> HTTPS & `www` canonical redirects + TLS certificate**:
   ```bash
   curl -sSI http://gantclub.ee | head -n 5
   curl -sSI https://www.gantclub.ee | head -n 5
   echo | openssl s_client -servername gantclub.ee -connect gantclub.ee:443 2>/dev/null \
     | openssl x509 -noout -dates -subject -issuer
   ```
3. **Verify sensitive files and hidden endpoints return 404 or 401/403 (never 200)**:
   ```bash
   for p in /.env /.env.admin /.env.members /.git/HEAD /AGENTS.md; do
     code=$(curl -sS -o /dev/null -w "%{http_code}" "https://gantclub.ee${p}")
     echo "${p} -> HTTP ${code}"
   done
   ```
4. **Verify Auth, CSRF, MCP, and RBAC gates**:
   ```bash
   # Admin API must reject unauthenticated access (401)
   curl -sS -o /dev/null -w "GET /api/admin/events -> %{http_code}\n" https://gantclub.ee/api/admin/events
   # Member admin directory must reject unauthenticated/non-admin access (401/403)
   curl -sS -o /dev/null -w "GET /api/member/admin/members -> %{http_code}\n" https://gantclub.ee/api/member/admin/members
   # Member POST without Origin / JSON content-type must reject with 403
   curl -sS -X POST -o /dev/null -w "POST /api/member/apply (no Origin) -> %{http_code}\n" \
     -H "Content-Type: text/plain" -d '{}' https://gantclub.ee/api/member/apply
   # MCP write tool without Bearer token must return JSON-RPC isError: true
   curl -sS -X POST -H "Content-Type: application/json" \
     -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"delete_article","arguments":{"slug":"nonexistent"}}}' \
     https://gantclub.ee/api/mcp
   ```

### Playbook D: Server, PostgreSQL & Secret Rotation Hardening

1. **Filesystem permissions on production host**:
   ```bash
   sudo chown gantclub:gantclub /srv/gantclub/.env.admin /srv/gantclub/.env.members
   sudo chmod 600 /srv/gantclub/.env.admin /srv/gantclub/.env.members
   sudo chmod 700 /srv/gantclub/.members
   ```
2. **Loopback isolation**: `gantclub-backend` must bind only loopback (`127.0.0.1`, port configured via env) behind Caddy TLS termination. PostgreSQL must listen only on loopback or an internal Docker network (`DATABASE_URL`, no public TCP exposure in firewall) using a dedicated non-superuser role (`gantclub`) owning only its own database.
3. **Secret rotation schedule & procedure**:
   - **`SESSION_SECRET`**: generate `openssl rand -hex 32`, update `.env.admin`, restart `gantclub-admin.service` (all existing admin cookies invalidate immediately).
   - **`ADMIN_PASSWORD_HASH`**: run `node scripts/set-admin-password.mjs <user> <new-strong-password>`, verify `.env.admin` stays `0600`, restart `gantclub-admin.service`.
   - **`MCP_ADMIN_TOKEN`**: generate `openssl rand -base64 36`, update `.env.admin` and authorized MCP clients, restart service, test old token is rejected.
   - **OAuth client secrets (`GOOGLE_CLIENT_SECRET`, `FACEBOOK_CLIENT_SECRET`, `TELEGRAM_CLIENT_SECRET`)**: generate new secret in provider console, update `.env.members`, restart service, verify `/account/` login, then revoke old secret in provider console.
   - **`FIENTA_API_KEY` & `SMTP_PASSWORD`**: rotate in provider dashboard, update `.env.members`, restart service, verify Fienta sync and email OTP delivery.

### Playbook E: Security Incident Response Runbook

Follow these six phases strictly during a suspected breach or secret leak:

1. **Detect & Triage (first 15 min)**: Confirm scope from Caddy logs, systemd journal (`journalctl -u gantclub-admin -n 200`), PostgreSQL audit state, or GitHub alerts.
2. **Contain (15–30 min)**:
   - If admin/MCP is compromised: temporarily block `/api/admin/*` or `/api/mcp` mutations at Caddy or stop `gantclub-admin.service` (`sudo systemctl stop gantclub-admin`) while public static pages keep serving cleanly via Caddy!
   - If an IP is abusing endpoints: rate-limit / block at firewall / Cloudflare WAF.
3. **Rotate Credentials Immediately**: Rotate EVERY potentially exposed secret (`SESSION_SECRET`, `ADMIN_PASSWORD_HASH`, `MCP_ADMIN_TOKEN`, `DATABASE_URL` DB password, `FIENTA_API_KEY`, OAuth secrets, SMTP password). If an OAuth/member session was compromised, clear `member_sessions` / `oauth_flows` rows in PostgreSQL.
4. **Preserve Forensics & Check Persistence**: Snapshot `/var/log/caddy/`, `journalctl` output, recent `event_backups`/`article_backups`, git history, and authorized SSH keys before modifying logs.
5. **Remediate & Add Regression Tests**: Fix the root cause in Rust/Svelte/Caddy, add a regression test (unit + E2E + rule in `scripts/check-security.mjs` / `eslint.config.js`), verify 100% coverage & CI green.
6. **Post-Mortem & Disclosure**: Rebuild static site atomically (`node scripts/atomic-build.mjs`), re-run Playbook C against `https://gantclub.ee`, and notify affected users/organizers if any member PII was impacted under GDPR timelines (72 hours to Data Protection Inspectorate if required).
