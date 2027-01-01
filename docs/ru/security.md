[English](../security.md) | [Eesti](../et/security.md) | **Русский**

# Подробное руководство по безопасности GANT Club и инструкции для команды

Этот документ содержит исчерпывающее описание архитектуры защиты `gantclub.ee`, эталонных HTTP-заголовков, всех настроенных линтеров/сканеров безопасности и пошаговые операционные регламенты (чек-листы перед коммитом, проверка сборки, аудит продакшена, ротация ключей и реагирование на инциденты). Полный разбор всех известных классов веб-атак см. в [Энциклопедии веб-атак](web-attacks.md).

---

## 1. Эшелонированная архитектура защиты (Defense-in-Depth)

Публичная витрина сайта полностью отделена от серверной логики с привилегиями: даже полная компрометация клиентской среды на публичной странице не даёт доступа к Node.js-рантайму (его вообще нет в продакшене) или серверным шаблонам.

| Уровень | Технология / механизм | Реальная реализация в репозитории |
| --- | --- | --- |
| Публичный фронтенд | Предварительно отрендеренный статический HTML/CSS/JS, раздаваемый напрямую через Caddy (`file_server`) без Node.js в production | [atomic-build.mjs](../../scripts/atomic-build.mjs), [externalize-bootstrap.mjs](../../scripts/externalize-bootstrap.mjs) |
| Вынос bootstrap и Trusted Types | Скрипт инициализации SvelteKit выносится во внешний файл с контентным хэшем `/_app/immutable/entry/boot.<hash>.js`, регистрируется `trusted-types default`; при обнаружении любого инлайн-`<script>` (кроме `application/ld+json`) сборка аварийно прерывается | [externalize-bootstrap.mjs](../../scripts/externalize-bootstrap.mjs) |
| Бэкенд-сервер | Единый бинарник на **Rust** (`gantclub-backend`), слушающий исключительно loopback `127.0.0.1` (порт задаётся через env), с глобальным запретом `unsafe` (`#![forbid(unsafe_code)]`, `[lints.rust] unsafe_code = "forbid"`) и строгим Clippy (`-D warnings`) | [lib.rs](../../backend/src/lib.rs), [Cargo.toml](../../backend/Cargo.toml) |
| Защита от DoS и переполнения памяти | Глобальный лимит тела HTTP-запроса `DefaultBodyLimit::max(12 * 1024 * 1024)` (12 МиБ), перехват паник `catch_panic_layer()`, лимит JSON кабинета `16 KiB` (`parse_body`), лимит загрузок изображений `8 MiB` (`MAX_UPLOAD_BYTES`) | [lib.rs](../../backend/src/lib.rs), [member/http.rs](../../backend/src/member/http.rs), [store.rs](../../backend/src/store.rs) |
| Работа с БД | PostgreSQL через `sqlx` (`tls-rustls`), параметризованные запросы (`$1`, `$2`, ...), ограничение ролей на уровне схемы `CHECK (role IN ('member', 'admin'))` | [db.rs](../../backend/src/db.rs), [store.rs](../../backend/src/store.rs) |
| Пароли и constant-time проверки | `scrypt` (`N=16384, r=8, p=1`), `subtle::ConstantTimeEq` для хэшей и HMAC-подписей, length-hiding SHA-256 сравнение логина (`constant_time_eq_str`) против timing-атак | [auth.rs](../../backend/src/auth.rs) |
| Сессии и cookie админки | Подписанный HMAC-SHA256 токен `gant_admin_session` (TTL `7` дней), флаги cookie `HttpOnly; Path=/; SameSite=Strict; Secure` (при HTTPS), заголовок `Cache-Control: no-store` | [admin_http.rs](../../backend/src/admin_http.rs), [auth.rs](../../backend/src/auth.rs) |
| Сессии участников и приватность | Криптослучайные непрозрачные токены (`HttpOnly; SameSite=Lax; Path=/; Secure`), обязательные заголовки `Cache-Control: private, no-store`, `X-Robots-Tag: noindex, nofollow`, `Referrer-Policy: no-referrer` | [member/http.rs](../../backend/src/member/http.rs) |
| Защита от CSRF | Изменяющие `/api/admin/*` запросы требуют заголовок `X-Requested-With: gant-admin` + проверку `Origin` по `allowed_origins`; POST-запросы `/api/member/*` проверяют точный `Origin == svc.origin` и `Content-Type: application/json` | [admin_http.rs](../../backend/src/admin_http.rs), [member/http.rs](../../backend/src/member/http.rs) |
| Rate limiting и защита от brute-force | `dara-rate-limit::KeyedRateLimiter`: максимум `10` неудачных попыток входа в админку за `15` минут на IP; максимум `30` POST-запросов кабинета за `10` минут на IP (плюс лимиты отправки писем и email-кодов) | [auth.rs](../../backend/src/auth.rs), [member/http.rs](../../backend/src/member/http.rs) |
| OAuth 2.0 / OIDC | Криптографический `state`, привязанный к `HttpOnly`-cookie потока, проверка `nonce` внутри ID-токена, PKCE `code_verifier`, валидация RSA-подписи по JWKS и проверка `iss`/`aud`/`exp` (Google, Telegram, Facebook) | [oauth.rs](../../backend/src/member/oauth.rs), [member/http.rs](../../backend/src/member/http.rs) |
| Ролевой доступ (RBAC) | Строгий `require_auth_and_csrf` на админ-эндпоинтах; `svc.is_admin(&member)` на `/api/member/admin/*` и смене ролей с запретом снятия админки с самого себя | [admin_http.rs](../../backend/src/admin_http.rs), [member/http.rs](../../backend/src/member/http.rs) |
| Авторизация MCP API | Streamable HTTP JSON-RPC 2.0 на `/api/mcp`: публичное чтение и запись строго по `Authorization: Bearer <MCP_ADMIN_TOKEN>`; чтение черновиков (`status: "draft"`) без токена заблокировано | [mcp.rs](../../backend/src/mcp.rs) |
| Санитизация URL, данных и файлов | Проверка всех ссылок и медиа через `dara_sanitize::validate_safe_href`; загрузка изображений принимает только `JPEG`/`PNG`/`WebP`/`AVIF` до 8 МиБ, очищает имя файла и перекодирует в WebP; `preview_image` пропускает только `[a-z0-9-.].webp` и запрещает `..` | [models.rs](../../backend/src/models.rs), [store.rs](../../backend/src/store.rs), [admin_http.rs](../../backend/src/admin_http.rs) |
| Кодирование вывода (anti-XSS / injection) | `serializeJsonLd` экранирует `<` в `\u003c`; фиды XML/RSS/Sitemap экранируют сущности (`escapeXml`); экспорт календаря экранирует ICS (`escapeIcsText`/`push_escaped_ics`); внешние ссылки имеют `rel="noopener noreferrer"` | [site.ts](../../src/lib/site.ts), [ai-feeds.ts](../../src/lib/ai-feeds.ts), [calendar.ts](../../src/lib/calendar.ts) |
| Формальная верификация бизнес-правил | **Rattle** + **AnTT** математически доказывают инварианты `ticket_in_stock` и `subscription_flags` на всём диапазоне `i64` с расширением до `i128` против переполнений | [availability.rs](../../backend/src/member/availability.rs), [Lib.antt](../../backend/proofs/Lib.antt) |

