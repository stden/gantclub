[English README](../../README.md) | [Русский README](../../README.ru.md) | [Архитектура](architecture.md) | [Алгоритмы и технологии](algorithms-and-tech.md) | [Учебник по современным веб-технологиям](modern-web-technologies-textbook.md) | [Учебник по SEO](seo-textbook.md) | [Типы веб-атак](web-attacks.md) | [Безопасность](security.md) | [Развёртывание](deployment.md) | **Учебник по всем технологиям gantclub.ee**

# Подробный учебник по всем технологиям сайта `gantclub.ee`

> Полное практическое руководство по **каждому** инструменту, библиотеке, протоколу, базе данных, криптографическому механизму, формальному доказательству и CI/CD-сканеру, которые реально используются в репозитории **GANT Discussion Club** ([gantclub.ee](https://gantclub.ee)).
>
> Все версии, имена файлов, конфигурации и примеры команд сверены непосредственно с исходным кодом проекта (`package.json`, `vite.config.ts`, `tsconfig.json`, `eslint.config.js`, `backend/Cargo.toml`, `backend/deny.toml`, `backend/BUILD.bazel`, `scripts/*.mjs`, `.github/workflows/*.yml`).

---

## Содержание

1. [Полный реестр технологий `gantclub.ee`](#полный-реестр-технологий-gantclubee)
2. [Архитектура: сборка, рантайм и конвейер качества](#архитектура-сборка-рантайм-и-конвейер-качества)
3. [Глава 1. Фронтенд-ядро: Svelte 5, SvelteKit 3 и Vite 8](#глава-1-фронтенд-ядро-svelte-5-sveltekit-3-и-vite-8)
4. [Глава 2. Типизация, CSS, шрифты, иконки, карты, эффекты и админ-UI](#глава-2-типизация-css-шрифты-иконки-карты-эффекты-и-админ-ui)
5. [Глава 3. Серверная часть на Rust: Axum, Tokio, Tower и экосистема крейтов](#глава-3-серверная-часть-на-rust-axum-tokio-tower-и-экосистема-крейтов)
6. [Глава 4. Хранение данных: PostgreSQL 18, `sqlx 0.9` и Node `pg`](#глава-4-хранение-данных-postgresql-18-sqlx-09-и-node-pg)
7. [Глава 5. Криптография, аутентификация, почта и внешние интеграции](#глава-5-криптография-аутентификация-почта-и-внешние-интеграции)
8. [Глава 6. AI-слой и поисковая видимость: MCP, Ollama, SEO и GEO](#глава-6-ai-слой-и-поисковая-видимость-mcp-ollama-seo-и-geo)
9. [Глава 7. Сборка, безопасность HTML (CSP / Trusted Types), Caddy и `systemd`](#глава-7-сборка-безопасность-html-csp--trusted-types-caddy-и-systemd)
10. [Глава 8. Формальная верификация: Bazel, Rattle и AnTT](#глава-8-формальная-верификация-bazel-rattle-и-antt)
11. [Глава 9. Тестирование, 3-слойный BDD, покрытие 100% и бенчмарки](#глава-9-тестирование-3-слойный-bdd-покрытие-100-и-бенчмарки)
12. [Глава 10. Безопасность, статический анализ и GitHub Actions CI/CD](#глава-10-безопасность-статический-анализ-и-github-actions-cicd)
13. [Глава 11. Шпаргалка команд и чек-лист онбординга разработчика](#глава-11-шпаргалка-команд-и-чек-лист-онбординга-разработчика)

---

## Полный реестр технологий `gantclub.ee`

| Слой | Технологии и точные версии | Где настроено / используется |
| :--- | :--- | :--- |
| **Среда сборки JS** | Node.js `^22.18 \|\| >=24` (в CI — Node 26), npm | [package.json](../../package.json), `.github/workflows/*.yml` |
| **UI и SSG-фреймворк** | `svelte` `^5.63.0` (Runes), `@sveltejs/kit` `^3.7.0`, `@sveltejs/adapter-static` `^4.0.2`, `@sveltejs/vite-plugin-svelte` `^7.4.0` | [vite.config.ts](../../vite.config.ts), `src/routes/**` |
| **Сборщик и языки** | `vite` `^8.4.6`, `typescript` `~6.0.3`, `svelte-check` `^4.8.2` | [vite.config.ts](../../vite.config.ts), [tsconfig.json](../../tsconfig.json) |
| **Типографика и UI** | `@fontsource/golos-text` `^6.0.0`, `@fontsource/manrope` `^6.0.0`, `@fontsource/playfair-display` `^6.0.0`, `@lucide/svelte` `^1.96.0`, чистый CSS | `src/routes/site.css`, `src/lib/styles/*.css` |
| **Интерактивная карта** | `leaflet` `^1.9.4`, `@types/leaflet` `^1.9.23` | `src/lib/venues-map.ts`, `src/lib/components/VenuesMap.svelte` |
| **Админ-интерфейс** | Vanilla HTML/CSS/ES-модули (без сборщика) | `server/public/{index.html,admin.js,admin-helpers.js,admin.css}` |
| **Backend (Rust)** | Rust `edition = "2021"`, `axum 0.8`, `tokio 1`, `tower 0.5`, `tower-http 0.7`, `http 1` | [backend/Cargo.toml](../../backend/Cargo.toml), `backend/src/*.rs` |
| **Сериализация, ошибки, логи** | `serde 1`, `serde_json 1`, `thiserror 2`, `tracing 0.1`, `uuid 1` (`v4`) | `backend/src/models.rs`, `backend/src/main.rs` |
| **Парсинг и время** | `chrono 0.4`, `chrono-tz 0.10`, `regex 1`, `url 2`, `scraper 0.29` | `backend/src/announcement.rs`, `backend/src/fienta_sync.rs` |
| **Платформа `dara`** | `dara-config`, `dara-service`, `dara-mcp-server`, `dara-rate-limit`, `dara-http-client`, `dara-sanitize` | [backend/Cargo.toml](../../backend/Cargo.toml), [backend/src/lib.rs](../../backend/src/lib.rs) |
| **База данных** | PostgreSQL 18, `sqlx 0.9` (`tls-rustls`), `pg` `^8.23.1` (Node.js для seed/тестов) | [backend/src/db.rs](../../backend/src/db.rs), `server/db.ts`, `db/seed.mjs` |
| **Криптография и Auth** | `scrypt 0.12`, `hmac 0.13`, `sha2 0.11`, `subtle 2`, `jsonwebtoken 12` (`aws_lc_rs`, `use_pem`), `rand 0.10`, `hex 0.4`, `base64 0.23` | `backend/src/auth.rs`, `backend/src/member/oauth.rs`, `scripts/set-admin-password.mjs` |
| **Почта и HTTP-интеграции** | `lettre 0.11` (`tokio1-rustls-tls`), `reqwest 0.13` (`rustls`), Fienta API, Google OAuth 2.1, IndexNow | `backend/src/member/email.rs`, `backend/src/fienta_sync.rs`, `scripts/indexnow.mjs` |
| **Медиа-инструменты (CI)** | ImageMagick, WebP tools (`imagemagick`, `webp`) | `.github/workflows/ci.yml` |
| **AI / LLM** | Model Context Protocol (`dara-mcp-server` Streamable HTTP), Ollama (`OLLAMA_URL`, loopback) | `backend/src/mcp.rs`, `backend/src/ollama.rs`, `src/routes/models/` |
| **Edge и рантайм** | Caddy (HTTP/2–3, auto-TLS, `file_server`, reverse proxy), Linux `systemd` (`gantclub-admin.service`) | [docs/ru/deployment.md](deployment.md), `bin/gantclub-backend` |
| **Формальная верификация** | Bazel (Bazelisk), Rattle, AnTT | [backend/BUILD.bazel](../../backend/BUILD.bazel), [backend/proofs/Lib.antt](../../backend/proofs/Lib.antt), [scripts/check-rattle.sh](../../scripts/check-rattle.sh) |
| **Тестирование и BDD** | `node --test`, `happy-dom` `^21.0.4`, `cargo-llvm-cov`, `wiremock 0.6`, `rsa 0.10`, `tempfile 3`, Python 3.12, `pytest`, `Playwright` (Chromium), Gherkin `features/*.feature` | `tests/`, `backend/tests/`, `features/` |
| **Бенчмарки** | `criterion 0.8` (`core`, `catalog_and_member`), `benchmarks/bench-frontend.ts` | `backend/benches/`, `benchmarks/` |
| **Безопасность и линтинг** | ESLint `^10.17.0` (`@eslint/js`, `typescript-eslint`, `eslint-plugin-svelte`), `rustfmt`, `Clippy`, `cargo-audit`, `cargo-deny`, `npm audit`, `Gitleaks 8.30.1`, `Ruff 0.17.8`, `Bandit 1.9.4`, `ShellCheck`, `actionlint 1.7.12`, `yamllint 1.38.0`, `CodeQL`, `scripts/check-security.mjs` | [eslint.config.js](../../eslint.config.js), [backend/deny.toml](../../backend/deny.toml), `.gitleaks.toml`, `.bandit.yaml`, `.github/workflows/{security,lint}.yml` |

> **Ключевой архитектурный принцип:** на продакшен-сервере **нет Node.js-процесса**. Node.js нужен исключительно во время сборки, сидинга и прогона тестов. Живой сайт обслуживают **Caddy** (статические файлы `build/`), бинарник **`gantclub-backend`** на Rust (loopback `127.0.0.1`, порт из env) и **PostgreSQL 18**.

---

## Архитектура: сборка, рантайм и конвейер качества

```mermaid
flowchart TB
    subgraph BUILD["Этап сборки (Build-Time: Node.js + Vite 8 + SvelteKit 3)"]
        PG_B[("PostgreSQL 18\n(каталог событий, статей, текстов)")] -->|"server/db.ts (pg)"| SK["SvelteKit 3 + Svelte 5\n(@sveltejs/adapter-static)"]
        SK -->|"vite build"| REL["releases/build-<ts>-<pid>/"]
        REL -->|"externalize-bootstrap.mjs"| BOOT["boot.<sha256>.js\n+ Trusted Types + modulepreload"]
        BOOT -->|"POSIX rename()"| SYM["симлинк build/"]
        SYM -->|"scripts/indexnow.mjs"| IDX["IndexNow API"]
    end

    subgraph RUNTIME["Продакшен (Runtime: 0% Node.js)"]
        U["Пользователь / Поисковик / ИИ-агент"] -->|"HTTPS HTTP/2-3"| CADDY["Caddy Reverse Proxy\n(TLS, CSP, HSTS, 301, 404.html)"]
        CADDY -->|"статика"| SYM
        CADDY -->|"/api/*, /admin/*, /.well-known/mcp.json"| RUST["gantclub-backend (Rust / Axum / Tokio)\nsystemd · loopback"]
        RUST -->|"sqlx 0.9 (rustls)"| PG_R[("PostgreSQL 18\n12 таблиц")]
        RUST -->|"reqwest (rustls)"| EXT["Fienta API / Google OAuth 2.1"]
        RUST -->|"lettre (rustls)"| SMTP["SMTP (OTP-коды)"]
        RUST -->|"loopback HTTP"| OLLAMA["Ollama (OLLAMA_URL, loopback)"]
    end

    subgraph QA["Качество и безопасность (CI/CD)"]
        GHA["GitHub Actions:\nci.yml · security.yml · lint.yml · benchmarks.yml"]
        GHA --> COV["100% покрытие:\nnode --test + cargo-llvm-cov + BDD"]
        GHA --> FORMAL["Bazel + Rattle + AnTT"]
        GHA --> SEC["Gitleaks · CodeQL · cargo-deny\ncargo-audit · ESLint · Ruff · Bandit"]
    end
```

---

## Глава 1. Фронтенд-ядро: Svelte 5, SvelteKit 3 и Vite 8

### 1.1. Svelte 5 (`^5.63.0`) и система реактивности Runes

В отличие от React (который сравнивает виртуальный DOM в браузере), Svelte компилирует компоненты `.svelte` во время сборки в компактный императивный JavaScript. В 5-й версии реактивность построена на **Runes** (явных компиляторных примитивах):

- **`$state(...)`** — реактивное состояние.
- **`$derived(...)`** — вычисляемое значение (пересчитывается только при изменении реальных зависимостей).
- **`$effect(...)`** — побочные эффекты (синхронизация с DOM, `localStorage`, картой Leaflet, часами Таллинна).
- **`$props()`** — типизированные входные параметры компонента.

Пример из проекта — проброс единых часов сайта через типизированный контекст Svelte 5 в [src/lib/site-clock.ts](../../src/lib/site-clock.ts):

```ts
import { createContext } from 'svelte';

export const [getSiteClock, setSiteClock] = createContext<() => Date>();
```

Это гарантирует, что все компоненты на странице (`ClubHero.svelte`, `EventCard.svelte`, `HolidayEffects.svelte`) используют согласованный момент времени `Europe/Tallinn` без рассинхронизации при SSR-пререндере и гидратации.

### 1.2. SvelteKit 3 (`^3.7.0`) и `@sveltejs/adapter-static` (`^4.0.2`)

> **Важная особенность репозитория:** файла `svelte.config.js` **не существует**. Вся конфигурация SvelteKit и адаптера встроена напрямую в [vite.config.ts](../../vite.config.ts):

```ts
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

const outDir = process.env.BUILD_OUT_DIR || 'build';

export default defineConfig({
  server: { proxy: { '/api/member/': 'http://127.0.0.1:<BACKEND_PORT>' } },
  plugins: [
    sveltekit({
      adapter: adapter({
        pages: outDir,
        assets: outDir,
        fallback: '404.html',
      }),
      inlineStyleThreshold: Infinity,
    }),
  ],
});
```

Зачем здесь каждая опция:
- **`pages: outDir` / `assets: outDir`** — позволяет `scripts/atomic-build.mjs` передавать `BUILD_OUT_DIR=releases/build-<ts>-<pid>`, собирая новый релиз в стороне от боевого каталога `build/`.
- **`fallback: '404.html'`** — генерирует статическую страницу ошибок, которую Caddy отдаёт с честным статусом HTTP `404` для несуществующих URL.
- **`inlineStyleThreshold: Infinity`** — встраивает CSS прямо в HTML-документ, убирая блокирующий сетевой запрос за внешним таблицами стилей (улучшает FCP и LCP на мобильных сетях).
- **`server.proxy`** — в локальном режиме `npm run dev` прозрачно пересылает `/api/member/*` на локальный Rust-сервер (`127.0.0.1`, порт задаётся в env).

### 1.3. Файловая маршрутизация `src/routes/`

| Тип маршрута | Примеры в репозитории | Роль |
| :--- | :--- | :--- |
| Главная и служебные | `+layout.{svelte,ts,server.ts}`, `+error.svelte`, `+page.{svelte,server.ts}` | Общая оболочка, часы Таллинна, обработка 404/ошибок |
| Контент и афиша | `events/+page.*`, `events/archive/`, `events/[slug]/`, `events/topic/[topic]/` | Каталог предстоящих и прошедших встреч, карточки, 9 тематических хабов |
| Новости и статьи | `news/+page.*`, `news/[slug]/` | Редакционные статьи, включая опубликованный учебник |
| Локализации | `en/`, `en/events/`, `et/`, `et/events/`, `uk/`, `uk/events/` | Отдельные статические страницы под `EN`, `ET`, `UK` (основной язык — `RU`) |
| О клубе и кабинет | `about/`, `contacts/`, `account/`, `sitemap/` | Информация, карта площадок, личный кабинет участника (динамика через API) |
| Инвентарь LLM | `models/+page.{svelte,server.ts}` | Список локальных моделей Ollama (закрыт от индексации `noindex`) |
| Машиночитаемые эндпоинты (`+server.ts`) | `sitemap.xml/+server.ts`, `robots.txt/+server.ts`, `rss.xml/+server.ts`, `llms.txt/+server.ts`, `llms-full.txt/+server.ts` | Статически генерируемые XML/TXT-артефакты для поисковиков и ИИ |

### 1.4. Vite 8 (`^8.4.6`) и Node.js (`^22.18 || >=24`)

Vite 8 обслуживает мгновенный HMR в `npm run dev` (через нативные ES-модули) и собирает продакшен-чанки в `npm run build` с tree-shaking и контент-хешированием файлов под `/_app/immutable/`. Требование `engines.node: "^22.18 || >=24"` в `package.json` выбрано ради встроенного запуска TypeScript-файлов и нативного тест-раннера `node --test --experimental-test-coverage` без сторонних транспайлеров.

---

## Глава 2. Типизация, CSS, шрифты, иконки, карты, эффекты и админ-UI

### 2.1. TypeScript `~6.0.3` и `svelte-check` `^4.8.2`

В [tsconfig.json](../../tsconfig.json) включены `"strict": true`, `"forceConsistentCasingInFileNames": true`, `"allowImportingTsExtensions": true` и наследование от `"$app/tsconfig"`. Поле `include` покрывает не только `src/`, но и `server/**/*.ts`, `tests/**/*.ts`, `benchmarks/**/*.ts` и `vite.config.ts`. Команда `npm run check` (`svelte-kit sync && svelte-check --tsconfig ./tsconfig.json`) проверяет типы и внутри шаблонов `.svelte`.

### 2.2. Стилизация, шрифты `@fontsource` и иконки `@lucide/svelte`

Проект сознательно **не использует** Tailwind или тяжёлые CSS-фреймворки — вместо этого применяются компактные модульные CSS-файлы:
- `src/routes/site.css` — глобальные токены, сетка, типографика, доступность.
- `src/routes/homepage.css` и `src/lib/styles/club-hero.css` — оформление главной страницы и hero-секции.
- `src/lib/styles/holiday-effects.css` — анимации сезонных эффектов (с поддержкой `prefers-reduced-motion`).
- `src/routes/account/account.css` — личный кабинет участника.

**Локальные шрифты (self-hosted через `@fontsource` v6):**
- `@fontsource/golos-text` — основной текст интерфейса.
- `@fontsource/manrope` — UI-элементы и подзаголовки.
- `@fontsource/playfair-display` — акцентная антиква для заголовков и слогана.

Локальный хостинг полностью исключает внешние запросы к Google Fonts (быстрее LCP, стабильнее в офлайн/CI, нет передачи IP-адресов пользователей стороннему CDN).

**Иконки (`@lucide/svelte` `^1.96.0`)** импортируются поштучно как лёгкие inline SVG-компоненты — в финальный бандл попадают только фактически использованные иконки.

### 2.3. Интерактивная карта площадок (`leaflet` `^1.9.4`)

Модуль [src/lib/venues-map.ts](../../src/lib/venues-map.ts) и компонент `src/lib/components/VenuesMap.svelte` отображают площадки Таллинна (например, `IMO Lounge, Lootsi 6`, `Art Gallery, Roseni 10`). Чтобы карту можно было покрыть 100% модульными и BDD-тестами без реального браузера, в `venues-map.ts` определены минимальные интерфейсы `LeafletLike`, `LeafletMapLike`, `LeafletMarkerLike`, `LeafletTileLayerLike` — это позволяет подменять библиотеку легковесным двойником в `node --test`.

### 2.4. Время Таллинна и праздничные эффекты

- `src/lib/site-clock.ts` + `src/lib/events.ts` определяют статусы событий (`upcoming` / `past`) строго по часовому поясу `Europe/Tallinn`.
- [src/lib/holiday-effects.ts](../../src/lib/holiday-effects.ts) и `src/lib/components/HolidayEffects.svelte` вычисляют фазу (`christmas` / `new-year` / `off`), обратный отсчёт (`NewYearCountdown` — размеченное объединение `days | hours | celebrating | null`), координаты гирлянды, хвои и снежинок (`far | crystal | bokeh`) как чистые детерминированные функции, что даёт 100% тестируемость и нулевые сюрпризы в SSR.

### 2.5. Ванильный админ-интерфейс (`server/public/`)

Панель организатора живёт в `server/public/` (`index.html`, `admin.js`, `admin-helpers.js`, `admin.css`) и отдаётся напрямую Rust-сервером `gantclub-backend`. Отсутствие сборщика и фреймворка делает её независимой от фронтенд-зависимостей и позволяет редактировать события, статьи, переводы, просматривать заявки участников и запускать синхронизацию с Fienta.

---

## Глава 3. Серверная часть на Rust: Axum, Tokio, Tower и экосистема крейтов

### 3.1. Строгие гарантии компилятора в `backend/Cargo.toml`

В [backend/Cargo.toml](../../backend/Cargo.toml) зафиксированы жёсткие статические ограничения:
```toml
[lints.rust]
unsafe_code = "forbid"
[lints.clippy]
all = "deny"
dbg_macro = "deny"
todo = "deny"
unimplemented = "deny"
```
Дополнительно [backend/src/lib.rs](../../backend/src/lib.rs) начинается с `#![forbid(unsafe_code)]`. Это гарантирует отсутствие ручной небезопасной работы с памятью, забытых `todo!()`/`dbg!()` и предупреждений Clippy.

### 3.2. HTTP-стек: `tokio 1`, `axum 0.8`, `tower 0.5`, `tower-http 0.7`, `http 1`

В функции `build_app_with_sync` ([backend/src/lib.rs](../../backend/src/lib.rs)) собирается единый `axum::Router`, объединяющий три подсистемы:
1. **`admin_router(admin_state)`** (`backend/src/admin_http.rs`) — панель организатора, загрузка и обработка обложек, управление событиями/статьями/текстами, ручной запуск синхронизации Fienta, список моделей Ollama.
2. **`member_router(members)`** (`backend/src/member/http.rs`) — личный кабинет, вход по email-коду и Google OAuth, анкеты, статусы клубных карт, роль администратора.
3. **`mcp_rpc_router_at(mcp_server, "/api/mcp")`** + `/.well-known/mcp.json` (`backend/src/mcp.rs`) — сервер Model Context Protocol.

Поверх всего роутера навешаны два слоя безопасности/устойчивости:
- `DefaultBodyLimit::max(12 * 1024 * 1024)` — жёсткий лимит тела запроса 12 МБ.
- `catch_panic_layer()` из `dara-service` — перехватывает паники в обработчиках и возвращает контролируемый HTTP-ответ вместо падения процесса.

### 3.3. Модульная структура `backend/src/`

| Модуль | Назначение |
| :--- | :--- |
| `main.rs` | Точка входа: чтение `.env`, подключение пула PG, запуск фонового `FientaSyncService`, `tokio::net::TcpListener`, graceful shutdown по сигналам ОС |
| `config.rs` | Типизированная конфигурация `AdminConfig` и `MemberEnv` |
| `models.rs` | Доменные структуры и enum для событий, площадок, статей, переводов |
| `store.rs` | Операции чтения/записи контента и резервных копий (`event_backups`, `article_backups`) |
| `db.rs` | Идемпотентная инициализация схемы PostgreSQL (12 таблиц) и `search_path` |
| `auth.rs` | Пароли, сессии админа, rate limiter попыток входа (`new_login_limiter`) |
| `admin_http.rs` | REST API и статика админки, проверка `Origin` (`https://gantclub.ee`, `http://127.0.0.1:<port>`) |
| `announcement.rs` | Парсинг текстовых анонсов (например, из Telegram) в структуру события (`scraper 0.29`, `regex 1`, очистка UTM в `clean_tracking_url`) |
| `site_texts.rs` | Реестр редактируемых текстов интерфейса (`is_valid_text_key`, `merge_site_texts`) |
| `fienta_sync.rs` | Автоматическая синхронизация событий Fienta, классификация тем (`classify_event_topic`), очистка юрлиц (`strip_legal_entities`), безопасные слаги (`build_safe_slug`) |
| `mcp.rs` | Инструменты MCP (чтение и защищённое админ-редактирование) |
| `ollama.rs` | Опрос локального Ollama (`OLLAMA_URL`, loopback): установленные и активные модели, VRAM, квантизация |
| `member/` | `access.rs`, `availability.rs` (общие правила с Rattle!), `email.rs`, `fienta.rs`, `http.rs`, `oauth.rs`, `store.rs` |

### 3.4. Вспомогательные крейты и семейство `dara-*`

- **`serde 1` / `serde_json 1`** — десериализация JSON-API и колонок `JSONB` с compile-time проверкой полей.
- **`thiserror 2`** — чистые типизированные enum ошибок без ручного бойлерплейта `Display`/`Error`.
- **`tracing 0.1`** — структурированное асинхронное логирование.
- **`uuid 1` (`v4`)** — уникальные идентификаторы сущностей и потоков.
- **`chrono 0.4` + `chrono-tz 0.10`** — точный пересчёт UTC ↔ `Europe/Tallinn` с учётом летнего/зимнего времени.
- **`scraper 0.29` + `regex 1` + `url 2`** — безопасный разбор HTML-описаний Fienta в абзацы (`html_to_paragraphs`) и валидация URL.
- **Семейство `dara-*`** (подключено по зафиксированному Git commit SHA в `Cargo.toml` и разрешено в `backend/deny.toml`):
  - `dara-config` — загрузка `.env`-файлов;
  - `dara-service` — `catch_panic_layer`, хелперы безопасности (`constant_time_eq_str`);
  - `dara-mcp-server` — транспорт Streamable HTTP JSON-RPC 2.0 и discovery-документ;
  - `dara-rate-limit` — защита от перебора паролей и спама;
  - `dara-http-client` — безопасный HTTP-клиент;
  - `dara-sanitize` — санитизация и валидация внешних URL/строк.

---

## Глава 4. Хранение данных: PostgreSQL 18, `sqlx 0.9` и Node `pg`

### 4.1. Схема базы данных (12 таблиц)

Вся схема создаётся идемпотентно в [backend/src/db.rs](../../backend/src/db.rs) через `CREATE TABLE IF NOT EXISTS`:

| Группа | Таблицы | Что хранят |
| :--- | :--- | :--- |
| **Контент и афиша** | `venues`, `events`, `event_backups`, `articles`, `article_backups`, `site_texts` | Площадки с координатами (`lat`/`lon`), события (`jsonb payload` + индексируемые поля `slug`, `start_date`, `status`, `category`), статьи, снимки-бэкапы при правках, переопределения UI-текстов на 4 языках |
| **Участники и безопасность** | `members`, `identities`, `sessions`, `flows`, `applications`, `member_email_codes` | Профили участников и роли, привязанные внешние идентичности (Google), серверные сессии, временные OAuth-потоки (`state`/`nonce`/`code_verifier`), анкеты на вступление, одноразовые коды подтверждения email |

### 4.2. `sqlx 0.9` без OpenSSL

`sqlx` подключён со строгим набором фич: `["chrono", "json", "postgres", "runtime-tokio", "tls-rustls"]`. Использование **`rustls`** вместо `openssl`/`openssl-sys` закреплено на уровне политики в [backend/deny.toml](../../backend/deny.toml) — это упрощает кросс-сборку, устраняет зависимость от системной библиотеки OpenSSL и сокращает поверхность C-уязвимостей.

Для изоляции интеграционных и E2E-тестов `db.rs` поддерживает параметр `search_path` в `DATABASE_URL`: каждый тест работает в собственной схеме PostgreSQL и не затрагивает боевые данные.

### 4.3. Роль Node `pg` (`^8.23.1`)

Клиент `pg` используется **только вне продакшен-рантайма**:
- `db/seed.mjs` — загрузка начальных данных из `db/seed.json` (`npm run db:seed`).
- `server/db.ts` — чтение каталога событий, статей, площадок и текстов из PostgreSQL во время сборки SvelteKit (`npm run build`) и тестов.
- `tests/pg-test-helper.ts` — создание и очистка изолированных тестовых схем PostgreSQL.

---

## Глава 5. Криптография, аутентификация, почта и внешние интеграции

### 5.1. Криптографические крейты Rust

| Крейт | Роль в `gantclub.ee` |
| :--- | :--- |
| **`scrypt 0.12`** | Медленный memory-hard хеш пароля администратора (совместим с `crypto.scryptSync` в `scripts/set-admin-password.mjs`: 16-байтная случайная соль + 64-байтный ключ) |
| **`hmac 0.13` + `sha2 0.11`** | Подписи сессий, PKCE `code_challenge = BASE64URL(SHA256(code_verifier))`, хеширование одноразовых кодов |
| **`subtle 2`** | Сравнение секретов за константное время (`constant-time comparison`) против timing-атак |
| **`jsonwebtoken 12`** (`aws_lc_rs`, `use_pem`) | Проверка подписи `id_token` (RS256) по публичным ключам JWKS Google |
| **`rand 0.10`** | Криптостойкий генератор случайных токенов, `state`, `nonce`, `code_verifier` и OTP |
| **`hex 0.4` / `base64 0.23`** | Кодирование ключей, PKCE-челленджей и подписей |

### 5.2. Google OAuth 2.1 + PKCE (`backend/src/member/oauth.rs`)

Реализует вход через Gmail для участников клуба:
1. `start(...)` генерирует `state`, `nonce` и `code_verifier`, сохраняет поток в таблицу `flows` и отправляет пользователя на Google с `code_challenge_method=S256`.
2. `finish(...)` проверяет `state`, обменивает `code` + `code_verifier` на токены через `reqwest 0.13` (`rustls`), верифицирует `id_token` (подпись JWKS, `iss`, `aud`, `exp`, `nonce`, `email_verified`) и извлекает подтверждённый адрес (`verified_gmail`).
3. Подробнее см. [Пошаговую инструкцию по подключению входа через Google](google-login.md).

### 5.3. SMTP OTP (`lettre 0.11`) и синхронизация с Fienta (`reqwest 0.13`)

- **`lettre 0.11`** (`tokio1-rustls-tls`, `smtp-transport`, `builder`, `hostname`) в `backend/src/member/email.rs` отправляет одноразовые коды подтверждения почты (`normalize_email`, `start`, `verify`). В тестах отправщик подменяется параметром `custom_email_sender: Option<SendCodeFn>`.
- **`reqwest 0.13`** (`form`, `json`, `query`, `rustls`) обслуживает:
  - **`backend/src/fienta_sync.rs`** — фоновая (`spawn_background`) и ручная (`sync_now`) загрузка событий из Fienta API, парсинг времени в `Europe/Tallinn` (`parse_fienta_datetime_tallinn`), перевод HTML-описаний в абзацы (`html_to_paragraphs`), парсинг цен, классификация по 9 темам, очистка упоминаний юрлиц (`strip_legal_entities`), генерация безопасных слагов (`build_safe_slug`).
  - **`backend/src/member/fienta.rs`** — проверка доступности клубной карты (`plan_available`), формирование ссылки оплаты (`checkout_url`, `fienta_payment_url`) и чтение заказов (`fetch_orders`).
- **ImageMagick и WebP tools** устанавливаются в CI (`.github/workflows/ci.yml`) для проверки и конвертации изображений в форматы веб-доставки.

---

## Глава 6. AI-слой и поисковая видимость: MCP, Ollama, SEO и GEO

### 6.1. Model Context Protocol (`backend/src/mcp.rs`)

Через `dara-mcp-server` сайт выставляет стандартный JSON-RPC 2.0 Streamable HTTP эндпоинт `/api/mcp` и документ обнаружения `/.well-known/mcp.json`. Это позволяет ИИ-ассистентам читать афишу, статьи и календарь напрямую, а организатору (при наличии токена `MCP_ADMIN_TOKEN`) — безопасно обновлять тексты сайта и материалы через единый канал авторизации.

### 6.2. Инвентарь локальных LLM (`ollama.rs` + `/models/`)

Модуль [backend/src/ollama.rs](../../backend/src/ollama.rs) опрашивает локальный экземпляр Ollama по умолчанию на loopback-адресе (`OLLAMA_URL`, не открывая его наружу в интернет) и возвращает `LocalLlmCatalog`:
- список всех установленных моделей (`name`, `size_bytes`, `modified_at`, `family`, `parameter_size`, `quantization`, `context_length`, `capabilities`);
- состояние памяти: какие модели сейчас загружены (`running`), объём занятой `vram_bytes` и `runner`.

Страница `src/routes/models/+page.svelte` (при участии `src/lib/ollama.ts`) отображает этот инвентарь и помечена `noindex`, чтобы техническая страница не попадала в поисковый индекс и `sitemap.xml`.

### 6.3. SEO и GEO-инфраструктура сайта

| Технология / маршрут | Реализация | Назначение |
| :--- | :--- | :--- |
| `src/lib/components/PageMeta.svelte` | `<title>`, `<meta name="description">`, `canonical`, `hreflang` (`ru`/`en`/`et`/`uk` + `x-default`), Open Graph, JSON-LD | Расширенные сниппеты и мультиязычное индексирование |
| `src/routes/sitemap.xml/+server.ts` | `src/lib/sitemap.ts` | Каноническая XML-карта сайта (без `noindex`-страниц) |
| `src/routes/robots.txt/+server.ts` | SvelteKit static endpoint | Инструкции для поисковых и ИИ-краулеров |
| `src/routes/rss.xml/+server.ts` | `src/lib/ai-feeds.ts` | RSS 2.0 лента встреч и новостей |
| `src/routes/llms.txt/+server.ts` и `llms-full.txt/+server.ts` | `src/lib/ai-feeds.ts` | Машиночитаемые Markdown-сводки для LLM-агентов (GEO) |
| `scripts/indexnow.mjs` | Автозапуск в `scripts/atomic-build.mjs` | Мгновенное уведомление `api.indexnow.org` об URL из `sitemap.xml` (отключается через `INDEXNOW_DISABLE=1`) |

Подробнее о стратегии продвижения читайте в [Учебнике по SEO](seo-textbook.md).

---

## Глава 7. Сборка, безопасность HTML (CSP / Trusted Types), Caddy и `systemd`

### 7.1. Атомарная сборка (`scripts/atomic-build.mjs`)

Вместо перезаписи боевой папки `build/` на лету команда `npm run build` выполняет атомарный конвейер:
1. Создаёт изолированный каталог `releases/build-<timestamp>-<pid>`.
2. Запускает `vite build` с `BUILD_OUT_DIR=releases/build-<timestamp>-<pid>`.
3. Вызывает `externalizeBootstrap(releaseDir)` для выноса inline-скриптов.
4. Создаёт временный симлинк `.build-link-<stamp>` на новый релиз.
5. Атомарно заменяет `build` вызовом POSIX **`fs.rename(tempLink, buildLink)`** (никакого «промежуточного» состояния или 404 во время деплоя!).
6. При ошибке удаляет временный симлинк и сломанный каталог релиза, оставляя предыдущий сайт нетронутым.
7. Хранит последние 3 релиза (`keepReleases = 3`) для мгновенного отката.
8. Если `INDEXNOW_DISABLE !== '1'`, уведомляет IndexNow.

### 7.2. Вынос inline-гидратации (`scripts/externalize-bootstrap.mjs`)

Чтобы сайт работал со строгим **`Content-Security-Policy`** без `'unsafe-inline'` для скриптов, пост-обработчик проходит по всем `.html`-файлам релиза:
1. Находит inline bootstrap-скрипт SvelteKit (`__sveltekit_*`).
2. Добавляет маркер `data-sveltekit-root` к корневому контейнеру (чтобы скрипт работал без `document.currentScript`).
3. Добавляет политику **Trusted Types** (`window.trustedTypes.createPolicy("default", ...)`), если браузер её поддерживает.
4. Сохраняет код во внешний файл `/_app/immutable/entry/boot.<sha256_10>.js` и подключает `<link rel="modulepreload">` + `<script type="module" src="...">`.
5. **Контрольная проверка:** если в любом HTML остался inline `<script>` (кроме `<script type="application/ld+json">`), сборка завершается с ошибкой!

### 7.3. Caddy и `systemd`

- **Caddy** принимает внешний HTTPS-трафик (автоматический ACME/TLS, HTTP/2 и HTTP/3), отдаёт предсобранную статику из `build/` через `file_server`, выполняет постоянные `301`-редиректы со старых URL и WWW, отдаёт `404.html` со статусом `404`, проставляет заголовки безопасности (CSP, HSTS, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`) и проксирует API/админку/MCP на loopback-адрес backend (`127.0.0.1`, порт из env).
- **`systemd`** (`gantclub-admin.service`) запускает скомпилированный релизный бинарник `bin/gantclub-backend` с переменными окружения из защищённых `.env.admin` и `.env.members` (примеры без секретов — `.env.admin.example` и `.env.members.example`). См. также [Развёртывание](deployment.md).

---

## Глава 8. Формальная верификация: Bazel, Rattle и AnTT

Для критических финансовых и клубных правил одних unit-тестов недостаточно: они проверяют лишь выбранные примеры. В `gantclub.ee` бизнес-правила клубной карты и остатка билетов **математически доказаны для всех допустимых значений `i64`**.

### 8.1. Единый источник для Rust и Rattle ([backend/src/member/availability.rs](../../backend/src/member/availability.rs))

Контракты записаны прямо в комментариях `// rattle: ...` рядом с настоящим Rust-кодом:

```rust
pub fn ticket_in_stock(limit: Option<i64>, sold: i64, pending: i64) -> bool
// rattle: ensures stock {
// rattle:     result ≡ true ↔ (pos 0 ≤ℤ sold × pos 0 ≤ℤ pending ×
// rattle:         (elim limit [ None ↦ ⊤ | Some n ↦ sold +ℤ pending <ℤ n ]))
// rattle: }
{
    if sold < 0 || pending < 0 {
        return false;
    }
    match limit {
        Some(n) => i128::from(sold) + i128::from(pending) < i128::from(n),
        None => true,
    }
}

pub fn subscription_flags(period_end: i64, now: i64) -> (bool, bool)
// rattle: ensures active { result.0 ≡ true ↔ now <ℤ period_end }
// rattle: ensures renewable { result.1 ≡ true ↔ period_end ≤ℤ now +ℤ pos 604800 }
{
    let remaining = i128::from(period_end) - i128::from(now);
    (remaining > 0, remaining <= 7 * 86_400)
}
```
Обратите внимание на расширение до **`i128`**: это исключает целочисленное переполнение даже при `sold = i64::MAX` и `pending = i64::MAX`.

### 8.2. Сборка и проверка через Bazel + AnTT

- **[backend/BUILD.bazel](../../backend/BUILD.bazel)** через `genrule` (`availability_source`) добавляет директиву `#![total]` (гарантия тотальности / отсутствия расходимости) и разворачивает комментарии `// rattle: ` в файл `availability.rt`, который проверяется правилом `rattle_library(name = "availability", ...)`.
- **[backend/proofs/Lib.antt](../../backend/proofs/Lib.antt)** явно требует три теоремы (чтобы случайное удаление комментария-контракта не прошло незамеченным):
  - `ticket_in_stock-returns-clause-stock-goal`
  - `subscription_flags-returns-clause-active-goal`
  - `subscription_flags-returns-clause-renewable-goal`
- Запуск выполняется через [scripts/check-rattle.sh](../../scripts/check-rattle.sh) (`npm run test:rattle`), а в GitHub Actions для этого предусмотрена отдельная джоба `rattle` в `.github/workflows/ci.yml`.

---

## Глава 9. Тестирование, 3-слойный BDD, покрытие 100% и бенчмарки

### 9.1. Модульное и компонентное тестирование (Node.js + `happy-dom 21`)

- Встроенный раннер `node --test` с флагом `--experimental-test-coverage` проверяет жёсткий порог **`100% lines / 100% branches / 100% functions`** (`npm run test:coverage`) по `src/**`, `server/public/**`, `server/db.ts`, `scripts/**` и `db/seed.mjs`.
- `happy-dom` (`^21.0.4`) эмулирует браузерный DOM для быстрых компонентных тестов Svelte (`tests/svelte/components.test.ts`).

### 9.2. Трёхслойный BDD на Gherkin (`features/*.feature`)

Одни и те же спецификации на языке Gherkin (`backend_club_api.feature`, `browser_e2e.feature`, `events_and_archive.feature`, `holiday_effects.feature`, `member_account.feature`, `navigation_i18n_and_content.feature`, `venues_map.feature`) прогоняются на **трёх уровнях**:
1. **Svelte / DOM (`npm run test:bdd`)** — `tests/bdd/run-svelte-bdd.test.ts` (порог покрытия `100/100/100` по `src/**/*.svelte`!).
2. **Rust backend (`npm run test:bdd:rust`)** — `backend/tests/bdd.rs`.
3. **Реальный браузер Chromium (`npm run test:bdd:e2e`)** — `tests/e2e/test_bdd_browser.py` (Python + `pytest` + `Playwright`).

### 9.3. Тестирование Rust и порог `cargo-llvm-cov`

- `wiremock 0.6` — локальный mock HTTP-сервер для детерминированной проверки Fienta API, Google OAuth и Ollama.
- `rsa 0.10` — генерация тестовых ключей RSA и подпись поддельных/валидных JWT/JWKS в тестах `oauth.rs`.
- `tempfile 3` — изолированные временные каталоги для проверок загрузки файлов и конфигов.
- **Гейт покрытия в CI (`.github/workflows/ci.yml`):**
  `cargo llvm-cov --locked --manifest-path backend/Cargo.toml --fail-under-lines 100 --fail-under-regions 99.9 --fail-under-functions 100`.

### 9.4. End-to-End (Python 3.12 + `pytest` + `Playwright`)

Набор `tests/e2e/` (`test_public_site.py`, `test_admin_editor.py`, `test_member_form.py`, `test_member_admin.py`, `test_articles_mcp.py`, `test_event_meta_links.py`, `test_bdd_browser.py`, `test_admin_editor_head_repro.py`) запускает настоящий Chromium и изолированный экземпляр Rust-сервера, проверяя рендеринг, навигацию, формы, админку и MCP.

### 9.5. Бенчмарки производительности

- **Rust (`criterion 0.8`)** — `backend/benches/core.rs` и `backend/benches/catalog_and_member.rs` (`npm run bench:rust`, `npm run bench:rust:quick`).
- **Frontend / Svelte 5 SSR** — [benchmarks/bench-frontend.ts](../../benchmarks/bench-frontend.ts) (`npm run bench`, `npm run bench:quick`).
- В CI запускается отдельный workflow `.github/workflows/benchmarks.yml`, выводящий сводку прямо в `$GITHUB_STEP_SUMMARY`.

---

## Глава 10. Безопасность, статический анализ и GitHub Actions CI/CD

### 10.1. Четыре workflow в `.github/workflows/`

| Workflow | Триггеры | Что проверяет |
| :--- | :--- | :--- |
| **`ci.yml`** | push/PR в `main`, manual | `rattle` (формальные доказательства), `rust` (`rustfmt`, `clippy`, `llvm-cov` 100/99.9/100, doc tests, benches, release build, Playwright E2E для Rust), `svelte` (`check`, `test:svelte`, `test:bdd`, `bench:quick`, `test:coverage` 100/100/100, `build`, `security:build`) |
| **`security.yml`** | push/PR в `main`, cron еженедельно (`17 4 * * 1`), manual | `Gitleaks 8.30.1` (вся история Git + рабочее дерево), `cargo-audit`, `cargo-deny`, `npm audit`, ESLint, `security:static`, `Ruff`, `Bandit`, `ShellCheck`, `CodeQL` (`actions`, `javascript-typescript`, `python`) |
| **`lint.yml`** | push в любую ветку, PR в `main`, manual | `actionlint 1.7.12`, `yamllint 1.38.0 --strict .github`, `ShellCheck`, `ESLint`, `Ruff 0.17.8`, `Bandit 1.9.4` |
| **`benchmarks.yml`** | push/PR в `main`, manual | Быстрый прогон `criterion` и `benchmarks/bench-frontend.ts --markdown` |

### 10.2. Политика линтеров и сканеров

- **ESLint 10 ([eslint.config.js](../../eslint.config.js))**: `@eslint/js`, `typescript-eslint`, `eslint-plugin-svelte`; жёсткий запрет `svelte/no-at-html-tags`, `no-eval`, `no-implied-eval`, `no-new-func`, `no-script-url`, `document.write`, `insertAdjacentHTML`, присваиваний `innerHTML`/`outerHTML`.
- **`cargo-deny` ([backend/deny.toml](../../backend/deny.toml))**: запрещены `yanked`-крейты, wildcard-версии, неизвестные реестры/git-источники (разрешён только `crates.io` и `https://github.com/stden/dara.git`), явно **запрещены `openssl` и `openssl-sys`**, проверены лицензии (allowlist).
- **`Gitleaks 8.30.1` (`.gitleaks.toml`)**: сканирование рабочей директории и всей истории Git с маскированием (`--redact`).
- **Python SAST (`Ruff` + `Bandit`)**: проверка безопасности E2E-тестов в `tests/e2e` по правилам `.bandit.yaml`.
- **Кастомный аудитор [scripts/check-security.mjs](../../scripts/check-security.mjs)** (и оркестратор [scripts/security-check.sh](../../scripts/security-check.sh)):
  - `npm run security:static` — аудит исходников, прав workflow, `.gitignore`, Rust-линтов.
  - `npm run security:build` — дополнительная проверка сгенерированного HTML в `build/`.
  - `npm run security:headers` — проверка живых HTTPS-заголовков на `https://gantclub.ee`.

Подробнее обо всех классах атак и регламентах см. [Типы веб-атак](web-attacks.md) и [Безопасность](security.md).

---

## Глава 11. Шпаргалка команд и чек-лист онбординга разработчика

### 11.1. Основные команды

| Задача | Команда |
| :--- | :--- |
| Локальный фронтенд (dev) | `npm run dev` |
| Локальный Rust-сервер | `npm run admin` |
| Заполнение PostgreSQL | `npm run db:seed` |
| Проверка типов Svelte + TS | `npm run check` |
| Линтер JS/TS/Svelte (0 warnings) | `npm run lint` |
| Атомарная продакшен-сборка | `npm run build` |
| Покрытие JS/TS/скриптов (100/100/100) | `npm run test:coverage` |
| Компонентные тесты Svelte | `npm run test:svelte` |
| BDD (Svelte / Rust / Browser) | `npm run test:bdd` · `npm run test:bdd:rust` · `npm run test:bdd:e2e` |
| Все E2E-тесты Playwright | `npm run test:e2e` |
| Покрытие Rust | `cargo llvm-cov --locked --manifest-path backend/Cargo.toml --summary-only` |
| Формальная верификация Rattle | `npm run test:rattle` |
| Бенчмарки (фронтенд / Rust) | `npm run bench:quick` · `npm run bench:rust:quick` |
| Полная локальная проверка безопасности | `npm run security` |
| Статический аудит / аудит сборки / заголовки | `npm run security:static` · `npm run security:build` · `npm run security:headers` |
| Аудит зависимостей | `npm run security:audit` |

### 11.2. Чек-лист первого запуска у нового разработчика

1. **Установить инструменты:** Node.js `>=24` (или `^22.18`), Rust stable (`rustfmt`, `clippy`, `llvm-tools-preview`), PostgreSQL 18, Python 3.12 + `pytest` + `playwright` (+ опционально `gitleaks`, `cargo-audit`, `cargo-deny`, `ruff`, `bandit`, `shellcheck`, `bazel` + `RATTLE_DIR`).
2. **Установить зависимости:** `npm ci`.
3. **Настроить окружение:** скопировать `.env.admin.example` → `.env.admin` и `.env.members.example` → `.env.members`, задать `DATABASE_URL` и локальный пароль админа через `node scripts/set-admin-password.mjs`.
4. **Наполнить БД:** `npm run db:seed`.
5. **Запустить проверку перед первым PR:**
   `npm run check && npm run lint && npm run security:static && npm run test:svelte && npm run test:bdd`.
6. **Не коммитить секреты и личные файлы:** `.env*`, `AGENTS.md`, `bin/`, `releases/`, `build/`. Перед пушем обязательно прогнать `gitleaks dir --config .gitleaks.toml .`.

---

*Связанная документация в репозитории:*
- [Архитектура GANT Club](architecture.md)
- [Алгоритмы и технологии (с ER-диаграммами)](algorithms-and-tech.md)
- [Учебник по современным веб-технологиям (общий курс)](modern-web-technologies-textbook.md)
- [Учебник по техническому, контентному и AI SEO](seo-textbook.md)
- [Энциклопедия веб-атак](web-attacks.md)
- [Руководство по безопасности](security.md)
- [Развёртывание на сервере](deployment.md)
