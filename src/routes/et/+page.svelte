<script lang="ts">
  import { ArrowRight, ArrowUpRight, MapPin } from '@lucide/svelte';
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import ClubHero from '../../lib/components/ClubHero.svelte';
  import ClubMetrics from '../../lib/components/ClubMetrics.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import EventMetaLink from '../../lib/components/EventMetaLink.svelte';
  import ImoLoungeGuide from '../../lib/components/ImoLoungeGuide.svelte';
  import { getEventCalendarUrl } from '../../lib/calendar';
  import { computeClubMetrics } from '../../lib/club-metrics';
  import { clubPlan } from '../../lib/membership';
  import {
    buildGoogleMapsUrl,
    eventPath,
    formatLocalizedDate,
    formatTicketPrice,
    getClubVenues,
    getSchedule,
    getTicketOffer,
    getVenueLabel,
    normalizeEventRecords,
    telegramUrl,
    type ClubEvent,
    type EventRecord,
  } from '../../lib/events';
  import { getSiteClock } from '../../lib/site-clock';
  import { resolveSiteText, type SiteTextsMap } from '../../lib/site-texts';
  import {
    breadcrumbsSchema,
    buildTicketUrl,
    etClubFaq,
    faqPageSchema,
    homeAlternates,
    organizationSchema,
    sitePages,
  } from '../../lib/site';

  let {
    data,
  }: {
    data: {
      events: ClubEvent[];
      rawEvents?: EventRecord[];
      publishedArticlesCount?: number;
      siteTexts?: SiteTextsMap;
    };
  } = $props();
  const now = getSiteClock();
  let currentNow = $derived(now());
  function t(key: Parameters<typeof resolveSiteText>[1]) {
    return resolveSiteText(data.siteTexts, key, 'et');
  }
  let eventsEt = $derived(data.rawEvents ? normalizeEventRecords(data.rawEvents, 'et') : data.events);
  let schedule = $derived(getSchedule(currentNow, eventsEt));
  let venues = $derived(getClubVenues(eventsEt, currentNow));
  let metrics = $derived(computeClubMetrics(eventsEt, data.publishedArticlesCount ?? 0, currentNow));

  let breadcrumbs = $derived([
    { name: t('overview.breadcrumbHome'), path: sitePages.home },
    { name: 'Eesti', path: sitePages.et },
  ]);
</script>

<PageMeta
  title="GANT Club Tallinnas — aruteluõhtud ja kultuuriüritused"
  description="GANT Discussion Club (GANT Club) on Stanislav Kruzi asutatud venekeelne arutelu- ja kultuuriklubi Tallinnas. Kava, toimumiskohad, Fienta piletid ja KKK."
  path={sitePages.et}
  locale="et_EE"
  alternates={homeAlternates}
  structuredData={[organizationSchema, breadcrumbsSchema(breadcrumbs), faqPageSchema(etClubFaq)]}
/>

<ClubHero locale="et" featured={schedule.upcoming[0]} now={currentNow} eventsHref="#et-upcoming-title" texts={data.siteTexts} />

<div class="shell content-page" lang="et">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h2>{t('overview.heading')}</h2>
    <p>{t('overview.lead')}</p>
    <p><a class="text-link" href="/account/">Aastane liikmekaart — {clubPlan.amount / 100} € kõigi klubi ürituste, sealhulgas pidude eest.</a></p>
    <div class="page-links">
      <a class="button button-primary" href={sitePages.etEvents}>{t('overview.scheduleCta')} <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        Telegram @GantClub <ArrowUpRight size={16} aria-hidden="true" />
      </a>
    </div>
  </div>

  <ClubMetrics {metrics} locale="et" compact />

  <section class="detail-block" aria-labelledby="et-facts-title">
    <h2 id="et-facts-title">{t('overview.factsHeading')}</h2>
    <dl class="detail-list">
      <div><dt>Klubi</dt><dd>GANT Discussion Club (GANT Club)</dd></div>
      <div><dt>Linn</dt><dd>Tallinn, Eesti (Kristiine, Kitseküla, Kalamaja, Rotermanni, Vanalinn)</dd></div>
      <div><dt>Asutaja</dt><dd>Stanislav Kruz — CEO ja peakorraldaja</dd></div>
      <div><dt>Arendus</dt><dd>Denis Stepulenok · <a class="text-link" href="https://t.me/StDenX" target="_blank" rel="noopener noreferrer">@StDenX</a></dd></div>
      <div><dt>Töökeel</dt><dd>Vene keel (ülevaated: <a class="text-link" href={sitePages.home} lang="ru">Русский</a>, <a class="text-link" href={sitePages.en} lang="en">English</a> ja <a class="text-link" href={sitePages.uk} lang="uk">Українська</a>)</dd></div>
      <div><dt>Piletid</dt><dd>Tavaliselt 10–25 € Fienta kaudu või registreerimine Telegramis @GantClub</dd></div>
    </dl>
  </section>

  <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="et-philosophy-title">
    <h2 id="et-philosophy-title">{t('overview.philosophyHeading')}</h2>
    <dl class="detail-list">
      <div><dt>Miks klubi loodi</dt><dd>Rahulik ja kammerlik alternatiiv pealiskaudsele sotsiaalmeediale ning formaalsele võrgustumisele — ühine laud sisukaks vestluseks eri põlvkondade ja erialade vahel.</dd></div>
      <div><dt>Ilma surveta</dt><dd>Võid aktiivselt kaasa rääkida, küsimusi esitada või lihtsalt kuulata. Üksi tulemine on täiesti loomulik — enamik külalisi teeb nii.</dd></div>
      <div><dt>Ideed, mitte inimesed</dt><dd>Vaidleme ideede, mitte inimeste üle. Laua taga jagatud isiklikud lood jäävad kohtumise usalduslikku ruumi.</dd></div>
    </dl>
  </section>

  {#if schedule.upcoming.length > 0}
    <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="et-upcoming-title">
      <h2 id="et-upcoming-title">{t('overview.upcomingHeading')} ({schedule.upcoming.length})</h2>
      <dl class="detail-list">
        {#each schedule.upcoming as event (event.slug)}
          {@const offer = getTicketOffer(event, currentNow)}
          <div>
            <dt>
              <EventMetaLink href={getEventCalendarUrl(event, currentNow, 'et')} text={`${formatLocalizedDate(event.startDate, 'et')} · ${event.startDate.slice(11, 16)}`} kind="calendar" locale="et" />
            </dt>
            <dd>
              <strong><a class="text-link" href={eventPath(event.slug)}>{event.title}</a></strong>
              <div><EventMetaLink href={buildGoogleMapsUrl(event.venue)} text={getVenueLabel(event, 'et')} kind="map" locale="et" /></div>
              <div class="page-links">
                {#if offer}
                  <a
                    class="button button-ticket"
                    href={buildTicketUrl(offer.url, event.slug)}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {offer.price > 0 ? `Piletid (${formatTicketPrice(offer)})` : t('hero.freeReg')} <ArrowUpRight size={16} aria-hidden="true" />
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
      <h2 id="et-venues-title">{t('overview.venuesHeading')}</h2>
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
              {#if venue.key === 'lootsi-8' && venue.title === 'IMO Lounge'}
                <ImoLoungeGuide compact locale="et" />
              {/if}
            </dd>
          </div>
        {/each}
      </dl>
    </section>
  {/if}

  <section class="detail-block faq-section" id="faq" aria-labelledby="et-faq-title">
    <h2 id="et-faq-title">{t('overview.faqHeading')}</h2>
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
