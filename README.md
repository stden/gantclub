**English** | [Eesti](README.et.md) | [Русский](README.ru.md)

# GANT Club

Website for the GantClub.ee discussion club in Tallinn. SvelteKit prerenders HTML for the homepage, event schedule, archive, news and articles, event detail pages, about page, and contacts at build time. The backend (admin panel, member accounts, and MCP API) is written in Rust (`backend/`) using shared libraries from [`dara`](https://github.com/stden/dara).

## Architecture

All live server-side execution runs in a single **Rust** binary (`gantclub-backend`, managed by `systemd`, listening on loopback `127.0.0.1` via env port config, `#![forbid(unsafe_code)]`). SvelteKit runs strictly at build time to emit static files served by Caddy — there is no Node.js runtime in production.

![GANT Club 100% Rust Server Architecture](docs/architecture.svg)

[Interactive diagram (EN / ET / RU)](docs/architecture.html) · [Full architecture guide](docs/architecture.md) · [Algorithms, principles & technologies (RU)](docs/ru/algorithms-and-tech.md)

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

## Security

Run all configured security linters, dependency scanners, secret checks, and static HTML audits locally:

```bash
npm run security              # Run available local checks (skips missing optional binaries)
npm run security:static       # Audit source code, workflow permissions, .gitignore, Rust lints
npm run security:build        # Audit repository + generated static HTML in build/
npm run security:headers      # Verify live HTTPS security headers on https://gantclub.ee
npm run security:audit        # Run npm audit + cargo-audit + cargo-deny
```

GitHub Actions runs the dedicated [Security workflow](.github/workflows/security.yml) (`Gitleaks`, `cargo-audit`, `cargo-deny`, `npm audit`, ESLint security rules, static repository scan, Ruff `S` rules, Bandit, ShellCheck, and `CodeQL`), **Lint** (`actionlint`, `yamllint`, `shellcheck`, ESLint, Ruff, Bandit), and **CI** (`npm run security:build` on the built site).

- [Security Policy](SECURITY.md)
- [Security Handbook & Operational Playbooks](docs/security.md)
- [Vulnerability Auditing, Official CVE Catalogs & Remediation Guide (RU)](docs/ru/vulnerability-management-and-cve-guide.md)
- [Complete Web Attacks Encyclopedia (38 Classes)](docs/web-attacks.md)
- [Technical, Content & AI Search (SEO / GEO) Textbook](docs/seo-textbook.md) · [Published Web Textbook](https://gantclub.ee/news/web-security-and-seo-textbook/)
- [Comprehensive Modern Web Technologies Textbook (RU)](docs/ru/modern-web-technologies-textbook.md)
- [Complete Textbook on All Technologies Used on gantclub.ee (RU)](docs/ru/gantclub-technologies-textbook.md)
- [AI Agent Security & Strict UI/UX Design Self-Critique Guide (RU)](docs/ru/ai-agents-security-and-design.md)
- [Local LLM (Ollama), Announcement Parser & MCP Style Rules Guide (RU)](docs/ru/local-llm-ollama-and-mcp.md)
- [Docker & Docker Compose Guide for gantclub.ee (RU)](docs/ru/docker.md)
- [Local LLMs, OpenAI Platform, Anthropic (Claude) & Google Gemini Guide (RU)](docs/ru/llm-providers-guide.md)
- [Aeneas Textbook: Direct Verification of Rust Code in Lean 4 (RU)](docs/ru/aeneas-rust-lean4-textbook.md)
- [Software Reliability & Formal Specification Verification Textbook (RU)](docs/ru/reliability-and-formal-verification-textbook.md)
- [AI Engineering, Agentic Systems, Hybrid RAG, MCP & Evals Illustrated Textbook (RU)](docs/ru/ai-engineering-rag-agents-textbook.md)
- [Cloud-Native, Kubernetes, OpenTofu, GitOps & Edge Computing Illustrated Textbook (RU)](docs/ru/cloud-native-k8s-iac-textbook.md)
- [Data Engineering: PostgreSQL 18, pgvector, Streaming & Open Lakehouse Illustrated Textbook (RU)](docs/ru/data-engineering-postgres-streaming-textbook.md)
- [Systems Backend (TypeScript, Go, Rust), OpenTelemetry & Zero-Trust Security Illustrated Textbook (RU)](docs/ru/backend-systems-otel-security-textbook.md)

## Club Members

The [application form and member dashboard](https://gantclub.ee/account/) run through the `gantclub-admin` service API. Applications appear in the «Анкеты» section of the editor. [Sign-in, email, and Fienta setup](docs/membership.md) documents the transition from personal application codes to verified accounts and membership card payments (45 € for 12 months, all club events including parties). Renewal is manual. [Step-by-step Google (Gmail) login setup guide](docs/google-login.md).