---

## 2. Эталон HTTP-заголовков безопасности (Production)

Живой домен `https://gantclub.ee` отдаёт строгий набор браузерных политик изоляции и транспорта, автоматически проверяемый командой `npm run security:headers` ([check-security.mjs](../../scripts/check-security.mjs)):

| Заголовок | Значение в production | От каких угроз защищает |
| --- | --- | --- |
| `Strict-Transport-Security` | `max-age=63072000; includeSubDomains; preload` | SSL Stripping, откат на HTTP, перехват первого соединения (MitM) |
| `Content-Security-Policy` | `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self' data:; img-src 'self' data: https://tile.openstreetmap.org; connect-src 'self'; base-uri 'self'; form-action 'self'; frame-ancestors 'self'; object-src 'none'; require-trusted-types-for 'script'; trusted-types default svelte-trusted-html; upgrade-insecure-requests` | Stored/Reflected/DOM XSS, инъекция `<script>`, Clickjacking, подмена `<base>`, угон `<form action>`, загрузка плагинов, небезопасные DOM-приёмники (Trusted Types) |
| `Content-Security-Policy` (`/admin/`) | Отдельная строгая политика с `frame-ancestors 'none'` и `X-Robots-Tag: noindex, nofollow` | Встраивание админ-панели в чужой `<iframe>` и индексация поисковиками |
| `X-Content-Type-Options` | `nosniff` | Атаки через MIME-сниффинг (попытка выполнить картинку/текст как JS) |
| `X-Frame-Options` | `SAMEORIGIN` (и `frame-ancestors 'none'` в `/admin/`) | Защита от Clickjacking в устаревших браузерах |
| `Referrer-Policy` | `strict-origin-when-cross-origin` (`no-referrer` на API кабинета) | Утечка внутренних путей URL, OAuth `code`/`state` или параметров во внешний `Referer` |
| `Permissions-Policy` | `accelerometer=(), camera=(), display-capture=(), fullscreen=(self), geolocation=(), gyroscope=(), magnetometer=(), microphone=(), payment=(), serial=(), usb=()` | Доступ скомпрометированных зависимостей к камере, микрофону, геолокации, USB и датчикам |
| `Cross-Origin-Opener-Policy` | `same-origin` | Атаки через `window.opener` и изоляция от Spectre-утечек через чужие вкладки |
| `Cross-Origin-Resource-Policy` | `same-site` | Запрет кросс-доменного подключения ресурсов сайта чужими сайтами |
| `Cross-Origin-Embedder-Policy` | `unsafe-none` | Совместимость загрузки картографических тайлов с `https://tile.openstreetmap.org` |
| `Origin-Agent-Cluster` | `?1` | Принудительное выделение отдельного браузерного агента/процесса для источника |
| `X-Permitted-Cross-Domain-Policies` | `none` | Блокировка кросс-доменных политик Flash/PDF-движков |
| `X-XSS-Protection` | `0` | Отключение устаревшего XSS-аудитора браузера (мог сам создавать XS-Leak уязвимости) |
| `Cache-Control` | `no-cache, no-store, must-revalidate` (`private, no-store` / `no-store` в API/админке) | Оседание токенов, анкет и админ-ответов в прокси-кешах и CDN |

