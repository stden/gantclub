<script module lang="ts">
  import { breadcrumbsSchema, buildTicketUrl, eventListSchema, eventsAlternates, sitePages } from '../site';

  const RAW_LOCALE_CONFIG = {
    en: {
      metaTitle: 'Upcoming Events in Tallinn — GANT Club',
      metaDescription:
        'Upcoming lectures, discussions, and social events at GANT Discussion Club in Tallinn. Dates, venues, tickets on Fienta, and recent past talks.',
      ogLocale: 'en_US' as const,
      path: '/en/events/',
      homePath: '/en/',
      homeLabel: 'English',
      breadcrumbLabel: 'Events',
      heading: 'Upcoming Events in Tallinn',
      lead: 'Intimate Russian-speaking discussions, guest talks, and cultural evenings hosted across Tallinn.',
      upcomingHeading: 'Upcoming events',
      pastHeading: 'Recent past meetings',
      emptyText:
        'New dates are being prepared. Browse recent meetings below or follow @GantClub on Telegram for announcements.',
      detailsLabel: 'Details',
      ticketsLabel: 'Tickets on Fienta',
      freeLabel: 'Free registration',
      telegramLabel: 'Register via Telegram',
      archiveCta: 'Full archive (RU)',
      telegramHeading: 'Announcements in Telegram',
      telegramBody: 'Follow @GantClub for upcoming topics, speakers, and early seats in Tallinn.',
      telegramButton: 'Open @GantClub',
    },
    et: {
      metaTitle: 'Ürituste kava Tallinnas — GANT Club',
      metaDescription:
        'GANT Discussion Club eelseisvad aruteluõhtud, loengud ja kultuuriüritused Tallinnas. Kuupäevad, kohad, Fienta piletid ja varasemad kohtumised.',
      ogLocale: 'et_EE' as const,
      path: '/et/events/',
      homePath: '/et/',
      homeLabel: 'Eesti',
      breadcrumbLabel: 'Kava',
      heading: 'Ürituste kava Tallinnas',
      lead: 'Kammerlikud venekeelsed aruteluõhtud, loengud külalisesinejatega ja kultuuriüritused üle Tallinna.',
      upcomingHeading: 'Tulevased üritused',
      pastHeading: 'Hiljutised kohtumised',
      emptyText:
        'Uued kuupäevad on ettevalmistamisel. Vaadake varasemaid kohtumisi või jälgige teateid Telegramis @GantClub.',
      detailsLabel: 'Lähemalt',
      ticketsLabel: 'Piletid Fientas',
      freeLabel: 'Tasuta registreerimine',
      telegramLabel: 'Registreerumine Telegramis',
      archiveCta: 'Kogu arhiiv (RU)',
      telegramHeading: 'Teated Telegramis',
      telegramBody: 'Liituge @GantClub kanaliga, et saada teada uutest teemadest ja esinejatest Tallinnas.',
      telegramButton: 'Ava @GantClub',
    },
    uk: {
      metaTitle: 'Афіша подій у Таллінні — GANT Club',
      metaDescription:
        'Найближчі лекції, дискусії та культурні зустрічі GANT Club у Таллінні. Дати, локації, квитки на Fienta та архів попередніх подій.',
      ogLocale: 'uk_UA' as const,
      path: '/uk/events/',
      homePath: '/uk/',
      homeLabel: 'Українська',
      breadcrumbLabel: 'Афіша',
      heading: 'Афіша подій у Таллінні',
      lead: 'Камерні російськомовні дискусії, лекції із запрошеними спікерами та культурні вечори в Таллінні.',
      upcomingHeading: 'Найближчі зустрічі',
      pastHeading: 'Останні минулі зустрічі',
      emptyText:
        'Нові дати вже готуються. Перегляньте останні події нижче або підпишіться на @GantClub у Telegram.',
      detailsLabel: 'Детальніше',
      ticketsLabel: 'Квитки на Fienta',
      freeLabel: 'Безкоштовна реєстрація',
      telegramLabel: 'Запис у Telegram',
      archiveCta: 'Увесь архів (RU)',
      telegramHeading: 'Анонси в Telegram',
      telegramBody: 'Підписуйтесь на @GantClub, щоб першими дізнаватися про нові теми, спікерів і місця в Таллінні.',
      telegramButton: 'Відкрити @GantClub',
    },
  } as const;

  function withBreadcrumbs<T extends { homeLabel: string; homePath: string; breadcrumbLabel: string; path: string }>(cfg: T) {
    const breadcrumbs = [
      { name: cfg.homeLabel, path: cfg.homePath },
      { name: cfg.breadcrumbLabel, path: cfg.path },
    ];
    return {
      ...cfg,
      breadcrumbs,
      breadcrumbsLd: breadcrumbsSchema(breadcrumbs),
    };
  }

  const LOCALE_CONFIG = {
    en: withBreadcrumbs(RAW_LOCALE_CONFIG.en),
    et: withBreadcrumbs(RAW_LOCALE_CONFIG.et),
    uk: withBreadcrumbs(RAW_LOCALE_CONFIG.uk),
  } as const;
</script>

