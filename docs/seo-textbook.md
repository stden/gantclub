**English** | [Eesti](et/seo-textbook.md) | [Русский](ru/seo-textbook.md)

# GANT Club Technical, Content & AI Search (SEO / GEO) Textbook

- Live public textbook article on the site: **[https://gantclub.ee/news/web-security-and-seo-textbook/](https://gantclub.ee/news/web-security-and-seo-textbook/)**
- Companion security references: [Security Handbook](security.md) · [Web Attacks Encyclopedia (38 Classes)](web-attacks.md)

---

## Chapter 1. Crawling, Indexability & Single-Source-of-Truth Rendering

Modern SEO starts before content is written: search bots must reliably fetch complete HTML without executing brittle client-side API cascades, and every discovery surface must agree on canonical URLs.

- **Prerendered Static HTML**: SvelteKit prerenders every public page (`export const prerender = true`, `trailingSlash = 'always'`), including homepage, schedule, archive, events, news/articles, about, contacts, and locale roots (`/en/`, `/et/`, `/uk/`). Both browsers with JavaScript disabled and crawlers receive full semantic HTML immediately.
- **Canonical Redirects & Status Hygiene**:
  - `http://gantclub.ee/*` and `https://www.gantclub.ee/*` permanently redirect (`HTTP 308`) to canonical `https://gantclub.ee/...`.
  - Unknown routes return real HTTP `404` status serving compiled `404.html` (avoiding soft-404 indexing bloat).
  - Private portals (`/admin/`, `/api/admin/*`, `/api/member/*`, `/api/mcp`) send `X-Robots-Tag: noindex, nofollow`, `Cache-Control: no-store`, and are disallowed in `robots.txt` alongside SvelteKit internal `*__data.json` endpoints.
- **`robots.txt` & XML Sitemap**: Generated dynamically at build time from the same PostgreSQL catalog via [robots.txt/+server.ts](../src/routes/robots.txt/+server.ts) and [sitemap.xml/+server.ts](../src/routes/sitemap.xml/+server.ts) / [sitemap.ts](../src/lib/sitemap.ts), including `image:image` extensions (`image:loc`, `image:title`) and `lastmod` timestamps.

---

## Chapter 2. Multilingual SEO (`hreflang`, `x-default`, and Localized Routing)

GANT Club serves audiences across **Russian** (`/`), **English** (`/en/`), **Estonian** (`/et/`), and **Ukrainian** (`/uk/`):

- Every localized homepage links all four variants symmetrically via `<link rel="alternate" hreflang="ru|en|et|uk" ...>` plus `<link rel="alternate" hreflang="x-default" href="https://gantclub.ee/">`.
- Each page specifies its exact self-referencing `<link rel="canonical" href="https://gantclub.ee/...">` and `<html lang="...">`.
- `hreflang` completeness is continuously verified by automated SSR tests ([seo.test.ts](../tests/seo.test.ts)) and live Playwright E2E tests ([test_public_site.py](../tests/e2e/test_public_site.py)).

---

## Chapter 3. On-Page Semantic HTML, Heading Hierarchy & Media SEO

Search engines and screen readers parse document outline and media signals together:

- **One Unique `<h1>` per Page**, paired with unique `<title>` (`<= 60` chars target where feasible) and compelling `<meta name="description">`.
- **Clean Section Hierarchy**: `<h1>` -> table of contents `<nav class="article-toc">` -> `<h2 id="section-N">` chapters -> `<h3 id="section-N">` subsections -> `<ul><li>` / `<pre><code>` / `<p>`. Verified cleanly by `parseArticleBlocks` ([articles.ts](../src/lib/articles.ts)) without unsafe HTML injection.
- **Image Optimization**: Bespoke `1200x675` (16:9) WebP assets in `/static/images/gallery/` with explicit `width`, `height`, `alt`, and `decoding="async"` eliminate Cumulative Layout Shift (`CLS = 0.0000`) while enriching Google Image Sitemap and Open Graph cards.

---

## Chapter 4. Structured Data (Schema.org JSON-LD) & E-E-A-T Signals

[site.ts](../src/lib/site.ts) generates validated JSON-LD graphs embedded via [PageMeta.svelte](../src/lib/components/PageMeta.svelte):

| Page Type | JSON-LD Schema Graph |
| --- | --- |
| Homepage / Hub Pages | `WebSite` + `Organization` + `BreadcrumbList` |
| Event Detail (`/events/<slug>/`) | `BreadcrumbList` + `Event` (Tallinn ISO-8601 offsets, `EventScheduled`/`EventCancelled`/`EventRescheduled`, `Place` + `GeoCoordinates`, `Person` speakers, `inLanguage`, `Offer` on Fienta, `image`) |
| News / Textbook / Articles (`/news/<slug>/`) | `BreadcrumbList` + `NewsArticle` / `Article` (`headline`, `description`, `datePublished`, `dateModified`, `author`, `publisher`, `image`, `mainEntityOfPage`) |
| Club Overview (`/about/`) | `AboutPage` + `FAQPage` (`Question` / `acceptedAnswer`) |

All JSON-LD payloads pass through `serializeJsonLd()` replacing `<` with `\u003c` so user/content strings can never trigger `<script>` breakout XSS.

---

## Chapter 5. Performance & Core Web Vitals (`LCP`, `INP`, `CLS`)

Speed directly governs crawl budget, mobile rankings, and visitor retention ([audit-after.md](audit-after.md)):

- **Zero Runtime Server Overhead**: Static files served by Caddy with HTTP/2 & HTTP/3 (`alt-svc: h3=":443"`), self-hosted `@fontsource` fonts (preloaded display weights, zero third-party CDN latency), compressed WebP imagery, and minimal client JS hydration (`TBT = 0 ms`).
- **Automated Performance Regression Gate**: Every push runs **Benchmarks** (`bench:quick` frontend/SSR timings and Criterion Rust microbenchmarks) in GitHub Actions ([benchmarks.yml](../.github/workflows/benchmarks.yml)).

---

## Chapter 6. AI Search Optimization (GEO / AEO), RSS, MCP & IndexNow

Search is no longer only "ten blue links" — LLM answer engines, aggregators, and AI agents discover and cite structured machine-readable endpoints:

- **`/llms.txt` & `/llms-full.txt`**: Clean curated Markdown summaries and full catalog descriptions ([ai-feeds.ts](../src/lib/ai-feeds.ts)) giving AI assistants verified dates, venues, speakers, article bodies, and `/api/mcp` discovery URLs without scraping noise or tracker URLs (`fbclid` / redirect wrappers stripped).
- **`/rss.xml`**: RSS 2.0 XML feed combining upcoming events and published articles/news with `escapeXml()` safety.
- **`/.well-known/mcp.json` & `/api/mcp`**: Public read-only Model Context Protocol endpoint enabling compliant AI agents to query verified schedules, venues, calendars, and articles directly.
- **IndexNow ([indexnow.mjs](../scripts/indexnow.mjs))**: Automatically submits canonical `sitemap.xml` URLs upon production release swaps to search engines supporting the IndexNow protocol, verified by `/8f3c2e7b4a915d60e12c8b4f903a7d1e.txt`.

---

## Chapter 7. How Security & SEO Mutually Reinforce Each Other

1. **HTTPS + HSTS (`max-age=63072000; includeSubDomains; preload`)**: Google explicitly uses HTTPS as a ranking signal; strict HSTS prevents duplicate `http://` vs `https://` canonical splitting and protects link equity.
2. **Strict CSP + Trusted Types + Zero XSS**: Prevents malicious script injection, spam pharma cloaking, and hidden SEO doorway links from tarnishing domain reputation (`Google Safe Browsing`).
3. **Clean URL Sanitization & Tracker Stripping**: Removing Facebook `l.php` wrappers and `fbclid` yields clean outbound/canonical links and cleaner crawl logs.
4. **Preventing Cache Deception & Private Route Indexing**: `noindex, nofollow` + `no-store` + auth gates keep member data and draft previews completely out of search caches.
5. **Pre-Release Parity Gate**: Every build passes `npm run check`, `npm run test:coverage` (100% coverage on [seo.test.ts](../tests/seo.test.ts), [sitemap.ts](../src/lib/sitemap.ts), [ai-feeds.ts](../src/lib/ai-feeds.ts)), `npm run security:build`, and Playwright SEO/crawl tests ([test_public_site.py](../tests/e2e/test_public_site.py)) before deployment.
