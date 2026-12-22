<script lang="ts">
  import { ArrowRight, ArrowUpRight, MapPin } from '@lucide/svelte';
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import ClubHero from '../../lib/components/ClubHero.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import EventMetaLink from '../../lib/components/EventMetaLink.svelte';
  import { getEventCalendarUrl } from '../../lib/calendar';
  import { clubPlan } from '../../lib/membership';
  import {
    buildGoogleMapsUrl,
    eventPath,
    formatTicketPrice,
    getClubVenues,
    getSchedule,
    getTicketOffer,
    getVenueLabel,
    telegramUrl,
    type ClubEvent,
  } from '../../lib/events';
  import { getSiteClock } from '../../lib/site-clock';
  import {
    breadcrumbsSchema,
    buildTicketUrl,
    etClubFaq,
    faqPageSchema,
    homeAlternates,
    organizationSchema,
    sitePages,
  } from '../../lib/site';

  let { data }: { data: { events: ClubEvent[] } } = $props();
  const now = getSiteClock();
  let schedule = $derived(getSchedule(now(), data.events));
  let venues = $derived(getClubVenues(data.events, now()));

  const dateEt = new Intl.DateTimeFormat('et-EE', {
    timeZone: 'Europe/Tallinn',
    day: 'numeric',
    month: 'long',
    year: 'numeric',
  });
  const timeEt = new Intl.DateTimeFormat('et-EE', {
    timeZone: 'Europe/Tallinn',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
  });

  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Eesti', path: sitePages.et },
  ];
</script>

<PageMeta
  title="GANT Club Tallinnas — aruteluõhtud ja kultuuriüritused"
  description="GANT Discussion Club (GANT Club) on Stanislav Kruzi asutatud venekeelne arutelu- ja kultuuriklubi Tallinnas. Kava, toimumiskohad, Fienta piletid ja KKK."
  path={sitePages.et}
  locale="et_EE"
  alternates={homeAlternates}
  structuredData={[organizationSchema, breadcrumbsSchema(breadcrumbs), faqPageSchema(etClubFaq)]}
/>

<ClubHero locale="et" featured={schedule.upcoming[0]} now={now()} eventsHref="#et-upcoming-title" />