<script lang="ts">
  import Breadcrumbs from './Breadcrumbs.svelte';
  import EventMetaLink from './EventMetaLink.svelte';
  import PageMeta from './PageMeta.svelte';
  import { getEventCalendarUrl } from '../calendar';
  import {
    buildGoogleMapsUrl,
    eventPath,
    formatLocalizedDate,
    formatTicketPrice,
    getSchedule,
    getTicketOffer,
    getVenueLabel,
    telegramUrl,
    type ClubEvent,
  } from '../events';
  import { getSiteClock } from '../site-clock';

  let { locale, events }: { locale: 'en' | 'et' | 'uk'; events: ClubEvent[] } = $props();
  const now = getSiteClock();
  let currentNow = $derived(now());
  let copy = $derived(LOCALE_CONFIG[locale]);
  let schedule = $derived(getSchedule(currentNow, events));
  let upcomingItems = $derived(
    schedule.upcoming.map((event) => ({
      event,
      offer: getTicketOffer(event, currentNow),
      calendarHref: getEventCalendarUrl(event, currentNow, locale),
      mapsHref: buildGoogleMapsUrl(event.venue),
      dateLabel: `${formatLocalizedDate(event.startDate, locale)} · ${event.startDate.slice(11, 16)}`,
      venueLabel: getVenueLabel(event, locale),
      href: eventPath(event.slug),
    })),
  );
  let schemaEvents = $derived(
    schedule.upcoming.length > 0 ? schedule.upcoming : schedule.past.slice(0, 6),
  );
  let structuredData = $derived([
    copy.breadcrumbsLd,
    ...(schemaEvents.length > 0 ? [eventListSchema(schemaEvents)] : []),
  ]);
</script>

{#snippet arrowRight(size: number)}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14" /><path d="m12 5 7 7-7 7" /></svg>
{/snippet}

{#snippet arrowUpRight(size: number)}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 7h10v10" /><path d="M7 17 17 7" /></svg>
{/snippet}

<PageMeta
  title={copy.metaTitle}
  description={copy.metaDescription}
  path={copy.path}
  locale={copy.ogLocale}
  alternates={eventsAlternates}
  {structuredData}
/>

<div class="shell content-page" lang={locale}>
  <div class="page-intro">
    <Breadcrumbs items={copy.breadcrumbs} />
    <h1>{copy.heading}</h1>
    <p>{copy.lead}</p>
    <div class="page-links">
      <a class="text-link" href={sitePages.archive}>
        {copy.archiveCta} {@render arrowRight(17)}
      </a>
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        Telegram @GantClub {@render arrowUpRight(16)}
      </a>
    </div>
  </div>

  <section class="detail-block" aria-labelledby="localized-upcoming-title">
    <h2 id="localized-upcoming-title">{copy.upcomingHeading} ({schedule.upcoming.length})</h2>
    {#if upcomingItems.length > 0}
      <dl class="detail-list">
        {#each upcomingItems as { event, offer, calendarHref, mapsHref, dateLabel, venueLabel, href } (event.slug)}
          <div>
            <dt>
              <EventMetaLink
                href={calendarHref}
                text={dateLabel}
                kind="calendar"
                {locale}
              />
            </dt>
            <dd>
              <strong><a class="text-link" {href}>{event.title}</a></strong>
              <p>{event.description}</p>
              <div>
                <EventMetaLink
                  href={mapsHref}
                  text={venueLabel}
                  kind="map"
                  {locale}
                />
              </div>
              <div class="page-links">
                <a class="text-link" {href}>
                  {copy.detailsLabel} {@render arrowRight(16)}
                </a>
                {#if offer}
                  <a
                    class="button button-ticket"
                    href={buildTicketUrl(offer.url, event.slug)}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {offer.price > 0 ? `${copy.ticketsLabel} (${formatTicketPrice(offer)})` : copy.freeLabel}
                    {@render arrowUpRight(16)}
                  </a>
                {:else if event.registrationUrl}
                  <a
                    class="button button-ticket"
                    href={event.registrationUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {copy.telegramLabel} {@render arrowUpRight(16)}
                  </a>
                {/if}
              </div>
            </dd>
          </div>
        {/each}
      </dl>
    {:else}
      <p class="sitemap-note">{copy.emptyText}</p>
    {/if}
  </section>

  {#if schedule.past.length > 0}
    <section class="detail-block related-events" aria-labelledby="localized-past-title">
      <div class="section-heading">
        <h2 id="localized-past-title">{copy.pastHeading}</h2>
        <a class="text-link" href={sitePages.archive}>
          {copy.archiveCta} {@render arrowRight(17)}
        </a>
      </div>
      <ul class="sitemap-list">
        {#each schedule.past.slice(0, 12) as event (event.slug)}
          <li>
            <a class="sitemap-link" href={eventPath(event.slug)}>{event.title}</a>
            <span class="sitemap-note">
              {formatLocalizedDate(event.startDate, locale)} · {getVenueLabel(event, locale)}
            </span>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <aside class="telegram-callout" aria-label={copy.telegramHeading}>
    <div>
      <p class="eyebrow">{copy.telegramHeading}</p>
      <p class="telegram-callout__text">{copy.telegramBody}</p>
    </div>
    <a class="button button-primary" href={telegramUrl} target="_blank" rel="noopener noreferrer">
      {copy.telegramButton} {@render arrowUpRight(17)}
    </a>
  </aside>
</div>
