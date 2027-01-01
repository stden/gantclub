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
    enClubFaq,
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
    return resolveSiteText(data.siteTexts, key, 'en');
  }
  let eventsEn = $derived(data.rawEvents ? normalizeEventRecords(data.rawEvents, 'en') : data.events);
  let schedule = $derived(getSchedule(currentNow, eventsEn));
  let venues = $derived(getClubVenues(eventsEn, currentNow));
  let metrics = $derived(computeClubMetrics(eventsEn, data.publishedArticlesCount ?? 0, currentNow));

  let breadcrumbs = $derived([
    { name: t('overview.breadcrumbHome'), path: sitePages.home },
    { name: 'English', path: sitePages.en },
  ]);
</script>

<PageMeta
  title="GANT Club Tallinn — Russian-Speaking Events & Talks"
  description="GANT Discussion Club is an intimate Russian-speaking discussion and cultural club in Tallinn, Estonia. Upcoming events, venues, Fienta tickets, and FAQ."
  path={sitePages.en}
  locale="en_US"
  alternates={homeAlternates}
  structuredData={[organizationSchema, breadcrumbsSchema(breadcrumbs), faqPageSchema(enClubFaq)]}
/>

<ClubHero locale="en" featured={schedule.upcoming[0]} now={currentNow} eventsHref="#en-upcoming-title" texts={data.siteTexts} />

<div class="shell content-page" lang="en">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h2>{t('overview.heading')}</h2>
    <p>{t('overview.lead')}</p>
    <p><a class="text-link" href="/account/">Annual membership — {clubPlan.amount / 100} € for all club events, including parties.</a></p>
    <div class="page-links">
      <a class="button button-primary" href={sitePages.enEvents}>{t('overview.scheduleCta')} <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        Telegram @GantClub <ArrowUpRight size={16} aria-hidden="true" />
      </a>
    </div>
  </div>

  <ClubMetrics {metrics} locale="en" compact />

  <section class="detail-block" aria-labelledby="en-facts-title">
    <h2 id="en-facts-title">{t('overview.factsHeading')}</h2>
    <dl class="detail-list">
      <div><dt>Club</dt><dd>GANT Discussion Club (GANT Club)</dd></div>
      <div><dt>City</dt><dd>Tallinn, Estonia (Kristiine, Kitseküla, Kalamaja, Rotermanni, Vanalinn)</dd></div>
      <div><dt>Founder</dt><dd>Stanislav Kruz — CEO &amp; Lead Organizer</dd></div>
      <div><dt>Development</dt><dd>Denis Stepulenok · <a class="text-link" href="https://t.me/StDenX" target="_blank" rel="noopener noreferrer">@StDenX</a></dd></div>
      <div><dt>Language</dt><dd>Russian (with overview pages in <a class="text-link" href={sitePages.home} lang="ru">Русский</a>, <a class="text-link" href={sitePages.et} lang="et">Eesti</a> and <a class="text-link" href={sitePages.uk} lang="uk">Українська</a>)</dd></div>
      <div><dt>Tickets</dt><dd>Typically 10–25 EUR via Fienta or registration via Telegram @GantClub</dd></div>
    </dl>
  </section>

  <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="en-philosophy-title">
    <h2 id="en-philosophy-title">{t('overview.philosophyHeading')}</h2>
    <dl class="detail-list">
      <div><dt>Why it exists</dt><dd>A calm, intimate alternative to noisy social feeds and formal networking — a shared table for thoughtful conversation across generations and professions.</dd></div>
      <div><dt>No pressure</dt><dd>Speak actively, ask questions, or simply listen. Coming alone is completely natural — most guests do.</dd></div>
      <div><dt>Ideas, not egos</dt><dd>We debate ideas rather than people. Personal stories shared around the table stay inside the respectful space of the evening.</dd></div>
    </dl>
  </section>

  {#if schedule.upcoming.length > 0}
    <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="en-upcoming-title">
      <h2 id="en-upcoming-title">{t('overview.upcomingHeading')} ({schedule.upcoming.length})</h2>
      <dl class="detail-list">
        {#each schedule.upcoming as event (event.slug)}
          {@const offer = getTicketOffer(event, currentNow)}
          <div>
            <dt>
              <EventMetaLink href={getEventCalendarUrl(event, currentNow, 'en')} text={`${formatLocalizedDate(event.startDate, 'en')} · ${event.startDate.slice(11, 16)}`} kind="calendar" locale="en" />
            </dt>
            <dd>
              <strong><a class="text-link" href={eventPath(event.slug)}>{event.title}</a></strong>
              <div><EventMetaLink href={buildGoogleMapsUrl(event.venue)} text={getVenueLabel(event, 'en')} kind="map" locale="en" /></div>
              <div class="page-links">
                {#if offer}
                  <a
                    class="button button-ticket"
                    href={buildTicketUrl(offer.url, event.slug)}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {offer.price > 0 ? `Tickets (${formatTicketPrice(offer)})` : t('hero.freeReg')} <ArrowUpRight size={16} aria-hidden="true" />
                  </a>
                {:else if event.registrationUrl}
                  <a class="button button-ticket" href={event.registrationUrl} target="_blank" rel="noopener noreferrer">
                    Register via Telegram <ArrowUpRight size={16} aria-hidden="true" />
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
    <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="en-venues-title">
      <h2 id="en-venues-title">{t('overview.venuesHeading')}</h2>
      <dl class="detail-list">
        {#each venues as venue (venue.key)}
          <div>
            <dt>{venue.title}</dt>
            <dd>
              {venue.streetAddress}, Tallinn{venue.district ? ` · ${venue.district}` : ''}
              <div class="venue-inline-links">
                <a class="text-link" href={`/#venue-${encodeURIComponent(venue.key)}`}>
                  <MapPin size={15} aria-hidden="true" /> View on club map
                </a>
                <a class="text-link" href={venue.googleMapsUrl} target="_blank" rel="noopener noreferrer">
                  Google Maps <ArrowUpRight size={15} aria-hidden="true" />
                </a>
              </div>
              {#if venue.key === 'lootsi-8' && venue.title === 'IMO Lounge'}
                <ImoLoungeGuide compact locale="en" />
              {/if}
            </dd>
          </div>
        {/each}
      </dl>
    </section>
  {/if}

  <section class="detail-block faq-section" id="faq" aria-labelledby="en-faq-title">
    <h2 id="en-faq-title">{t('overview.faqHeading')}</h2>
    <div class="faq-list">
      {#each enClubFaq as item (item.question)}
        <details class="faq-item">
          <summary>{item.question}</summary>
          <p>{item.answer}</p>
        </details>
      {/each}
    </div>
  </section>
</div>
