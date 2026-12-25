[English](../deployment.md) | **Eesti** | [Русский](../ru/deployment.md)

# GANT Clubi paigaldamine

Ehitus loob iseseisva staatiliste failide puu. Lõpukaldkriipsuga lehed salvestatakse kataloogi sisse failina `index.html`. Caddy serveerib neid aadresse `file_server` abil. Olematute aadresside puhul säilitab Caddy staatuse 404 ja tagastab SvelteKiti adapteri loodud faili `404.html`. Vaata [100% Rusti serveri arhitektuuridiagrammi](architecture.md).

## Ehituse kontroll tootmisserveris

Töötav Caddy serveerib kataloogi `<app-dir>/build`. Otse selles kataloogis ehitamine asendab avalikud failid kohe. Kopeeri lähtekood eraldi kataloogi ja käivita ehituskäsud seal.

```bash
APP_DIR="${APP_DIR:-$(pwd)}"
gantclub_stage=$(mktemp -d)
rsync -a --exclude=.git/ --exclude=node_modules/ --exclude=.svelte-kit/ --exclude=build --exclude=releases/ --exclude=.data-backups/ --exclude=bin/ --exclude=backend/target/ --exclude=".env*" "$APP_DIR/" "$gantclub_stage/"
cd "$gantclub_stage"
npm ci
npm run check
npm test
npm run build
npm run preview -- --host 127.0.0.1 --port 4183
```

## Väljalaske ühendamine

Backend kompileeritakse failiks `backend/target/release/gantclub-backend` ja paigaldatakse asukohta `<app-dir>/bin/gantclub-backend`, et käivitada see systemdi kaudu (`gantclub-admin.service`).

Enne Caddy ümberlülitamist kontrolli eraldatud kataloogi `build/`. Plokis **gantclub.ee** suuna `root` ja 404-töötleja juurkataloog kontrollitud ehituskataloogile. Praegune plokk serveerib `robots.txt` ja `sitemap.xml` SvelteKitist. Vana seadistuse taastamisel veendu, et ükski globaalne veebiserveri koodilõik ei kirjuta üle `robots.txt` ja `sitemap.xml` genereerimist. Kontrolli seadistust enne Caddy taaslaadimist ja jäta eelmine kataloog tagasipööramiseks alles.

Pärast ümberlülitamist kontrolli HTTP ja `www` suunamist kanoonilisele HTTPS-domeenile, vastust 200 aadressidel `/events/`, `/events/archive/`, `/events/relocation-new-life/`, `/news/`, `/robots.txt`, `/sitemap.xml` ja `/llms.txt` ning vastust 404 olematul üritusel. Sitemap peab sisaldama kõigi väljalaske HTML-lehtede kanoonilisi URL-e. Ehitus sisaldab JSON-LD-d ja metaandmeid HTML-is; eraldi SSR-veebiserverit ei ole vaja.

Staatilise kava ja uudistevoo värskendamiseks valmista uus väljalase pärast muudatusi PostgreSQL-i andmebaasis (`DATABASE_URL`, algandmed `db/seed.json` käsuga `npm run db:seed`) ja ajakava piiridel. Aktiivses brauseris muutub ürituste olek Tallinna aja järgi, kuid ilma JavaScriptita külastajatele ja otsirobotitele uueneb see ainult pärast uut ehitust.