---

## 3. Подробный справочник по всем линтерам и сканерам безопасности

### Быстрые команды локальной проверки

```bash
# Запустить все доступные локальные проверки безопасности (отсутствующие опциональные бинарники будут пропущены с предупреждением):
npm run security

# Строгий режим: падать, если отсутствует ХОТЯ БЫ ОДИН сканер + проверить живые заголовки prod:
npm run security -- --strict --headers https://gantclub.ee

# Только статический аудит репозитория (без сети и без сборки):
npm run security:static

# Аудит исходников + готовой статической сборки build/:
npm run security:build

# Проверка HTTP-заголовков живого сайта https://gantclub.ee:
npm run security:headers

# Проверка уязвимостей зависимостей, лицензий и банов (npm + cargo-audit + cargo-deny):
npm run security:audit
```

### Подробная матрица инструментов

| Инструмент | Конфигурация / код | Что именно проверяет | Команда локально | В GitHub Actions |
| --- | --- | --- | --- | --- |
| **Собственный статический и live-сканер** | [scripts/check-security.mjs](../../scripts/check-security.mjs), [tests/security.test.ts](../../tests/security.test.ts) | 1) Наличие `#![forbid(unsafe_code)]` в Rust.<br>2) Исключение `.env*`, `.members/`, `AGENTS.md`, `*.local` в `.gitignore`.<br>3) Явные `permissions:` во всех workflow.<br>4) Запрет `eval()`, `new Function()`, `.innerHTML`, `.outerHTML`, `.insertAdjacentHTML()`, `document.write()`, `javascript:` и неаннотированных `{@html}` в `src/` и `server/public/`.<br>5) В `build/`: запрет `.env*`, `*.map`, `*.pem`, `*.key`, `.git`, неэкранированных инлайн-`<script>`, `on*=`, `javascript:`/`vbscript:` URI и `<a target="_blank">` без `noopener`.<br>6) Наличие и строгость всех заголовков на `https://gantclub.ee` (и отсутствие утечки версий в `Server` / `X-Powered-By`). | `npm run security:build` и `npm run security:headers` | `Security` (`node-security`) и `CI` (`svelte`) |
| **ESLint (правила безопасности JS/TS/Svelte)** | [eslint.config.js](../../eslint.config.js) | `no-eval`, `no-implied-eval`, `no-new-func`, `no-script-url`, `no-proto`, `no-caller`, `no-extend-native`, запрет `document.write`/`writeln`/`.insertAdjacentHTML`, AST-запрет присваивания `.innerHTML`/`.outerHTML`, `svelte/no-at-html-tags`, `svelte/no-target-blank`, `svelte/no-raw-special-elements`. | `npm run lint` | `Lint` (`frontend`) и `Security` (`node-security`) |
| **`npm audit` + безопасная установка** | [package-lock.json](../../package-lock.json) | Аудит всех зависимостей Node.js по базе GitHub Advisory Database; в security-пайплайне используется `npm ci --ignore-scripts` для блокировки атак через `postinstall`-скрипты. | `npm audit --audit-level=moderate` | `Security` (`node-security`) |
| **`cargo-audit` (RustSec)** | [backend/Cargo.lock](../../backend/Cargo.lock) | Сверка всех 390+ зависимостей Rust с базой уязвимостей RustSec (`advisory-db`). | `cargo audit --file backend/Cargo.lock` | `Security` (`rust-security`) |
| **`cargo-deny`** | [backend/deny.toml](../../backend/deny.toml) | Проверка `advisories` (yanked-версии запрещены; временно игнорируются лишь два транзитивных `unmaintained`-уведомления `chrono`/`chrono-tz` из `sqlx 0.9` с комментарием-обоснованием), `licenses` (белый список OSI-совместимых SPDX-лицензий), `bans` (запрет OpenSSL — только чистый `rustls`, запрет `*`-wildcards на crates.io), `sources` (только `crates.io` и проверенный `https://github.com/stden/dara.git`). | `cargo deny --manifest-path backend/Cargo.toml check` | `Security` (`rust-security`) |
| **Rust `forbid(unsafe_code)` + Clippy** | [backend/Cargo.toml](../../backend/Cargo.toml) | Гарантия отсутствия небезопасной работы с памятью и всех предупреждений компилятора/линтера, запрет `dbg!()`, `todo!()`, `unimplemented!()`. | `cargo clippy --locked --manifest-path backend/Cargo.toml --all-targets -- -D warnings` | `CI` (`rust`) |
| **Gitleaks (сканер секретов)** | [.gitleaks.toml](../../.gitleaks.toml) | Сканирует всю Git-историю (`gitleaks git`) и рабочую директорию (`gitleaks dir`): стандартные правила Gitleaks + 4 проектных правила (`SESSION_SECRET`, `MCP_ADMIN_TOKEN`, `FIENTA_API_KEY`, пароли в удалённых PostgreSQL URL). | `gitleaks git --config .gitleaks.toml --redact --no-banner && gitleaks dir --config .gitleaks.toml --redact --no-banner .` | `Security` (`secrets`) |
| **Ruff (`S`, `B`, `I`)** | [ruff.toml](../../ruff.toml) | Правила безопасности flake8-bandit (`S*`), потенциальные баги (`B*`) и порядок импортов (`I*`) в Playwright-тестах `tests/e2e`. | `ruff check tests/e2e` | `Lint` (`python`) и `Security` (`python-shell-security`) |
| **Bandit** | [.bandit.yaml](../../.bandit.yaml) | Глубокий AST-анализ Python-кода (инъекции `subprocess`, небезопасные URL-схемы в `urllib`, уязвимые XML-парсеры XXE/Billion Laughs). | `bandit -c .bandit.yaml -q -r tests/e2e` | `Lint` (`python`) и `Security` (`python-shell-security`) |
| **ShellCheck** | `scripts/*.sh` | Поиск небезопасных подстановок переменных, word splitting, command injection и ошибок `set -euo pipefail` в shell-скриптах. | `shellcheck scripts/*.sh` | `Lint` (`workflows`) и `Security` (`python-shell-security`) |
| **`actionlint` + `yamllint`** | [.yamllint.yml](../../.yamllint.yml) | Поиск инъекций выражений `${{ ... }}` в GitHub Actions, некорректных `permissions:`, небезопасных триггеров и синтаксических ошибок YAML. | `actionlint && yamllint --strict .github` | `Lint` (`workflows`) |
| **GitHub CodeQL** | [.github/workflows/security.yml](../../.github/workflows/security.yml) | Семантический анализ потоков данных (taint tracking) для `actions`, `javascript-typescript` и `python` при каждом push/PR в `main` и еженедельно по понедельникам в 04:17 UTC. | Запускается на GitHub Actions | `Security` (`codeql`) |

