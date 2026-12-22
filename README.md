**English** | [Eesti](README.et.md) | [Русский](README.ru.md)

# GANT Club

Website for the GantClub.ee discussion club in Tallinn. SvelteKit prerenders HTML for the homepage, event schedule, archive, news and articles, event detail pages, about page, and contacts at build time. The backend (admin panel, member accounts, and MCP API) is written in Rust (`backend/`) using shared libraries from [`dara`](https://github.com/stden/dara).

## Architecture

All live server-side execution runs in a single **Rust** binary (`gantclub-backend`, managed by `systemd`, listening on `127.0.0.1:3842`, `#![forbid(unsafe_code)]`). SvelteKit runs strictly at build time to emit static files served by Caddy — there is no Node.js runtime in production. See the [full architecture guide](docs/architecture.md).

```mermaid
flowchart TB
    Browser["Browser (Visitors, Members, Admins)"]
    MCPClient["AI Agents and MCP Clients"]

    Caddy["Caddy Edge (TLS, HTTP/2-3, zstd/gzip)"]
    Static["Static HTML in build/ (file_server, no Node.js runtime)"]

    subgraph RustServer["Rust Server: gantclub-backend (Axum + Tokio + dara, 127.0.0.1:3842)"]
        Admin["Admin UI and API (/admin/, /api/admin/*)"]
        Members["Members, OAuth and Billing (/api/member/*)"]
        MCP["MCP API (/api/mcp, /.well-known/mcp.json)"]
        Core["Shared Rust Core (dara-* crates, sqlx, rustls)"]
    end

    PG["PostgreSQL (events, articles, members, sessions, OTP)"]
    OAuth["OAuth / OIDC (Google Gmail PKCE S256, Facebook, Telegram)"]
    SMTP["SMTP Server (lettre TLS/STARTTLS)"]
    Fienta["Fienta (API and Checkout)"]

    subgraph BuildTime["Build-Time Only (CI or Admin Rebuild)"]
        SvelteKit["SvelteKit SSG (@sveltejs/adapter-static)"]
    end

    Browser --> Caddy
    MCPClient --> Caddy

    Caddy -->|"/*, /events/, /news/, /account/, feeds"| Static
    Caddy -->|"/admin/*, /api/admin/*"| Admin
    Caddy -->|"/api/member/*"| Members
    Caddy -->|"/api/mcp, /.well-known/mcp.json"| MCP

    Admin --> Core
    Members --> Core
    MCP --> Core

    Core --> PG
    Members --> OAuth
    Members --> SMTP
    Members --> Fienta

    SvelteKit -.->|"read catalog at build time"| PG
    SvelteKit -.->|"emit prerendered HTML/assets"| Static
```

## Development

Requires Node.js 22.18+ (22.x line) or 24+, plus Rust (stable toolchain) for the backend.

```bash
npm ci
npm run dev
npm run lint
npm run check
npm run test:svelte
npm run test:coverage
npm run bench
npm run bench:quick
```

GitHub Actions runs ESLint for JavaScript, TypeScript, and Svelte, Ruff for Python tests, and actionlint and yamllint for workflow files. For local checks, run `npm run lint`, `ruff check tests/e2e`, `actionlint`, and `yamllint --strict .github`.

Three workflows run on pushes to `main` and pull requests targeting `main`: **Lint**, **CI**, and **Benchmarks**. In **CI**, the **Rust tests** job checks formatting and Clippy, runs tests with PostgreSQL, smoke-tests benchmarks (`cargo test --benches`), and tests the editor against the built server; the **Svelte tests** job checks types, runs `npm run test:svelte`, code coverage, quick frontend benchmarks (`npm run bench:quick`), builds the site, and runs Chromium scenarios. The separate **Benchmarks** workflow runs Rust Criterion (`core`, `catalog_and_member`) and frontend/SSR benchmarks (`benchmarks/bench-frontend.ts`) with a report in the job summary.

### Rust Backend

```bash
cargo test --manifest-path backend/Cargo.toml
npm run bench:rust
npm run bench:rust:quick
cargo run --manifest-path backend/Cargo.toml
```

Criterion (`core` and `catalog_and_member`) measures announcement and settings parsing, event and article catalog validation and formatting, member and auth utilities, and session creation and verification. To invoke Criterion directly without npm scripts, run `cargo bench --locked --manifest-path backend/Cargo.toml --bench core --bench catalog_and_member -- --quick`. To run a single group, pass e.g. `--bench core -- models`. Reports are saved under `criterion` inside Cargo's target directory.

For a Rust coverage report, install `cargo-llvm-cov` and the `llvm-tools-preview` component, then run `cd backend && cargo llvm-cov --summary-only`. For PostgreSQL tests, set `TEST_DATABASE_URL` to your test database URL.

`npm run build` outputs the static site to `build/`. On the production server, Caddy serves this directory directly. To test a build on a production host, use a separate copy of the project as described in the [deployment guide](docs/deployment.md).

### Verifying Club Rules with Rattle

`npm run test:rattle` checks two functions in [availability.rs](backend/src/member/availability.rs) across the full `i64` range. Verification covers arithmetic and three rules:

- If sold or reserved counters are negative, the ticket is unavailable. When a cap is set, the sum of sold and reserved tickets must be strictly less than the cap.
- A membership card is active strictly before its expiration timestamp.
- Renewal opens exactly seven days (604,800 seconds) before expiration and remains available after expiration.

[Bazel](backend/BUILD.bazel) reads the function bodies directly from Rust and expands `// rattle:` comments into contracts in a temporary `.rt` file. [AnTT](backend/proofs/Lib.antt) requires all three contracts. A proof failure halts the build. Verification does not cover HTTP, PostgreSQL, calendar date conversions, or the rest of the backend. Rattle is not required to build the site or server.

Local runs require Linux x86-64 with AVX2, Bazelisk installed as `bazel`, and a [built Rattle binary](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#building-from-source). If `rattle` in `PATH` points to `build/rattle` inside the source tree, the script finds it automatically. Otherwise, point to the directory containing `MODULE.bazel` and `build/rattle`:

```bash
RATTLE_DIR=/path/to/rattle/rattle npm run test:rattle
```

[Rattle is research software](https://github.com/anthropics/rattle#security-considerations). Use only trusted code and an isolated cache. In GitHub Actions, the **Rattle membership proofs** job is enabled by setting the `RATTLE_RUNNER` repository variable to the label of a dedicated isolated runner. It runs on pushes to `main` and manual **CI** runs on `main`. It is skipped for pull requests or when the variable is unset.

## Updating Events and News

- Add or edit records in PostgreSQL (`DATABASE_URL`, seeded from `db/seed.json` via `npm run db:seed`) using the `/admin/` editor or the `/api/mcp` MCP API. Use stable `id` and `slug` values, source copy in `ru`, and local timestamps with the matching Tallinn UTC offset, e.g. `2026-12-10T18:30:00+02:00`.
- Only list verified venues, speakers, languages, prices, and ticket availability. Leave unknown fields empty. Purchases happen on Fienta, where visitors can confirm current price and availability.
- Pages, cards, RSS, `llms.txt`, `llms-full.txt`, sitemap, and JSON-LD are generated from a single data source. Rebuild the static HTML after content changes.
- In the browser, ticket links hide once an event starts, and finished events move to the archive automatically. HTML served to non-JavaScript visitors and crawlers reflects the state at the last build time.

## MCP API

The `/api/mcp` endpoint implements Streamable HTTP (JSON-RPC 2.0):

- Public read tools: `get_club_info`, `list_events`, `get_event`, `list_venues`, `search_site`, `get_event_calendar`, `parse_announcement`, `list_articles`, `get_article`.
- Resources: `gantclub://site/info`, `gantclub://events/schedule`, `gantclub://venues`, `gantclub://articles`.
- Write tools (require `Authorization: Bearer <MCP_ADMIN_TOKEN>` from `.env.admin`): `create_article`, `update_article`, `delete_article`, `create_event`, `update_event`, `delete_event`. Article drafts (`status: "draft"`) also require a valid Bearer token.

[Initial audit](docs/audit-before.md) · [Final audit](docs/audit-after.md)

## Club Members

The [application form and member dashboard](https://gantclub.ee/account/) run through the `gantclub-admin` service API. Applications appear in the «Анкеты» section of the editor. [Sign-in, email, and Fienta setup](docs/membership.md) documents the transition from personal application codes to verified accounts and membership card payments (20 € for 6 months, priority seating). Renewal is manual. [Step-by-step Google (Gmail) login setup guide](docs/google-login.md).
