# GANT Club

Сайт дискуссионного клуба в Таллинне. SvelteKit генерирует HTML главной страницы, афиши, архива, новостей и статей, страниц мероприятий, клуба и контактов при сборке. Backend (админка, кабинеты участников и MCP API) написан на Rust (`backend/`) с использованием общих библиотек [`dara`](https://github.com/stden/dara).

## Разработка

Нужны Node.js 22.18+ (ветка 22) или 24+, а также Rust (stable toolchain) для backend.

```bash
npm ci
npm run dev
npm run lint
npm run check
npm run test:svelte
npm run test:coverage
```

GitHub Actions запускает ESLint для JavaScript, TypeScript и Svelte, Ruff для тестов Python, actionlint и yamllint для файлов workflow. Для локальной проверки используйте `npm run lint`, `ruff check tests/e2e`, `actionlint` и `yamllint --strict .github`.

При отправке изменений в `main` и в запросах на слияние в `main` выполняются два независимых задания CI. Задание **Rust tests** проверяет форматирование и Clippy, запускает тесты с PostgreSQL, проверяет запуск бенчмарков и тестирует редактор с собранным сервером. Задание **Svelte tests** проверяет типы, запускает `npm run test:svelte` и покрытие кода, собирает сайт и запускает в Chromium сценарии входа и заполнения анкеты на локальной сборке.

### Backend на Rust

```bash
cargo test --manifest-path backend/Cargo.toml
cargo bench --locked --manifest-path backend/Cargo.toml --bench core
cargo run --manifest-path backend/Cargo.toml
```

Criterion измеряет разбор объявлений и настроек, обработку ссылок и событий, создание и проверку сессий. Для быстрого замера добавьте к команде `cargo bench` аргументы `-- --quick`. Для запуска отдельной группы укажите, например, `-- models`. Отчёты сохраняются в каталоге `criterion` внутри каталога сборки Cargo.

Для отчёта о покрытии Rust установите `cargo-llvm-cov` и компонент `llvm-tools-preview`, затем выполните `cd backend && cargo llvm-cov --summary-only`. Для тестов с PostgreSQL укажите `TEST_DATABASE_URL` с адресом тестовой базы.

Команда `npm run build` создаёт статический сайт в `build/`. На production-сервере Caddy раздаёт эту директорию напрямую. Для проверки сборки на таком сервере используйте отдельную копию проекта по [инструкции развёртывания](docs/deployment.md).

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

[Исходный аудит](docs/audit-before.md) · [Итоговый аудит](docs/audit-after.md)

## Участники клуба

[Анкета и кабинет](https://gantclub.ee/account/) работают через API сервиса `gantclub-admin`. Заявки видны в разделе «Анкеты» редактора. [Настройка входа, почты и Fienta](docs/membership.md) описывает переход от личных кодов заявок к подтверждённым кабинетам и оплате клубной карты за 25 € на полгода. Продление вручную.