### Установка полного набора сканеров локально (Linux x86_64)

```bash
# 1. Инструменты Rust
cargo install cargo-audit cargo-deny --locked

# 2. Gitleaks v8.30.1
GITLEAKS_VERSION=8.30.1
curl -fsSL "https://github.com/gitleaks/gitleaks/releases/download/v${GITLEAKS_VERSION}/gitleaks_${GITLEAKS_VERSION}_linux_x64.tar.gz" \
  | sudo tar -xz -C /usr/local/bin gitleaks

# 3. Python SAST и YAML/Workflow/Shell-линтеры
python3 -m pip install ruff==0.17.8 bandit==1.9.4 yamllint==1.38.0
sudo apt-get update && sudo apt-get install -y --no-install-recommends shellcheck
go install github.com/rhysd/actionlint/cmd/actionlint@v1.7.12
```

### Как правильно оформлять исключения (Suppression Policy)

- **Никогда не отключайте правило безопасности целиком** ради быстрого прохождения CI.
- Сначала исправьте источник проблемы в коде (валидация схемы URL, параметризация SQL, отказ от `innerHTML`/`{@html}`).
- Если правило срабатывает на заведомо безопасный тестовый или обёрточный участок:
  - **ESLint**: добавьте точечный комментарий `// eslint-disable-next-line <rule> -- <техническое обоснование>` ровно над одной строкой (например, в негативном тесте на отклонённый `javascript:` URI).
  - **Ruff / Bandit**: сначала реализуйте реальную защитную проверку в коде (проверьте `scheme in ("http", "https")` перед `urlopen` и отсутствие `<!DOCTYPE`/`<!ENTITY` перед парсингом XML), и только потом добавьте парную строчную аннотацию `# noqa: S310  # nosec B310`.
  - **Gitleaks**: в [.gitleaks.toml](../../.gitleaks.toml) разрешается добавлять в allowlist только подтверждённые публичные не-секреты (например, публичный ключ верификации IndexNow, отдаваемый как статический файл `/8f3c2e7b4a915d60e12c8b4f903a7d1e.txt`) или синтетические тестовые соли строго с привязкой к пути файла.
  - **`cargo-deny`**: допускается игнорировать только `unmaintained`-предупреждения без эксплуатируемых CVE с указанием причины и транзитивного источника.

