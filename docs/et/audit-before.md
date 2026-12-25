[English](../audit-before.md) | **Eesti** | [Русский](../ru/audit-before.md)

# GANT Clubi algne tehniline audit (`https://gantclub.ee/`)

- **Auditi kuupäev:** 2026-12-09 (klubi ajavöönd: `Europe/Tallinn`, EET `UTC+02:00` / EEST `UTC+03:00`)
- **Projektikataloog:** `<project-root>`
- **Tootmis-URL:** `https://gantclub.ee/` (308 suunamine aadressidelt `http://gantclub.ee/` ja `http(s)://www.gantclub.ee/`)
- **Kohalik eelvaade:** `vite preview` (`http://127.0.0.1:4173/`, `HTTP 200 OK`)

---

## 1. Tehnoloogiapinu ja arhitektuur

| Komponent | Hetkeseis |
| --- | --- |
| **Framework** | SvelteKit `^3.5.2`, Svelte `^5.60.2` (Runes: `$state`, `$derived`) |
| **Bundler / Keel** | Vite `^8.4.2`, TypeScript `~6.0.3`, Node.js `v26.14.0` (`^22.18 \|\| >=24`) |
| **HTML genereerimine** | **SSG (Static Site Generation)** adapteriga `@sveltejs/adapter-static` `^4.0.1` ja `export const prerender = true;` failis `src/routes/+layout.ts` |
| **Fondid ja ikoonid** | Kohalikud `@fontsource/manrope` (800) ja `@fontsource/golos-text` (400, 600); `@lucide/svelte` `^1.89.0` |
| **Veebiserver (tootmine)** | Caddy (`HTTP/1.1`, `HTTP/2`, `HTTP/3`, tihendamine `zstd`/`gzip`, Let's Encrypt TLS, kataloogi `build/` serveerimine) |
| **Lähtekoodi marsruudid** | Üks marsruut `/` (`src/routes/+page.svelte` + `src/routes/homepage.css`), 1 HTML-fail `build/index.html` |
| **Dokumentatsioon** | Repositooriumis puudub `README.md` |

### Algne repositooriumi struktuur enne muudatusi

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

Adapter antakse SvelteKiti pluginale failis `vite.config.ts`, eelrenderdamine on lubatud failis `src/routes/+layout.ts`. Auditi ajal lõppes `npm run check` ilma vigadeta ja mõlemad algsed testid läbisid. Vaikimisi kirjutab ehitus kataloogi `build/`, mida Caddy serveerib avalikult. Kontroll-ehitused kasutavad eraldi väljundkataloogi.

---

## 2. Algsed Lighthouse'i tulemused

Laborimõõtmised tehti Chrome 159.0.8154.58 brauseris Lighthouse 13.7.0-ga, kasutades standardset mobiiliprofiili ja `desktop` profiili, üks külm käivitus kombinatsiooni kohta. Uue ehitusega võrdlemiseks kasutatakse algse ehituse kohalikke tulemusi. Avalikul Caddyl on eraldi HTTP-, tihendus- ja vahemäluseadistus.

| Keskkond | Režiim | Performance | Accessibility | Best Practices | SEO | FCP, s | LCP, s | TBT, ms | CLS | Ülekanne, KiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Preview | Mobile | 100 | 100 | 100 | 100 | 0,75 | 1,80 | 0 | 0,022 | 290,2 |
| Preview | Desktop | 100 | 100 | 100 | 100 | 0,33 | 0,46 | 0 | 0,002 | 290,2 |
| Production | Mobile | 100 | 100 | 100 | 100 | 0,90 | 1,50 | 5 | 0,015 | 295,2 |
| Production | Desktop | 100 | 100 | 100 | 100 | 0,24 | 0,35 | 0 | 0,001 | 297,1 |

Laboris jäävad LCP ja CLS piiridesse 2,5 s ja 0,1. Tegelike Core Web Vitals näitajate hindamiseks on vaja väljaandmeid, sh INP ([Web Vitals definitsioonid ja läved](https://web.dev/articles/vitals)).

1. `image-delivery-insight` hindab võimalikku kokkuhoidu kuni 83 KiB mobiilis ja 91 KiB lauaarvutis. „Klubist" illustratsioon on 111 882 baiti ja laaditakse ühe 1050 × 788 failina, kuigi mobiilivaates on laius 372 CSS px.
2. Avalik Caddy hoiab pilte vahemälus ühe päeva. Räsitud `/_app/immutable/*` varadele on juba määratud üks aasta. Lighthouse hindab korduvkülastustel kahe pildi pealt kokkuhoiuks 69 KiB.
3. Lighthouse märgib laadilehe renderdust blokeerivaks. Hinnanguline võit mobiilis on kohalikult 110 ms ja avalikul lehel 140 ms.

---

## 3. Võrgupäringud, konsool ja linkide kontroll

- **Brauseri konsooli vead ja `pageerror`:** `0` viga, `0` hoiatust.
- **Avalehe võrgupäringud:** 19 päringut (`1 HTML`, `1 CSS`, `9 JS chunks`, `2 WebP`, `6 WOFF2`), kõik staatusega `HTTP 200`, välised jälgijad ja kolmandate osapoolte CDN-id puuduvad.
- **Kõigi väliste ja teenus-URL-ide kontroll:**

| URL | Staatus | Märkus |
| --- | --- | --- |
| `https://t.me/GantClub` | `200` | Klubi Telegrami kanal |
| `https://fienta.com/et/novaya-strana-novaya-zhizn-ili-novyy-vyzov` | `200` | Piletid (10. detsember 2026) |
| `https://eventeeka.com/ru/tallinn/event/relokatsiya/fi-217520` | `200` | Arhiivilink (10. detsember 2026) |
| `https://fienta.com/et/duhi-vne-pravil` | `200` | Piletid (16. detsember 2026) |
| `https://stayhappening.com/e/...O8J` | `200` | Arhiivilink (16. detsember 2026) |
| `https://fienta.com/et/koroli-i-igrushki` | `200` | Piletid (17. detsember 2026) |
| `https://stayhappening.com/e/...PAS` | `200` | Arhiivilink (17. detsember 2026) |
| `https://fienta.com/et/na-ushedshie-poezda-bilety-ne-prodayutsya` | `200` | Piletid (21. detsember 2026) |
| `https://eventeeka.com/ru/tallinn/event/na-ushedshie-poezda-bilety-ne-prodayutsya/fi-217974` | `200` | Arhiivilink (21. detsember 2026) |
| `https://eventeeka.com/ru/tallinn/event/finansovye-moshenniki-kak-raspoznat-obman-i-sohranit-dengi/fi-217967` | `200` | Möödunud üritus (3. detsember 2026) |
| `https://tbcest.eu/events/gant-ai-career` | `200` | Möödunud üritus (25. november 2026) |
| `https://viidad.ee/tallinn/events/tondi-27-tallinn-2026-11-23` | `200` | Möödunud üritus (23. november 2026) |
| `https://gantclub.ee/robots.txt` | `200` | Caddy sünteetiline vastus (pole repos, sisaldab liigset `Disallow: /api/`) |
| `https://gantclub.ee/sitemap.xml` | `200` | Caddy sünteetiline vastus 1 URL-iga (`/`), ei sisalda üritusi |
| `https://gantclub.ee/llms.txt` | **`404`** | Fail puudub |

---

## 4. Tehnilise SEO ja sisustruktuuri audit

DOM-i ja lähtekoodi HTML-i kontrollimisel leitud puudused:

1. **Üheleheline struktuur ilma omaette ürituste URL-ideta:**
   - Seitsmel reaalsel üritusel puuduvad lehed `/events/{slug}/`, kataloog `/events/` ja arhiiv `/events/archive/`.
   - Üritusel klõpsamine viib külastaja kohe domeenilt `gantclub.ee` välisele piletivahendajale (`fienta.com`, `eventeeka.com`, `stayhappening.com`, `viidad.ee`, `tbcest.eu`). Otsimootorid ei saa üksikuid üritusi domeenil `gantclub.ee` indekseerida.
2. **HTML `<head>` sees puudub `<link rel="canonical">`** (olemas on vaid Caddy HTTP `Link` päis).
3. **Puuduvad Open Graph ja Twitter/X Card metatagid:** puuduvad `og:title`, `og:description`, `og:type`, `og:url`, `og:image`, `og:site_name`, `og:locale`, `twitter:card`, `twitter:title`, `twitter:description`, `twitter:image` ning ettevalmistatud `1200×630` sotsiaalmeedia eelvaatepilt.
4. **Puudub JSON-LD (`application/ld+json`):** ei ole `Organization`, `Event`, `BreadcrumbList` ega `ItemList` skeeme.
5. **Mitteinformatiivne avalehe `<h1>`:** praegune `<h1>` sisaldab vaid loosungit `«Хороший разговор меняет всё.»`, samas kui põhikirjeldus («Дискуссионный клуб в Таллинне») on pandud elemendi `<p class="eyebrow">` sisse.
6. **Projektis puuduvad `robots.txt`, `sitemap.xml` ja `llms.txt`:** leht tugineb ühe URL-iga veebiserveri asendusele selle asemel, et genereerida sisukaart tegelikest marsruutidest ja domeenimudelist.

---

## 5. Domeenimudeli audit (`src/lib/events.ts`)

1. **Single Source of Truth põhimõtte rikkumine:** väljad `day: '10'`, `month: 'декабря'` ja `time: '18:30–20:00'` on käsitsi dubleeritud `startsAt` ja `endsAt` kõrval, selle asemel et vormindada need automaatselt `Europe/Tallinn` ajavööndis koos suve-/talveaja üleminekuga (`UTC+02:00` / `UTC+03:00`).
2. **Struktureerimata olemid:**
   - Kirjeldustes nimetatud esinejad (`Катрин Шейн`, `Александра Линд`, `Андрей Кедрин`, `Станислав Круз`, `Ольга`) on lihttekstina väljas `description`, mistõttu ei kuvata neid kaartidel ega lisata JSON-LD `performer` väljale.
   - Asukohad (`Tondi 27`, `XO Studio, Pärnu mnt 146`, `T35 — The Breakfast Club`, `Sarle Art Gallery & Studio`) on ühe sõnena `venue?: string`, mitte tüübitud `Venue` (`name`, `streetAddress`, `city`, `country`) — ning avalehel on mitte-esimeste ürituste asukoht ja kirjeldus täielikult peidetud.
   - Hinnad (`'10 €'`, `'22 €'`, `'15 €'`, `'19 €'`) on sõnena `ticketPrice?: string`, mitte tüübitud `TicketOffer` (`price`, `currency`, `url`, `availability`).
3. **Puuduvad püsivad `id` ja `slug`** ning kohustuslike väljade ja kuupäevainvariantide kontroll (`endDate > startDate`, `id`/`slug` unikaalsus).

---

## 6. Kohanduva kujunduse, UX-i ja ligipääsetavuse audit (320 px – 2560 px)

Täislehekülje ekraanipildid ja DOM-geomeetria mõõtmised tehti kõigil 11 kontrolllaiusel: `320`, `360`, `375`, `390`, `414`, `768`, `1024`, `1280`, `1440`, `1920`, `2560 px` (ning avatud mobiilimenüüga laiusel `375 px`).

### Mis juba töötab hästi
- **Horisontaalne kerimine:** `0` ülevoolu (`scrollWidth === innerWidth` kõigil 11 laiusel alates `320 px` kuni `2560 px`), globaalset `overflow-x: hidden` ei kasutata.
- **Värvikontrast (WCAG AA/AAA):** kõik tekstipaarid läbivad WCAG AA suure varuga (miinimum `5.51:1` elemendil `.featured-category`, `5.99:1` teisejärgulisel tekstil taustal `#efeee8`, `15.91:1` põhitekstil `#181c24` taustal `#f8f7f2`).
- **Baasligipääsetavus:** olemas `.skip-link`, `aria-expanded`/`aria-controls` ning mobiilimenüü sulgemine klahviga `Escape` koos fookuse tagastamisega nupule.

### Kinnitatud kujundus- ja UX-probleemid

1. **Sõnade kokkukleepumine pealkirjades `Manrope 800` liigse negatiivse tähevahe tõttu:**
   - CSS määrab `letter-spacing: -0.073em` (`h1`), `-0.062em` (`h2`), `-0.045em` (`.archive h3`), `-0.025em` (`.event-row-title`).
   - Ekraanipiltidel `320–768 px` sulanduvad kirillitsa sõnavahed kokku: *«Духи вне правил»* loeb kui *«Духи внеправил»*, *«Как распознать»* kui *«Какраспознать»*, *«ИИ и ваша карьера»* kui *«ИИи ваша карьера»*, *«билеты не»* kui *«билетыне»*.
2. **Kitsas tahvelarvuti paigutus laiusel `768 px` (`@media (max-width: 760px)`):**
   - `760 px` murdepunkti tõttu aktiveerub laiusel `768 px` 3-veeruline töölauapäis (`gap: 38px`) ja 2-veeruline Hero, kus foto surutakse kitsaks vertikaalseks ribaks (`min-height: 423px`) ja pealkiri jääb vasakule kokku surutuks.
3. **Hüppeline desktop-first tüpograafia sujuva `clamp()` ja mobile-first asemel:**
   - `h1` suurus hüppab mittemonotoonselt: `85px` (desktop) → `71px` (`≤1170px`) → `59px` (`≤960px`) → **`65px`** (`≤760px`, järsk suurenemine väiksemal ekraanil!) → `55px` (`≤460px`) → `47px` (`≤355px`).
4. **Liiga väikesed puutealasid (`< 44×44 px`):**
   - Mobiilimenüü nupp `.menu-toggle`: `43×43 px`.
   - Päisenupp `.header-action`: kõrgus `43 px`; lingid `.desktop-nav a`: kõrgus `37 px`.
   - Tekstilingid `.text-link` (*«О клубе»*, *«Анонсы в Telegram»*, *«Выбрать встречу»*) ja jaluse kontaktid (`mailto:`, `tel:`): kõrgus vaid **`17 px`**.
   - Logo link `.brand`: kõrgus `29–33 px`.
5. **Dubleeritud DOM-navigeerimine ja mobiilimenüü piirangud:**
   - Päises renderdatakse samaaegselt `<nav class="desktop-nav">` ja `<nav class="mobile-nav">`.
   - Mobiilimenüüs puudub põhitoiming (hüpe tulevaste ürituste juurde) ning menüü ei sulgu väljaspool klõpsamisel ega akna suuruse muutmisel.
6. **Puuduvad andmed ürituste kaartidel ja nõrk esimese ekraani konversioonihierarhia:**
   - Esimesel ekraanil on ainult lingid «Смотреть афишу» ja «О клубе». Järgmise ürituse pealkiri ja kuupäev ilmuvad järgmises sektsioonis pildi all.
   - Ülejäänud tulevastel üritustel (16., 17., 21. detsember) on avalehel kirjeldus, esineja ja asukoht peidetud, kuigi need on `events.ts` failis olemas; eraldi korduvkasutatav `EventCard` komponent puudub.

## 7. Ühilduvus ja järkjärguline täiustamine

- Playwright 1.65.3, WebKit 27.2, 390 px: algne avaleht tagastas 200 ilma horisontaalse ülevoolu ja konsooli vigadeta. Menüü avanes klõpsuga ja sulgus klahviga `Escape`, tagastades fookuse.
- Keelatud JavaScriptiga Chromium kuvas pealkirja, kava ja lingid eelrenderdatud HTML-is. Mobiilimenüü nupp ilma JS-ita ei toimi.
- Eemaldatud `Array.prototype.toSorted` meetodiga Chromium tagastas algse avalehe HTTP 200, kuid hüdratsioonil ilmus ekraan «500» ja viga `toSorted is not a function`, mis kordab vanemate mootorite puuduvat tuge.
- Kuupäevale 22. detsember 2026 seatud brauseristsenaarium liigutab üritused arhiivi, kuid avalehel on näha ainult kolm ning täisarhiivi leht puudub.

## 8. Toorandmed

Andmed salvestati kohalikult väljaspool repositooriumi. Avaliku tootmisversiooni ja algse kohaliku eelvaate `index.html` SHA-256 räsi ühtis — `06c4ef617c7efc5eaba7bb2454d7785d099108a83b67d2b276b749a1cf87277d`.

| Artifakt | Failid |
| --- | --- |
| Lighthouse HTML ja JSON | `local-mobile.report.*`, `local-desktop.report.*`, `production-mobile.report.*`, `production-desktop.report.*` |
| Võrgu- ja brauseritulemused | `browser.json` |
| Algse kohaliku ehituse täisekraanipildid | `local-<laius>.png`, laiused 320 kuni 2560 px |
| Tootmine ja WebKit | `production-390.png`, `production-1440.png`, `local-390-webkit.png` |

Kohalikku auditit saab korrata algse Vite eelvaate vastu (lauaarvuti profiili jaoks lisa `--preset=desktop`):

```bash
npx --yes lighthouse@13.7.0 http://127.0.0.1:4173/ \
  --chrome-flags='--headless --no-sandbox' \
  --output=json --output=html --output-path=./lighthouse-before/local-mobile
```
