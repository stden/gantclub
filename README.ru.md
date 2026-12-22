[English](README.md) | [Eesti](README.et.md) | **Русский**

# GANT Club

Сайт дискуссионного клуба GantClub.ee в Таллинне. SvelteKit генерирует HTML главной страницы, афиши, архива, новостей и статей, страниц мероприятий, клуба и контактов при сборке. Backend (админка, кабинеты участников и MCP API) написан на Rust (`backend/`) с использованием общих библиотек [`dara`](https://github.com/stden/dara).

## Архитектура

Вся серверная часть работает в едином бинарнике на **Rust** (`gantclub-backend`, управляется через `systemd`, слушает `127.0.0.1:3842`, `#![forbid(unsafe_code)]`). SvelteKit запускается только при сборке и создаёт статические файлы для Caddy — в production нет Node.js runtime. Подробнее — в [описании архитектуры](docs/ru/architecture.md).

```mermaid
flowchart TB
    Browser["Браузер (посетители, участники, админы)"]
    MCPClient["ИИ-агенты и MCP-клиенты"]

    Caddy["Caddy Edge (TLS, HTTP/2-3, zstd/gzip)"]
    Static["Статический HTML в build/ (file_server, без Node.js runtime)"]

    subgraph RustServer["Rust-сервер: gantclub-backend (Axum + Tokio + dara, 127.0.0.1:3842)"]
        Admin["Админка и API (/admin/, /api/admin/*)"]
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
    Members --> Core
    MCP --> Core

    Core --> PG
    Members --> OAuth
    Members --> SMTP
    Members --> Fienta

    SvelteKit -.->|"чтение каталога при сборке"| PG
    SvelteKit -.->|"генерация HTML и ресурсов"| Static
```

## Разработка

Нужны Node.js 22.18+ (ветка 22) или 24+, а также Rust (stable toolchain) для backend.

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

GitHub Actions запускает ESLint для JavaScript, TypeScript и Svelte, Ruff для тестов Python, actionlint и yamllint для файлов workflow. Для локальной проверки используйте `npm run lint`, `ruff check tests/e2e`, `actionlint` и `yamllint --strict .github`.

При отправке изменений в `main` и в запросах на слияние в `main` выполняются три workflow: **Lint**, **CI** и **Benchmarks**. В **CI** задание **Rust tests** проверяет форматирование и Clippy, запускает тесты с PostgreSQL, smoke-тестирует бенчмарки (`cargo test --benches`) и тестирует редактор с собранным сервером; задание **Svelte tests** проверяет типы, запускает `npm run test:svelte`, покрытие кода, быстрые фронтенд-бенчмарки (`npm run bench:quick`), собирает сайт и запускает сценарии в Chromium. Отдельный workflow **Benchmarks** прогоняет Rust Criterion (`core`, `catalog_and_member`) и фронтенд/SSR-бенчмарки (`benchmarks/bench-frontend.ts`) с отчётом в Summary.

### Backend на Rust

```bash
cargo test --manifest-path backend/Cargo.toml
npm run bench:rust
npm run bench:rust:quick
cargo run --manifest-path backend/Cargo.toml
```

Criterion (`core` и `catalog_and_member`) измеряет разбор объявлений и настроек, валидацию и форматирование каталога событий и статей, утилиты участников и авторизации, а также создание и проверку сессий. Для прямого вызова без npm-скриптов используйте `cargo bench --locked --manifest-path backend/Cargo.toml --bench core --bench catalog_and_member -- --quick`. Для запуска отдельной группы укажите, например, `--bench core -- models`. Отчёты сохраняются в каталоге `criterion` внутри каталога сборки Cargo.

Для отчёта о покрытии Rust установите `cargo-llvm-cov` и компонент `llvm-tools-preview`, затем выполните `cd backend && cargo llvm-cov --summary-only`. Для тестов с PostgreSQL укажите `TEST_DATABASE_URL` с адресом тестовой базы.

Команда `npm run build` создаёт статический сайт в `build/`. На production-сервере Caddy раздаёт эту директорию напрямую. Для проверки сборки на таком сервере используйте отдельную копию проекта по [инструкции развёртывания](docs/ru/deployment.md).

### Проверка правил клуба с Rattle

`npm run test:rattle` проверяет две функции из [availability.rs](backend/src/member/availability.rs) на всём диапазоне `i64`. Проверка охватывает арифметику и три правила.

- Если счётчик продаж или броней отрицательный, билет недоступен. При наличии лимита сумма продаж и броней должна быть строго меньше лимита.
- Карта активна строго до момента окончания.
- Продление открывается ровно за семь дней (604 800 секунд) до окончания и остаётся доступным после истечения срока.

[Bazel](backend/BUILD.bazel) берёт тела функций прямо из Rust и раскрывает комментарии `// rattle:` в контракты временного файла `.rt`. [AnTT](backend/proofs/Lib.antt) требует все три контракта. Ошибка доказательства останавливает сборку. Проверка не охватывает HTTP, PostgreSQL, преобразование календарных дат и остальной backend. Для сборки сайта и сервера Rattle не нужен.

Для локального запуска нужны Linux x86-64 с AVX2, Bazelisk под именем `bazel` и [собранный Rattle](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#building-from-source). Если команда `rattle` в `PATH` указывает на `build/rattle` в дереве исходников, скрипт найдёт его сам. Иначе укажите каталог с `MODULE.bazel` и `build/rattle`.

```bash
RATTLE_DIR=/path/to/rattle/rattle npm run test:rattle
```

[Rattle — исследовательская версия](https://github.com/anthropics/rattle#security-considerations). Используйте только доверенный код и отдельный кеш. В GitHub Actions задание **Rattle membership proofs** включается переменной репозитория `RATTLE_RUNNER` с меткой подготовленного изолированного runner. Оно запускается при push в `main` и ручном запуске **CI** на `main`. Для pull request или при отсутствии переменной задание пропускается.

## Обновление афиши и новостей

- Добавьте или измените записи в базе PostgreSQL (`DATABASE_URL`, начальные данные — `db/seed.json` через `npm run db:seed`) через редактор `/admin/` или через MCP API `/api/mcp`. Используйте постоянные `id` и `slug`, исходные тексты в `ru` и местные даты с соответствующим смещением Таллинна, например `2026-12-10T18:30:00+02:00`.
- Указывайте только проверенные площадки, спикеров, языки, цены и наличие билетов. Оставляйте неизвестные поля пустыми. Покупка проходит на Fienta, где посетитель может проверить актуальную цену и наличие.
- Страницы, карточки, RSS, `llms.txt`, `llms-full.txt`, sitemap и JSON-LD формируются из единых данных. При изменении контента пересоберите статический HTML.
- В браузере ссылки покупки скрываются после начала встречи, а завершённые встречи автоматически перемещаются в архив. HTML для посетителей без JavaScript и поисковых роботов отражает состояние на момент последней сборки.

## MCP API

Endpoint `/api/mcp` реализует Streamable HTTP (JSON-RPC 2.0):

- Публичные инструменты чтения: `get_club_info`, `list_events`, `get_event`, `list_venues`, `search_site`, `get_event_calendar`, `parse_announcement`, `list_articles`, `get_article`.
- Ресурсы: `gantclub://site/info`, `gantclub://events/schedule`, `gantclub://venues`, `gantclub://articles`.
- Инструменты записи (требуют заголовок `Authorization: Bearer <MCP_ADMIN_TOKEN>` из `.env.admin`): `create_article`, `update_article`, `delete_article`, `create_event`, `update_event`, `delete_event`. Черновики статей (`status: "draft"`) также доступны только с валидным Bearer-токеном.

[Исходный аудит](docs/ru/audit-before.md) · [Итоговый аудит](docs/ru/audit-after.md)

## Участники клуба

[Анкета и кабинет](https://gantclub.ee/account/) работают через API сервиса `gantclub-admin`. Заявки видны в разделе «Анкеты» редактора. [Настройка входа, почты и Fienta](docs/ru/membership.md) описывает переход от личных кодов заявок к подтверждённым кабинетам и оплате клубной карты (членские взносы 20 € за полгода, приоритетная посадка). Продление вручную. [Пошаговая инструкция по подключению входа через Google (Gmail)](docs/ru/google-login.md).
