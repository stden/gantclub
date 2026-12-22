[English](README.md) | **Eesti** | [Русский](README.ru.md)

# GANT Club

Tallinnas tegutseva GantClub.ee aruteluklubi veebileht. SvelteKit genereerib ehitamisel HTML-i avalehele, kavale, arhiivile, uudistele ja artiklitele, ürituste lehtedele, klubi tutvustusele ja kontaktidele. Backend (halduspaneel, liikmekontod ja MCP API) on kirjutatud Rustis (`backend/`), kasutades jagatud teeke [`dara`](https://github.com/stden/dara).

## Arhitektuur

Kogu serveripoolne käitusloogika töötab ühes **Rusti** binaarfailis (`gantclub-backend`, hallatav systemdi kaudu, kuulab aadressil `127.0.0.1:3842`, `#![forbid(unsafe_code)]`). SvelteKit töötab ainult ehitamise ajal, luues staatilised failid, mida serveerib Caddy — tootmises puudub Node.js käituskeskkond. Vaata [täielikku arhitektuurijuhendit](docs/et/architecture.md).

```mermaid
flowchart TB
    Browser["Brauser (külastajad, liikmed, administraatorid)"]
    MCPClient["Tehisintellekti agendid ja MCP kliendid"]

    Caddy["Caddy servaproksi (TLS, HTTP/2-3, zstd/gzip)"]
    Static["Staatiline HTML kataloogis build/ (file_server, ilma Node.js-ita)"]

    subgraph RustServer["Rusti server: gantclub-backend (Axum + Tokio + dara, 127.0.0.1:3842)"]
        Admin["Halduspaneel ja API (/admin/, /api/admin/*)"]
        Members["Liikmed, OAuth ja maksed (/api/member/*)"]
        MCP["MCP API (/api/mcp, /.well-known/mcp.json)"]
        Core["Jagatud Rusti tuum (dara-* teegid, sqlx, rustls)"]
    end

    PG["PostgreSQL (üritused, artiklid, liikmed, sessioonid, OTP)"]
    OAuth["OAuth / OIDC (Google Gmail PKCE S256, Facebook, Telegram)"]
    SMTP["SMTP server (lettre TLS/STARTTLS)"]
    Fienta["Fienta (API ja maksevärav)"]

    subgraph BuildTime["Ainult ehitamise ajal (CI või administraatori uuesti ehitus)"]
        SvelteKit["SvelteKit SSG (@sveltejs/adapter-static)"]
    end

    Browser --> Caddy
    MCPClient --> Caddy

    Caddy -->|"/*, /events/, /news/, /account/, vood"| Static
    Caddy -->|"/admin/*, /api/admin/*"| Admin
    Caddy -->|"/api/member/*"| Members
    Caddy -->|"/api/mcp, /.well-known/mcp.json"| MCP

    Admin --> Core
    Members --> Core
    MCP --> Core

    Core --> PG
    Members --> OAuth
    Members --> SMTP
    Members --> Fienta

    SvelteKit -.->|"loeb kataloogi ehitamise ajal"| PG
    SvelteKit -.->|"kirjutab eelrenderdatud HTML-i ja varad"| Static
```

## Arendus

Vajalik on Node.js 22.18+ (22.x haru) või 24+ ning backendi jaoks Rust (stable toolchain).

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

GitHub Actions käivitab ESLinti JavaScripti, TypeScripti ja Svelte jaoks, Ruffi Pythoni testide jaoks ning actionlinti ja yamllinti töövoofailide kontrollimiseks. Kohalikuks kontrolliks käivita `npm run lint`, `ruff check tests/e2e`, `actionlint` ja `yamllint --strict .github`.

Muudatuste lükkamisel harru `main` ja `main` harule suunatud pull requestides käivituvad kolm töövoogu: **Lint**, **CI** ja **Benchmarks**. **CI** töös kontrollib **Rust tests** vormindust ja Clippyt, käivitab PostgreSQL-i testid, teeb jõudlustestide smoke-kontrolli (`cargo test --benches`) ja testib redaktorit ehitatud serveriga; **Svelte tests** kontrollib tüüpe, käivitab `npm run test:svelte`, koodikatvuse, kiired frontendi jõudlustestid (`npm run bench:quick`), ehitab lehe ja käivitab Chromiumi stsenaariumid. Eraldi töövoog **Benchmarks** käivitab Rust Criterioni (`core`, `catalog_and_member`) ja frontendi/SSR-i jõudlustestid (`benchmarks/bench-frontend.ts`) koos kokkuvõttega Summary vaates.

### Rusti backend

```bash
cargo test --manifest-path backend/Cargo.toml
npm run bench:rust
npm run bench:rust:quick
cargo run --manifest-path backend/Cargo.toml
```

Criterion (`core` ja `catalog_and_member`) mõõdab teadaannete ja seadete parsimist, ürituste ja artiklite kataloogi valideerimist ja vormindamist, liikmete ja autentimise utiliite ning sessioonide loomist ja kontrollimist. Otseseks käivitamiseks ilma npm-skriptideta kasuta `cargo bench --locked --manifest-path backend/Cargo.toml --bench core --bench catalog_and_member -- --quick`. Ühe grupi käivitamiseks lisa näiteks `--bench core -- models`. Aruanded salvestatakse kataloogi `criterion` Cargo ehituskataloogi sees.

Rusti katvusaruande jaoks paigalda `cargo-llvm-cov` ja komponent `llvm-tools-preview`, seejärel käivita `cd backend && cargo llvm-cov --summary-only`. PostgreSQL-i testide jaoks määra `TEST_DATABASE_URL` testandmebaasi aadressiga.

Käsk `npm run build` loob staatilise veebilehe kataloogi `build/`. Tootmisserveris serveerib Caddy seda kataloogi otse. Ehituse testimiseks tootmisserveris kasuta eraldi projektikoopiat vastavalt [paigaldusjuhendile](docs/et/deployment.md).

### Klubi reeglite kontroll Rattle'iga

`npm run test:rattle` kontrollib kaht funktsiooni failis [availability.rs](backend/src/member/availability.rs) kogu `i64` vahemikus. Kontroll hõlmab aritmeetikat ja kolme reeglit:

- Kui müüdud või broneeritud piletite loendur on negatiivne, ei ole pilet saadaval. Piirangu olemasolul peab müüdud ja broneeritud piletite summa olema rangelt väiksem kui piirang.
- Liikmekaart on aktiivne rangelt enne aegumishetke.
- Pikendamine avaneb täpselt seitse päeva (604 800 sekundit) enne aegumist ja jääb kättesaadavaks pärast tähtaja möödumist.

[Bazel](backend/BUILD.bazel) võtab funktsioonide kehad otse Rustist ja laiendab `// rattle:` kommentaarid lepinguteks ajutises `.rt`-failis. [AnTT](backend/proofs/Lib.antt) nõuab kõiki kolme lepingut. Tõestuse ebaõnnestumine peatab ehituse. Kontroll ei hõlma HTTP-d, PostgreSQL-i, kalendrikuupäevade teisendusi ega ülejäänud backendi. Lehe ja serveri ehitamiseks ei ole Rattle vajalik.

Kohalikuks käivitamiseks on vaja Linux x86-64 platvormi AVX2 toega, Bazeliski nimega `bazel` ja [kompileeritud Rattle'it](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#building-from-source). Kui `PATH`-is olev käsk `rattle` viitab lähtekoodi puus asuvale `build/rattle` failile, leiab skript selle ise. Vastasel juhul määra kataloog, kus asuvad `MODULE.bazel` ja `build/rattle`:

```bash
RATTLE_DIR=/path/to/rattle/rattle npm run test:rattle
```

[Rattle on uurimuslik tarkvara](https://github.com/anthropics/rattle#security-considerations). Kasuta ainult usaldusväärset koodi ja eraldatud vahemälu. GitHub Actionsis lubatakse töö **Rattle membership proofs** repositooriumi muutujaga `RATTLE_RUNNER`, mis määrab ettevalmistatud isoleeritud runneri sildi. See käivitub pushil harusse `main` ja käsitsi käivitatud **CI** töövoos harul `main`. Pull requestide puhul või muutuja puudumisel jäetakse töö vahele.

## Kava ja uudiste uuendamine

- Lisa või muuda kirjeid PostgreSQL-i andmebaasis (`DATABASE_URL`, algandmed failist `db/seed.json` käsuga `npm run db:seed`) redaktori `/admin/` või MCP API `/api/mcp` kaudu. Kasuta püsivaid `id` ja `slug` väärtusi, algtekste keeles `ru` ning kohalikke kellaaegu vastava Tallinna ajavööndi nihkega, näiteks `2026-12-10T18:30:00+02:00`.
- Lisa ainult kontrollitud asukohad, esinejad, keeled, hinnad ja piletite saadavus. Jäta teadmata väljad tühjaks. Ostmine toimub Fientas, kus külastaja näeb ajakohast hinda ja saadavust.
- Lehed, kaardid, RSS, `llms.txt`, `llms-full.txt`, sitemap ja JSON-LD genereeritakse ühest andmeallikast. Sisu muutmisel ehita staatiline HTML uuesti.
- Brauseris peidetakse piletilingid ürituse algamisel ja lõppenud üritused liiguvad automaatselt arhiivi. Ilma JavaScriptita külastajatele ja otsirobotitele näidatakse viimase ehituse seisu.

## MCP API

Otspunkt `/api/mcp` rakendab Streamable HTTP protokolli (JSON-RPC 2.0):

- Avalikud lugemistööriistad: `get_club_info`, `list_events`, `get_event`, `list_venues`, `search_site`, `get_event_calendar`, `parse_announcement`, `list_articles`, `get_article`.
- Ressursid: `gantclub://site/info`, `gantclub://events/schedule`, `gantclub://venues`, `gantclub://articles`.
- Kirjutamistööriistad (nõuavad päist `Authorization: Bearer <MCP_ADMIN_TOKEN>` failist `.env.admin`): `create_article`, `update_article`, `delete_article`, `create_event`, `update_event`, `delete_event`. Artiklite mustandid (`status: "draft"`) on samuti kättesaadavad ainult kehtiva Bearer-tokeniga.

[Algne audit](docs/et/audit-before.md) · [Lõppaudit](docs/et/audit-after.md)

## Klubi liikmed

[Ankeet ja liikmekonto](https://gantclub.ee/account/) töötavad teenuse `gantclub-admin` API kaudu. Avaldused on nähtavad redaktori jaotises «Анкеты». [Sisselogimise, e-posti ja Fienta seadistamine](docs/et/membership.md) kirjeldab üleminekut isiklikelt avalduskoodidelt kinnitatud kontodele ja liikmekaardi tasumisele (liikmemaks 20 € pooleks aastaks, eelisistekohad). Pikendamine on käsitsi. [Samm-sammuline juhend Google'i (Gmaili) sisselogimise ühendamiseks](docs/et/google-login.md).
