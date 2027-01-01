**English** | [Eesti](et/architecture.md) | [Русский](ru/architecture.md)

# GANT Club Architecture (100% Rust Server)

All live server-side execution in GANT Club runs inside a **single Rust binary** (`backend/`, compiled to `gantclub-backend`, managed by `systemd` as `gantclub-admin.service`, listening on loopback `127.0.0.1` via env config, compiled with `#![forbid(unsafe_code)]`). There is **zero Node.js runtime** in production.

SvelteKit (`@sveltejs/adapter-static`) is used strictly at **build time** to prerender static HTML, CSS, JavaScript, `robots.txt`, `sitemap.xml`, `rss.xml`, `llms.txt`, and `llms-full.txt` into `build/`. Caddy terminates TLS and serves those static files directly while reverse-proxying all dynamic traffic to the Rust server.

## Architecture Diagram

![GANT Club 100% Rust Server Architecture](architecture.svg)

[Open interactive diagram (EN / ET / RU)](architecture.html)

<details>
<summary>Mermaid diagram source</summary>

```mermaid
flowchart TB
    Browser["Browser (Visitors, Members, Admins)"]
    MCPClient["AI Agents and MCP Clients"]

    Caddy["Caddy Edge (TLS, HTTP/2-3, zstd/gzip)"]
    Static["Static HTML in build/ (file_server, no Node.js runtime)"]

    subgraph RustServer["Rust Server: gantclub-backend (Axum + Tokio + dara, loopback)"]
        Admin["Admin UI and API (/admin/, /api/admin/*)"]
        FientaSync["Fienta Auto-Sync (15m, /api/admin/fienta-sync)"]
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
    FientaSync --> Core
    Members --> Core
    MCP --> Core

    Core --> PG
    Fienta -.->|"Public Events API (RU/ET/EN)"| FientaSync
    Members --> OAuth
    Members --> SMTP
    Members --> Fienta

    SvelteKit -.->|"read catalog at build time"| PG
    SvelteKit -.->|"emit prerendered HTML/assets"| Static
```

</details>

## Rust Backend Modules

| Subsystem | Source Files | Routes / Responsibility | Key Crates |
| --- | --- | --- | --- |
| **HTTP Host & Composition** | `backend/src/main.rs`, `backend/src/lib.rs`, `backend/src/config.rs` | Loads `.env.admin` / `.env.members`, merges Admin, Member, and MCP routers, enforces body limits and panic handling, binds loopback (`127.0.0.1`) via env config | `axum`, `tokio`, `tower-http`, `dara-config`, `dara-service` |
| **Admin UI & API** | `backend/src/admin_http.rs`, `backend/src/auth.rs`, `backend/src/announcement.rs` | Serves `/admin/` and `/api/admin/*`, scrypt password authentication, rate-limited login, announcement parsing, event image uploads, member list review | `axum`, `scrypt`, `subtle`, `hmac`, `dara-rate-limit`, `dara-sanitize` |
| **Members, OAuth & Billing** | `backend/src/member/http.rs`, `oauth.rs`, `email.rs`, `fienta.rs`, `availability.rs`, `store.rs`, `access.rs` | Handles `/api/member/*`, OIDC + PKCE (`S256`) with JWKS verification, 6-digit SMTP OTP codes, Fienta card price/order verification, membership validity and renewal rules | `reqwest`, `jsonwebtoken`, `lettre`, `scraper`, `sha2`, `chrono-tz`, `dara-http-client` |
| **MCP API** | `backend/src/mcp.rs` | Streamable HTTP JSON-RPC 2.0 endpoint at `/api/mcp` and discovery at `/.well-known/mcp.json`; public read tools, resources, and Bearer-protected write tools | `dara-mcp-server`, `serde_json` |
| **Fienta Event Auto-Sync** | `backend/src/fienta_sync.rs` | Polls Fienta Public Events API (`RU`/`ET`/`EN`) every 15 min (and via `/api/admin/fienta-sync`), filters out VIP cards/donations, downloads WebP covers, writes to PostgreSQL, and triggers atomic SSG rebuild on change | `reqwest`, `scraper`, `chrono-tz`, `tokio`, `dara-http-client` |
| **Content & Database Layer** | `backend/src/store.rs`, `backend/src/db.rs`, `backend/src/models.rs` | Typed catalog models, validation invariants, PostgreSQL persistence for events, articles, members, applications, sessions, and OTP codes | `sqlx` (`postgres`, `tls-rustls`), `serde`, `chrono`, `uuid` |
| **Shared Libraries** | External [`dara`](https://github.com/stden/dara) workspace | Reusable config, service middleware, MCP server runtime, rate limiting, HTTP client, and sanitization helpers | `dara-config`, `dara-service`, `dara-mcp-server`, `dara-rate-limit`, `dara-http-client`, `dara-sanitize` |

## Related Documentation

- [Deployment guide](deployment.md)
- [Sign-in, email, and Fienta setup](membership.md)
- [Step-by-step Google (Gmail) login setup guide](google-login.md)
