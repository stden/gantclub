[English README](../../README.md) | [Русский README](../../README.ru.md) | [Архитектура](architecture.md) | [Алгоритмы и технологии](algorithms-and-tech.md) | [Технологии gantclub.ee](gantclub-technologies-textbook.md) | [Учебник по SEO](seo-textbook.md) | [Типы веб-атак](web-attacks.md) | [Безопасность](security.md) | **Учебник по современным веб-технологиям**

# Подробный учебник по современным веб-технологиям

> Практическое руководство для инженеров, архитекторов и технических лидов: от пакета TCP/TLS и семантического HTML5 до Rust-бэкенда, PostgreSQL, криптографии, Core Web Vitals, AI-поиска (GEO/MCP), формальной верификации и эксплуатации без простоев.
>
> Все архитектурные решения и примеры разобраны с опорой на реальный продакшен-стек **GANT Discussion Club** ([gantclub.ee](https://gantclub.ee)): **SvelteKit 3 (`adapter-static`) + Svelte 5 Runes + TypeScript 6 + Vite 8 + Rust (Axum, Tokio, `sqlx`) + PostgreSQL 18 + Caddy + MCP**.

---

## Оглавление

1. [Глава 1. Сеть и фундамент веба](#глава-1-сеть-и-фундамент-веба)
2. [Глава 2. Современный HTML5, семантика и доступность (A11y / WCAG 2.2)](#глава-2-современный-html5-семантика-и-доступность-a11y--wcag-22)
3. [Глава 3. Современный CSS: раскладки, токены и скорость рендеринга](#глава-3-современный-css-раскладки-токены-и-скорость-рендеринга)
4. [Глава 4. JavaScript, TypeScript и современные браузерные API](#глава-4-javascript-typescript-и-современные-браузерные-api)
5. [Глава 5. Стратегии рендеринга и современные фронтенд-фреймворки](#глава-5-стратегии-рендеринга-и-современные-фреймворки)
6. [Глава 6. Серверная разработка, протоколы API и AI-веб (MCP)](#глава-6-серверная-разработка-протоколы-api-и-ai-веб-mcp)
7. [Глава 7. Базы данных, кеширование и миграции без простоя](#глава-7-базы-данных-кеширование-и-миграции-без-простоя)
8. [Глава 8. Аутентификация, криптография и защита от веб-атак](#глава-8-аутентификация-криптография-и-защита-от-веб-атак)
9. [Глава 9. Производительность веба и Core Web Vitals](#глава-9-производительность-веба-и-core-web-vitals)
10. [Глава 10. Техническое SEO, мультиязычность, Schema.org и AI-поиск (GEO)](#глава-10-техническое-seo-мультиязычность-schemaorg-и-ai-поиск-geo)
11. [Глава 11. Тестирование, покрытие кода и формальная верификация](#глава-11-тестирование-покрытие-кода-и-формальная-верификация)
12. [Глава 12. Инфраструктура, CI/CD, деплой без простоя и наблюдаемость](#глава-12-инфраструктура-cicd-деплой-без-простоя-и-наблюдаемость)
- [Приложение А. Чек-лист запуска веб-проекта в продакшен](#приложение-а-чек-лист-запуска-веб-проекта-в-продакшен)
- [Приложение Б. Глоссарий ключевых терминов](#приложение-б-глоссарий-ключевых-терминов)

---

## Как этот учебник связан со стеком `gantclub.ee`

| Слой системы | Используемые технологии в `gantclub.ee` | Глава учебника |
| :--- | :--- | :--- |
| Сеть, TLS, прокси, заголовки | Caddy (ACME TLS, HTTP/2–3, Brotli/Zstd, CSP/HSTS) | Глава 1, 8 |
| Разметка, семантика, A11y | HTML5, WCAG 2.2 AA, `ET / RU / EN / UK` | Глава 2 |
| Стилизация и дизайн-система | Современный CSS (`clamp()`, Grid/Flex, `@layer`, `oklch()`) | Глава 3 |
| Клиентская логика и API браузера | TypeScript 6 (`strict`), Fetch + `AbortController`, View Transitions | Глава 4 |
| Рендеринг и UI-фреймворк | SvelteKit 3 (`@sveltejs/adapter-static`), Svelte 5 Runes, Vite 8 | Глава 5 |
| Сервер, фоновые задачи, AI-API | Rust (`Axum`, `Tokio`, `#![forbid(unsafe_code)]`), MCP Streamable HTTP | Глава 6 |
| Хранилище и миграции | PostgreSQL 18, `sqlx 0.9`, параметризованные запросы | Глава 7 |
| Вход, роли, защита от атак | Google OAuth 2.1 + PKCE (`S256`), `__Host-`/HttpOnly cookies, CSP | Глава 8 |
| Скорость загрузки и метрики | AVIF/WebP, `woff2` preload, `fetchpriority="high"`, JS budgets | Глава 9 |
| Поиск и ИИ-цитируемость | `hreflang`, Schema.org JSON-LD, `llms.txt`, RSS 2.0, IndexNow | Глава 10 |
| Гарантии качества | `node --test`, `cargo-llvm-cov`, BDD Gherkin, Playwright, Rattle/AnTT | Глава 11 |
| Эксплуатация и безопасность кода | Multi-stage сборка, `systemd` hardening, Gitleaks/CodeQL, atomic deploy | Глава 12 |

---

## Глава 1. Сеть и фундамент веба

Современный веб-интерфейс может быть идеально написан на фронтенде, но если соединение до сервера тратит 600 мс на DNS, рукопожатия и неоптимальное кеширование, пользователь всё равно увидит белый экран. Понимание сетевого слоя — база инженерной грамотности.

### 1.1. DNS: как имя превращается в адрес

Перед открытием соединения браузер разрешает домен (например, `gantclub.ee`) через иерархию DNS: кеш браузера → кеш ОС → рекурсивный резолвер провайдера/Cloudflare/Google → корневой сервер → TLD (`.ee`) → авторитативный DNS-сервер домена.

Ключевые типы записей и современные стандарты:
- **`A` / `AAAA`** — IPv4 и IPv6 адреса сервера (Dual-Stack предпочтителен, при этом Happy Eyeballs RFC 8305 автоматически выбирает более быстрый стек).
- **`CNAME` / `ALIAS`** — канонические имена (нельзя ставить `CNAME` на корень домена apex без flattening/ALIAS на стороне DNS-провайдера).
- **`HTTPS` / `SVCB` (RFC 9460)** — современная запись, позволяющая клиенту ещё на этапе DNS узнать поддержку HTTP/3 (`alpn="h3,h2"`), IP-хинты и параметры Encrypted Client Hello (ECH), экономя целый RTT.
- **DoH (DNS over HTTPS, порт 443)** и **DoT (DNS over TLS, порт 853)** — шифруют DNS-запросы от пассивного перехвата и подмены в публичных сетях.
- **DNSSEC** — криптографическая подпись DNS-ответов (защищает целостность, но сама по себе не шифрует трафик).
- **TTL (Time to Live)** — время жизни записи в кеше. Для стабильных продакшен-записей используют `300–3600` секунд; перед миграцией сервера TTL заранее снижают до `60` секунд.

### 1.2. Транспорт и шифрование: TCP + TLS 1.3 против QUIC

В классическом стеке HTTPS работает поверх `TCP + TLS 1.3`:
- TCP требует 3-стороннее рукопожатие (`SYN`, `SYN-ACK`, `ACK` — 1 RTT).
- TLS 1.3 сократил криптографическое рукопожатие до **1 RTT** (в отличие от 2 RTT в TLS 1.2) и убрал устаревшие алгоритмы (SHA-1, RC4, статический RSA key exchange, CBC-шифры). Все наборы шифров TLS 1.3 обеспечивают **Forward Secrecy** (PFS).
- Режим **TLS 1.3 0-RTT (Early Data)** позволяет повторному клиенту отправить данные в первом же пакете, но **уязвим к replay-атакам**. Поэтому 0-RTT допускается только для строго идемпотентных безопасных запросов (`GET` без побочных эффектов).

**QUIC (RFC 9000)** заменяет пару `TCP + TLS` протоколом поверх **UDP** со встроенным TLS 1.3:
- Объединяет транспортное и криптографическое рукопожатие: **1 RTT** при первом подключении, **0 RTT** при повторном.
- Устраняет **TCP Head-of-Line (HoL) blocking**: потеря одного пакета блокирует только тот логический поток (stream), которому он принадлежит, а остальные потоки продолжают доставляться без задержки.
- **Connection ID** позволяет соединению выживать при смене IP/сети (например, переход смартфона с Wi-Fi на 5G — *connection migration*).

### 1.3. Эволюция HTTP: HTTP/1.1 → HTTP/2 → HTTP/3

| Характеристика | HTTP/1.1 | HTTP/2 | HTTP/3 |
| :--- | :--- | :--- | :--- |
| Транспорт | TCP | TCP | QUIC (UDP) |
| Формат заголовков | Текст (без сжатия) | Бинарные фреймы + HPACK | Бинарные фреймы + QPACK |
| Параллелизм на одном соединении | Нет (обычно 6 соединений на домен) | Мультиплексирование потоков | Мультиплексирование потоков |
| Head-of-Line blocking | На уровне HTTP и TCP | Только на уровне TCP | Устранён между потоками |
| Server Push | Недоступен | Есть, но фактически отключён в браузерах | Не используется (предпочтителен `103 Early Hints`) |
| Типичная польза | Legacy / отладка | Стандарт для проводных сетей | Лучший отклик на мобильных сетях с потерями |

> **Инженерный совет:** не используйте устаревшие техники HTTP/1.1 (domain sharding, спрайты и агрессивный инлайнинг всего CSS/JS). На HTTP/2 и HTTP/3 они часто ухудшают кеширование и мешают приоритизации. Вместо них используйте `<link rel="preload">` и заголовок `103 Early Hints` для критических ресурсов.

### 1.4. Reverse Proxy, CDN и сжатие (Caddy в `gantclub.ee`)

Между интернетом и прикладным сервером (например, Rust/Axum на локальном loopback-адресе `127.0.0.1`) всегда ставят **reverse proxy** (Caddy, Nginx, Envoy) и при необходимости **CDN** (Cloudflare, Fastly, CloudFront):
1. **Терминация TLS и автоматический выпуск сертификатов** (Caddy автоматически управляет ACME/Let's Encrypt и включает HTTP/2 + HTTP/3).
2. **Сжатие ответов**:
   - **Brotli (`br`)** — на 15–25% компактнее gzip для HTML/CSS/JS/SVG (для статики прекомпрессию можно делать на уровне `q=11` во время сборки, для динамики — `q=4..5`).
   - **Zstd (`zstd`)** — очень высокая скорость распаковки и степень сжатия, активно поддерживается современными браузерами и Caddy.
   - **Gzip** — универсальный fallback.
   - Никогда не сжимайте уже сжатые форматы (AVIF, WebP, JPEG, PNG, `woff2`, MP4) — это тратит CPU впустую.
3. **Усиление безопасности**: централизованная установка CSP, HSTS, `X-Content-Type-Options`, ограничение размера тела запроса и rate limiting.
4. **Отдача статики**: Caddy раздаёт предсобранные файлы SvelteKit (`adapter-static`) напрямую с диска с правильными `ETag` и `Cache-Control`, не нагружая прикладной бэкенд.

### 1.5. Матрица `Cache-Control`

| Тип ресурса | Рекомендуемый `Cache-Control` | Пояснение |
| :--- | :--- | :--- |
| Статика с контент-хешем (`app.8f3c2a.js`, `main.1b9d.css`) | `public, max-age=31536000, immutable` | При изменении кода изменится имя файла; браузер год не делает ревалидацию |
| Локальные шрифты (`inter-cyrillic.woff2`) | `public, max-age=31536000, immutable` | Меняются крайне редко, желательно версионировать имя |
| HTML-страницы SSG (`index.html`, `/events/...`) | `public, max-age=0, must-revalidate` (или `s-maxage=300, stale-while-revalidate=600`) | Всегда свежая ссылка на актуальные хешированные JS/CSS-бандлы |
| Изображения без хеша в имени | `public, max-age=86400, stale-while-revalidate=604800` | Баланс между скоростью и возможностью заменить обложку |
| Публичные API-ответы (справочники, афиша) | `public, max-age=60, stale-while-revalidate=300` + `ETag` | Снижает нагрузку, допускает `304 Not Modified` |
| Приватные / пользовательские данные (`/api/member/*`) | `private, no-store` | Запрет кеширования в CDN/общих прокси и на диске клиента |
| `404` / ошибки API | `no-store` (или очень короткий TTL на CDN против DDoS) | Чтобы временный сбой не закрепился в кеше |

### 1.6. Critical Rendering Path (Критическая цепочка рендеринга)

Ниже показан путь от ввода URL до первого отрисованного кадра на экране:

```mermaid
sequenceDiagram
    autonumber
    participant U as Пользователь / Браузер
    participant D as DNS / DoH
    participant C as Caddy (TLS / HTTP/3)
    participant A as Rust API / Static FS
    participant R as Движок рендеринга

    U->>D: Запрос HTTPS/AAAA для gantclub.ee
    D-->>U: IP + ALPN (h3, h2)
    U->>C: QUIC/TLS 1.3 рукопожатие (1 RTT)
    U->>C: GET /events/ (Accept-Encoding: br, zstd)
    C->>A: Чтение предсобранного HTML или проксирование API
    A-->>C: HTML-документ (UTF-8)
    C-->>U: Стриминг HTML + Security/Cache заголовки
    U->>R: Инкрементальный парсинг HTML → DOM
    Note over U,R: Preload Scanner параллельно запрашивает CSS, woff2, LCP-фото
    R->>R: Парсинг CSS → CSSOM
    R->>R: DOM + CSSOM → Render Tree
    R->>R: Layout (геометрия) → Paint (слои) → Composite (GPU)
    R-->>U: Первый видимый кадр (FCP / LCP)
```

> **Ключевой вывод:** CSS по умолчанию **блокирует рендеринг** (чтобы не мигал нестилизованный контент), а классический `<script>` без `defer`/`type="module"` **блокирует парсинг HTML**. Поэтому критический CSS должен быть компактным, а скрипты — модульными (`type="module"`, отложенными по стандарту).

---

## Глава 2. Современный HTML5, семантика и доступность (A11y / WCAG 2.2)

HTML — это не «контейнеры для CSS», а **декларативный контракт смысла**. По нему ориентируются скринридеры, поисковые роботы, ИИ-агенты, читалки (Reader Mode) и клавиатурная навигация.

### 2.1. Семантические ориентиры и нативные интерактивные элементы

Используйте ориентиры (landmarks), чтобы пользователь вспомогательных технологий мог мгновенно прыгать между зонами страницы:
- `<header>`, `<nav aria-label="...">`, `<main id="main">`, `<article>`, `<section aria-labelledby="...">`, `<aside>`, `<footer>`.
- Строгая иерархия заголовков: один смысловой `<h1>` на страницу, далее `<h2>` → `<h3>` без перепрыгивания уровней ради размера шрифта (размер задаётся в CSS).
- Нативные элементы вместо самописных `<div>`-велосипедов:
  - **`<dialog>`** — встроенные модальные окна (`showModal()` автоматически управляет top layer, `::backdrop`, закрытием по `Escape` и инертностью фона через `inert`).
  - **`<details>` и `<summary>`** — нативный аккордеон/FAQ без единой строки JavaScript (включая атрибут `name` для взаимоисключающих групп в современных браузерах).
  - **Popover API (`popover`, `popovertarget`)** — всплывающие меню и подсказки с автоматическим `light dismiss` и корректным фокусом.
  - **`<button type="button">` vs `<a href="...">`**: кнопка выполняет действие, ссылка ведёт на URL. Никогда не используйте `<div onclick>`!

### 2.2. Пример семантического и доступного фрагмента HTML5

```html
<!doctype html>
<html lang="ru">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Ближайшие встречи — GANT Discussion Club</title>
  </head>
  <body>
    <a class="skip-link" href="#main">Перейти к основному содержимому</a>

    <header>
      <nav aria-label="Основная навигация">
        <a href="/">GANT</a>
        <ul>
          <li><a href="/events/" aria-current="page">Афиша</a></li>
          <li><a href="/news/">Новости</a></li>
        </ul>
      </nav>
    </header>

    <main id="main">
      <h1>Ближайшие встречи в Таллинне</h1>

      <article aria-labelledby="event-1-title">
        <h2 id="event-1-title">Бесконечное саморазвитие</h2>
        <p>
          <time datetime="2027-01-10T12:00:00+02:00">10 января 2027, 12:00</time>
          · Онлайн (Google Meet)
        </p>
        <button type="button" popovertarget="event-info">Условия участия</button>
        <div id="event-info" popover>
          <p>Участие бесплатное, регистрация обязательна.</p>
        </div>
      </article>

      <section aria-labelledby="sub-title">
        <h2 id="sub-title">Подписаться на анонсы</h2>
        <form action="/api/subscribe" method="post" novalidate>
          <div>
            <label for="email">Электронная почта</label>
            <input
              id="email"
              name="email"
              type="email"
              autocomplete="email"
              inputmode="email"
              required
              aria-describedby="email-hint email-err"
            />
            <p id="email-hint">Присылаем только анонсы новых встреч.</p>
            <p id="email-err" role="alert" aria-live="polite" hidden></p>
          </div>
          <button type="submit">Подписаться</button>
        </form>
      </section>
    </main>
  </body>
</html>
```

### 2.3. Стандарты WCAG 2.2 (уровень AA)

| Требование | Критерий | Практическое правило |
| :--- | :--- | :--- |
| Контраст текста | 1.4.3 | Минимум **4.5:1** для обычного текста и **3:1** для крупного (от 18pt / 14pt bold) и UI-элементов |
| Видимый фокус | 2.4.7 / 2.4.11 | Используйте `:focus-visible` с чётким `outline`; липкая шапка не должна перекрывать сфокусированный элемент (`scroll-padding-top`) |
| Размер целей нажатия | 2.5.8 | Минимум **24×24 CSS px** (WCAG 2.2 AA); на мобильных лучше **44×44 CSS px** |
| Язык документа | 3.1.1 / 3.1.2 | Корректный `<html lang="ru|en|et|uk">` и `lang` на иноязычных фрагментах — критично для произношения в скринридерах |
| Уменьшение движения | 2.3.3 | Уважайте `@media (prefers-reduced-motion: reduce)` для параллакса, снега, салюта и резких переходов |
| Альтернативный текст | 1.1.1 | Информативным `<img>` — смысловой `alt`; декоративным иконкам — `alt=""` и `aria-hidden="true"` |

> **Правило ARIA:** *No ARIA is better than bad ARIA.* Неправильный `role` или `aria-hidden="true"` на интерактивном элементе полностью ломает страницу для незрячих пользователей.

---

## Глава 3. Современный CSS: раскладки, токены и скорость рендеринга

Современный CSS за последние годы заменил десятки JS-библиотек и сложных препроцессоров.

### 3.1. Flexbox, Grid и Subgrid: матрица выбора

| Задача | Инструмент | Почему |
| :--- | :--- | :--- |
| Один ряд или колонка (меню, чипсы, тулбар) | **Flexbox** | Простая работа с распределением вдоль одной оси и `gap` |
| Двумерная сетка (афиша, дашборд, макет страницы) | **CSS Grid** | Одновременный контроль строк и столбцов, `minmax()`, `auto-fit` |
| Выравнивание внутренних элементов соседних карточек (заголовки, цены, кнопки на одной линии) | **Subgrid** | Вложенная сетка наследует треки родителя без хаков с фиксированной высотой |

### 3.2. Адаптивность, каскадные слои и современный цвет

- **Логические свойства**: `inline-size`, `block-size`, `margin-inline`, `padding-block`, `inset-inline-start` вместо `left/right` — корректно работают и для LTR, и для RTL-языков.
- **Плавная типографика**: `font-size: clamp(1.125rem, 0.9rem + 0.8vw, 1.5rem)` — заменяет ступенчатые `@media`-правила.
- **Container Queries (`@container`)**: компонент адаптируется под ширину *своего родителя*, а не всего окна браузера. Это делает карточки по-настоящему переиспользуемыми в сайдбаре и на главной.
- **Псевдокласс `:has()`**: «родительский селектор» позволяет менять стиль карточки в зависимости от наличия картинки, ошибки в форме (`:has(:user-invalid)`) или открытого чекбокса без JS.
- **Каскадные слои (`@layer`)**: явная и предсказуемая иерархия специфичности (`@layer reset, tokens, base, components, utilities;`), исключающая войну `!important`.
- **Цветовое пространство `oklch()`**: перцептивно равномерное — изменение светлоты (`L`) или насыщенности (`C`) не искажает воспринимаемую яркость так, как это делает `hsl()`. Удобно сочетать с `color-mix()` и `light-dark()`.

### 3.3. Пример современного CSS (дизайн-система + сетка + Subgrid + `@container`)

```css
@layer reset, tokens, base, components, utilities;

@layer tokens {
  :root {
    color-scheme: light dark;
    --bg: light-dark(oklch(0.985 0.005 85), oklch(0.16 0.02 260));
    --surface: light-dark(oklch(1 0 0), oklch(0.22 0.025 260));
    --text: light-dark(oklch(0.2 0.02 260), oklch(0.95 0.01 85));
    --accent: oklch(0.76 0.16 82); /* фирменный золотой акцент */
    --space-md: clamp(1rem, 0.8rem + 0.8vw, 1.5rem);
    --radius: 0.875rem;
  }
}

@layer base {
  html {
    scroll-padding-top: 5rem; /* не перекрывать :focus-visible липкой шапкой */
  }
  body {
    margin: 0;
    background: var(--bg);
    color: var(--text);
    font-family: system-ui, -apple-system, sans-serif;
    line-height: 1.55;
  }
  :focus-visible {
    outline: 3px solid color-mix(in oklch, var(--accent) 85%, white);
    outline-offset: 2px;
  }
}

@layer components {
  .events-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 19rem), 1fr));
    gap: var(--space-md);
  }

  .event-card {
    container-type: inline-size;
    display: grid;
    grid-template-rows: subgrid;
    grid-row: span 3; /* обложка, текст, футер с кнопкой */
    gap: 0.75rem;
    padding-block-end: var(--space-md);
    background: var(--surface);
    border-radius: var(--radius);
    overflow: clip;
  }

  .event-card:has(img) {
    border-block-start: 3px solid var(--accent);
  }

  @container (inline-size > 28rem) {
    .event-card__body {
      display: flex;
      justify-content: space-between;
      align-items: center;
      gap: 1rem;
    }
  }

  /* Ленивая отрисовка длинных архивных секций вне экрана */
  .archive-section {
    content-visibility: auto;
    contain-intrinsic-size: 0 42rem;
  }
}

@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 0.01ms !important;
    transition-duration: 0.01ms !important;
    scroll-behavior: auto !important;
  }
}
```

### 3.4. Производительность рендеринга и Layout Thrashing

Конвейер кадра в браузере: `Style → Layout → Paint → Composite`.
- **Дешево анимировать**: `transform`, `opacity`, (часто) `filter`/`clip-path` — выполняются на GPU в фазе **Composite**.
- **Дорого анимировать**: `width`, `height`, `top`, `left`, `margin`, `padding` — вызывают пересчёт геометрии (**Layout**) и перерисовку (**Paint**) на каждом кадре.
- **Layout Thrashing (Forced Synchronous Layout)**: происходит, когда код чередует запись стилей и синхронное чтение геометрии (`el.style.width = ...; const h = el.offsetHeight;`). Решение: **сначала сгруппировать все чтения**, затем **все записи**.
- **`content-visibility: auto`** пропускает расчёт Layout/Paint для элементов далеко за пределами вьюпорта; обязательно задавайте `contain-intrinsic-size`, чтобы не «прыгал» ползунок прокрутки и не страдал CLS.

---

## Глава 4. JavaScript, TypeScript и современные браузерные API

### 4.1. Event Loop: почему интерфейс «подвисает»

JavaScript в основном потоке браузера однопоточен. Его работа координируется циклом событий (**Event Loop**):
1. Выполняется текущая задача (**macrotask**: скрипт, событие клика, `setTimeout`, сетевой коллбэк) до опустошения **Call Stack**.
2. Сразу после этого опустошается **вся очередь микрозадач (microtask queue)**: коллбэки `Promise.then/catch/finally`, `await`, `queueMicrotask`, `MutationObserver`. Бесконечное порождение микрозадач полностью заморозит отрисовку!
3. При необходимости выполняется рендер-фаза (`requestAnimationFrame` → Style → Layout → Paint → Composite) с целевым бюджетом **16.6 мс** для 60 Hz или **8.3 мс** для 120 Hz.
4. Переход к следующей макрозадаче.

Любая непрерывная JS-задача длительностью более **50 мс** считается **Long Task** и напрямую ухудшает метрику отзывчивости **INP**.

### 4.2. Строгий TypeScript, Discriminated Unions и `AbortController`

Включите в `tsconfig.json`:
- `"strict": true`
- `"noUncheckedIndexedAccess": true` (защищает от `undefined` при обращении к элементу массива по индексу)
- `"exactOptionalPropertyTypes": true` (отличает отсутствие ключа от явного `undefined`)

Вместо хрупких наборов булевых флагов (`isLoading && !isError && data`) используйте **размеченные объединения (discriminated unions)** и исчерпывающую проверку через `never`:

```typescript
export type ApiState<T> =
  | { status: 'idle' }
  | { status: 'loading' }
  | { status: 'success'; data: T }
  | { status: 'error'; message: string };

export interface EventSummary {
  slug: string;
  title: string;
  priceEur: number;
}

export async function fetchUpcomingEvents(
  signal: AbortSignal,
): Promise<ApiState<EventSummary[]>> {
  // Комбинируем внешний сигнал отмены (например, при уходе со страницы) и таймаут
  const combinedSignal = AbortSignal.any([signal, AbortSignal.timeout(8_000)]);

  try {
    const response = await fetch('/api/events?status=upcoming', {
      signal: combinedSignal,
      headers: { Accept: 'application/json' },
    });

    if (!response.ok) {
      return { status: 'error', message: `HTTP ${response.status}` };
    }

    const data: unknown = await response.json();
    if (!Array.isArray(data)) {
      return { status: 'error', message: 'Неожиданный формат ответа сервера' };
    }

    return { status: 'success', data: data as EventSummary[] };
  } catch (err) {
    if (err instanceof DOMException && err.name === 'AbortError') {
      return { status: 'idle' };
    }
    if (err instanceof DOMException && err.name === 'TimeoutError') {
      return { status: 'error', message: 'Превышено время ожидания ответа' };
    }
    return { status: 'error', message: 'Сетевая ошибка при загрузке афиши' };
  }
}

export function renderStatusLabel(state: ApiState<EventSummary[]>): string {
  switch (state.status) {
    case 'idle':
      return 'Ожидание';
    case 'loading':
      return 'Загрузка…';
    case 'success':
      return `Событий: ${state.data.length}`;
    case 'error':
      return state.message;
    default: {
      // Компилятор гарантирует обработку всех вариантов ApiState
      const exhaustive: never = state;
      throw new Error(`Unhandled state: ${JSON.stringify(exhaustive)}`);
    }
  }
}
```

### 4.3. Ключевые современные браузерные API

- **`IntersectionObserver`** — отслеживание видимости элементов (ленивая загрузка, аналитика дочитывания, подсветка активного раздела) без тяжёлых обработчиков `scroll`.
- **`ResizeObserver`** — реакция на изменение размеров конкретного блока (графики, адаптивные таблицы, виртуальные списки).
- **Web Workers** — вынос тяжёлых вычислений (парсинг больших CSV/JSON, сжатие изображений, поиск по локальному индексу) в отдельный поток без блокировки UI.
- **Service Workers** — программируемый прокси для офлайн-режима и стратегий кеширования (`Cache First` для версионированной статики, `Network First` для HTML, `Stale-While-Revalidate` для афиши).
- **View Transitions API (`document.startViewTransition`)** — плавные переходы между состояниями DOM и многостраничными переходами (MPA cross-document transitions в CSS `@view-transition`).
- **WebAuthn / Passkeys (FIDO2)** — беспарольная криптографическая аутентификация (Touch ID, Face ID, YubiKey) с привязкой к origin домена — встроенная защита от фишинга.
- **WebAssembly (WASM)** — выполнение кода на Rust/C++/Go в песочнице браузера с близкой к нативной скоростью. Оправдан для видео/аудио-обработки, CAD, криптографии, локальных БД (SQLite WASM); **не нужен** для обычного CRUD-интерфейса.

---

## Глава 5. Стратегии рендеринга и современные фронтенд-фреймворки

Выбор стратегии рендеринга — одно из самых дорогих архитектурных решений.

### 5.1. Сравнение стратегий рендеринга

| Стратегия | Где собирается HTML | TTFB | SEO / AI-краулеры | Интерактивность | Когда выбирать |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **CSR (SPA)** | В браузере через JS | Быстрый пустой HTML | Слабее (нужен JS-рендеринг) | Высокая | Закрытые админ-панели, сложные редакторы |
| **SSG** | На этапе сборки (CI/CD) | Минимальный (CDN/диск) | Идеальное | Через гидратацию | Контент-сайты, документация, клубы (`gantclub.ee`) |
| **SSR** | На сервере на каждый запрос | Зависит от БД/API | Идеальное | Через гидратацию | Персонализированные страницы, частые изменения |
| **Streaming SSR** | Потоково с сервера (`Suspense`) | Быстрый первый байт | Хорошее | Прогрессивная | Сложные витрины, e-commerce |
| **ISR** | Статика + фоновая регенерация | Минимальный | Идеальное | Через гидратацию | Тысячи страниц каталога/новостей |
| **Islands** | Статический HTML + точечные островки JS | Минимальный | Идеальное | Минимум JS на клиенте | Блоги, медиа, лендинги (Astro) |

```mermaid
flowchart TD
    Q1{"Контент публичный и нужен в SEO / AI-поиске?"}
    Q1 -- "Нет (личный кабинет, редактор)" --> CSR["CSR / SPA за авторизацией"]
    Q1 -- "Да" --> Q2{"Данные меняются каждую секунду или зависят от пользователя?"}
    Q2 -- "Нет (события, статьи, лендинг)" --> Q3{"Страниц больше ~50 000?"}
    Q3 -- "Нет" --> SSG["SSG (например, SvelteKit adapter-static)"]
    Q3 -- "Да" --> ISR["ISR / On-demand revalidation"]
    Q2 -- "Да (цена, остаток, персональная лента)" --> SSR["SSR / Streaming SSR"]
```

### 5.2. Обзор современных фронтенд-фреймворков

- **Svelte 5 + SvelteKit 3** (выбор `gantclub.ee`): компилирует компоненты в компактный императивный JS без тяжёлого Virtual DOM. Система реактивности на сигналах (**Runes**): `$state`, `$derived`, `$effect`, `$props`.
- **React 19 + Next.js / React Router**: крупнейшая экосистема, **React Server Components (RSC)** позволяют выполнять тяжёлые запросы и рендерить компоненты исключительно на сервере без отправки их JS-кода в браузер.
- **Vue 3 + Nuxt**: сбалансированная реактивность (Composition API), отличная эргономика шаблонов и сильный SSR/SSG-слой.
- **Astro**: пионер архитектуры «островов» — по умолчанию отправляет **0 KB JavaScript**, позволяя подключать компоненты Svelte, React или Vue только там, где реально нужна интерактивность (`client:visible`, `client:idle`).
- **SolidJS**: мелкозернистая (fine-grained) реактивность без Virtual DOM и перерендеров целых функций-компонентов.
- **Сборщики (Vite / Rolldown)**: в dev-режиме Vite отдаёт нативные ES-модули за миллисекунды (без полной пересборки), в продакшене собирает оптимизированные чанки с tree-shaking, code splitting и контент-хешами.

### 5.3. Пример Svelte 5 Runes (в стиле `gantclub.ee`)

```svelte
<script lang="ts">
  interface EventItem {
    slug: string;
    title: string;
    topic: string;
    priceEur: number;
  }

  let { events }: { events: EventItem[] } = $props();
  let selectedTopic = $state('all');

  let filteredEvents = $derived(
    selectedTopic === 'all'
      ? events
      : events.filter((event) => event.topic === selectedTopic),
  );
</script>

<select bind:value={selectedTopic} aria-label="Фильтр по теме">
  <option value="all">Все темы</option>
  <option value="culture">Культура</option>
  <option value="psychology">Психология</option>
</select>

<p aria-live="polite">Найдено встреч: {filteredEvents.length}</p>

<ul>
  {#each filteredEvents as event (event.slug)}
    <li>
      <a href="/events/{event.slug}/">{event.title}</a>
      <span>{event.priceEur === 0 ? 'Бесплатно' : `${event.priceEur} €`}</span>
    </li>
  {/each}
</ul>
```

> **Почему в `gantclub.ee` используется гибрид SSG + Rust API:** публичная афиша, статьи, темы и переводы на 4 языках предсобираются в чистый статический HTML (молниеносный TTFB, отличное SEO, нулевой риск падения сайта под всплеском трафика), а всё динамическое — вход через Google OAuth, профили участников, синхронизация с Fienta и MCP-сервер — обслуживает безопасный Rust-бэкенд.

---

## Глава 6. Серверная разработка, протоколы API и AI-веб (MCP)

### 6.1. Выбор серверного стека

| Стек | Память и латентность | Типобезопасность | Сильные стороны | Типичные компромиссы |
| :--- | :--- | :--- | :--- | :--- |
| **Rust (Axum + Tokio + `sqlx`)** | Минимальное потребление RAM, предсказуемый p99 без пауз GC | Максимальная (ownership + `#![forbid(unsafe_code)]`) | Безопасность памяти, скорость, надёжность продакшена (`gantclub.ee`) | Дольше компиляция и выше порог входа |
| **Go (`net/http`, Chi, `pgx`)** | Низкая память, быстрый GC | Хорошая (строгая статическая) | Простота, быстрый билд, отличная конкурентность (goroutines) | Менее выразительная система типов (обработка ошибок вручную) |
| **Node.js / Bun / Deno (Hono, Fastify)** | Средняя RAM, паузы GC | TypeScript (только на этапе сборки, нужна runtime-валидация Zod/Valibot) | Единый язык с фронтендом, огромная экосистема | CPU-bound задачи блокируют event loop без worker threads |
| **Python (FastAPI)** | Выше потребление RAM | Подсказки типов + Pydantic в runtime | Лучшая экосистема для ML/AI/аналитики | Ограничения многопоточности и более высокий расход ресурсов |

### 6.2. Протоколы и паттерны API

- **REST (HTTP + JSON)**: стандарт для большинства публичных API. Важные правила зрелого REST:
  - **Идемпотентность**: повтор `GET`, `PUT`, `DELETE` даёт тот же результат; для критических `POST` (платежи, бронирования) используйте заголовок `Idempotency-Key`.
  - **Оптимистичная блокировка**: клиент получает `ETag` и отправляет `If-Match` при изменении — сервер возвращает `412 Precondition Failed`, предотвращая тихую перезапись чужих правок.
  - **Пагинация курсором** (`?cursor=<opaque>&limit=20`) вместо `OFFSET 100000` (которое деградирует линейно).
  - **Единый формат ошибок** по **RFC 9457 (Problem Details)**: `application/problem+json` с полями `type`, `title`, `status`, `detail`, `instance`.
- **GraphQL**: удобен, когда разные клиенты запрашивают сильно разные срезы графа данных. Обязательно ограничивайте глубину, сложность запроса (query cost) и используйте DataLoader против N+1.
- **gRPC (HTTP/2 + Protobuf)**: оптимален для межсервисного взаимодействия внутри кластера благодаря строгой схеме и бинарной сериализации.
- **Server-Sent Events (SSE)**: односторонний поток «сервер → браузер» поверх обычного HTTP с автоматическим переподключением (`EventSource`) — идеален для прогресс-баров, уведомлений и потоковой генерации ответов LLM.
- **WebSockets**: полнодуплексный канал (чаты, совместное редактирование, игры).
- **Webhooks**: сервер-серверные уведомления. Всегда проверяйте **HMAC-SHA256 подпись** по *сырому телу запроса*, проверяйте свежесть метки времени (например, окно ±5 минут) и храните ID события для защиты от повторной доставки (replay/idempotency).

### 6.3. AI-веб и Model Context Protocol (MCP)

Веб больше не строится только для людей в браузере — значительную часть запросов выполняют ИИ-ассистенты и агенты. **Model Context Protocol (MCP)** стандартизирует доступ моделей к инструментам и данным сайта через JSON-RPC 2.0 (в том числе по **Streamable HTTP**).

Как это организовано в `gantclub.ee`:
- **Discovery-манифест** `/.well-known/mcp.json` описывает точку входа (`/api/mcp`), протокол и доступные инструменты.
- **Публичные инструменты** (read-only): `list_events`, `get_event`, `list_articles`, `search_site`, `get_event_calendar`, `get_club_info`.
- **Административные инструменты** (строго защищённые авторизацией и валидацией ролей): редактирование текстов сайта, управление событиями и статьями (`update_site_text`, `create_event`, `update_event`).
- **Главный принцип безопасности MCP**: каждая команда модели проходит **те же серверные проверки прав, валидацию схем и параметризованные SQL-запросы**, что и обычный UI. Нельзя доверять промпту как границе безопасности (prompt injection).

---

## Глава 7. Базы данных, кеширование и миграции без простоя

### 7.1. PostgreSQL: ACID, уровни изоляции и `JSONB`

PostgreSQL — «золотой стандарт» реляционных СУБД для веба благодаря строгой поддержке **ACID** (Atomicity, Consistency, Isolation, Durability), расширяемости и богатым типам данных.

Уровни изоляции транзакций:
- **`READ COMMITTED`** (по умолчанию): каждый запрос видит только зафиксированные данные. Для гонок типа «списать баланс, если хватает» используйте атомарный `UPDATE ... WHERE balance >= $1` или `SELECT ... FOR UPDATE`.
- **`REPEATABLE READ`**: снимок данных фиксируется на старте транзакции (возможна ошибка сериализации `40001` — её нужно уметь повторять).
- **`SERIALIZABLE`**: строгая гарантия, эквивалентная последовательному выполнению транзакций.

**Когда использовать `JSONB`**: для слабоструктурированных расширений (сырой payload внешнего webhook, переводы произвольных ключей метаданных), но **не вместо нормальных колонок** для дат, цен, статусов, внешних ключей и всего, по чему строятся `JOIN` и агрегации.

### 7.2. Индексы и `EXPLAIN (ANALYZE, BUFFERS)`

| Тип индекса | Назначение | Пример |
| :--- | :--- | :--- |
| **B-Tree** (по умолчанию) | Равенство, диапазоны, сортировка (`=`, `<`, `>`, `BETWEEN`, `ORDER BY`) | `events(starts_at DESC)` |
| **Составной (Composite)** | Запросы по нескольким полям (правило левого префикса!) | `events(status, starts_at)` — работает для `status` и `status + starts_at`, но не для одного `starts_at` |
| **Частичный (Partial)** | Индексирует только горячее подмножество строк (компактнее и быстрее) | `CREATE INDEX idx_upcoming ON events(starts_at) WHERE status = 'upcoming';` |
| **GIN** | Поиск внутри `JSONB`, массивов и полнотекстовый поиск (`tsvector`) | `GIN (metadata jsonb_path_ops)` |
| **Covering (`INCLUDE`)** | Index-Only Scan без чтения таблицы (heap) | `(slug) INCLUDE (title, starts_at)` |

Как диагностировать медленный запрос:
```sql
EXPLAIN (ANALYZE, BUFFERS)
SELECT slug, title, starts_at
FROM events
WHERE status = 'upcoming'
ORDER BY starts_at ASC
LIMIT 20;
```
На что смотреть:
- **`Seq Scan`** на большой таблице (десятки тысяч строк+) обычно указывает на отсутствие нужного индекса или неселективное условие.
- **`Buffers: shared hit=... read=...`**: большое число `read` означает чтение с диска вместо оперативной памяти.
- **`Rows Removed by Filter`**: если отфильтровано 95% строк — индекс не покрывает условие `WHERE`.
- **Разница `estimated` vs `actual rows`**: если планировщик ошибся на порядки, выполните `ANALYZE table_name;` (устаревшая статистика).

### 7.3. Пул соединений и борьба с N+1

- Создание нового TCP-соединения к PostgreSQL стоит дорого, поэтому всегда используйте пул (`sqlx::PgPool`, `deadpool`, `pgxpool` или внешний `PgBouncer`).
- **Проблема N+1**: 1 запрос за списком из 50 событий + 50 отдельных запросов за переводами/спикерами. Лечение: `JOIN`, `WHERE event_id = ANY($1::uuid[])` или агрегация через `json_agg` прямо в PostgreSQL.

### 7.4. Кеширование и защита от Stampede

Самый надёжный паттерн — **Cache-Aside**: приложение ищет ключ в кеше (в памяти или Redis/Valkey); при промахе читает из PostgreSQL, записывает в кеш с TTL и возвращает ответ.

Типичные грабли:
- **Cache Stampede (Thundering Herd)**: популярный ключ истёк, и 1 000 одновременных запросов пробили БД. Решение: **singleflight** (только один поток обновляет кеш, остальные ждут результат), jitter к TTL (разброс ±10–20%) и *probabilistic early expiration*.
- **Устаревшие данные**: при мутации в админке/MCP явно инвалидируйте затронутые ключи или пересобирайте снапшот.

### 7.5. Миграции схемы без простоя (Expand-and-Contract)

Никогда не делайте `ALTER TABLE ... RENAME COLUMN` или `DROP COLUMN` одновременно с выкаткой нового кода — пока работают и старые, и новые инстансы, часть запросов упадёт.

**4 фазы Expand-and-Contract:**
1. **Expand**: добавить новую колонку (nullable или с безопасным default без переписывания таблицы в PG 11+). Код продолжает работать со старой.
2. **Dual-write / Backfill**: новый код пишет в обе колонки; фоновый батч-скрипт заполняет исторические строки.
3. **Switch read**: новый код читает из новой колонки; старую ещё не удаляем.
4. **Contract**: после подтверждения стабильности удалить старую колонку отдельной миграцией.

Безопасные приёмы для PostgreSQL:
- **`CREATE INDEX CONCURRENTLY`** — строит индекс без блокировки записи (выполняется вне транзакции).
- **`ADD CONSTRAINT ... NOT VALID`**, затем **`VALIDATE CONSTRAINT ...`** — не держит тяжёлую блокировку `ACCESS EXCLUSIVE` на всю проверку старых строк.
- Всегда задавайте **`SET lock_timeout = '3s';`** и **`SET statement_timeout = '30s';`** в начале миграции, чтобы одна застрявшая миграция не поставила в очередь весь продакшен.

---

## Глава 8. Аутентификация, криптография и защита от веб-атак

Подробные разборы векторов атак и политика безопасности репозитория собраны в документах [Типы веб-атак](web-attacks.md) и [Безопасность](security.md). Ниже — инженерная выжимка, которую обязан знать каждый веб-разработчик.

### 8.1. Пароли и сравнение секретов

- Для хранения паролей (если приложение не ограничивается внешним IdP/Passkeys) используйте **Argon2id** (рекомендация OWASP: например, память 19–64 MiB, 2–3 итерации, parallelism 1) или **scrypt**. **Категорически запрещены** MD5, SHA-1, «голый» SHA-256 и даже SHA-256 с солью (слишком быстро перебираются на GPU).
- Любое сравнение токенов, HMAC-подписей и API-ключей должно выполняться **за константное время (`constant-time comparison`)**, например через крейт `subtle` в Rust или `crypto.timingSafeEqual` в Node.js, чтобы исключить timing-атаки.

### 8.2. Сессионные Cookie против JWT

| Параметр | Серверная сессия + Cookie | JWT (Stateless) |
| :--- | :--- | :--- |
| Хранение на клиенте | Cookie (`__Host-session`) | Cookie или память (не `localStorage`!) |
| Мгновенный отзыв (logout, бан) | Да, просто удалить строку в БД/Redis | Сложно (нужен denylist или очень короткий TTL) |
| Защита от XSS | **`HttpOnly`** — JS не может прочитать токен | Если в `localStorage` — крадётся любой XSS |
| Межсервисность | Требует общей БД/хранилища | Удобен для проверки подписи через JWKS |

Эталонные атрибуты cookie для сессии:
```http
Set-Cookie: __Host-gant_session=<RANDOM_256BIT_OPAQUE_ID>; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=604800
```
- Префикс **`__Host-`** обязывает браузер принимать cookie только по HTTPS, без атрибута `Domain` и с `Path=/` (защита от подмены с поддоменов).
- **`HttpOnly`** скрывает значение от `document.cookie`.
- **`SameSite=Lax`** блокирует отправку cookie при кросс-сайтовых `POST`/`PUT`/`DELETE` (базовая защита от CSRF), при этом сохраняя вход по обычной ссылке.

### 8.3. OAuth 2.1 + OpenID Connect (PKCE `S256`)

Именно так работает вход через Gmail для участников `gantclub.ee`:

```mermaid
sequenceDiagram
    autonumber
    participant B as Браузер
    participant S as Rust API (gantclub.ee)
    participant G as Google Authorization Server

    B->>S: GET /api/member/auth/google/start
    S->>S: Генерация state, nonce, code_verifier + SHA-256 code_challenge
    S-->>B: 302 Redirect на Google (+ state, nonce, code_challenge, S256)
    B->>G: Пользователь подтверждает вход
    G-->>B: 302 Redirect на /api/member/auth/google/callback?code=...&state=...
    B->>S: GET callback (с временной HttpOnly cookie)
    S->>S: Проверка совпадения state (защита от CSRF/login fixation)
    S->>G: POST token endpoint (code + code_verifier + client_secret)
    G-->>S: id_token (JWT)
    S->>S: Проверка подписи по JWKS, iss, aud, exp, nonce, email_verified
    S-->>B: 302 Redirect в кабинет + Set-Cookie: __Host-gant_session
```

### 8.4. Основные классы веб-атак и меры защиты

| Атака | Суть угрозы | Основная защита |
| :--- | :--- | :--- |
| **XSS (Cross-Site Scripting)** | Исполнение чужого JS в браузере жертвы | Автоэкранирование шаблонов (Svelte/React), строгий **CSP** (без `unsafe-inline` где возможно), санитизация HTML (`DOMPurify`/ammonia), **Trusted Types** |
| **SQL Injection** | Подмена структуры SQL-запроса через ввод | **Только** параметризованные запросы (`$1, $2` / `sqlx::query!`). Никакой конкатенации строк! |
| **CSRF** | Выполнение действия от имени авторизованного пользователя с чужого сайта | `SameSite=Lax/Strict`, проверка заголовков **`Origin`** / **`Sec-Fetch-Site`**, анти-CSRF токены |
| **IDOR / BOLA** | Доступ к чужому объекту простой подменой ID в URL | Серверная проверка владения и роли **на каждом запросе** (`WHERE id = $1 AND user_id = $2`) |
| **SSRF** | Принуждение сервера сделать запрос во внутреннюю сеть (`169.254.169.254`, `127.0.0.1`) | Жёсткий allowlist хостов/схем (`https`), блокировка приватных IP-диапазонов после DNS-резолва, отключение слепых редиректов |
| **Brute-force / OTP abuse** | Перебор паролей, кодов или спам запросами | Rate limiting по IP и аккаунту, экспоненциальные задержки, короткий TTL одноразовых кодов, аудит-логи |
| **Supply-chain** | Вредоносный код в зависимости npm/crates | Lockfile (`package-lock.json`, `Cargo.lock`), `npm audit`/`cargo audit`, минимальное число зависимостей, SBOM |

### 8.5. Эталонные HTTP-заголовки безопасности (Caddyfile)

```caddyfile
header {
    Strict-Transport-Security "max-age=63072000; includeSubDomains; preload"
    X-Content-Type-Options "nosniff"
    Referrer-Policy "strict-origin-when-cross-origin"
    Permissions-Policy "camera=(), microphone=(), geolocation=(), payment=()"
    Cross-Origin-Opener-Policy "same-origin-allow-popups"
    X-Frame-Options "DENY"
    Content-Security-Policy "default-src 'self'; img-src 'self' data: https:; font-src 'self'; style-src 'self'; script-src 'self'; connect-src 'self'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'; object-src 'none'; upgrade-insecure-requests"
    -Server
}
```
> **Примечание для SvelteKit/SSG:** если используется инлайновый скрипт гидратации, вместо `'unsafe-inline'` применяйте **криптографический nonce** (для SSR) или **SHA-256 хеш** скрипта (для SSG). А для Google OAuth popup может понадобиться `same-origin-allow-popups`, чтобы окно входа корректно возвращало результат.

---

## Глава 9. Производительность веба и Core Web Vitals

### 9.1. Метрики Google Core Web Vitals

| Метрика | Что измеряет | Хорошо (Good) | Требует внимания | Плохо (Poor) |
| :--- | :--- | :--- | :--- | :--- |
| **LCP** (Largest Contentful Paint) | Скорость отрисовки главного контента (герой-фото, `<h1>`) | **≤ 2.5 с** | 2.5–4.0 с | > 4.0 с |
| **INP** (Interaction to Next Paint) | Отзывчивость интерфейса на клики/ввод за всю сессию | **≤ 200 мс** | 200–500 мс | > 500 мс |
| **CLS** (Cumulative Layout Shift) | Неожиданные сдвиги макета при загрузке | **≤ 0.1** | 0.1–0.25 | > 0.25 |

Сопутствующие диагностические метрики: **TTFB** (Time to First Byte, ориентир ≤ 800 мс) и **FCP** (First Contentful Paint, ≤ 1.8 с).

**Разделяйте лабораторные и полевые данные:**
- *Лаборатория* (Lighthouse, WebPageTest) хороша для отладки и CI-регрессий.
- *Поле / RUM* (CrUX, Google Search Console, библиотека `web-vitals`) показывает реальный опыт пользователей на недорогих Android-смартфонах и медленной мобильной связи — именно **75-й перцентиль полевых данных** учитывает Google.

### 9.2. Изображения: главный рычаг для LCP

```html
<picture>
  <source
    type="image/avif"
    srcset="/images/hero-640.avif 640w, /images/hero-1280.avif 1280w"
    sizes="(max-width: 768px) 100vw, 1200px"
  />
  <source
    type="image/webp"
    srcset="/images/hero-640.webp 640w, /images/hero-1280.webp 1280w"
    sizes="(max-width: 768px) 100vw, 1200px"
  />
  <img
    src="/images/hero-1280.jpg"
    alt="Вечерняя встреча дискуссионного клуба Gant в Таллинне"
    width="1280"
    height="720"
    fetchpriority="high"
    decoding="async"
  />
</picture>
```
- **Никогда** не ставьте `loading="lazy"` на LCP-изображение первого экрана — это откладывает его загрузку и ломает LCP! Используйте `loading="lazy"` только для картинок *ниже сгиба*.
- Всегда указывайте `width` и `height` (или `aspect-ratio` в CSS), чтобы браузер заранее зарезервировал место и CLS был равен `0`.

### 9.3. Шрифты без сдвигов и задержек

1. **Хостите шрифты локально** в формате `woff2` (избегаете лишнего DNS/TLS-рукопожатия к внешнему CDN и проблем с GDPR).
2. Делайте **subsetting** (только нужные алфавиты: латиница + кириллица + эстонские/украинские диакритические символы).
3. Предзагружайте только 1–2 критических начертания:
   ```html
   <link rel="preload" href="/fonts/inter-var.woff2" as="font" type="font/woff2" crossorigin />
   ```
   *(Атрибут `crossorigin` обязателен даже для шрифтов с того же домена, иначе браузер скачает файл дважды!)*
4. Используйте `font-display: swap` и подберите метрики fallback-шрифта (`size-adjust`, `ascent-override`), чтобы замена шрифта не сдвигала строки текста.

### 9.4. Бюджеты производительности

Установите жёсткие бюджеты в CI:
- Критический HTML (сжатый): ≤ **30–50 KB**
- Критический CSS (сжатый): ≤ **20–40 KB**
- Начальный JS на контент-странице (сжатый): ≤ **100–150 KB**
- Веб-шрифты первого экрана: ≤ **100 KB**
- Разбивайте длинные JS-вычисления (>50 мс) через `await scheduler.yield()` (с fallback на `setTimeout(0)`), чтобы браузер успевал отрисовать отклик на клик пользователя.

---

## Глава 10. Техническое SEO, мультиязычность, Schema.org и AI-поиск (GEO)

Подробная методология продвижения приведена в [Учебнике по SEO](seo-textbook.md). Здесь — инженерные механизмы, которые закладываются прямо в код и сборку сайта.

### 10.1. Краулинг, индексирование и статусы HTTP

- **`robots.txt`** управляет *обходом*, но не гарантирует исключение из индекса. Чтобы закрыть страницу (например, служебный раздел `/models/` или личный кабинет), используйте `<meta name="robots" content="noindex, nofollow">` или заголовок `X-Robots-Tag: noindex`.
- **`sitemap.xml`** включает только канонические индексируемые URL со статусом `200` и честным `<lastmod>`.
- **Честные HTTP-коды**: `301`/`308` для постоянных переездов (например, редиректы старых слагов Fienta на канонические URL событий в `gantclub.ee`), `404` для удалённых страниц (никаких «мягких 404» со статусом `200`!), `410` для навсегда удалённого контента.
- **`<link rel="canonical" href="...">`** — абсолютный URL на каждой странице, устраняющий дубли с UTM-метками и вариантами с завершающим слэшем/без него.

### 10.2. Мультиязычность (`ET / RU / EN / UK`)

Каждая языковая версия обязана указывать **полную взаимную матрицу `hreflang`** (включая ссылку на саму себя) и **`x-default`**:

```html
<link rel="canonical" href="https://gantclub.ee/events/" />
<link rel="alternate" hreflang="ru" href="https://gantclub.ee/events/" />
<link rel="alternate" hreflang="en" href="https://gantclub.ee/en/events/" />
<link rel="alternate" hreflang="et" href="https://gantclub.ee/et/events/" />
<link rel="alternate" hreflang="uk" href="https://gantclub.ee/uk/events/" />
<link rel="alternate" hreflang="x-default" href="https://gantclub.ee/events/" />
```
- Ориентир длины сниппета: `<title>` **≤ 60 символов**, `<meta name="description">` **≤ 155 символов** — уникальные на каждом языке.

### 10.3. Безопасный Schema.org JSON-LD

Структурированные данные (`Event`, `Article`, `Organization`, `BreadcrumbList`) помогают поисковикам показывать расширенные сниппеты и однозначно понимать сущности страницы.

> **Критическая ловушка безопасности:** если внутри JSON-строки окажется последовательность `</script>`, браузер преждевременно закроет тег `<script type="application/ld+json">` и выполнит внедрённый HTML/JS (**Stored XSS**!). Всегда экранируйте `<` как `\u003c` при сериализации:

```typescript
export function safeJsonLd(payload: Record<string, unknown>): string {
  return JSON.stringify(payload)
    .replaceAll('<', '\\u003c')
    .replaceAll('>', '\\u003e')
    .replaceAll('&', '\\u0026')
    .replaceAll('\u2028', '\\u2028')
    .replaceAll('\u2029', '\\u2029');
}
```

### 10.4. Оптимизация под ИИ-поиск (GEO)

Чтобы сайт находили и цитировали ChatGPT, Perplexity, Claude и Google AI Overviews:
- **`/llms.txt`** — структурированное оглавление сайта в Markdown для LLM-агентов (краткое описание клуба, ссылки на ключевые страницы и API).
- **`/llms-full.txt`** — расширенная сводка ключевых фактов, правил участия и расписания.
- **RSS 2.0 / Atom-ленты** — машиночитаемый поток новых встреч и статей.
- **IndexNow** — мгновенное push-уведомление Bing/Yandex/других поисковиков сразу после публикации или изменения URL.
- **MCP (`/.well-known/mcp.json`)** — прямой структурированный доступ для ИИ-ассистентов.
- **Ясные факты в HTML без JS**: кто, что, где, когда, сколько стоит, как зарегистрироваться.

---

## Глава 11. Тестирование, покрытие кода и формальная верификация

### 11.1. Слои тестирования

| Слой | Цель | Инструменты в `gantclub.ee` | Скорость |
| :--- | :--- | :--- | :--- |
| **Unit** | Чистая логика: парсинг дат, слагов, цен, i18n, FSM | `node --test`, `cargo test` | Миллисекунды |
| **Integration** | SQL-запросы, транзакции, OAuth, внешние API | Изолированные схемы PostgreSQL + `wiremock` | Секунды |
| **BDD (Behavior-Driven)** | Бизнес-сценарии на языке продукта | Gherkin `.feature`-сценарии + раннер | Секунды |
| **Component / SSR** | Проверка рендера и интерактивности Svelte | Svelte test runner | Секунды |
| **E2E (End-to-End)** | Критические пользовательские пути в реальном браузере | Playwright (headless Chromium) | Десятки секунд |
| **Formal Verification** | Математическое доказательство инвариантов | Rattle / AnTT | Секунды |

### 11.2. Покрытие кода и его ограничения

В `gantclub.ee` используются:
- **Фронтенд/скрипты**: встроенный `node --test --experimental-test-coverage` (lines / branches / functions).
- **Бэкенд Rust**: `cargo llvm-cov` (lines / functions / regions).

Важно помнить:
- **Line coverage** показывает лишь то, что строка выполнялась.
- **Branch coverage** проверяет оба исхода каждого `if`/`match`/тернарного оператора.
- Даже **100% покрытие** не гарантирует отсутствие багов логики (например, забытой проверки прав или неверного часового пояса). Поэтому покрытие комбинируют с **property-based testing** (рандомизированные входы), **мутационным тестированием** и **BDD-спецификациями**.

### 11.3. Формальная верификация (Rattle / AnTT)

Для самых критичных правил (например, в `gantclub.ee`: переходы статусов членства, корректность скидок и сроков, отсутствие недопустимых состояний роли администратора) применяются формальные спецификации: они доказывают, что **для всех допустимых входов** заданный инвариант не нарушается, а не только для нескольких вручную написанных примеров в тестах.

```mermaid
flowchart LR
    A["Lint + Typecheck"] --> B["Unit + Component тесты"]
    B --> C["Integration (PG test schema + wiremock)"]
    C --> D["BDD + Playwright E2E"]
    D --> E["Coverage gate (node --test / llvm-cov)"]
    E --> F["Formal check (Rattle/AnTT)"]
    F --> G["Security (SAST, Gitleaks, CodeQL, Audit)"]
    G --> H["Production Build & Deploy"]
```

---

## Глава 12. Инфраструктура, CI/CD, деплой без простоя и наблюдаемость

### 12.1. Контейнеры и hardening на Linux

При развёртывании в Docker используйте **multi-stage builds** (сборка в тяжёлом SDK-образе, запуск в минимальном `distroless`/`debian-slim`/Alpine-образе), никогда не запускайте процесс от `root` и ограничивайте доступ к файловой системе (`read_only: true`).

При прямом запуске на Linux через **`systemd`** включайте минимальные привилегии:
```ini
[Service]
User=gantclub
Group=gantclub
ExecStart=/srv/gantclub/current/bin/gantclub-server
Restart=on-failure
RestartSec=3

# Hardening
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/var/lib/gantclub
ProtectKernelTunables=true
ProtectControlGroups=true
RestrictSUIDSGID=true
LockPersonality=true
```

### 12.2. Деплой без простоя (Zero-Downtime Deployment)

Для предсобранной статики и одиночного бинарника Rust надёжный способ — **атомарная смена симлинка** (позикс-вызов `rename()` атомарен на уровне ФС):
```bash
# 1. Собираем новый релиз в отдельную директорию releases/20261228-101500
# 2. Переключаем симлинк current атомарно
ln -sfn /srv/gantclub/releases/20261228-101500 /srv/gantclub/current.tmp
mv -Tf /srv/gantclub/current.tmp /srv/gantclub/current
# 3. Мягко перезапускаем сервис и проверяем /api/health
systemctl reload-or-restart gantclub.service
```
Для кластеров с несколькими узлами применяют:
- **Blue-Green**: две идентичные среды; трафик переключается на уровне балансировщика после прохождения health-checks. Мгновенный откат!
- **Canary**: 1% → 10% → 50% → 100% трафика с автоматическим откатом при росте ошибок `5xx` или деградации `p95`/`p99`.

### 12.3. Наблюдаемость (Observability): Logs, Metrics, Traces

1. **Структурированные JSON-логи**:
   - Обязательные поля: `timestamp`, `level`, `service`, `request_id`/`trace_id`, `method`, `path`, `status`, `latency_ms`.
   - **Строго без PII и секретов**: никогда не логируйте пароли, session cookies, `Authorization`, OAuth `code`/`client_secret`, токены и личные телефоны/почту в открытом виде.
2. **Метрики**:
   - **RED** для сервисов: **R**ate (RPS), **E**rrors (% `5xx`/`4xx`), **D**uration (гистограммы `p50`/`p95`/`p99` — не среднее!).
   - **USE** для ресурсов: **U**tilization (CPU/RAM/Disk), **S**aturation (очереди, занятые соединения пула PG), **E**rrors (ошибки ФС/сети).
3. **Распределённая трассировка (OpenTelemetry)**: сквозной `traceparent` от Caddy через Rust API до конкретного SQL-запроса позволяет за секунды найти узкое место.

### 12.4. Резервное копирование PostgreSQL

> **Золотое правило эксплуатации:** *непроверенный бэкап — это не бэкап, а надежда.*

- Регулярные логические дампы (`pg_dump -Fc`) **и/или** непрерывное архивирование WAL для **PITR (Point-in-Time Recovery)** с шифрованием и хранением вне основного сервера (off-site).
- Автоматический периодический тест восстановления на отдельную временную БД с проверкой целостности таблиц и контрольных сумм.
- Зафиксированные целевые показатели: **RPO** (максимально допустимая потеря данных по времени) и **RTO** (максимально допустимое время восстановления).

---

## Приложение А. Чек-лист запуска веб-проекта в продакшен

- **Сеть и TLS:**
  - [ ] Включён HTTPS с TLS 1.3 и редиректом с HTTP → HTTPS; настроен HTTP/2 и HTTP/3.
  - [ ] Включено сжатие Brotli/Zstd/Gzip для текстовых типов, без пересжатия изображений/шрифтов.
  - [ ] Проверена матрица `Cache-Control` (hashed assets `immutable`, HTML `must-revalidate`, приватные API `no-store`).
- **HTML, A11y и CSS:**
  - [ ] Валидный семантический HTML5, один `<h1>`, корректный `<html lang="...">`, skip-link.
  - [ ] Контраст ≥ 4.5:1, видимый `:focus-visible`, тач-таргеты ≥ 24×24 (лучше 44×44).
  - [ ] Уважается `prefers-reduced-motion`, нет Layout Thrashing.
- **JS и производительность:**
  - [ ] `LCP ≤ 2.5 с`, `INP ≤ 200 мс`, `CLS ≤ 0.1` на мобильном профиле.
  - [ ] AVIF/WebP + `srcset`/`sizes` + `width`/`height`; `fetchpriority="high"` на LCP-фото; `loading="lazy"` только ниже сгиба.
  - [ ] Локальные `woff2` шрифты с `preload` (`crossorigin`) и `font-display: swap`.
- **API и база данных:**
  - [ ] Все запросы параметризованы; настроены пул соединений, таймауты и пагинация курсором.
  - [ ] Медленные запросы проверены через `EXPLAIN (ANALYZE, BUFFERS)`.
  - [ ] Миграции безопасны (expand-and-contract, `lock_timeout`, `CREATE INDEX CONCURRENTLY`).
- **Безопасность:**
  - [ ] Сессионные cookie имеют `Secure`, `HttpOnly`, `SameSite`, префикс `__Host-`.
  - [ ] OAuth 2.1 использует PKCE (`S256`), `state`, `nonce` и проверку `id_token` по JWKS.
  - [ ] Выставлены CSP, HSTS, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`.
  - [ ] Пройдены `gitleaks`, статические сканеры безопасности (SAST/CodeQL), аудит зависимостей.
- **SEO и GEO:**
  - [ ] Настроены `robots.txt`, `sitemap.xml`, `canonical`, взаимные `hreflang` + `x-default`.
  - [ ] Уникальные `title` (≤ 60) и `description` (≤ 155); экранированный Schema.org JSON-LD (`\u003c`).
  - [ ] Опубликованы `llms.txt`, RSS 2.0, `/.well-known/mcp.json`, подключён IndexNow.
- **Тесты и эксплуатация:**
  - [ ] Пройдены unit, integration, BDD, E2E и проверки покрытия.
  - [ ] Деплой выполняется атомарно с проверкой `/api/health` и планом отката.
  - [ ] JSON-логи не содержат PII/секретов; настроены алерты по `5xx`/латентности/диску.
  - [ ] Бэкапы PostgreSQL настроены off-site и проверено их реальное восстановление.

---

## Приложение Б. Глоссарий ключевых терминов

- **ACID** — набор гарантий надёжности транзакций БД (Atomicity, Consistency, Isolation, Durability).
- **BOLA / IDOR** — уязвимость авторизации, позволяющая обратиться к чужому ресурсу по его идентификатору.
- **CLS (Cumulative Layout Shift)** — метрика визуальной стабильности страницы (сумма неожиданных сдвигов макета).
- **CORS** — механизм браузера, разрешающий или запрещающий кросс-ориджин запросы из JS.
- **CSP (Content Security Policy)** — HTTP-заголовок, ограничивающий разрешённые источники скриптов, стилей, картинок и подключений.
- **Discriminated Union** — тип данных (в TS/Rust enum), каждый вариант которого однозначно определяется тегом-дискриминантом.
- **DoH / DoT** — шифрованные протоколы разрешения DNS поверх HTTPS и TLS.
- **ETag** — идентификатор версии ресурса для условных запросов (`If-None-Match` → `304`) и оптимистичных блокировок (`If-Match`).
- **GEO (Generative Engine Optimization)** — оптимизация контента и машиночитаемых сигналов под ответы ИИ-поисковиков.
- **INP (Interaction to Next Paint)** — метрика отзывчивости UI на взаимодействия пользователя.
- **JWKS** — JSON-набор публичных криптографических ключей, по которым сервер проверяет подписи JWT / `id_token`.
- **LCP (Largest Contentful Paint)** — время отрисовки самого крупного видимого элемента первого экрана.
- **MCP (Model Context Protocol)** — открытый стандарт подключения ИИ-агентов к инструментам и ресурсам приложения.
- **PITR (Point-in-Time Recovery)** — восстановление PostgreSQL на произвольную секунду по базовому бэкапу и WAL-журналам.
- **PKCE (Proof Key for Code Exchange)** — криптографическая защита обмена `authorization_code` в OAuth 2.1 от перехвата.
- **QUIC** — современный транспортный протокол поверх UDP со встроенным TLS 1.3 и независимым мультиплексированием потоков (основа HTTP/3).
- **RED / USE** — фреймворки метрик наблюдаемости для сервисов (Rate, Errors, Duration) и ресурсов (Utilization, Saturation, Errors).
- **RPO / RTO** — допустимая потеря данных по времени и допустимое время восстановления после аварии.
- **SSG / SSR / CSR / ISR** — стратегии рендеринга (статическая генерация, серверный рендеринг, клиентский, инкрементальная регенерация).
- **SSRF** — атака, заставляющая сервер выполнять сетевые запросы по адресу, заданному злоумышленником.
- **Subgrid** — возможность вложенной CSS-сетки наследовать размеры треков родительского Grid-контейнера.
- **WCAG 2.2** — международный стандарт доступности веб-контента для людей с разными особенностями восприятия и взаимодействия.
- **WebAuthn / Passkeys** — стандарт беспарольной аутентификации на базе асимметричной криптографии, устойчивый к фишингу.
- **XSS (Cross-Site Scripting)** — внедрение и исполнение произвольного скрипта в контексте доверенного сайта.

---

*Продолжение изучения в этом репозитории:*
- [Подробный учебник по всем технологиям сайта gantclub.ee](gantclub-technologies-textbook.md)
- [Архитектура GANT Club](architecture.md)
- [Алгоритмы и технологии](algorithms-and-tech.md)
- [Учебник по техническому, контентному и AI SEO](seo-textbook.md)
- [Каталог веб-атак](web-attacks.md)
- [Руководство по безопасности](security.md)
