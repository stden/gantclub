[English](../audit-after.md) | **Eesti** | [Русский](../ru/audit-after.md)

# GANT Clubi lõppaudit

Kontrolli kuupäev: 9. detsember 2026. Tabel võrdleb kaht eraldatud SvelteKiti ehitust identsetes mõõtetingimustes. Lõppkontrolli ajal uuendati tootmiskeskkond aadressil `https://gantclub.ee/`; avalikud lehed ühtivad sisult kontrollitud eelvaateehitusega ning nende CSS, JavaScript ja pildifailid ühtivad baidihaaval.

## Mis muutus

- Avaleht säilitab algse logo, värvipaleti ja fotod, parandades mobiilis pealkirjade murdmist, puutealade suurust ja kava ligipääsetavust. Natiivne menüü töötab ka ilma JavaScriptita.
- Staatiline HTML genereeriti 13 lehele, sh kaheksale kontrollitud üritusele, teemafiltriga kavale, täisarhiivile, klubi tutvustusele ja kontaktidele. Ürituste püsivad URL-id jäävad kättesaadavaks ka pärast ürituse lõppu.
- Kuupäevad, lokaliseeritav tekst, kellaajad, staatused ja piletite saadavus tulevad ühest püsivate ID-dega mudelist ajavööndis `Europe/Tallinn`. Piletid ostetakse Fientast. Aktiivses brauseris peidetakse müük ürituse algamisel ja arhiiv täieneb pärast lõppu.
- Lehtedel on unikaalsed pealkirjad ja kirjeldused, canonical, Open Graph, Twitter Cards ja favicon. Veebilehe, organisatsiooni, leivapururadade ja ürituste JSON-LD genereeritakse projekti andmetest. `robots.txt`, XML-sisukaart ja `llms.txt` ehitatakse koos lehtedega.
- Kohanduvad WebP-failid säilitavad algpildid ja vähendavad andmemahtu. Piltide mõõdud on määratud selgesõnaliselt ning kaks pealkirjafondi varianti eellaaditakse.

## Lighthouse'i võrdlus

Identsed kohalikud Lighthouse 13.7.0 profiilid Chrome 159-s. Laborimõõtmised kajastavad avalehe laadimismahtu.

| Mõõdik | Mobiil enne | Mobiil pärast | Arvuti enne | Arvuti pärast |
| --- | ---: | ---: | ---: | ---: |
| Performance | 100 | 98 | 100 | 100 |
| Accessibility | 100 | 100 | 100 | 100 |
| Best Practices | 100 | 100 | 100 | 100 |
| SEO | 100 | 100 | 100 | 100 |
| FCP | 0,751 s | 1,374 s | 0,332 s | 0,367 s |
| LCP | 1,802 s | 2,179 s | 0,463 s | 0,502 s |
| TBT | 0 ms | 0 ms | 0 ms | 0 ms |
| CLS | 0,0215 | 0,0000 | 0,0021 | 0,0000 |
| Ülekanne | 290,2 KiB | 237,2 KiB | 290,2 KiB | 237,2 KiB |

Ülekandemaht vähenes 18,3%. Paigutusnihke skoor langes mõlemas profiilis nullini. LCP kasvas mobiiliprofiilis 0,377 s ja arvutiprofiilis 0,039 s.

### Avalik HTTPS

Pärast paigaldamist korrati samu mõõtmisi töötaval domeenil. Performance, Accessibility, Best Practices ja SEO said mõlemas profiilis 100 punkti.

| Mõõdik | Mobiil enne | Mobiil pärast | Arvuti enne | Arvuti pärast |
| --- | ---: | ---: | ---: | ---: |
| FCP | 0,901 s | 0,901 s | 0,241 s | 0,241 s |
| LCP | 1,501 s | 1,576 s | 0,346 s | 0,341 s |
| TBT | 5 ms | 0 ms | 0 ms | 0 ms |
| CLS | 0,0145 | 0,0000 | 0,0014 | 0,0016 |
| Ülekanne | 295,2 KiB | 246,5 KiB | 297,1 KiB | 248,5 KiB |

## Kontrollid

- `npm run check` lõppes ilma vigade ja hoiatusteta, `npm test` — 15 läbitud testi. Eraldatud staatiline ehitus õnnestus. `npm audit` ei teatanud teadaolevatest turvanõrkustest praeguses sõltuvuspuus.
- Chromiumis kontrolliti laiusi `320`, `360`, `375`, `390`, `414`, `768`, `1024`, `1280`, `1440`, `1920` ja `2560 px`. Logi hõlmab ka klaviatuuriga mobiilimenüüd, teemafiltrit, kõigi 13 lehe laadimist ilma JavaScriptita telefonis ja arvutis, WebKiti valikkontrolli, 404 vastuseid ja 29 vigadeta linki.
- Testkuupäeval 22. detsember on kõik kaheksa üritust arhiivis ja möödunud piletid on peidetud. Kontrolliti, et ürituste kellaajad ei sõltu arvuti ajavööndist.
- Axe ei leidnud 13 lehel automaatses WCAG A/AA reeglite kontrollis ühtegi rikkumist.
- Avalik HTTPS serveerib kõik 13 sisukaardi lehte, `robots.txt` ja `llms.txt`, suunab `www` põhidomeenile koodiga 308 ning tagastab tundmatute ürituste puhul 404.

## Piirangud

- Relokatsiooniürituse teadaannetes olid erinevad aadressid. Lehel kuvatakse kinnitatud linn ja Event JSON-LD asukohaväli jäetakse välja. Ilma täpse asukohata ei pruugi Google seda kohtumist laiendatud ürituste plokis näidata. Sotsiaalmeedia kaartidel kasutatakse ühist illustratsiooni; üksikud üritused vajavad kinnitatud kaanepilte.
- Fienta kohtade saadavus võib kava uuenduste vahel muutuda. Staatiline HTML uueneb uuesti ehitamisel; brauseris muutuvad staatused vastavalt ürituse kellaajale.
- Lõppseadistuses serveerib Caddy `robots.txt` ja `sitemap.xml` faile ehitusest. HTTP 404 tagastatakse otse, vealehe kujundus laaditakse JavaScripti kaudu ([paigaldusjuhend](deployment.md)).

## Artifaktid

Üksikasjalikud Lighthouse'i aruanded (mobiili- ja arvutiprofiilid kohalikule ehitusele ja HTTPS-ile), enne/pärast ekraanipildid, brauserikontrolli logid ja axe tulemused salvestati kohalikult väljaspool Git-repositooriumi.