<div class="shell content-page" lang="et">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h2>GANT Discussion Club Tallinnas</h2>
    <p>
      GANT Club on Stanislav Kruzi asutatud venekeelne arutelu- ja kultuuriklubi Tallinnas.
      Kammerlikud õhtused kohtumised kultuurist, suhetest, kolimisest, finantsturvalisusest ning tehisintellektist tööturul.
    </p>
    <p><a class="text-link" href="/account/">Aastane liikmekaart — {clubPlan.amount / 100} € kõigi klubi ürituste, sealhulgas pidude eest.</a></p>
    <div class="page-links">
      <a class="button button-primary" href={sitePages.events}>Kogu kava (RU) <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        Telegram @GantClub <ArrowUpRight size={16} aria-hidden="true" />
      </a>
    </div>
  </div>

  <section class="detail-block" aria-labelledby="et-facts-title">
    <h2 id="et-facts-title">Lühidalt klubist</h2>
    <dl class="detail-list">
      <div><dt>Klubi</dt><dd>GANT Discussion Club (GANT Club)</dd></div>
      <div><dt>Linn</dt><dd>Tallinn, Eesti (Kristiine, Kitseküla, Kalamaja, Rotermanni, Vanalinn)</dd></div>
      <div><dt>Asutaja</dt><dd>Stanislav Kruz — CEO ja peakorraldaja</dd></div>
      <div><dt>Arendus ja tehniline tugi</dt><dd>Denis Stepulenok — Tehnikadirektor</dd></div>
      <div><dt>Töökeel</dt><dd>Vene keel (ülevaated: <a class="text-link" href={sitePages.home} lang="ru">Русский</a> ja <a class="text-link" href={sitePages.en} lang="en">English</a>)</dd></div>
      <div><dt>Piletid</dt><dd>Tavaliselt 10–25 € Fienta kaudu või registreerimine Telegramis @GantClub</dd></div>
    </dl>
  </section>

  <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="et-philosophy-title">
    <h2 id="et-philosophy-title">Klubi filosoofia ja vestluse põhimõtted</h2>
    <dl class="detail-list">
      <div><dt>Miks klubi loodi</dt><dd>Rahulik ja kammerlik alternatiiv pealiskaudsele sotsiaalmeediale ning formaalsele võrgustumisele — ühine laud sisukaks vestluseks eri põlvkondade ja erialade vahel.</dd></div>
      <div><dt>Ilma surveta</dt><dd>Võid aktiivselt kaasa rääkida, küsimusi esitada või lihtsalt kuulata. Üksi tulemine on täiesti loomulik — enamik külalisi teeb nii.</dd></div>
      <div><dt>Ideed, mitte inimesed</dt><dd>Vaidleme ideede, mitte inimeste üle. Laua taga jagatud isiklikud lood jäävad kohtumise usalduslikku ruumi.</dd></div>
    </dl>
  </section>

  {#if schedule.upcoming.length > 0}
    <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="et-upcoming-title">
      <h2 id="et-upcoming-title">Tulevased kohtumised ({schedule.upcoming.length})</h2>
      <dl class="detail-list">
        {#each schedule.upcoming as event (event.slug)}
          {@const offer = getTicketOffer(event, now())}
          <div>
            <dt>
              <EventMetaLink href={getEventCalendarUrl(event, now(), 'et')} text={`${dateEt.format(Date.parse(event.startDate))} · ${timeEt.format(Date.parse(event.startDate))}`} kind="calendar" locale="et" />
            </dt>
            <dd>
              <strong><a class="text-link" href={eventPath(event.slug)} lang="ru">{event.title}</a></strong>
              <div><EventMetaLink href={buildGoogleMapsUrl(event.venue)} text={getVenueLabel(event, 'et')} kind="map" locale="et" /></div>
              <div class="page-links">
                {#if offer}
                  <a
                    class="button button-ticket"
                    href={buildTicketUrl(offer.url, event.slug)}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    Piletid ({formatTicketPrice(offer)}) <ArrowUpRight size={16} aria-hidden="true" />
                  </a>
                {:else if event.registrationUrl}
                  <a class="button button-ticket" href={event.registrationUrl} target="_blank" rel="noopener noreferrer">
                    Registreeru Telegramis <ArrowUpRight size={16} aria-hidden="true" />
                  </a>
                {/if}
              </div>
            </dd>
          </div>
        {/each}
      </dl>
    </section>
  {/if}

  {#if venues.length > 0}
    <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="et-venues-title">
      <h2 id="et-venues-title">Toimumiskohad Tallinnas</h2>
      <dl class="detail-list">
        {#each venues as venue (venue.key)}
          <div>
            <dt>{venue.title}</dt>
            <dd>
              {venue.streetAddress}, Tallinn{venue.district ? ` · ${venue.district}` : ''}
              <div class="venue-inline-links">
                <a class="text-link" href={`/#venue-${encodeURIComponent(venue.key)}`}>
                  <MapPin size={15} aria-hidden="true" /> Näita klubi kaardil
                </a>
                <a class="text-link" href={venue.googleMapsUrl} target="_blank" rel="noopener noreferrer">
                  Google Maps <ArrowUpRight size={15} aria-hidden="true" />
                </a>
              </div>
            </dd>
          </div>
        {/each}
      </dl>
    </section>
  {/if}

  <section class="detail-block faq-section" id="faq" aria-labelledby="et-faq-title">
    <h2 id="et-faq-title">Korduma kippuvad küsimused</h2>
    <div class="faq-list">
      {#each etClubFaq as item (item.question)}
        <details class="faq-item">
          <summary>{item.question}</summary>
          <p>{item.answer}</p>
        </details>
      {/each}
    </div>
  </section>
</div>
