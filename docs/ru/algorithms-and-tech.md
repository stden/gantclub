[English](../../README.md) | [Архитектура](architecture.md) | **Алгоритмы, принципы и технологии**

# Алгоритмы, принципы и технологии GANT Club

Полное инженерное описание устройства сайта и платформы дискуссионного клуба **GantClub.ee** (Таллинн): архитектурные принципы, технологический стек, схема PostgreSQL, криптографические и защитные алгоритмы, конвейеры синхронизации и атомарной сборки, формальная верификация на Rattle/AnTT, клиентские алгоритмы, MCP API и инженерия качества.

## Содержание

1. [Архитектурные принципы и инженерная философия](#1-архитектурные-принципы-и-инженерная-философия)
2. [Технологический стек](#2-технологический-стек)
3. [Схема данных PostgreSQL и алгоритмы хранения](#3-схема-данных-postgresql-и-алгоритмы-хранения)
4. [Алгоритмы безопасности, криптографии и аутентификации](#4-алгоритмы-безопасности-криптографии-и-аутентификации)
5. [Синхронизация контента, парсинг и атомарная сборка](#5-синхронизация-контента-парсинг-и-атомарная-сборка)
6. [Алгоритмы клубной карты и формальная верификация (Rattle / AnTT)](#6-алгоритмы-клубной-карты-и-формальная-верификация-rattle--antt)
7. [Клиентские алгоритмы: время Таллинна, i18n, SEO/GEO, карта и эффекты](#7-клиентские-алгоритмы-время-таллинна-i18n-seogeo-карта-и-эффекты)
8. [MCP API и интеграция локальных LLM (Ollama)](#8-mcp-api-и-интеграция-локальных-llm-ollama)
9. [Инженерия качества: тестирование, 3-слойный BDD, бенчмарки и CI/CD](#9-инженерия-качества-тестирование-3-слойный-bdd-бенчмарки-и-cicd)

---

## 1. Архитектурные принципы и инженерная философия

Проект построен вокруг семи базовых принципов, которые проверяются автоматически на уровне компилятора, тестов, формальных доказательств и CI:

| Принцип | Реализация в репозитории | Что даёт на практике |
| --- | --- | --- |
| **Ноль Node.js в production** | Вся живая серверная логика скомпилирована в единый бинарник `gantclub-backend` (`systemd`-юнит `gantclub-admin.service`, loopback `127.0.0.1`). SvelteKit (`@sveltejs/adapter-static`) работает **только** при сборке и отдаёт статический HTML через Caddy. | Минимальное потребление памяти, отсутствие runtime-поверхности атак Node.js/npm в production, быстрая раздача HTTP/2–3. |
| **Безопасность памяти на уровне компилятора** | В [backend/Cargo.toml](../../backend/Cargo.toml) заданы `[lints.rust] unsafe_code = "forbid"` и `[lints.clippy] all/dbg_macro/todo/unimplemented = "deny"`. | Запрет `unsafe`-кода, панических заглушек и предупреждений Clippy на этапе сборки. |
| **Единый источник правды (Single Source of Truth)** | Каталог событий, площадок, статей и UI-текстов хранится в PostgreSQL; из него одновременно строятся HTML-страницы, карточки, `sitemap.xml`, `rss.xml`, `llms.txt`, `llms-full.txt`, JSON-LD и ответы MCP API. | Нулевая рассинхронизация между сайтом, поисковиками, ИИ-агентами и календарём. |
| **Атомарная публикация без простоя (Zero-Downtime)** | [scripts/atomic-build.mjs](../../scripts/atomic-build.mjs) собирает новый релиз в `releases/build-<ts>-<pid>`, подготавливает временный симлинк и переключает `build` атомарным системным вызовом POSIX `rename()`. | Caddy никогда не отдаёт частично собранный HTML, 404 или смешанные чанки во время пересборки. |
| **Эшелонированная защита (Defense-in-Depth)** | Комбинация `scrypt`, `HMAC-SHA256`, `subtle::ConstantTimeEq`, PKCE `S256` + JWKS, атомарного SQL-лимитера для Email OTP, жёсткого `CSP script-src 'self'` (без inline executable `<script>`), SSRF-ограничений и ресурсных лимитов ImageMagick. | Компрометация одного слоя не даёт злоумышленнику прямого доступа к данным или сессиям. |
| **100% покрытие + формальные доказательства** | Пороги покрытия в CI: **100% / 99.9% / 100%** (Rust) и **100% / 100% / 100%** (JS/TS/Svelte), единые BDD-сценарии на 3 слоях и формальная проверка правил клубной карты через **Rattle / AnTT**. | Регрессии и арифметические переполнения выявляются до выкладки. |
| **Переиспользуемые крейты `dara`** | Общие примитивы конфигурации, HTTP-клиента, MCP-сервера, rate limiting и санитизации вынесены в общий репозиторий [`dara`](https://github.com/stden/dara) и зафиксированы точным commit-хешем `rev`. | Предсказуемые сборки (`Cargo.lock` + `--locked`) и отсутствие дублирования критичного кода. |

---

## 2. Технологический стек

![Технологический стек GANT Club](../images/tech-stack-ru.svg)

### 2.1. Периметр, сборка и клиентская часть

| Слой | Технологии | Назначение |
| --- | --- | --- |
| **Edge / Reverse Proxy** | Caddy (TLS, HTTP/2–3, `zstd`/`gzip`, `file_server`) | Терминация TLS, раздача статики из симлинка `build/`, проксирование `/admin/*`, `/api/*`, `/.well-known/mcp.json` на loopback-адрес backend (`127.0.0.1`, порт из env). |
| **SSG-фреймворк** | SvelteKit 3 (`@sveltejs/kit` `^3.7.0`), Svelte 5 (`^5.63.0`), `@sveltejs/adapter-static` (`^4.0.2`) | Пререндер страниц на RU / EN / ET / UK, тематических хабов, новостей, статей и фидов. |
| **Язык и сборщик** | TypeScript `~6.0.3`, Vite 8 (`^8.4.6`), Node.js `^22.18 \|\| >=24` | Строгая типизация (`svelte-check`), сборка статического бандла в изолированный каталог релиза. |
| **UI и медиа** | `@lucide/svelte`, `@fontsource/{golos-text,manrope,playfair-display}`, `leaflet` `^1.9.4` | Локальные веб-шрифты (без сторонних CDN), SVG-иконки, ленивая интерактивная карта площадок Таллинна. |
| **Пост-обработка** | `scripts/atomic-build.mjs`, `scripts/externalize-bootstrap.mjs`, `scripts/indexnow.mjs` | Атомарное переключение релиза, вынос inline-гидратации во внешние файлы с SHA-256 именем, уведомление IndexNow. |

### 2.2. Серверная часть (Rust)

| Категория | Крейты / компоненты | Роль в `gantclub-backend` |
| --- | --- | --- |
| **HTTP и асинхронность** | `axum 0.8`, `tokio`, `tower 0.5`, `tower-http 0.7`, `http 1` | Объединённый роутер админки, личных кабинетов и MCP; лимиты тела запроса; graceful shutdown. |
| **База данных** | `sqlx 0.9` (`postgres`, `tls-rustls`, `chrono`, `json`, `runtime-tokio`) | Асинхронный пул PostgreSQL 18, параметризованные запросы, TLS без OpenSSL. |
| **Криптография и Auth** | `scrypt 0.12`, `hmac 0.13`, `sha2 0.11`, `subtle 2`, `jsonwebtoken 12` (`aws_lc_rs`), `rand 0.10`, `hex`, `base64` | Хеширование паролей, подписи сессий, constant-time сравнения, PKCE `S256`, проверка JWKS RS256. |
| **Сеть, почта и парсинг** | `reqwest 0.13` (`rustls`), `lettre 0.11` (`tokio1-rustls-tls`), `scraper 0.29`, `regex 1`, `url 2`, `chrono-tz 0.10` | Запросы к Fienta и OAuth-провайдерам, отправка OTP через SMTP TLS/STARTTLS, очистка HTML, таймзона `Europe/Tallinn`. |
| **Сериализация и ошибки** | `serde 1`, `serde_json 1`, `thiserror 2`, `tracing 0.1`, `uuid 1` | Строгая валидация JSONB-полезных нагрузок, структурированное логирование, UUID-идентификаторы. |
| **Библиотеки `dara`** | `dara-config`, `dara-service`, `dara-mcp-server`, `dara-rate-limit`, `dara-http-client`, `dara-sanitize` | Конфигурация `.env`, `constant_time_eq_str`, Streamable HTTP MCP-сервер, rate limiter, безопасный HTTP-клиент, валидация URL. |

### 2.3. Верификация, безопасность и производительность

- **Формальные доказательства:** `Bazel` ([backend/BUILD.bazel](../../backend/BUILD.bazel)), `Rattle`, `AnTT` ([backend/proofs/Lib.antt](../../backend/proofs/Lib.antt)).
- **Тестирование:** встроенный `node --test` + `happy-dom`, `cargo llvm-cov`, `wiremock`, `rsa`, `tempfile`, `pytest` + `playwright` (Chromium).
- **Бенчмарки:** `criterion 0.8` (`core`, `catalog_and_member`) и [benchmarks/bench-frontend.ts](../../benchmarks/bench-frontend.ts).
- **Безопасность и линтинг:** `Gitleaks`, `cargo-audit`, `cargo-deny`, `npm audit`, `ESLint 10` (`eslint-plugin-svelte`, `typescript-eslint`), `Ruff` (включая правила `S`), `Bandit`, `ShellCheck`, `actionlint`, `yamllint`, `CodeQL`, собственный аудитор [scripts/check-security.mjs](../../scripts/check-security.mjs).

---

## 3. Схема данных PostgreSQL и алгоритмы хранения

Инициализация схемы в [backend/src/db.rs](../../backend/src/db.rs) **идемпотентна** (`CREATE TABLE IF NOT EXISTS`, `CREATE INDEX IF NOT EXISTS`, `ALTER TABLE ... ADD COLUMN IF NOT EXISTS`). При подключении функция `extract_search_path()` читает параметр `search_path` из `DATABASE_URL` (позволяет изолировать тесты по схемам без вмешательства в боевые данные).

### 3.1. ER-диаграмма базы данных (12 таблиц)

```mermaid
erDiagram
    venues {
        integer position PK
        text name
        text street_address
        text postal_code
        text district
        double lat
        double lon
    }
    events {
        text id PK
        text slug UK
        integer position
        text start_date
        text end_date
        text status
        text category
        jsonb payload
        timestamptz updated_at
    }
    event_backups {
        text filename PK
        timestamptz created_at
        jsonb payload
        integer size_bytes
    }
    articles {
        text id PK
        text slug UK
        integer position
        text kind "article | news"
        text status "published | draft"
        text published_at
        jsonb payload
        timestamptz updated_at
    }
    article_backups {
        text filename PK
        timestamptz created_at
        jsonb payload
        integer size_bytes
    }
    members {
        text email PK
        text id UK
        jsonb profile
        bigint updated
        text role "member | admin"
    }
    identities {
        text provider PK
        text subject PK
        text email FK
    }
    sessions {
        text token PK
        text email FK
        bigint expires
    }
    flows {
        text token PK
        jsonb data
        bigint expires
    }
    applications {
        text email PK
        jsonb profile
        bigint updated
        text access_hash
        text session_hash UK
        bigint expires
    }
    member_email_codes {
        bytea binding_hash PK
        bytea code_hash
        text email
        bigint issued_at
        integer attempts
    }
    site_texts {
        text key PK
        text ru
        text en
        text et
        text uk
        timestamptz updated_at
    }

    members ||--o{ identities : "OAuth-привязки (ON DELETE CASCADE)"
    members ||--o{ sessions : "активные сессии (ON DELETE CASCADE)"
```

### 3.2. Алгоритмы целостности, версионирования и работы с медиа ([backend/src/store.rs](../../backend/src/store.rs))

1. **Потоковое версионирование каталога (`compute_catalog_version`):**
   - Вместо загрузки всего JSON в память используется адаптер `Sha256Writer(Sha256)` с реализацией `std::io::Write`.
   - `serde_json::to_writer` потоково скармливает сериализованные `venues`/`events` или `articles` в хешер SHA-256.
   - Версия каталога — первые 16 hex-символов дайджеста (`full_hex[..16]`). Используется для оптимистической синхронизации и кэширования в админке.
2. **Ротация резервных копий:**
   - Каждое сохранение создаёт снимок `events-YYYY-MM-DDTHH-MM-SS-mmmZ.json` (или `articles-...`) в `event_backups` / `article_backups`.
   - Имена файлов строго валидируются регулярными выражениями `EVENTS_BACKUP_RE` / `ARTICLES_BACKUP_RE` (защита от path traversal и некорректных имён).
   - Лимит хранения: **`MAX_BACKUPS = 30`** последних снимков на сущность.
3. **Загрузка изображений и песочница ImageMagick (`magick_convert_cmd`):**
   - Принимаются только data-URI форматы `jpeg`, `jpg`, `png`, `webp`, `avif` с максимальным размером **`MAX_UPLOAD_BYTES = 8 MiB`**.
   - Конвертация в WebP запускается через `/usr/bin/magick` (или `convert`) с жёсткими аппаратными ограничениями, защищающими от image-bomb DoS-атак:
     - `-limit memory 256MiB`
     - `-limit map 512MiB`
     - `-limit area 64MP`
     - `-limit time 15`
4. **Сборка мусора осиротевших WebP (`prune_orphans`):**
   - Периодически проверяет файлы обложек, на которые не ссылается ни одно событие.
   - Используется период отсрочки **`DEFAULT_ORPHAN_GRACE = 3600 с` (1 час)**, чтобы не удалить свежую картинку, загруженную в ещё не сохранённом черновике.

---

## 4. Алгоритмы безопасности, криптографии и аутентификации

![Контуры безопасности и криптографии GANT Club](../images/auth-security-flow-ru.svg)

### 4.1. Аутентификация администратора ([backend/src/auth.rs](../../backend/src/auth.rs))

- **Хеширование пароля (`verify_password`):** совместимо с форматом Node.js `crypto.scryptSync(password, salt, 64)` → `<salt>:<hex>`.
  - Параметры: $N = 16384$ (`log_n = 14`), $r = 8$, $p = 1$.
  - Важная деталь совместимости: hex-строка `salt` передаётся как UTF-8 байты (не декодируется из hex), как это делает Node.js.
  - Сравнение ожидаемого и вычисленного дайджеста выполняется за постоянное время (`subtle::ConstantTimeEq`).
- **Сравнение имени пользователя (`verify_username`):** `dara_service::constant_time_eq_str` (скрывает длину через SHA-256).
- **Токен сессии (`sign_session` / `verify_session`):**
  - Формат: `BASE64URL({"u": username, "exp": epoch_ms}).BASE64URL(HMAC_SHA256(payload_b64, secret))`.
  - Cookie: `gant_admin_session`, срок жизни **`SESSION_TTL_SEC = 604 800 с` (7 дней)**.
  - Подпись сверяется через `ConstantTimeEq`; отклоняются пустой логин, невалидный base64/JSON и просроченные токены.
- **Ограничение частоты попыток (`new_login_limiter`):** `KeyedRateLimiter` из `dara-rate-limit` — **10 попыток за 15 минут на IP**.
- **CSRF-защита (`check_csrf` в [backend/src/admin_http.rs](../../backend/src/admin_http.rs)):** проверка заголовков `Origin` / `Referer` на всех мутирующих запросах админки.

### 4.2. OAuth 2.0 / OIDC с PKCE `S256` и JWKS ([backend/src/member/oauth.rs](../../backend/src/member/oauth.rs))

Поддерживаются **Google (Gmail)**, **Facebook** и **Telegram** (`https://oauth.telegram.org`). Эфемерное состояние авторизации хранится в таблице `flows` с TTL **`FLOW_SECONDS = 600 с`**, а успешная сессия участника — в `sessions` с TTL **`SESSION_SECONDS = 30 × 86 400 с` (30 дней)** (в БД записывается только `SHA-256(token)`).

```mermaid
sequenceDiagram
    actor U as Пользователь
    participant R as Rust backend (/api/member/*)
    participant DB as PostgreSQL (flows, sessions)
    participant P as OAuth / OIDC провайдер

    U->>R: Запрос входа (Google / Facebook / Telegram)
    R->>R: Генерация state, nonce, PKCE verifier
    R->>R: code_challenge = BASE64URL(SHA256(verifier))
    R->>DB: INSERT flows (TTL 600 с)
    R-->>U: Редирект на authorization endpoint (method=S256)
    U->>P: Подтверждение входа
    P-->>U: Callback с code и state
    U->>R: Передача code + state
    R->>DB: Чтение и однократное удаление flow
    R->>P: Обмен code + code_verifier на токены
    P-->>R: id_token / access_token
    R->>P: Получение и кэш JWKS
    R->>R: Проверка RS256-подписи, iss, aud, exp, nonce
    alt Сторонний email на Google-аккаунте
        R-->>U: Требуется дополнительный Email OTP
    else Подтверждённая личность
        R->>DB: UPSERT members/identities, INSERT sessions (SHA-256)
        R-->>U: HttpOnly session cookie (TTL 30 дней)
    end
```

### 4.3. Беспарольный Email OTP ([backend/src/member/email.rs](../../backend/src/member/email.rs))

Протокол исключает хранение одноразовых кодов в открытом виде и защищён от гонок на уровне SQL:

1. **Строгая нормализация (`normalize_email`):**
   - Блокировка `\r` и `\n` (защита от SMTP-инъекции заголовков).
   - Длина ≤ 254 байта, только печатный ASCII (`0x21..=0x7e`).
   - Проверка `local` (≤ 64, без двойных точек и точек по краям), меток домена (≤ 63) и TLD (буквы ≥ 2 или Punycode `xn--...`).
   - Приведение к нижнему регистру.
2. **Атомарный rate limit в PostgreSQL:**
   - Автоматическая очистка записей старше 60 минут.
   - Условный `INSERT ... SELECT ... WHERE NOT EXISTS (...) AND (SELECT COUNT(*) ...) < 6`: не чаще **1 кода в минуту** и не более **6 кодов в час** на адрес.
3. **Криптографическая привязка:**
   - Первичный ключ записи: `binding_hash = SHA-256(binding)`.
   - 6-значный код генерируется CSPRNG (`rand::rng().random_range(0..1_000_000)`), отправляется по SMTP через `lettre` (`relay` на порту `465` или `starttls_relay` на `587`) и сохраняется **только** как `code_hash = HMAC-SHA256(binding, code)`.
4. **Однократное атомарное погашение (`verify`):**
   - Один запрос `UPDATE member_email_codes SET attempts = attempts + 1, code_hash = CASE WHEN code_hash = $1 THEN NULL ELSE code_hash END WHERE binding_hash = $2 AND code_hash IS NOT NULL AND attempts < 5 AND issued_at > $3`.
   - Срок действия кода — **10 минут**, максимум **5 попыток**, повторное использование невозможно.

### 4.4. Заявки (временный код) и строгий CSP статики

- **Временные анкеты (`applications`):** до подтверждения аккаунта через OAuth или Email OTP заявителю выдаётся персональный код; в БД хранятся только его хеш (`access_hash`) и хеш сессии (`session_hash`).
- **Вынос inline-скриптов гидратации ([scripts/externalize-bootstrap.mjs](../../scripts/externalize-bootstrap.mjs)):**
  - SvelteKit при пререндере вставляет inline `<script>{ __sveltekit_xxx = ... }</script>`.
  - Пост-процессор извлекает этот блок, переписывает локальное обращение на `window.__sveltekit_xxx` и `document.querySelector("[data-sveltekit-root]")`, сохраняет в `_app/immutable/entry/boot.<sha256>.js` и подключает с `defer` (обработка пачками по 16 файлов).
  - Результат: сайт полностью совместим с жёсткой политикой **`script-src 'self'`** без `'unsafe-inline'`.
- **Автоматический аудит безопасности ([scripts/check-security.mjs](../../scripts/check-security.mjs)):**
  - В исходниках запрещены: `eval()`, `new Function()`, `.innerHTML`, `.outerHTML`, `insertAdjacentHTML()`, `document.write()`, `javascript:` URI.
  - В готовой сборке `build/` запрещены: любые executable inline `<script>` (кроме `application/ld+json`), inline-обработчики `on*=`, небезопасные URI-атрибуты, ссылки `target="_blank"` без `rel="noopener"`, а также файлы `.env`, `.env.*`, `.git`, `AGENTS.md`, `.map`, `.pem`, `.key`.
  - Проверяется наличие обязательных паттернов в `.gitignore`: `.env`, `.env.*`, `.members/`, `AGENTS.md`, `*.local`.

---

## 5. Синхронизация контента, парсинг и атомарная сборка

![Конвейер синхронизации Fienta и атомарной сборки](../images/fienta-build-pipeline-ru.svg)

### 5.1. Автосинхронизация с Fienta ([backend/src/fienta_sync.rs](../../backend/src/fienta_sync.rs))

Фоновый воркер запускается каждые **`DEFAULT_SYNC_INTERVAL_SECS = 900 с` (15 минут)** (минимум `MIN_SYNC_INTERVAL_SECS = 60 с`) либо вручную через `/api/admin/fienta-sync`:

1. **Опрос трёх локалей:** запрашивает Public Events API Fienta отдельно для `RU`, `ET` и `EN` и объединяет записи по `series_id` / `fienta_id`.
2. **Фильтрация служебных позиций:** отсеиваются записи длиннее **`MAX_EVENT_DURATION_DAYS = 14`** дней и позиции, содержащие ключевые слова: `donate`, `vip cub card`, `vip club card`, `club card`, `клубная карта`, `пожертвован`, `абонемент`.
3. **Очистка HTML и текста:**
   - `html_to_paragraphs()` через `scraper` извлекает чистые абзацы (не более **`MAX_PARAGRAPHS = 12`**).
   - `summarize_paragraphs()` формирует краткое описание до **`MAX_SUMMARY_CHARS = 320`** символов.
   - `strip_legal_entities()` очищает названия площадок от юридических суффиксов.
4. **Unicode-безопасный разбор цены (`parse_fienta_price` / `build_ticket_offer`):**
   - Возвращает `Option<TicketOffer>`: нераспознанные ненулевые строки цен (например, арабско-индийские цифры) **не** сохраняются ошибочно как `0.0` (бесплатно), тогда как явные бесплатные билеты сохраняются с `0.0`.
5. **Классификация тем (`classify_event_topic`):**
   - Девять целевых категорий: *Психология и саморазвитие*, *Культура и искусство*, *Бизнес, карьера и финансы*, *Отношения и семья*, *Общество и открытые дискуссии*, *Путешествия и релокация*, *Вечеринки и клубные встречи*, *Технологии и наука*, *Игры и импровизация*.
   - Сначала применяются приоритетные regex-правила (`TOPIC_RULES`), затем fallback на категории Fienta (`music`/`party`, `theatre`/`art`/`culture`, `business`, `psychology`/`spirituality`), и по умолчанию `SocietyClub`.
6. **Обложки и безопасные slug:**
   - Скачивание обложек с лимитом **`MAX_COVER_BYTES = 8 MiB`** и конвертацией в WebP.
   - `build_safe_slug()` гарантирует уникальность относительно `used: &HashSet<String>`.
   - Даты нормализуются в `Europe/Tallinn` (`parse_fienta_datetime_tallinn()`).

### 5.2. Парсер русских анонсов ([backend/src/announcement.rs](../../backend/src/announcement.rs))

Инструмент `parse_announcement` (доступен и в админке, и через MCP API) превращает свободный текст поста из Telegram/соцсетей в структурированный черновик события:

- **Очистка трекинга (`clean_tracking_url`):** удаляет `utm_*` и прочие трекинговые query-параметры из ссылок.
- **Нормализация регистра (`to_sentence_case_if_shouty`):** переводит «кричащие» заголовки В ВЕРХНЕМ РЕГИСТРЕ в нормальный регистр предложения.
- **Извлечение дат, ссылок и площадок:** распознаёт русские названия месяцев (`ru_month_number`), конвертирует в ISO `Europe/Tallinn`, извлекает markdown-ссылки и URL регистрации, сопоставляет адрес с пресетами площадок (`match_venue`), разбивает инлайн-буллеты (`split_inline_bullets`) и определяет категорию (`infer_category`).
- **Транслитерация slug (`slugify_russian` в [backend/src/models.rs](../../backend/src/models.rs)):** переводит кириллицу в ASCII (`ё→yo`, `ж→zh`, `щ→shch`, `ъ/ь→""`, длина до 64 символов) со схлопыванием повторяющихся дефисов.

### 5.3. Атомарная пересборка и IndexNow ([scripts/atomic-build.mjs](../../scripts/atomic-build.mjs), [scripts/indexnow.mjs](../../scripts/indexnow.mjs))

```mermaid
sequenceDiagram
    participant S as Rust backend / CI
    participant B as atomic-build.mjs
    participant V as Vite / SvelteKit
    participant FS as Файловая система
    participant C as Caddy (file_server)
    participant I as IndexNow API

    S->>B: Запуск (таймаут 300 с)
    B->>V: vite build → BUILD_OUT_DIR=releases/build-<ts>-<pid>
    V-->>B: Статический HTML, CSS, JS, фиды
    B->>FS: externalize-bootstrap.mjs (boot.<sha256>.js)
    B->>FS: symlink("releases/build-<ts>-<pid>", ".build-link-<stamp>")
    B->>FS: POSIX rename(".build-link-<stamp>", "build")
    Note over C,FS: Мгновенное атомарное переключение без 404/500
    B->>FS: Ротация каталога releases/ (keepReleases = 3)
    opt INDEXNOW_DISABLE != "1"
        B->>I: POST sitemap.xml URLs (host, key, keyLocation, urlList)
    end
```

---

## 6. Алгоритмы клубной карты и формальная верификация (Rattle / AnTT)

![Расчёт клубной карты и формальная верификация Rattle / AnTT](../images/membership-rattle-ru.svg)

### 6.1. Расчёт подписки по календарным месяцам Таллинна ([backend/src/member/access.rs](../../backend/src/member/access.rs))

Поддерживаются два тарифа (константы в [backend/src/member/fienta.rs](../../backend/src/member/fienta.rs)):
- Актуальный тариф: **45 € за 12 месяцев** (`CLUB_PLAN_AMOUNT_CENTS = 4_500`, `CLUB_PLAN_MONTHS = 12`).
- Исторический (legacy) тариф: **20 € за 6 месяцев** (`LEGACY_PLAN_AMOUNT_CENTS = 2_000`, `LEGACY_PLAN_MONTHS = 6`).

Алгоритм `compute_periods(orders)`:
1. Сортирует все подтверждённые заказы по времени оплаты `paid_at` (по возрастанию).
2. Для каждого заказа вычисляет точку старта:
   $$\text{start} = \max(\text{prev\_end},\; \text{order.paid\_at})$$
   - **Раннее продление** (до окончания текущего периода): новые 12 месяцев **накладываются** сверху на `prev_end`, ни один день не теряется.
   - **Позднее продление** (после истечения): новый период **перезапускается** от `paid_at`.
3. Добавление календарных месяцев выполняется строго в таймзоне `Europe/Tallinn`: `tallinn(start).checked_add_months(Months::new(order.months))`.

Чтобы не перегружать API Fienta, в `MemberAccess` используется двухуровневый кэш:
- Доступность тарифа (`plan_available`): TTL **60 с**.
- Синхронизация заказов (`sync_orders`): TTL **30 с** (при принудительном обновлении `force = true` — **5 с**).

### 6.2. Проверка цены и остатков на Fienta ([backend/src/member/fienta.rs](../../backend/src/member/fienta.rs))

- **Режим API:** проверяет наличие билета и сумму заказа с точным целочисленным сравнением в центах (`matches_amount_val` допускает только цифры и 1–2 знака после точки).
- **Режим Public:** если API-ключ не задан, `public_ticket_available()` парсит публичную HTML-страницу чекаута через `scraper`.
- **Формирование ссылки оплаты (`fienta_payment_url`):** безопасно подставляет `ticket`, `step=payment` (или `contacts`) и `email` через `url::Url::query_pairs_mut()`.

### 6.3. Машинно проверяемые контракты в Rattle и AnTT

Критичные правила доступности билетов и окна продления вынесены в чистые функции в [backend/src/member/availability.rs](../../backend/src/member/availability.rs) и используют расширенную арифметику **`i128`**, полностью исключающую переполнение при любых значениях `i64`:

```rust
pub fn ticket_in_stock(limit: Option<i64>, sold: i64, pending: i64) -> bool
// rattle: ensures stock {
// rattle:     result ≡ true ↔ (pos 0 ≤ℤ sold × pos 0 ≤ℤ pending ×
// rattle:         (elim limit [ None ↦ ⊤ | Some n ↦ sold +ℤ pending <ℤ n ]))
// rattle: }

pub fn subscription_flags(period_end: i64, now: i64) -> (bool, bool)
// rattle: ensures active { result.0 ≡ true ↔ now <ℤ period_end }
// rattle: ensures renewable { result.1 ≡ true ↔ period_end ≤ℤ now +ℤ pos 604800 }
```

- [backend/BUILD.bazel](../../backend/BUILD.bazel) считывает тела функций напрямую из `.rs` и разворачивает комментарии `// rattle:` в контракты во временном файле `.rt`.
- [backend/proofs/Lib.antt](../../backend/proofs/Lib.antt) жёстко требует доказательства всех трёх целей (`ticket_in_stock-returns-clause-stock-goal`, `subscription_flags-returns-clause-active-goal`, `subscription_flags-returns-clause-renewable-goal`), поэтому случайное удаление комментария-контракта тоже роняет сборку.
- Локальный запуск: `RATTLE_DIR=/path/to/rattle/rattle npm run test:rattle` (Linux x86-64 с AVX2).
- Окно продления открывается ровно за **7 суток (604 800 с)** до истечения и остаётся открытым после истечения.

### 6.4. Прямая верификация Rust → Lean 4 (Charon + Aeneas)

Помимо Rattle/AnTT, в проекте настроена прямая трансляция реального безопасного Rust-кода в **Lean 4** через **Charon + Aeneas** (без ручного дублирования моделей):

- **Чистое production-ядро без зависимостей:** [backend/src/verified_rules.rs](../../backend/src/verified_rules.rs) (`period_start`, `checkout_decision`, `parse_eur_cents`, `matches_eur_cents`, `otp_issue_allowed`, `otp_verify_step`, `admin_session_valid`, `mcp_article_visible`, `mcp_write_authorized`) подключено в `access.rs`, `fienta.rs`, `auth.rs` и `mcp.rs`.
- **Точка входа для Charon:** [formal/aeneas/rust_rules_entry.rs](../../formal/aeneas/rust_rules_entry.rs) напрямую включает боевой `backend/src/verified_rules.rs` (а `formal/aeneas/rust/src/lib.rs` — боевой `backend/src/member/availability.rs`).
- **Автогенерируемый Lean-код:** [formal/aeneas/lean/GantClubAeneas/VerifiedRules.lean](../../formal/aeneas/lean/GantClubAeneas/VerifiedRules.lean) (0 ошибок, 0 `sorry`, 0 `axiom`).
- **Машинно проверяемые доказательства:** [formal/aeneas/lean/GantClubAeneas/RulesProofs.lean](../../formal/aeneas/lean/GantClubAeneas/RulesProofs.lean) доказывает 16 теорем напрямую по сгенерированному Rust-коду: монотонность и stacking `period_start`, fail-closed поведение и блокировку `409` в `checkout_decision`, отсутствие переполнений, лимит попыток (≤ 5), истечение (600 000 мс) и однократность (`otp_no_replay`) для Email OTP, эквивалентность `matches_eur_cents` и `parse_eur_cents`, проверку сессии админа и матрицы прав MCP.
- **Автоматическая проверка на отсутствие расхождений (drift check):** [scripts/check-aeneas.sh](../../scripts/check-aeneas.sh) при наличии `charon` и `aeneas` повторно извлекает оба Rust-модуля и сверяет результат через `diff -u`, затем запускает `lake build` и запрещает ключевые слова `sorry`/`axiom`.

---

## 7. Клиентские алгоритмы: время Таллинна, i18n, SEO/GEO, карта и эффекты

![Клиентские алгоритмы: время, графика, карта и SEO/GEO](../images/frontend-algorithms-ru.svg)

### 7.1. Переход на летнее/зимнее время `Europe/Tallinn` и машина состояний событий ([src/lib/events.ts](../../src/lib/events.ts))

Вместо тяжёлых вызовов `Intl.DateTimeFormat` в горячих циклах вычисление смещения DST реализовано чисто математически и кэшируется по годам в `dstBoundsCache: Map<number, [dstStart, dstEnd]>`:
- Переход на летнее время (`EEST +03:00`): последнее воскресенье марта в `01:00 UTC`.
- Возврат на зимнее время (`EET +02:00`): последнее воскресенье октября в `01:00 UTC`.
- `parseTallinnDateTimeMs()` выполняет **битовую валидацию** компонентов даты `(check.getUTCFullYear() ^ year) | ... === 0`, исключая «тихое» переполнение календаря (например, 31 февраля), и проверяет соответствие переданного смещения (`+02:00`/`+03:00`) реальному смещению Таллинна в этот момент.
- Контекст [src/lib/site-clock.ts](../../src/lib/site-clock.ts) предоставляет живое время всем компонентам: ссылки покупки скрываются после старта встречи, а прошедшие встречи автоматически уходят в архив прямо в браузере.

```mermaid
stateDiagram-v2
    [*] --> upcoming : status = scheduled
    [*] --> cancelled : status = cancelled
    [*] --> postponed : status = postponed

    upcoming --> registration_open : есть доступный билет
    upcoming --> sold_out : все офферы sold-out
    registration_open --> sold_out : билеты распроданы

    upcoming --> in_progress : now ≥ startDate
    registration_open --> in_progress : now ≥ startDate
    sold_out --> in_progress : now ≥ startDate

    in_progress --> completed : isPastAt(now, tallinnDay)
    completed --> [*]
```

### 7.2. Четырёхъязычная локализация, SEO/GEO и экспорт в календари

- **i18n (`ru`, `en`, `et`, `uk`):**
  - Функция `localizeText()` реализует детерминированную цепочку fallback: запрошенная локаль → `ru` → `en` → `et` → `uk`.
  - Хук [src/hooks.server.ts](../../src/hooks.server.ts) подставляет точный `<html lang="...">` на этапе пререндера по префиксу маршрута (`/en`, `/et`, `/uk`, по умолчанию `ru`).
  - Редактируемые тексты интерфейса (`site_texts`, [backend/src/site_texts.rs](../../backend/src/site_texts.rs)) сливаются со встроенными значениями по умолчанию (`merge_site_texts`); ключи валидируются regex (1–80 символов ASCII), длина текста на язык ограничена **4 000 символами**.
- **SEO, GEO и AI-фиды ([src/lib/ai-feeds.ts](../../src/lib/ai-feeds.ts), [src/lib/sitemap.ts](../../src/lib/sitemap.ts), [src/lib/topics.ts](../../src/lib/topics.ts)):**
  - Из единых данных генерируются тематические хабы `/events/topic/[topic]/` с FAQ, структурированные данные `JSON-LD`, `sitemap.xml`, `rss.xml`, а также оптимизированные для LLM Markdown-индексы `llms.txt` и `llms-full.txt`.
  - XML-значения экранируются табличной картой `XML_ESCAPE_MAP`.
- **Экспорт в календари ([src/lib/calendar.ts](../../src/lib/calendar.ts)):**
  - Генерация стандарта RFC 5545 `.ics` (экранирование текста, разделители `\r\n`, `data:text/calendar` URI) и ссылок Google Calendar (`ctz=Europe/Tallinn`).
  - Для завершённых, отменённых и перенесённых событий кнопка календаря автоматически скрывается.

### 7.3. Ленивая интерактивная карта площадок ([src/lib/venues-map.ts](../../src/lib/venues-map.ts))

- **Отложенная загрузка:** бандл `leaflet` не блокирует первый рендер — карта инициализируется через `IntersectionObserver` при приближении к области видимости.
- **Синхронизация с URL/hash:** `parseRequestedVenueKey(search, hash)` и `resolveActiveVenueKey()` позволяют открывать конкретную площадку по прямой ссылке с плавным перелётом `flyTo()` или показывать все точки через `fitBounds()`.
- **Защита от XSS:** всплывающие подсказки строятся исключительно через DOM API (`document.createElement` + `textContent`), без строковой конкатенации HTML.

### 7.4. Процедурные праздничные эффекты и физика частиц ([src/lib/holiday-effects.ts](../../src/lib/holiday-effects.ts))

Активируются автоматически по календарю Таллинна: фаза `'christmas'` (1–26 декабря), `'new-year'` (27 декабря – 15 января), `'off'` в остальное время; пик `'new-year'` — 31 декабря – 2 января. Настройка пользователя сохраняется в `localStorage` (`gantclub:holiday-effects`) с уважением системного `prefers-reduced-motion`.

- **Процедурная SVG-гирлянда (без растровых ассетов):**
  - Координаты шнура описываются косинусоидой по ширине 1440 px с периодом 480 px:
    $$y(x) = 6 + 12 \cdot \left(1 - \cos\!\left(2\pi \cdot \frac{x \bmod 480}{480}\right)\right)$$
  - `buildPineNeedles(132)` раскладывает 132 хвойные иголки под детерминированными углами; `buildGarlandBulbs(28)` ставит 28 лампочек пяти палитр свечения (`gold`, `amber`, `ivory`, `ruby`, `mint`).
  - `buildHangingOrnaments(9)` уменьшает свес и радиус игрушек в центральной зоне (`|x − 720| < 180`), чтобы на узких экранах (375 px) украшения не перекрывали заголовок.
- **Обратный отсчёт до Нового года:** учитывает строгое зимнее смещение Эстонии `EET (UTC+2)` для `targetYear` (`Date.UTC(targetYear, 0, 1, -2, 0, 0)`), переключается с дней на часы/минуты и поздравление.
- **Физика Canvas-снега и салюта:**
  - Адаптивный бюджет частиц: **38** (`< 640 px`), **58** (`< 1024 px`), **78** (`≥ 1024 px`).
  - Три глубинных слоя (`far`, `crystal`, `bokeh`), синусоидальное покачивание $x' = x + (\text{wind} + A\sin(\omega t + \varphi))\Delta t$, вращение и бесшовный wrap-around по краям экрана.
  - Интерактивный шлейф (`TrailGlint`) и искры салюта (`SparkParticle`) с гравитацией и временем жизни.

---

## 8. MCP API и интеграция локальных LLM (Ollama)

Эндпоинт `/api/mcp` реализует протокол **Streamable HTTP (JSON-RPC 2.0)** на базе крейта `dara-mcp-server`, а метаданные обнаружения публикуются на `/.well-known/mcp.json` ([backend/src/mcp.rs](../../backend/src/mcp.rs)).

### 8.1. Полный каталог инструментов MCP (20 инструментов)

| Группа | Инструмент | Доступ | Назначение |
| --- | --- | --- | --- |
| **Клуб и площадки** | `get_club_info` | Публичный (чтение) | Миссия, контакты, форматы и страницы RU/EN/ET/UK. |
| | `list_venues` | Публичный (чтение) | Проверенные площадки Таллинна с координатами. |
| | `search_site` | Публичный (чтение) | Поиск по событиям и статьям. |
| **События** | `list_events` | Публичный (чтение) | Список событий (`scope`: `upcoming` / `past` / `all`). |
| | `get_event` | Публичный (чтение) | Полная карточка события. |
| | `get_event_calendar` | Публичный (чтение) | Календарная выборка встреч. |
| | `parse_announcement` | Публичный (чтение) | Разбор сырого русского анонса в структуру события. |
| | `create_event`, `update_event`, `delete_event` | `Bearer <MCP_ADMIN_TOKEN>` | CRUD событий с валидацией и запуском пересборки. |
| **Статьи и новости** | `list_articles`, `get_article` | Публичный (черновики — Bearer) | Чтение публикаций (`kind`: `article` / `news`, `status`: `published` / `draft`). |
| | `create_article`, `update_article`, `delete_article` | `Bearer <MCP_ADMIN_TOKEN>` | CRUD статей и новостей. |
| **Тексты UI** | `list_site_texts`, `get_site_text` | Публичный (чтение) | Просмотр текстов интерфейса с фильтром `prefix` / `locale`. |
| | `update_site_text`, `reset_site_text` | `Bearer <MCP_ADMIN_TOKEN>` | Переопределение или сброс ключа в `site_texts` + пересборка. |
| **Локальные LLM** | `list_ollama_models` | Публичный (чтение) | Список установленных локальных моделей Ollama и их VRAM-статуса. |

**Ресурсы MCP (5 URI):** `gantclub://site/info`, `gantclub://site/texts`, `gantclub://events/schedule`, `gantclub://venues`, `gantclub://articles`.

### 8.2. Интеграция Ollama и SSRF-защита ([backend/src/ollama.rs](../../backend/src/ollama.rs))

- **Жёсткий loopback-фильтр (`is_loopback_ollama_url`):** разрешается только схема `http` и только адреса `127.0.0.1`, `localhost`, `[::1]`, `::1`. Это исключает SSRF-атаки к внутренним или внешним сетям через переопределение URL.
- **Объединение `/api/tags` и `/api/ps` (`merge_ollama_payloads`):** отфильтровывает облачные модели (с `remote_host` или суффиксом `:cloud`), объединяет метаданные с активной памятью (`running`, `vram_bytes`, `context_length`, `runner`) и нормализует список возможностей (`capabilities`).

---

## 9. Инженерия качества: тестирование, 3-слойный BDD, бенчмарки и CI/CD

![Пирамида качества, 3-слойный BDD и CI/CD](../images/quality-verification-ru.svg)

### 9.1. Трёхслойный BDD из единых Gherkin-файлов

В каталоге `features/` хранятся **7 спецификаций**, исполняемых на трёх уровнях стека:
- `backend_club_api.feature`, `browser_e2e.feature`, `events_and_archive.feature`, `holiday_effects.feature`, `member_account.feature`, `navigation_i18n_and_content.feature`, `venues_map.feature`.

1. **Svelte-слой (`npm run test:bdd`):** собственный лёгкий парсер Gherkin [tests/bdd/gherkin.ts](../../tests/bdd/gherkin.ts) (поддерживает `Background`, `Scenario Outline`, `Examples`, data tables и doc strings) запускает сценарии поверх `happy-dom` с порогом **100% lines / branches / functions**.
2. **Rust-слой (`npm run test:bdd:rust`):** интеграционный тест `backend/tests/bdd.rs` проверяет API и бизнес-правила клуба.
3. **Браузерный E2E-слой (`npm run test:bdd:e2e`):** `tests/e2e/test_bdd_browser.py` прогоняет сценарии в реальном Chromium через Playwright.

### 9.2. Покрытие кода и superuser-safe инъекция ошибок БД

- **Rust (`cargo llvm-cov`):** `--fail-under-lines 100 --fail-under-regions 99.9 --fail-under-functions 100`.
- **Frontend / скрипты (`npm run test:coverage`):** **100% lines / branches / functions** для `src/**`, `server/public/**`, `server/db.ts`, `scripts/**`, `db/seed.mjs`.
- **Техника superuser-safe тестирования ошибок БД:** в CI пользователь PostgreSQL часто имеет права суперпользователя и обходит политики Row Level Security (RLS), поэтому ошибки чтения/записи в тестах `store.rs` и `member/store.rs` эмулируются детерминированно без RLS: временным переименованием таблиц (`events`/`articles`) и `AFTER INSERT/UPDATE`-триггерами, переключающими `search_path` на теневую схему (тестовые пулы отключают кэш prepared statements через `statement_cache_capacity(0)`).

### 9.3. Четыре конвейера GitHub Actions

| Workflow | Файл | Основные проверки |
| --- | --- | --- |
| **CI** | [.github/workflows/ci.yml](../../.github/workflows/ci.yml) | Форматирование `rustfmt`, `clippy -D warnings`, Rust coverage gate (PostgreSQL 18 + ImageMagick/WebP), doc tests, smoke-test бенчмарков, релизная сборка и изолированные pytest/Playwright тесты админки; `svelte-check`, Svelte tests, BDD 100%, coverage 100%, `npm run build`, `security:build`; опциональные доказательства Rattle (при заданном `RATTLE_RUNNER`). |
| **Lint** | [.github/workflows/lint.yml](../../.github/workflows/lint.yml) | `actionlint`, `yamllint --strict .github`, `shellcheck scripts/*.sh`, `ESLint`, `Ruff`, `Bandit`. |
| **Security** | [.github/workflows/security.yml](../../.github/workflows/security.yml) | `Gitleaks` (по истории Git и рабочей копии, также по расписанию каждый понедельник в `04:17 UTC`), `cargo-audit`, `cargo-deny`, `npm audit --audit-level=moderate`, `security:static`, `Ruff S`, `Bandit`, `ShellCheck`, `CodeQL` (`actions`, `javascript-typescript`, `python`). |
| **Benchmarks** | [.github/workflows/benchmarks.yml](../../.github/workflows/benchmarks.yml) | Rust **Criterion** (`core` и `catalog_and_member`) и фронтенд / Svelte 5 SSR бенчмарки (`benchmarks/bench-frontend.ts --markdown`) с выводом сводки в `$GITHUB_STEP_SUMMARY`. |

---

## Связанная документация

- [Архитектура GANT Club (краткий обзор и интерактивная схема)](architecture.md)
- [Руководство по безопасности и эксплуатационные регламенты](security.md)
- [Полная энциклопедия веб-атак (38 классов)](web-attacks.md)
- [Учебник по техническому, контентному и AI SEO](seo-textbook.md)
- [Настройка членства, почты и Fienta](membership.md)
- [Подключение входа через Google (Gmail)](google-login.md)
- [Инструкция развёртывания](deployment.md)