---

## 4. Перечни и базы CVE, проверка на уязвимости и порядок их закрытия

Полная инструкция с Mermaid-схемой жизненного цикла, 7 уровнями аудита, матрицей приоритизации `KEV + EPSS + CVSS + Reachability` и пошаговыми регламентами закрытия вынесена в отдельный документ: **[Полное руководство по проверке на уязвимости, реестрам CVE и их закрытию](vulnerability-management-and-cve-guide.md)**.

### Основные официальные перечни CVE и базы уязвимостей

| Реестр / База | Ссылка | Назначение |
| --- | --- | --- |
| **CVE.org (MITRE)** | https://www.cve.org/ | Первичный международный реестр идентификаторов `CVE-YYYY-NNNNN` |
| **NIST NVD** | https://nvd.nist.gov/ | Карточки CVE с оценками **CVSS v3.1 / v4.0**, **CPE**, **CWE** и патчами |
| **CISA KEV** | https://www.cisa.gov/known-exploited-vulnerabilities-catalog | Каталог активно эксплуатируемых CVE (приоритет закрытия **P0**) |
| **FIRST EPSS** | https://www.first.org/epss/ | Вероятность эксплуатации CVE в ближайшие 30 дней |
| **MITRE CWE** | https://cwe.mitre.org/ | Классификатор корневых слабостей кода и архитектуры (`CWE-79`, `CWE-89`, `CWE-352`, …) |
| **ENISA EUVD** | https://euvd.enisa.europa.eu/ | Европейский реестр уязвимостей ЕС (NIS2 / CRA) |
| **OSV.dev** | https://osv.dev/ | Единая open-source база для npm, Cargo, PyPI, Go и Linux-пакетов |
| **GitHub Advisory DB** | https://github.com/advisories | Рекомендации `GHSA-*` (источник данных `npm audit` и Dependabot) |
| **RustSec** | https://rustsec.org/advisories/ | База `RUSTSEC-*` для крейтов Rust (`cargo-audit`, `cargo-deny`) |

