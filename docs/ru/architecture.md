[English](../architecture.md) | [Eesti](../et/architecture.md) | **Русский**

# Архитектура GANT Club (весь сервер на Rust)

Вся серверная часть GANT Club работает в **едином Rust-бинарнике** (`backend/`, собирается в `gantclub-backend`, управляется через `systemd` как `gantclub-admin.service`, слушает loopback `127.0.0.1` на порту из env, собран с `#![forbid(unsafe_code)]`). В production **нет Node.js runtime**.

SvelteKit (`@sveltejs/adapter-static`) используется строго **на этапе сборки** для генерации статического HTML, CSS, JavaScript, `robots.txt`, `sitemap.xml`, `rss.xml`, `llms.txt` и `llms-full.txt` в каталог `build/`. Caddy завершает TLS, отдаёт статику напрямую и проксирует все динамические маршруты в Rust-сервер.

## Диаграмма архитектуры

![Архитектура GANT Club — 100% сервер на Rust](../architecture.svg)

[Открыть интерактивную схему (EN / ET / RU)](../architecture.html)

<details>
<summary>Исходник диаграммы Mermaid</summary>

```mermaid
flowchart TB
    Browser["Браузер (посетители, участники, админы)"]
    MCPClient["ИИ-агенты и MCP-клиенты"]

    Caddy["Caddy Edge (TLS, HTTP/2-3, zstd/gzip)"]
    Static["Статический HTML в build/ (file_server, без Node.js runtime)"]

    subgraph RustServer["Rust-сервер: gantclub-backend (Axum + Tokio + dara, loopback)"]
        Admin["Админка и API (/admin/, /api/admin/*)"]
        FientaSync["Автосинхр. Fienta (15м, /api/admin/fienta-sync)"]
        Members["Участники, OAuth и оплата (/api/member/*)"]
        MCP["MCP API (/api/mcp, /.well-known/mcp.json)"]
        Core["Общее ядро Rust (крейты dara-*, sqlx, rustls)"]
    end

    PG["PostgreSQL (события, статьи, участники, сессии, OTP)"]
    OAuth["OAuth / OIDC (Google Gmail PKCE S256, Facebook, Telegram)"]
    SMTP["SMTP-сервер (lettre TLS/STARTTLS)"]
    Fienta["Fienta (API и оплата)"]

    subgraph BuildTime["Только на этапе сборки (CI или пересборка из админки)"]
        SvelteKit["SvelteKit SSG (@sveltejs/adapter-static)"]
    end

    Browser --> Caddy
    MCPClient --> Caddy

    Caddy -->|"/*, /events/, /news/, /account/, фиды"| Static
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

    SvelteKit -.->|"чтение каталога при сборке"| PG
    SvelteKit -.->|"генерация HTML и ресурсов"| Static
```

</details>

## Модули Rust backend

| Подсистема | Файлы | Маршруты / ответственность | Основные крейты |
| --- | --- | --- | --- |
| **HTTP-хост и композиция** | `backend/src/main.rs`, `backend/src/lib.rs`, `backend/src/config.rs` | Загрузка `.env.admin` / `.env.members`, объединение роутеров админки, кабинетов и MCP, лимиты тела запроса и защита от паник, запуск на loopback (`127.0.0.1`) из env | `axum`, `tokio`, `tower-http`, `dara-config`, `dara-service` |
| **Админка и API** | `backend/src/admin_http.rs`, `backend/src/auth.rs`, `backend/src/announcement.rs` | Раздача `/admin/` и `/api/admin/*`, авторизация `scrypt`, ограничение попыток входа, разбор объявлений, загрузка фото событий, просмотр анкет | `axum`, `scrypt`, `subtle`, `hmac`, `dara-rate-limit`, `dara-sanitize` |
| **Участники, OAuth и оплата** | `backend/src/member/http.rs`, `oauth.rs`, `email.rs`, `fienta.rs`, `availability.rs`, `store.rs`, `access.rs` | Обработка `/api/member/*`, OIDC + PKCE (`S256`) с проверкой JWKS, 6-значные коды через SMTP, проверка цены и заказов Fienta, правила срока действия и продления карты | `reqwest`, `jsonwebtoken`, `lettre`, `scraper`, `sha2`, `chrono-tz`, `dara-http-client` |
| **MCP API** | `backend/src/mcp.rs` | Streamable HTTP JSON-RPC 2.0 на `/api/mcp` и discovery на `/.well-known/mcp.json`; публичные инструменты чтения, ресурсы и защищённые Bearer-токеном инструменты записи | `dara-mcp-server`, `serde_json` |
| **Автосинхронизация Fienta** | `backend/src/fienta_sync.rs` | Опрашивает Fienta Public Events API (`RU`/`ET`/`EN`) каждые 15 мин (и вручную через `/api/admin/fienta-sync`), пропускает VIP-карту и donate, скачивает WebP-обложки, сохраняет в PostgreSQL и запускает атомарную пересборку | `reqwest`, `scraper`, `chrono-tz`, `tokio`, `dara-http-client` |
| **Контент и слой БД** | `backend/src/store.rs`, `backend/src/db.rs`, `backend/src/models.rs` | Типизированные модели каталога, инварианты валидации, работа с PostgreSQL для событий, статей, участников, анкет, сессий и OTP-кодов | `sqlx` (`postgres`, `tls-rustls`), `serde`, `chrono`, `uuid` |
| **Общие библиотеки** | Внешний репозиторий [`dara`](https://github.com/stden/dara) | Общие утилиты конфигурации, middleware, MCP-сервера, rate limit, HTTP-клиента и санитизации | `dara-config`, `dara-service`, `dara-mcp-server`, `dara-rate-limit`, `dara-http-client`, `dara-sanitize` |

## Связанная документация

- [Алгоритмы, принципы и технологии (с картинками и схемами)](algorithms-and-tech.md)
- [Инструкция развёртывания](deployment.md)
- [Настройка входа, почты и Fienta](membership.md)
- [Пошаговая инструкция по подключению входа через Google (Gmail)](google-login.md)
