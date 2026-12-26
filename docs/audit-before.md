**English** | [Eesti](et/audit-before.md) | [Русский](ru/audit-before.md)

# Initial Technical Audit of GANT Club (`https://gantclub.ee/`)

- **Audit date:** 2026-12-09 (club time zone: `Europe/Tallinn`, EET `UTC+02:00` / EEST `UTC+03:00`)
- **Project directory:** `<project-root>`
- **Production URL:** `https://gantclub.ee/` (308 redirect from `http://gantclub.ee/` and `http(s)://www.gantclub.ee/`)
- **Local preview:** `vite preview` (`http://127.0.0.1:4173/`, `HTTP 200 OK`)

---

## 1. Tech Stack and Architecture

| Component | Current State |
| --- | --- |
| **Framework** | SvelteKit `^3.5.2`, Svelte `^5.60.2` (Runes: `$state`, `$derived`) |
| **Bundler / Language** | Vite `^8.4.2`, TypeScript `~6.0.3`, Node.js `v26.14.0` (`^22.18 \|\| >=24`) |
| **HTML Rendering** | **SSG (Static Site Generation)** via `@sveltejs/adapter-static` `^4.0.1` and `export const prerender = true;` in `src/routes/+layout.ts` |
| **Fonts & Icons** | Local `@fontsource/manrope` (800) and `@fontsource/golos-text` (400, 600); `@lucide/svelte` `^1.89.0` |
| **Web server (production)** | Caddy (`HTTP/1.1`, `HTTP/2`, `HTTP/3`, `zstd`/`gzip` compression, Let's Encrypt TLS, serving `build/`) |
| **Source routes** | Single route `/` (`src/routes/+page.svelte` + `src/routes/homepage.css`), 1 HTML file `build/index.html` |
| **Documentation** | No `README.md` in repository |

### Original Repository Structure Before Changes

```text
.
├── package.json
├── tsconfig.json
├── vite.config.ts
├── src/
│   ├── app.html
│   ├── lib/
│   │   └── events.ts
│   └── routes/
│       ├── +layout.ts
│       ├── +page.svelte
│       └── homepage.css
├── static/
│   ├── favicon.svg
│   └── images/
│       ├── club-conversation-small.webp (800×640, 62 KiB)
│       ├── club-conversation.webp       (1402×1122, 166 KiB)
│       └── club-table.webp              (1050×788, 110 KiB)
└── tests/
    └── events.test.ts
```

The adapter is passed to the SvelteKit plugin in `vite.config.ts`, and prerendering is enabled in `src/routes/+layout.ts`. During the audit, `npm run check` finished with zero diagnostics and both original tests passed. The default build writes to `build/`, which Caddy serves publicly. Verification builds use a separate output directory.

---

## 2. Baseline Lighthouse Scores

Lab measurements were taken in Chrome 159.0.8154.58 using Lighthouse 13.7.0 with the standard mobile profile and the `desktop` profile, one cold run per combination. Local preview scores are used to compare against the new build. Public Caddy has a separate HTTP, compression, and caching configuration.

| Environment | Mode | Performance | Accessibility | Best Practices | SEO | FCP, s | LCP, s | TBT, ms | CLS | Transferred, KiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Preview | Mobile | 100 | 100 | 100 | 100 | 0.75 | 1.80 | 0 | 0.022 | 290.2 |
| Preview | Desktop | 100 | 100 | 100 | 100 | 0.33 | 0.46 | 0 | 0.002 | 290.2 |
| Production | Mobile | 100 | 100 | 100 | 100 | 0.90 | 1.50 | 5 | 0.015 | 295.2 |
| Production | Desktop | 100 | 100 | 100 | 100 | 0.24 | 0.35 | 0 | 0.001 | 297.1 |

In lab runs, LCP and CLS stay within the 2.5 s and 0.1 thresholds. Real-world Core Web Vitals require field data, including INP ([Web Vitals definitions and thresholds](https://web.dev/articles/vitals)).

1. `image-delivery-insight` estimates potential savings up to 83 KiB on mobile and 91 KiB on desktop. The "About the club" illustration weighs 111,882 bytes and loads as a single 1050 × 788 file even though it renders at 372 CSS px wide on mobile.
2. Public Caddy caches images for one day. Hashed `/_app/immutable/*` assets already use one year. Lighthouse estimates repeat-visit savings of 69 KiB across two images.
3. Lighthouse flags the stylesheet as render-blocking, estimating potential mobile savings of 110 ms locally and 140 ms on production.

---

## 3. Network Requests, Console, and Link Check

- **Browser console errors and `pageerror`:** `0` errors, `0` warnings.
- **Homepage network requests:** 19 requests (`1 HTML`, `1 CSS`, `9 JS chunks`, `2 WebP`, `6 WOFF2`), all `HTTP 200`, with no external trackers or third-party CDNs.
- **Check of all external and utility URLs:**

| URL | Status | Note |
| --- | --- | --- |
| `https://t.me/GantClub` | `200` | Club Telegram channel |
| `https://fienta.com/et/novaya-strana-novaya-zhizn-ili-novyy-vyzov` | `200` | Tickets (10 December 2026) |
| `https://eventeeka.com/ru/tallinn/event/relokatsiya/fi-217520` | `200` | Archive link (10 December 2026) |
| `https://fienta.com/et/duhi-vne-pravil` | `200` | Tickets (16 December 2026) |
| `https://stayhappening.com/e/...O8J` | `200` | Archive link (16 December 2026) |
| `https://fienta.com/et/koroli-i-igrushki` | `200` | Tickets (17 December 2026) |
| `https://stayhappening.com/e/...PAS` | `200` | Archive link (17 December 2026) |
| `https://fienta.com/et/na-ushedshie-poezda-bilety-ne-prodayutsya` | `200` | Tickets (21 December 2026) |
| `https://eventeeka.com/ru/tallinn/event/na-ushedshie-poezda-bilety-ne-prodayutsya/fi-217974` | `200` | Archive link (21 December 2026) |
| `https://eventeeka.com/ru/tallinn/event/finansovye-moshenniki-kak-raspoznat-obman-i-sohranit-dengi/fi-217967` | `200` | Past event (3 December 2026) |
| `https://tbcest.eu/events/gant-ai-career` | `200` | Past event (25 November 2026) |
| `https://viidad.ee/tallinn/events/tondi-27-tallinn-2026-11-23` | `200` | Past event (23 November 2026) |
| `https://gantclub.ee/robots.txt` | `200` | Synthetic Caddy response (not in repo, includes redundant `Disallow: /api/`) |
| `https://gantclub.ee/sitemap.xml` | `200` | Synthetic Caddy response with 1 URL (`/`), omits events |
| `https://gantclub.ee/llms.txt` | **`404`** | File missing |

---

## 4. Technical SEO and Content Structure Audit

Confirmed gaps found in DOM and source HTML:

1. **Single-page layout with no dedicated event URLs:**
   - The 7 real events have no `/events/{slug}/` pages, `/events/` catalog, or `/events/archive/`.
   - Clicking any event immediately sends visitors off `gantclub.ee` to third-party ticket aggregators (`fienta.com`, `eventeeka.com`, `stayhappening.com`, `viidad.ee`, `tbcest.eu`). Search engines cannot index individual club events on `gantclub.ee`.
2. **Missing `<link rel="canonical">` in HTML `<head>`** (only an HTTP `Link` header from Caddy is present).
3. **No Open Graph or Twitter/X Card meta tags:** missing `og:title`, `og:description`, `og:type`, `og:url`, `og:image`, `og:site_name`, `og:locale`, `twitter:card`, `twitter:title`, `twitter:description`, `twitter:image`, and no prepared `1200×630` social preview image.
4. **No JSON-LD (`application/ld+json`):** no `Organization`, `Event`, `BreadcrumbList`, or `ItemList`.
5. **Non-descriptive homepage `<h1>`:** the current `<h1>` only contains the slogan `«Хороший разговор меняет всё.»`, while the key entity description («Дискуссионный клуб в Таллинне») sits in `<p class="eyebrow">`.
6. **`robots.txt`, `sitemap.xml`, and `llms.txt` are missing from the project:** the site relies on a single-URL web-server stub instead of generating the sitemap from real routes and domain data.

---

## 5. Domain Model Audit (`src/lib/events.ts`)

1. **Broken Single Source of Truth:** `day: '10'`, `month: 'декабря'`, and `time: '18:30–20:00'` are duplicated manually alongside `startsAt` and `endsAt` instead of being formatted in `Europe/Tallinn` with DST transitions (`UTC+02:00` / `UTC+03:00`).
2. **Unstructured entities:**
   - Speakers explicitly named in descriptions (`Катрин Шейн`, `Александра Линд`, `Андрей Кедрин`, `Станислав Круз`, `Ольга`) are embedded in plain `description` text, so they do not render in list cards or appear in `performer` JSON-LD.
   - Venues (`Tondi 27`, `XO Studio, Pärnu mnt 146`, `T35 — The Breakfast Club`, `Sarle Art Gallery & Studio`) are stored as a single `venue?: string` instead of a typed `Venue` (`name`, `streetAddress`, `city`, `country`) — and non-featured homepage events hide venue and description completely.
   - Prices (`'10 €'`, `'22 €'`, `'15 €'`, `'19 €'`) are stored as `ticketPrice?: string` instead of a typed `TicketOffer` (`price`, `currency`, `url`, `availability`).
3. **No stable `id` or `slug`** on events, and no validation of required fields or date invariants (`endDate > startDate`, unique `id`/`slug`).

---

## 6. Responsive Layout, UX, and Accessibility Audit (320 px – 2560 px)

Full-page screenshots and DOM geometry checks were captured across 11 viewports: `320`, `360`, `375`, `390`, `414`, `768`, `1024`, `1280`, `1440`, `1920`, and `2560 px` (plus the open mobile menu at `375 px`).

### What Already Works Well
- **Horizontal scroll:** `0` overflows (`scrollWidth === innerWidth` across all 11 widths from `320 px` to `2560 px`), with no global `overflow-x: hidden`.
- **Color contrast (WCAG AA/AAA):** all text pairs clear WCAG AA comfortably (minimum `5.51:1` on `.featured-category`, `5.99:1` on secondary text over `#efeee8`, `15.91:1` on primary text `#181c24` over `#f8f7f2`).
- **Basic accessibility:** includes `.skip-link`, `aria-expanded`/`aria-controls`, and `Escape` dismissal for the mobile menu returning focus to the toggle button.

### Confirmed Layout and UX Issues

1. **Word crowding in `Manrope 800` headings due to excessive negative tracking:**
   - CSS sets `letter-spacing: -0.073em` (`h1`), `-0.062em` (`h2`), `-0.045em` (`.archive h3`), and `-0.025em` (`.event-row-title`).
   - On `320–768 px` screenshots, Cyrillic word spaces visually collapse: *«Духи вне правил»* reads like *«Духи внеправил»*, *«Как распознать»* like *«Какраспознать»*, *«ИИ и ваша карьера»* like *«ИИи ваша карьера»*, *«билеты не»* like *«билетыне»*.
2. **Cramped tablet layout at `768 px` (`@media (max-width: 760px)`):**
   - Because of the `760 px` breakpoint, `768 px` tablets activate the 3-column desktop header (`gap: 38px`) and 2-column Hero, squeezing the photo into a narrow vertical strip (`min-height: 423px`) while crowding the headline.
3. **Abrupt desktop-first typography instead of smooth `clamp()` and mobile-first scaling:**
   - `h1` jumps non-monotonically: `85px` (desktop) → `71px` (`≤1170px`) → `59px` (`≤960px`) → **`65px`** (`≤760px`, suddenly growing on smaller screens!) → `55px` (`≤460px`) → `47px` (`≤355px`).
4. **Undersized touch targets (`< 44×44 px`):**
   - Mobile menu button `.menu-toggle`: `43×43 px`.
   - Header button `.header-action`: height `43 px`; `.desktop-nav a` links: height `37 px`.
   - Inline CTA links `.text-link` (*«О клубе»*, *«Анонсы в Telegram»*, *«Выбрать встречу»*) and footer contact links (`mailto:`, `tel:`): height only **`17 px`**.
   - Logo link `.brand`: height `29–33 px`.
5. **Duplicate DOM navigation and mobile menu limits:**
   - Header renders both `<nav class="desktop-nav">` and `<nav class="mobile-nav">` simultaneously.
   - Mobile menu lacks a primary action (jumping to upcoming events) and does not close on outside click or viewport resize.
6. **Missing event card details and weak above-the-fold conversion hierarchy:**
   - Above the fold only links to «Смотреть афишу» and «О клубе»; the next event's title and date appear below the hero image.
   - Other upcoming events (16, 17, 21 December) hide description, speaker, and venue address on the homepage even though `events.ts` already contains them, with no reusable `EventCard` component.

## 7. Compatibility and Progressive Enhancement

- Playwright 1.65.3, WebKit 27.2, 390 px: original homepage returned 200 with no horizontal overflow or console errors. The menu opened on click and closed with `Escape`, returning focus.
- Chromium with JavaScript disabled rendered the heading, schedule, and links in prerendered HTML. The mobile menu toggle has no effect without JS.
- In Chromium with `Array.prototype.toSorted` removed, the original homepage returned HTTP 200 but crashed during hydration with a «500» screen and `toSorted is not a function`, reproducing missing support in older engines.
- The original browser scenario set to 22 December 2026 moves events to the archive, yet only three are shown on the homepage with no full archive page.

## 8. Raw Results

Raw outputs were saved locally outside the repository. Both the public production homepage and original local preview matched SHA-256 `index.html` = `06c4ef617c7efc5eaba7bb2454d7785d099108a83b67d2b276b749a1cf87277d`.

| Artifact | Files |
| --- | --- |
| Lighthouse HTML and JSON | `local-mobile.report.*`, `local-desktop.report.*`, `production-mobile.report.*`, `production-desktop.report.*` |
| Network and browser outputs | `browser.json` |
| Full-page local build screenshots | `local-<width>.png`, widths 320 to 2560 px |
| Production and WebKit | `production-390.png`, `production-1440.png`, `local-390-webkit.png` |

Re-run the local audit against the original Vite preview (add `--preset=desktop` for desktop):

```bash
npx --yes lighthouse@13.7.0 http://127.0.0.1:4173/ \
  --chrome-flags='--headless --no-sandbox' \
  --output=json --output=html --output-path=./lighthouse-before/local-mobile
```