### Краткий порядок закрытия уязвимости (5 шагов)

1. **Проверить все уровни:** `npm audit --audit-level=moderate`, `cargo audit --file backend/Cargo.lock`, `cargo deny --manifest-path backend/Cargo.toml check`, `gitleaks`, `npm run security -- --strict --headers https://gantclub.ee`.
2. **Оценить приоритет и достижимость:** сверить с **CISA KEV** и **EPSS**, проверить цепочку включения (`npm explain <pkg>`, `cargo tree -i <crate>`).
3. **Закрыть источник:** обновить lockfile (`npm audit fix` без слепого `--force`, затем `npm run check`; либо `cargo update -p <crate>`), исправить код/конфиг (CWE) или срочно ротировать скомпрометированные секреты и сессии.
4. **Поставить барьер невозврата:** добавить регрессионный тест и правило в [eslint.config.js](../../eslint.config.js) или [check-security.mjs](../../scripts/check-security.mjs).
5. **Пересобрать и проверить без простоя:** атомарная сборка (`node scripts/atomic-build.mjs`), `systemctl reload caddy`, зелёный прогон [.github/workflows/security.yml](../../.github/workflows/security.yml).

---

## 5. Пошаговые операционные регламенты (Playbooks)

### Регламент A: Чек-лист разработчика перед коммитом и PR

