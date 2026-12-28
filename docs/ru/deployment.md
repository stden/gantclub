[English](../deployment.md) | [Eesti](../et/deployment.md) | **Русский**

# Развёртывание GANT Club

Сборка создаёт самостоятельное дерево статических файлов. Страницы с завершающим слешем сохраняются как `index.html` внутри каталога. Caddy обслуживает такие адреса через `file_server`. Для несуществующих адресов Caddy сохраняет статус 404 и отдаёт `404.html`, созданный адаптером SvelteKit. См. [диаграмму архитектуры (весь сервер на Rust)](architecture.md).

## Проверка сборки на production-сервере

Действующий Caddy обслуживает `<app-dir>/build`. Сборка в этой директории сразу заменит публичные файлы. Скопируйте исходники в отдельный каталог и выполняйте команды сборки там.

```bash
APP_DIR="${APP_DIR:-$(pwd)}"
gantclub_stage=$(mktemp -d)
rsync -a --exclude=.git/ --exclude=node_modules/ --exclude=.svelte-kit/ --exclude=build --exclude=releases/ --exclude=.data-backups/ --exclude=bin/ --exclude=backend/target/ --exclude=".env*" "$APP_DIR/" "$gantclub_stage/"
cd "$gantclub_stage"
npm ci
npm run check
npm test
npm run build
npm run preview -- --host 127.0.0.1
```

## Подключение релиза

Backend собирается в `backend/target/release/gantclub-backend` и устанавливается в `<app-dir>/bin/gantclub-backend` для запуска через systemd (`gantclub-admin.service`).

Перед переключением Caddy проверьте изолированное дерево `build/`. В блоке **gantclub.ee** направьте `root` и корень обработчика 404 на каталог проверенной сборки. Текущий блок отдаёт `robots.txt` и `sitemap.xml` из SvelteKit. При восстановлении старой конфигурации убедитесь, что никакие глобальные сниппеты веб-сервера не перекрывают генерацию `robots.txt` и `sitemap.xml`. Проверьте конфигурацию перед перезагрузкой Caddy и оставьте предыдущий каталог доступным для отката.

После переключения проверьте редиректы HTTP и `www` на канонический HTTPS-домен, ответ 200 на `/events/`, `/events/archive/`, `/events/relocation-new-life/`, `/news/`, `/robots.txt`, `/sitemap.xml`, `/llms.txt` и 404 на несуществующую встречу. В sitemap должны быть канонические URL всех HTML-страниц релиза. Сборка содержит JSON-LD и метаданные в HTML. Дополнительный web-сервер для SSR не требуется. См. также [руководство по Docker и Docker Compose](docker.md) и [справочник по LLM-провайдерам](llm-providers-guide.md).

Для обновления статической афиши и ленты новостей подготавливайте новый релиз после изменений в базе PostgreSQL (`DATABASE_URL`, начальные данные — `db/seed.json` через `npm run db:seed`) и на границах расписания. В активном браузере состояние встреч меняется по часам Таллинна, а для посетителей без JavaScript и поисковых роботов оно обновляется только после пересборки.
