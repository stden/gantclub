[English](../membership.md) | **Eesti** | [Русский](../ru/membership.md)

# GANT Clubi ankeedid ja liikmelisus

[Ankeet](https://gantclub.ee/account/) on avatud kõigile. [Halduspaneelis](https://gantclub.ee/admin/) klõpsa «Анкеты», et näha kontakte, viimase uuenduse kuupäeva, e-posti kinnitust, liikmelisuse staatust ja perioodi lõppkuupäeva. Üksikute ürituste piletid ostetakse endiselt kava linkide kaudu.

## Mis töötab ilma võtmeteta

Ankeet küsib ees- ja perekonnanime, telefoninumbrit, Telegrami kasutajanime, e-posti aadressi, tegevusala ja ühte sotsiaalmeedia profiili linki. Kasutajanimi ja link on valikulised. E-posti töötlemisel eemaldatakse tühikud otstest ja aadress teisendatakse väiketähtedeks. E-posti aadressi ankeedis muuta ei saa.

Kuni SMTP ei ole seadistatud, näitab leht pärast saatmist üks kord isiklikku koodi. Liige salvestab selle ja avab ankeedi uuesti nupu «Войти в кабинет» kaudu, sisestades e-posti ja koodi. See sessioon võimaldab muuta ainult enda avaldust. Andmebaasis hoitakse koodi räsi; administraator koodi ennast ei näe. Sama e-postiga uuesti saatmine ei kirjuta esimest avaldust üle.

Pärast SMTP ühendamist peaks isikliku koodiga liige esmalt avama ankeedi koodiga ja klõpsama «Подтвердить email». Nii liiguvad andmed kinnitatud kontole. Kinnitatud e-postiga sisselogimine ilma vana avalduskoodita loob tühja konto, et kellegi teise andmed ei satuks postkasti omaniku kätte. Vana kood ja avaldussessioon lakkavad töötamast. Pärast e-posti lubamist salvestatakse uued ankeedid pärast kirjast saadud koodi kinnitamist.

## Seadistamine serveris

Seaded asuvad failis `.env.members` ja laaditakse teenuse `gantclub-admin.service` käivitamisel. Uuel paigaldusel loo see mallist `.env.members.example` ning määra teenuse kasutajale õigused `0600`. Teenuse keskkonnamuutujatel on eelisõigus. Märki `#` või tühikuid sisaldavad väärtused pane jutumärkidesse. Ära lisa saladusi Giti ega Vite kliendipoolsetesse muutujatesse.

1. Jäta `MEMBER_ORIGIN=https://gantclub.ee` ilma lõpukaldkriipsuta.
2. Määra `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD` ja `SMTP_FROM` saatmisõigusega postkasti jaoks. Port 465 kasutab TLS-i ühenduse algusest, port 587 nõuab STARTTLS-i ([SMTP seaded](https://nodemailer.com/smtp)). Kuuekohaline kood kehtib 10 minutit samas brauseris, kuni viie katsega. Ühe aadressi kohta on lubatud kuus saatmist tunnis vähemalt üheminutilise vahega.
3. Seadista allolevas tabelis toodud sisselogimisrakendused ja Fienta.
4. Pärast faili muutmist taaskäivita teenus. Võtmete vahetamiseks ei ole staatilist lehte vaja uuesti ehitada.

```bash
systemctl restart gantclub-admin.service
systemctl is-active gantclub-admin.service
curl -fsS https://gantclub.ee/api/member/session
```

Ilma küpsiseta vastus sisaldab tühja profiili. Väljas `providers` on seadistatud sisselogimisviisid. `emailEnabled` näitab SMTP seadete olemasolu; kohaletoimetamist kontrolli eraldi sisselogimisega. `billingEnabled` lülitub sisse ainult siis, kui klubi hinnaga kaart on müügis. `billingSync` näitab, kas tellimuste kontroll on seadistatud. `billingError` teatab veast Fienta kontrollimisel.

## Sisselogimine väliste teenuste kaudu

[Samm-sammuline juhend Google'i (Gmaili) sisselogimise ühendamiseks](google-login.md).

| Teenus | Seaded | Täpne suunamisaadress (Redirect URI) |
| --- | --- | --- |
| [Google](https://developers.google.com/identity/openid-connect/openid-connect) | OAuth klient tüübiga Web application, `GOOGLE_CLIENT_ID` ja `GOOGLE_CLIENT_SECRET` | `https://gantclub.ee/api/member/auth/google/callback` |
| [Facebook Login](https://developers.facebook.com/docs/facebook-login/guides/advanced/manual-flow/) | Web, Valid OAuth Redirect URIs, `FACEBOOK_CLIENT_ID` ja `FACEBOOK_CLIENT_SECRET` | `https://gantclub.ee/api/member/auth/facebook/callback` |
| [Telegram](https://core.telegram.org/bots/telegram-login) | Ava @BotFatheris klubi bot → Login Widget. Lisa domeen ja suunamisaadress jaotisse Allowed URLs. Kasuta `TELEGRAM_CLIENT_ID` ja `TELEGRAM_CLIENT_SECRET` | `https://gantclub.ee/api/member/auth/telegram/callback` |

[Google Cloudis](https://console.cloud.google.com/auth/clients) ava õige klient ja lisa tabelis olev URL väljale **Authorized redirect URIs**, jättes ülejäänud aadressid alles. Kui Google tagastab `redirect_uri_mismatch`, kontrolli, et URL ühtiks täpselt (protokoll, domeen, tee ja ilma lõpukaldkriipsuta).

Kinnitatud Gmail lubab kohe sisse logida. Uue Telegrami, Facebooki või kolmanda osapoole Google'i aadressi puhul küsib leht e-posti kinnitust. Sama kinnitatud e-post avab ühe konto ja ühe liikmelisuse. Pärast esimest sidumist töötab järgnev sisselogimine teenusepakkuja identifikaatori alusel. Kontrolli sisselogimist tavalise kontoga, millel puudub rakenduse arendaja roll.

## Tasumine Fienta kaudu

Uus aastane liikmelisus maksab **45 €** 12 kalendrikuu eest ja hõlmab kõiki GANT Clubi üritusi, sealhulgas pidusid, koos eelisistekohtadega klubi kohtumistel. Pikendamine on käsitsi; automaatseid makseid ei ole. Varem kinnitatud 20 € tellimused säilitavad kuuekuulise kehtivusaja.

### Maksete lubamine

1. Avalda [olemasoleval Fienta üritusel](https://fienta.com/ru/vecher-kluba-gant-179523) eraldi 45 € piletitüüp, mis kehtib 12 kuud kõigil klubi üritustel, sealhulgas pidudel. 22. detsembril 2026 oli kirjelduses üks kuu; paranda tingimused enne aastakaardi lubamist. Ära kasuta vana pileti ID-d uuesti ega muuda varasemaid 45 € oste automaatselt — kontrolli neid algsete tingimuste alusel eraldi.
2. Säilita olemasolev ürituse ID ja `FIENTA_TICKET_TYPE_ID` vanade tellimuste kontrolliks. Lisa eraldi aastakaardi ID muutujasse `FIENTA_ANNUAL_TICKET_TYPE_ID` alles pärast avaldatud tingimuste kontrolli. ID saab [ostulingilt](https://fienta.com/help/organisers/sharing-event-page) parameetriga `ticket`. Tühi või vana ID-ga kattuv väärtus keelab uue makse, kuid ei takista vanade tellimuste kontrolli.

```dotenv
FIENTA_EVENT_URL=https://fienta.com/ru/vecher-kluba-gant-179523
FIENTA_EVENT_ID=179523
FIENTA_TICKET_TYPE_ID=592550
FIENTA_ANNUAL_TICKET_TYPE_ID=
FIENTA_API_KEY=
```

3. Automaatseks maksete kontrolliks loo Fientas jaotises Settings → Integration [korraldaja API võti](https://fienta.com/help/api) lugemisõigusega üritusele, piletitüüpidele ja tellimustele. Lisa võti serveris muutujasse `FIENTA_API_KEY` ja taaskäivita teenus. Ära saada saladusi vestlusesse. Luba uus ID alles pärast avaldatud tingimuste ja kõigile üritustele liikmete sissepääsu korra kontrolli.
4. Ava konto leht ilma sisselogimiseta. Hinna sobivusel ilmub «Оплатить на Fienta». Veendu, et ostukorvis valitakse üks aastakaart hinnaga 45 € kokkulepitud tingimustel. Makse sooritatakse Fientas. Staatuse kontrollimiseks kasuta tasutud tellimust kinnitatud liikme e-postiga.

### Kuidas oste arvestatakse

Külaline võib minna otse maksma ja sisestada Fientas sama e-posti, mis ankeedis. Kui sisseloginud liige vajutab nuppu, eeltäidab leht Fienta lingis tema e-posti, jättes ülejäänud väljad klubi andmebaasi. Link ise makset ei kinnita.

Ilma korraldaja API võtmeta loeb leht hinna ja saadavuse avalikult lehelt ning kordab kontrolli maksele suundumisel. Kui lehe struktuur muutub ja kontroll ebaõnnestub, peatub maksmine konto kaudu. Liige saab Fientalt e-posti kinnituse ja administraator kontrollib tellimuse Fientas käsitsi.

Korraldaja API võtmega küsib leht kaardi- ja tellimusandmeid Fienta API kaudu ning sobitab tellimused ostja e-posti järgi. Staatus ilmub kontole pärast e-posti kinnitamist. Arvesse lähevad ainult [lõpule viidud tellimused](https://fienta.com/help/organisers/order-statuses) ühele täishinnaga kaardile ilma tagastuseta. Annetusi ja teiste ürituste pileteid ei arvestata.

Uue aastapileti kinnitatud ost lisab 12 kalendrikuud Tallinna aja järgi; vanad kinnitatud 20 € ostud lisavad algsed kuus kuud. Pikendamisel säilivad järelejäänud päevad. Kinnitatud ja sünkroniseeritud kontol ilmub pikendamisnupp seitse päeva enne kaardi lõppemist. Pärast ostu naase kontole ja klõpsa «Проверить оплату». Server hoiab tellimuste kontrolli tulemust mälus kuni 30 sekundit. Käsitsi korduskontroll teeb päringu kõige sagedamini kord viie sekundi jooksul.

## Salvestamine ja kontroll

### Automaatne ürituste sünkroniseerimine Fientast

Rusti backend suudab Fienta avalikust sündmuste API-st üritused automaatselt PostgreSQL-i tõmmata ja muudatuste korral käivitada staatilise lehe atomaarse uuesti ehitamise. Lisa `.env.members` faili:

```dotenv
FIENTA_ORGANIZER_ID=25435
FIENTA_SYNC_INTERVAL_SECS=900
FIENTA_SYNC_EXCLUDE_IDS=178210
```

- `FIENTA_ORGANIZER_ID` lubab sünkroniseerimise (`https://fienta.com/o/<id>`).
- `FIENTA_SYNC_INTERVAL_SECS` määrab taustakontrolli intervalli sekundites (vaikimisi `900` = 15 min; `0` keelab taimeri, jättes käsitsi sünkroniseerimise alles).
- Seadistatud liikmekaart (`FIENTA_EVENT_ID`), `FIENTA_SYNC_EXCLUDE_IDS` ID-d, annetused, VIP-kaardid ja üle 14 päeva kestvad kirjed jäetakse automaatselt vahele.
- Olemasolevate ürituste käsitsi täiendatud tekstid, lõpuajad, esinejad ja kaaned säilivad; uuendatakse ainult piletihindu/saadavust, puuduvaid tõlkeid/kaasi ning muutunud algusaegu või staatust.
- Administraatorid saavad olekut vaadata ja sünkroniseerimise kohe käivitada lehel `/admin/` nupu **«Синхр. Fienta»** kaudu (`GET` / `POST /api/admin/fienta-sync`).

Liikmete, avalduste, sessioonide ja sisselogimiskoodide andmeid hoitakse PostgreSQL-is (`DATABASE_URL`). Teenus töötab eraldi süsteemikasutaja all. Varundamiseks kasuta `pg_dump`. Enne ürituse või piletitüübi vahetamist kontrolli kehtivaid kaarte: automaatne kontroll hõlmab seadistatud üritust ning selle vanade ja aastapiletite ID-sid.

Kohalikuks arenduseks kasuta eraldi projektikoopiat ja määra `MEMBER_ORIGIN=http://localhost:5173`. Käivita Rusti server käsuga `cargo run --manifest-path backend/Cargo.toml` (või `npm run admin`, loopback-port määratakse env kaudu) ja teises terminalis `npm run dev`. Vite suunab `/api/member/*` päringud kohalikule serverile. Tootmismasinas on see port töötava teenuse kasutuses. Caddy suunab sama eesliite kohalikule backendile, säilitades `Origin` päise. `/api/admin/members` jaoks on vaja eraldi administraatorisessiooni.

Käsud `npm run check`, `npm run test:coverage` ja `cargo test --manifest-path backend/Cargo.toml` kontrollivad tüüpe, frontendi ja Rusti serveri teste. Failis `tests/e2e/test_member_form.py` on päringud brauseris asendatud, failis `tests/e2e/test_member_admin.py` kasutatakse eraldi ajutist redaktorit. Tootmisdomeenil käsitsi kontrollides kasuta enda kontosid, arvestades aasta liikmemaksu.