1. **Авторизация и CSRF**: каждый новый изменяющий обработчик в `/api/admin/*` вызывает `require_auth_and_csrf(&s, &headers, true)`; каждый админ-метод в портале участников проверяет `svc.is_admin(&member)`; каждый пишущий MCP-инструмент вызывает `is_mcp_admin`.
2. **SQL-инъекции**: только биндинги `sqlx::query("... $1 ...")`. Никакой конкатенации пользовательских строк в SQL.
3. **XSS и экранирование**: никаких новых `{@html}`, `innerHTML`, `eval`, `document.write`; JSON-LD пропускается через `serializeJsonLd`; XML и `.ics` — через `escapeXml` и `escapeIcsText`/`push_escaped_ics`; все ссылки с `target="_blank"` имеют `rel="noopener noreferrer"`.
4. **URL и редиректы**: внешние ссылки валидируются через `dara_sanitize::validate_safe_href` или строгий белый список `https://`; редиректы остаются внутри `/account/...` без пользовательских `next=` URL.
5. **Файлы и загрузки**: при добавлении загрузки проверяются максимальный размер, белый список типов, безопасное имя без `..` и перекодирование содержимого.
6. **OAuth и токены**: проверки `state`, `nonce`, PKCE `code_verifier`, подписи JWKS, `iss`/`aud`/`exp` не ослабляются; секреты, OAuth `code` и одноразовые коды никогда не попадают в логи.
7. **Отсутствие утечек секретов и ПДн**: проверьте `git diff --cached` и прогоните `gitleaks git --config .gitleaks.toml --redact --no-banner`. В коммит не должны попадать `.env*`, `.members/`, `AGENTS.md`, `static/images/events/`, личные номера телефонов или юрлица.
8. **Зависимости**: после любого обновления `Cargo.toml` или `package.json` выполните `npm run security:audit`.
9. **Единый скан безопасности**: `npm run security -- --strict` завершается с `0` ошибок.
10. **Тесты и 100% покрытие**: `npm run test:coverage` (100% lines/branches/functions), `npm run test:svelte`, `npm run check`, `cargo llvm-cov` (пороги CI 98/96/99).

### Регламент B: Проверка изолированной сборки перед выкладкой релиза

1. Скопируйте исходники во временный каталог (`mktemp -d`), исключив `.git`, `.env*`, `.members/`, `node_modules`, `backend/target` (см. [Инструкцию по деплою](deployment.md)).
2. Выполните чистую установку и сборку: `npm ci && INDEXNOW_DISABLE=1 npm run build`.
3. Проведите автоматический аудит всех 160+ HTML-страниц новой сборки:
   ```bash
   node scripts/check-security.mjs --root . --build build
   ```
4. Проверьте отсутствие утекших файлов и карт исходников в `build/`:
   ```bash
   find build -maxdepth 4 \( -name ".env*" -o -name "*.map" -o -name "AGENTS.md" -o -name ".git" \)
   ```
5. Прогоните Playwright E2E проверки (`tests/e2e/test_public_site.py`, `tests/e2e/test_member_admin.py`, `tests/e2e/test_articles_mcp.py`) до атомарного переключения `/srv/gantclub/build`.

### Регламент C: Безопасный аудит живого сервера (`https://gantclub.ee`)

Выполняется после каждого обновления Caddy, TLS, DNS или бэкенда:

1. **Автоматическая проверка всех заголовков безопасности**:
   ```bash
   npm run security:headers
   ```
2. **Проверка TLS-сертификата и редиректов HTTP -> HTTPS / `www` -> apex**:
   ```bash
   curl -sSI http://gantclub.ee | head -n 5
   curl -sSI https://www.gantclub.ee | head -n 5
   echo | openssl s_client -servername gantclub.ee -connect gantclub.ee:443 2>/dev/null \
     | openssl x509 -noout -dates -subject -issuer
   ```
3. **Проверка недоступности служебных и секретных путей (ожидается `404` или `403`, ни в коем случае не `200`)**:
   ```bash
   for p in /.env /.env.admin /.env.members /.git/HEAD /AGENTS.md; do
     code=$(curl -sS -o /dev/null -w "%{http_code}" "https://gantclub.ee${p}")
     echo "${p} -> HTTP ${code}"
   done
   ```
4. **Негативные проверки Auth / CSRF / RBAC / MCP**:
   ```bash
   # Админ API без cookie -> 401
   curl -sS -o /dev/null -w "GET /api/admin/events -> %{http_code}\n" https://gantclub.ee/api/admin/events
   # Список участников без прав admin -> 401/403
   curl -sS -o /dev/null -w "GET /api/member/admin/members -> %{http_code}\n" https://gantclub.ee/api/member/admin/members
   # POST без Origin и не-JSON Content-Type -> 403
   curl -sS -X POST -o /dev/null -w "POST /api/member/apply (no Origin) -> %{http_code}\n" \
     -H "Content-Type: text/plain" -d '{}' https://gantclub.ee/api/member/apply
   # Запись через MCP без Bearer-токена -> JSON-RPC isError: true
   curl -sS -X POST -H "Content-Type: application/json" \
     -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"delete_article","arguments":{"slug":"nonexistent"}}}' \
     https://gantclub.ee/api/mcp
   ```

