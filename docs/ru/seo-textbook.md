[English](../seo-textbook.md) | [Eesti](../et/seo-textbook.md) | **Русский**

# Учебник GANT Club по техническому, контентному и AI SEO (GEO)

- Полный объединённый учебник по уязвимостям и SEO на живом сайте: **[https://gantclub.ee/news/web-security-and-seo-textbook/](https://gantclub.ee/news/web-security-and-seo-textbook/)**
- Материалы по безопасности: [Руководство по безопасности](security.md) · [Энциклопедия всех видов веб-атак (38 классов)](web-attacks.md)

---

## Глава 1. Краулинг, индексация и единый источник правды (Single Source of Truth)

Техническое SEO начинается задолго до публикации текстов: поисковый бот должен мгновенно получать готовый семантический HTML без ожидания клиентского JavaScript, а все точки входа сайта должны выдавать согласованные URL.

- **Статический пререндеринг**: SvelteKit генерирует на этапе сборки готовые HTML-файлы для каждой публичной страницы (`prerender = true`, `trailingSlash = 'always'`) — главной, афиши, архива, встреч, новостей/статей, «О клубе», «Контакты» и языковых версий (`/en/`, `/et/`, `/uk/`).
- **Гигиена HTTP-кодов и канонических адресов**:
  - `http://gantclub.ee/*` и `https://www.gantclub.ee/*` перенаправляются через постоянный редирект `HTTP 308` на канонический `https://gantclub.ee/...`.
  - Несуществующие маршруты отдают честный `HTTP 404` со страницей `404.html` (исключая ошибки `Soft 404`).
  - Закрытые разделы (`/admin/`, `/api/admin/*`, `/api/member/*`, `/api/mcp`) отдают `X-Robots-Tag: noindex, nofollow`, `Cache-Control: no-store` и закрыты в `robots.txt` вместе с внутренними `*__data.json`.
- **`robots.txt` и XML Sitemap**: формируются автоматически из тех же записей PostgreSQL ([robots.txt/+server.ts](../../src/routes/robots.txt/+server.ts), [sitemap.xml/+server.ts](../../src/routes/sitemap.xml/+server.ts), [sitemap.ts](../../src/lib/sitemap.ts)), включая теги `image:image` (`image:loc`, `image:title`) и корректные даты `lastmod`.

---

## Глава 2. Мультиязычное SEO (`hreflang`, `x-default` и локализованные URL)

Сайт работает для аудитории на **русском** (`/`), **английском** (`/en/`), **эстонском** (`/et/`) и **украинском** (`/uk/`) языках:

- Все языковые версии связаны симметричной сеткой `<link rel="alternate" hreflang="ru|en|et|uk">` и `<link rel="alternate" hreflang="x-default" href="https://gantclub.ee/">`.
- Каждая страница указывает собственный `<link rel="canonical">` и `<html lang="...">`.
- Полнота `hreflang` контролируется автотестами ([seo.test.ts](../../tests/seo.test.ts)) и Playwright-проверкой в браузере ([test_public_site.py](../../tests/e2e/test_public_site.py)).

---

## Глава 3. Семантический HTML, структура заголовков и оптимизация медиа

- **Ровно один `<h1>` на страницу**, уникальный `<title>` и информативный `<meta name="description">`.
- **Чистая иерархия разделов**: `<h1>` → навигационное оглавление `<nav class="article-toc">` → главы `<h2 id="section-N">` → подразделы `<h3 id="section-N">` → списки `<ul><li>`, блоки кода `<pre><code>` и абзацы `<p>` без единого `{@html}` (парсер `parseArticleBlocks` в [articles.ts](../../src/lib/articles.ts)).
- **Изображения без сдвига макета**: оптимизированные 16:9 WebP `1200×675` в `static/images/gallery/` с явными `width`, `height`, `alt` и `decoding="async"` дают нулевой `CLS` (`0.0000`) и попадают в Open Graph и `sitemap.xml`.

---

## Глава 4. Микроразметка Schema.org (JSON-LD) и сигналы доверия E-E-A-T

Модуль [site.ts](../../src/lib/site.ts) и компонент [PageMeta.svelte](../../src/lib/components/PageMeta.svelte) формируют структурированные графы Schema.org:

- Главные и обзорные страницы: `WebSite` + `Organization` + `BreadcrumbList`.
- Карточки мероприятий (`/events/<slug>/`): `BreadcrumbList` + `Event` (временная зона `Europe/Tallinn`, статусы `EventScheduled` / `EventCancelled` / `EventRescheduled`, `Place` + `GeoCoordinates`, спикеры `Person`, `inLanguage`, `Offer` на Fienta, `image`).
- Новости, статьи и учебники (`/news/<slug>/`): `BreadcrumbList` + `NewsArticle` / `Article` (`headline`, `description`, `datePublished`, `dateModified`, `author`, `publisher`, `image`, `mainEntityOfPage`).
- Страница о клубе (`/about/`): `AboutPage` + `FAQPage` (`Question` / `acceptedAnswer`).
- Все JSON-LD блоки проходят через `serializeJsonLd()` (замена `<` на `\u003c`), что делает невозможным выход из тега `<script type="application/ld+json">` и XSS.

---

## Глава 5. Скорость загрузки и Core Web Vitals (`LCP`, `INP`, `CLS`)

- **Отсутствие серверного узкого места**: Caddy напрямую раздаёт статику по HTTP/2 и HTTP/3, шрифты `@fontsource` размещены локально с предзагрузкой начертаний (никаких тормозов от внешних CDN), `TBT = 0 ms`, а мобильный и десктопный Lighthouse стабильно близки к 100 баллам ([итоговый аудит](audit-after.md)).
- **Автоконтроль производительности**: каждый push прогоняет быстрые бенчмарки фронтенда/SSR (`npm run bench:quick`) и Rust Criterion (`bench:rust:quick`) в [benchmarks.yml](../../.github/workflows/benchmarks.yml).

---

## Глава 6. Оптимизация под AI-поиск (GEO / AEO), RSS, MCP и IndexNow

- **`/llms.txt` и `/llms-full.txt`** ([ai-feeds.ts](../../src/lib/ai-feeds.ts)): структурированные Markdown-документы для LLM-ассистентов и поисковых AI-агентов со всеми проверенными фактами, без «мусорного» HTML и без редирект-обёрток `l.facebook.com`/`fbclid`.
- **`/rss.xml`**: RSS 2.0-лента событий и публикаций с XML-экранированием (`escapeXml`).
- **`/.well-known/mcp.json` и `/api/mcp`**: официальная точка обнаружения и публичного чтения Model Context Protocol.
- **IndexNow** ([indexnow.mjs](../../scripts/indexnow.mjs)): мгновенное уведомление поисковых систем о новых URL из `sitemap.xml` после атомарной выкладки релиза (подтверждение ключом `/8f3c2e7b4a915d60e12c8b4f903a7d1e.txt`).

---

## Глава 7. Синергия безопасности и SEO + предрелизный чек-лист

1. **HTTPS + HSTS (`preload`)**: защищает канонизацию URL, исключает дублирование HTTP/HTTPS и усиливает ранжирование.
2. **Строгая CSP + Trusted Types + отсутствие XSS**: предотвращает скрытое внедрение спам-ссылок, клоакинга и блокировки домена в Safe Browsing.
3. **Запрет индексации служебных зон**: `X-Robots-Tag: noindex, nofollow` + `no-store` гарантируют, что черновики, админка и анкеты не утекут в поисковый индекс и кеш CDN.
4. **Обязательный прогон перед выкладкой**: `npm run check`, `npm run test:coverage` (100% на `seo.test.ts`, `sitemap.ts`, `ai-feeds.ts`, `articles.ts`), `npm run security:build` и E2E `test_public_site.py`.
