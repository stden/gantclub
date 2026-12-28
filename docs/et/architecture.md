[English](../architecture.md) | **Eesti** | [Русский](../ru/architecture.md)

# GANT Clubi arhitektuur (100% Rusti server)

Kogu GANT Clubi serveripoolne käitusloogika töötab **ühes Rusti binaarfailis** (`backend/`, kompileeritud kui `gantclub-backend`, hallatav systemdi teenusena `gantclub-admin.service`, kuulab loopback-aadressil `127.0.0.1` env-pordil, kompileeritud direktiiviga `#![forbid(unsafe_code)]`). Tootmiskeskkonnas **puudub Node.js käituskeskkond**.

SvelteKit (`@sveltejs/adapter-static`) töötab ainult **ehitamise ajal**, genereerides staatilise HTML-i, CSS-i, JavaScripti, `robots.txt`, `sitemap.xml`, `rss.xml`, `llms.txt` ja `llms-full.txt` kataloogi `build/`. Caddy lõpetab TLS-ühenduse, serveerib staatilised failid otse ning suunab kõik dünaamilised päringud Rusti serverisse.

## Arhitektuuridiagramm

![GANT Clubi 100% Rusti serveri arhitektuur](../architecture.svg)

[Ava interaktiivne skeem (EN / ET / RU)](../architecture.html)

<details>
<summary>Mermaid diagrammi lähtekood</summary>

```mermaid
flowchart TB
    Browser["Brauser (külastajad, liikmed, administraatorid)"]
    MCPClient["Tehisintellekti agendid ja MCP kliendid"]

    Caddy["Caddy servaproksi (TLS, HTTP/2-3, zstd/gzip)"]
    Static["Staatiline HTML kataloogis build/ (file_server, ilma Node.js-ita)"]

    subgraph RustServer["Rusti server: gantclub-backend (Axum + Tokio + dara, loopback)"]
        Admin["Halduspaneel ja API (/admin/, /api/admin/*)"]
        FientaSync["Fienta sünkroniseerimine (15m, /api/admin/fienta-sync)"]
        Members["Liikmed, OAuth ja maksed (/api/member/*)"]
        MCP["MCP API (/api/mcp, /.well-known/mcp.json)"]
        Core["Jagatud Rusti tuum (dara-* teegid, sqlx, rustls)"]
    end

    PG["PostgreSQL (üritused, artiklid, liikmed, sessioonid, OTP)"]
    OAuth["OAuth / OIDC (Google Gmail PKCE S256, Facebook, Telegram)"]
    SMTP["SMTP server (lettre TLS/STARTTLS)"]
    Fienta["Fienta (API ja maksevärav)"]

    subgraph BuildTime["Ainult ehitamise ajal (CI või administraatori uuesti ehitus)"]
        SvelteKit["SvelteKit SSG (@sveltejs/adapter-static)"]
    end

    Browser --> Caddy
    MCPClient --> Caddy

    Caddy -->|"/*, /events/, /news/, /account/, vood"| Static
    Caddy -->|"/admin/*, /api/admin/*"| Admin
    Caddy -->|"/api/member/*"| Members
    Caddy -->|"/api/mcp, /.well-known/mcp.json"| MCP

    Admin --> Core
    FientaSync --> Core
    Members --> Core
    MCP --> Core

    Core --> PG
    Fienta -.->|"avalik ürituste API (RU/ET/EN)"| FientaSync
    Members --> OAuth
    Members --> SMTP
    Members --> Fienta

    SvelteKit -.->|"loeb kataloogi ehitamise ajal"| PG
    SvelteKit -.->|"kirjutab eelrenderdatud HTML-i ja varad"| Static
```

</details>

## Rusti backendi moodulid

| Alamsüsteem | Lähtefailid | Marsruudid / vastutus | Peamised teegid |
| --- | --- | --- | --- |
| **HTTP host ja koosseis** | `backend/src/main.rs`, `backend/src/lib.rs`, `backend/src/config.rs` | Laadib `.env.admin` / `.env.members`, ühendab haldus-, liikme- ja MCP-ruuterid, määrab päringumahu piirangud ja paanikakaitse, kuulab loopback-aadressil (`127.0.0.1`) env-pordil | `axum`, `tokio`, `tower-http`, `dara-config`, `dara-service` |
| **Halduspaneel ja API** | `backend/src/admin_http.rs`, `backend/src/auth.rs`, `backend/src/announcement.rs` | Serveerib `/admin/` ja `/api/admin/*`, scrypt parooliautentimine, päringupiiranguga sisselogimine, teadaannete parsimine, ürituste piltide üleslaadimine, ankeetide ülevaade | `axum`, `scrypt`, `subtle`, `hmac`, `dara-rate-limit`, `dara-sanitize` |
| **Liikmed, OAuth ja maksed** | `backend/src/member/http.rs`, `oauth.rs`, `email.rs`, `fienta.rs`, `availability.rs`, `store.rs`, `access.rs` | Käsitleb `/api/member/*`, OIDC + PKCE (`S256`) koos JWKS-kontrolliga, 6-kohalisi SMTP OTP koode, Fienta hinna/tellimuste kontrolli, liikmekaardi kehtivust ja pikendamisreegleid | `reqwest`, `jsonwebtoken`, `lettre`, `scraper`, `sha2`, `chrono-tz`, `dara-http-client` |
| **MCP API** | `backend/src/mcp.rs` | Streamable HTTP JSON-RPC 2.0 otspunkt `/api/mcp` ja avastusdokument `/.well-known/mcp.json`; avalikud lugemistööriistad, ressursid ja Bearer-kaitsega kirjutamistööriistad | `dara-mcp-server`, `serde_json` |
| **Fienta ürituste automaatne sünk** | `backend/src/fienta_sync.rs` | Pärib Fienta avalikku API-d (`RU`/`ET`/`EN`) iga 15 min järel (ja `/api/admin/fienta-sync` kaudu), jätab VIP-kaardi/annetused vahele, laadib WebP-kaaned, salvestab PostgreSQL-i ja käivitab muudatuste korral uuesti ehitamise | `reqwest`, `scraper`, `chrono-tz`, `tokio`, `dara-http-client` |
| **Sisu ja andmebaasikiht** | `backend/src/store.rs`, `backend/src/db.rs`, `backend/src/models.rs` | Tüübitud kataloogimudelid, valideerimisreeglid, PostgreSQL-i püsiv salvestus ürituste, artiklite, liikmete, ankeetide, sessioonide ja OTP koodide jaoks | `sqlx` (`postgres`, `tls-rustls`), `serde`, `chrono`, `uuid` |
| **Jagatud teegid** | Väline [`dara`](https://github.com/stden/dara) tööruum | Taaskasutatav konfiguratsioon, teenuse vahevara, MCP serveri käituskiht, päringupiirangud, HTTP klient ja puhastusutiliidid | `dara-config`, `dara-service`, `dara-mcp-server`, `dara-rate-limit`, `dara-http-client`, `dara-sanitize` |

## Seotud dokumentatsioon

- [Paigaldusjuhend](deployment.md)
- [Sisselogimise, e-posti ja Fienta seadistamine](membership.md)
- [Samm-sammuline juhend Google'i (Gmaili) sisselogimise ühendamiseks](google-login.md)