### Регламент D: Защита сервера, PostgreSQL и регламент ротации секретов

1. **Права доступа к секретам на диске**:
   ```bash
   sudo chown gantclub:gantclub /srv/gantclub/.env.admin /srv/gantclub/.env.members
   sudo chmod 600 /srv/gantclub/.env.admin /srv/gantclub/.env.members
   sudo chmod 700 /srv/gantclub/.members
   ```
2. **Сетевая изоляция**: `gantclub-backend` обязан слушать только loopback (`127.0.0.1`, порт из env; снаружи закрыт Caddy), PostgreSQL — только loopback или внутреннюю сеть Docker (`DATABASE_URL`) под непривилегированной ролью `gantclub` (без прав `SUPERUSER`).
3. **Порядок ротации каждого ключа и секрета**:
   - **`SESSION_SECRET`**: сгенерируйте через `openssl rand -hex 32`, замените в `.env.admin`, перезапустите `gantclub-admin.service` (все старые админ-cookie мгновенно станут недействительными).
   - **`ADMIN_PASSWORD_HASH`**: запустите `node scripts/set-admin-password.mjs <user> <new-strong-password>`, проверьте права `0600` на `.env.admin`, перезапустите сервис.
   - **`MCP_ADMIN_TOKEN`**: сгенерируйте `openssl rand -base64 36`, обновите `.env.admin` и авторизованных MCP-клиентов, перезапустите сервис и проверьте отклонение старого токена.
   - **OAuth-секреты (`GOOGLE_CLIENT_SECRET`, `FACEBOOK_CLIENT_SECRET`, `TELEGRAM_CLIENT_SECRET`)**: выпустите новый ключ в консоли провайдера, обновите `.env.members`, перезапустите сервис, проверьте живой вход в `/account/`, затем отзовите старый секрет у провайдера.
   - **`FIENTA_API_KEY` и `SMTP_PASSWORD`**: перевыпустите ключи у провайдера, обновите `.env.members`, перезапустите сервис, проверьте синхронизацию Fienta и отправку email-кода.

### Регламент E: План реагирования на инцидент безопасности (Incident Response)

1. **Обнаружение и первичная оценка (0–15 мин)**: зафиксируйте аномалию в логах Caddy, `journalctl -u gantclub-admin -n 200`, PostgreSQL или алертах GitHub/Gitleaks.
2. **Локализация и сдерживание (15–30 мин)**:
   - При подозрении на компрометацию админки или MCP немедленно остановите `gantclub-admin.service` (`sudo systemctl stop gantclub-admin`) или заблокируйте `/api/admin/*` и `/api/mcp` в Caddy — публичная статика продолжит работать без перерыва.
   - При атаке на конкретные эндпоинты заблокируйте источник на уровне фаервола / Cloudflare WAF.
3. **Немедленная ротация ключей**: смените все потенциально затронутые секреты по Регламенту D, очистите активные таблицы `member_sessions` / `oauth_flows` в PostgreSQL при компрометации сессий.
4. **Сбор доказательств**: сохраните логи Caddy, `journalctl`, снимки `event_backups`/`article_backups`, вывод `git log` и активные SSH-сессии до ротации логов.
5. **Устранение причины и регрессионный тест**: исправьте уязвимость в коде/конфигурации, добавьте тест (unit + Playwright E2E + правило в `scripts/check-security.mjs` или `eslint.config.js`), добейтесь зелёного прохождения всех CI-проверок.
6. **Пересборка и закрытие**: выполните атомарную пересборку (`node scripts/atomic-build.mjs`), прогоните Регламент C против `https://gantclub.ee`, оформите отчёт о причинах и при необходимости уведомьте субъектов ПДн / инспекцию в установленные GDPR 72 часа.
