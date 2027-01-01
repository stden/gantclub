[English](README.md) | [Eesti](README.et.md) | **Русский**

# GANT Club

Сайт дискуссионного клуба GantClub.ee в Таллинне. SvelteKit генерирует HTML главной страницы, афиши, архива, новостей и статей, страниц мероприятий, клуба и контактов при сборке. Backend (админка, кабинеты участников и MCP API) написан на Rust (`backend/`) с использованием общих библиотек [`dara`](https://github.com/stden/dara).

## Архитектура

Вся серверная часть работает в едином бинарнике на **Rust** (`gantclub-backend`, управляется через `systemd`, слушает loopback `127.0.0.1` на порту из env, `#![forbid(unsafe_code)]`). SvelteKit запускается только при сборке и создаёт статические файлы для Caddy — в production нет Node.js runtime.

![Архитектура GANT Club — 100% сервер на Rust](docs/architecture.svg)

[Интерактивная схема (EN / ET / RU)](docs/architecture.html) · [Подробное описание архитектуры](docs/ru/architecture.md) · [Алгоритмы, принципы и технологии (с картинками и схемами)](docs/ru/algorithms-and-tech.md)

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

## Безопасность

Запуск всех настроенных линтеров безопасности, сканеров зависимостей, проверки секретов и аудита статической сборки:

```bash
npm run security              # Запустить доступные локальные проверки (с подсказками при отсутствии бинарников)
npm run security:static       # Проверить исходный код, permissions workflow, .gitignore и Rust lints
npm run security:build        # Проверить репозиторий + сгенерированный статический HTML в build/
npm run security:headers      # Проверить живые HTTPS-заголовки безопасности на https://gantclub.ee
npm run security:audit        # Проверить зависимости через npm audit + cargo-audit + cargo-deny
```

В GitHub Actions работают отдельный [Security workflow](.github/workflows/security.yml) (`Gitleaks`, `cargo-audit`, `cargo-deny`, `npm audit`, правила безопасности ESLint, статический аудит репозитория, Ruff `S`, Bandit, ShellCheck и `CodeQL`), **Lint** (`actionlint`, `yamllint`, `shellcheck`, ESLint, Ruff, Bandit) и **CI** (`npm run security:build` на готовой сборке).

- [Политика безопасности (SECURITY.md)](SECURITY.md)
- [Подробное руководство по безопасности и регламенты](docs/ru/security.md)
- [Полное руководство по проверке на уязвимости, реестрам CVE и их закрытию](docs/ru/vulnerability-management-and-cve-guide.md)
- [Полная энциклопедия всех видов веб-атак (38 классов)](docs/ru/web-attacks.md)
- [Учебник по техническому, контентному и AI SEO](docs/ru/seo-textbook.md) · [Опубликованный учебник на сайте](https://gantclub.ee/news/web-security-and-seo-textbook/)
- [Подробный учебник по современным веб-технологиям](docs/ru/modern-web-technologies-textbook.md)
- [Подробный учебник по всем технологиям сайта gantclub.ee](docs/ru/gantclub-technologies-textbook.md)
- [Безопасность и самокритика UI/UX-дизайна при работе с ИИ-агентами (Claude, ChatGPT)](docs/ru/ai-agents-security-and-design.md)
- [Как работают локальная LLM (Ollama), парсер анонсов и правила стиля через MCP](docs/ru/local-llm-ollama-and-mcp.md)
- [Docker и Docker Compose для стека gantclub.ee](docs/ru/docker.md)
- [Локальные LLM, OpenAI Platform, Anthropic (Claude) и Google Gemini API](docs/ru/llm-providers-guide.md)
- [Учебник по Aeneas: прямая верификация Rust-кода в Lean 4](docs/ru/aeneas-rust-lean4-textbook.md)
- [Учебник по надёжности ПО и формальной проверке ТЗ](docs/ru/reliability-and-formal-verification-textbook.md)
- [Иллюстрированный учебник: AI Engineering, агенты, Hybrid RAG, MCP и Evals](docs/ru/ai-engineering-rag-agents-textbook.md)
- [Иллюстрированный учебник: Cloud-Native, Kubernetes, OpenTofu, GitOps и Edge Computing](docs/ru/cloud-native-k8s-iac-textbook.md)
- [Иллюстрированный учебник: Data Engineering, PostgreSQL 18, pgvector, Streaming и Open Lakehouse](docs/ru/data-engineering-postgres-streaming-textbook.md)
- [Иллюстрированный учебник: Системный бэкенд (TypeScript, Go, Rust), OpenTelemetry и Zero-Trust безопасность](docs/ru/backend-systems-otel-security-textbook.md)

## Участники клуба

[Анкета и кабинет](https://gantclub.ee/account/) работают через API сервиса `gantclub-admin`. Заявки видны в разделе «Анкеты» редактора. [Настройка входа, почты и Fienta](docs/ru/membership.md) описывает переход от личных кодов заявок к подтверждённым кабинетам и оплате клубной карты (45 € за 12 месяцев, посещение всех мероприятий клуба, включая вечеринки). Продление вручную. [Пошаговая инструкция по подключению входа через Google (Gmail)](docs/ru/google-login.md).
