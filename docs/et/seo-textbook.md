[English](../seo-textbook.md) | **Eesti** | [Русский](../ru/seo-textbook.md)

# GANT Clubi tehnilise, sisu- ja AI-otsingu (SEO / GEO) õpik

- Avalik koondõpik veebis: **[https://gantclub.ee/news/web-security-and-seo-textbook/](https://gantclub.ee/news/web-security-and-seo-textbook/)**
- Turvajuhendid: [Turvajuhend](security.md) · [Kõigi veebirünnakute entsüklopeedia](web-attacks.md)

---

## 1. Roomamine, indekseerimine ja üks tõeallikas

- **Eelgenereeritud staatiline HTML**: SvelteKit ehitab kõik avalikud lehed (`prerender = true`, `trailingSlash = 'always'`) ette — nii otsimootorid kui ka JavaScriptita külastajad saavad täieliku HTML-i kohe kätte.
- **Staatuskoodid ja kanoonilised URL-id**: `http://` ja `www` suunatakse `HTTP 308` kaudu aadressile `https://gantclub.ee/...`; tundmatud teed tagastavad päris `HTTP 404`; `/admin/` ja API-d kasutavad `X-Robots-Tag: noindex, nofollow` ning on välistatud failis `robots.txt`.
- **Dünaamiline `robots.txt` ja `sitemap.xml`**: ehitatakse otse PostgreSQL-i kataloogist ([sitemap.ts](../../src/lib/sitemap.ts)), sh `image:image` pildilinkide ja `lastmod` kuupäevadega.

## 2. Mitmekeelne SEO (`hreflang`, `x-default`)

Avaleht toetab nelja keelt (`/` — `ru`, `/en/` — `en`, `/et/` — `et`, `/uk/` — `uk`) koos sümmeetriliste `<link rel="alternate" hreflang="...">`, `x-default`, unikaalsete kanooniliste viidete ja `<html lang="...">` atribuutidega.

## 3. Semantiline HTML ja meedia optimeerimine

- Igal lehel on üks `<h1>`, unikaalne `<title>` ja `<meta name="description">`.
- Õpikud ja artiklid kasutavad `parseArticleBlocks` ([articles.ts](../../src/lib/articles.ts)) abil navigeeritavat sisukorda (`<nav class="article-toc">`), peatükke (`<h2>`), alajaotusi (`<h3>`), loendeid (`<ul>`) ja koodiplokke (`<pre><code>`) ilma `{@html}` süstideta.
- `1200x675` WebP-illustratsioonid (`/static/images/gallery/`) hoiavad `CLS = 0.0000`.

## 4. Struktureeritud andmed (Schema.org JSON-LD)

[site.ts](../../src/lib/site.ts) ja [PageMeta.svelte](../../src/lib/components/PageMeta.svelte) genereerivad valideeritud `WebSite`, `Organization`, `BreadcrumbList`, `Event`, `NewsArticle`/`Article` ja `FAQPage` graafe. `serializeJsonLd()` asendab `<` märgiga `\u003c`, tõkestades skriptiväljumise.

## 5. Kiirus ja Core Web Vitals (`LCP`, `INP`, `CLS`)

Caddy serveerib staatilist HTML-i HTTP/2 ja HTTP/3 kaudu, `@fontsource` fondid on omamajutatud (ilma väliste CDN-ide viivituseta), `TBT = 0 ms`, ja iga push käivitab jõudlusmõõdikud töövoos [benchmarks.yml](../../.github/workflows/benchmarks.yml).

## 6. AI-otsing (GEO / AEO), RSS, MCP ja IndexNow

- `/llms.txt` ja `/llms-full.txt` ([ai-feeds.ts](../../src/lib/ai-feeds.ts)): struktureeritud Markdown LLM-agentidele ilma jälgimisparameetriteta.
- `/rss.xml`: XML-põhine RSS 2.0 voog `escapeXml()` kaitsega.
- `/.well-known/mcp.json` ja `/api/mcp`: avalik lugemine AI-agentidele.
- IndexNow ([indexnow.mjs](../../scripts/indexnow.mjs)): automaatne `sitemap.xml` URL-ide teavitus pärast reliisi vahetust.

## 7. Kuidas turvalisus ja SEO teineteist võimendavad

HSTS (`preload`), range CSP + Trusted Types, jälgimislinkide puhastus ja privaatmarsruutide `noindex` kaitsevad domeeni mainet, väldivad duplikaat-URL-e ja tagavad usaldusväärse indekseerimise.
