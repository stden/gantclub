<script module lang="ts">
  const LOCALE_CONFIG = {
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
      intlLocale: 'en-GB',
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
      intlLocale: 'et-EE',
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
      intlLocale: 'uk-UA',
    },
  } as const;
</script>

<script lang="ts">
  import { ArrowRight, ArrowUpRight } from '@lucide/svelte';
  import Breadcrumbs from './Breadcrumbs.svelte';
  import EventMetaLink from './EventMetaLink.svelte';
  import PageMeta from './PageMeta.svelte';
  import { getEventCalendarUrl } from '../calendar';
  import {
    buildGoogleMapsUrl,
    eventPath,
    formatTicketPrice,
    getSchedule,
    getTicketOffer,
    getVenueLabel,
    telegramUrl,
    type ClubEvent,
  } from '../events';
  import { getSiteClock } from '../site-clock';
  import {
    breadcrumbsSchema,
    buildTicketUrl,
    eventListSchema,
    eventsAlternates,
    sitePages,
  } from '../site';

  let { locale, events }: { locale: 'en' | 'et' | 'uk'; events: ClubEvent[] } = $props();
  const now = getSiteClock();
  let copy = $derived(LOCALE_CONFIG[locale]);
  let schedule = $derived(getSchedule(now(), events));
  let upcomingItems = $derived(
    schedule.upcoming.map((event) => ({ event, offer: getTicketOffer(event, now()) })),
  );
  let schemaEvents = $derived(
    schedule.upcoming.length > 0 ? schedule.upcoming : schedule.past.slice(0, 6),
  );
  let dateFmt = $derived(
    new Intl.DateTimeFormat(copy.intlLocale, {
      timeZone: 'Europe/Tallinn',
      day: 'numeric',
      month: 'long',
      year: 'numeric',
    }),
  );
  let timeFmt = $derived(
    new Intl.DateTimeFormat(copy.intlLocale, {
      timeZone: 'Europe/Tallinn',
      hour: '2-digit',
      minute: '2-digit',
      hourCycle: 'h23',
    }),
  );
  let breadcrumbs = $derived([
    { name: copy.homeLabel, path: copy.homePath },
    { name: copy.breadcrumbLabel, path: copy.path },
  ]);
  let structuredData = $derived([
    breadcrumbsSchema(breadcrumbs),
    ...(schemaEvents.length > 0 ? [eventListSchema(schemaEvents)] : []),
  ]);
</script>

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
    <Breadcrumbs items={breadcrumbs} />
    <h1>{copy.heading}</h1>
    <p>{copy.lead}</p>
    <div class="page-links">
      <a class="text-link" href={sitePages.archive}>
        {copy.archiveCta} <ArrowRight size={17} aria-hidden="true" />
      </a>
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        Telegram @GantClub <ArrowUpRight size={16} aria-hidden="true" />
      </a>
    </div>
  </div>

  <section class="detail-block" aria-labelledby="localized-upcoming-title">
    <h2 id="localized-upcoming-title">{copy.upcomingHeading} ({schedule.upcoming.length})</h2>
    {#if upcomingItems.length > 0}
      <dl class="detail-list">
        {#each upcomingItems as { event, offer } (event.slug)}
          <div>
            <dt>
              <EventMetaLink
                href={getEventCalendarUrl(event, now(), locale)}
                text={`${dateFmt.format(Date.parse(event.startDate))} · ${timeFmt.format(Date.parse(event.startDate))}`}
                kind="calendar"
                {locale}
              />
            </dt>
            <dd>
              <strong><a class="text-link" href={eventPath(event.slug)}>{event.title}</a></strong>
              <p>{event.description}</p>
              <div>
                <EventMetaLink
                  href={buildGoogleMapsUrl(event.venue)}
                  text={getVenueLabel(event, locale)}
                  kind="map"
                  {locale}
                />
              </div>
              <div class="page-links">
                <a class="text-link" href={eventPath(event.slug)}>
                  {copy.detailsLabel} <ArrowRight size={16} aria-hidden="true" />
                </a>
                {#if offer}
                  <a
                    class="button button-ticket"
                    href={buildTicketUrl(offer.url, event.slug)}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {offer.price > 0 ? `${copy.ticketsLabel} (${formatTicketPrice(offer)})` : copy.freeLabel}
                    <ArrowUpRight size={16} aria-hidden="true" />
                  </a>
                {:else if event.registrationUrl}
                  <a
                    class="button button-ticket"
                    href={event.registrationUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {copy.telegramLabel} <ArrowUpRight size={16} aria-hidden="true" />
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
          {copy.archiveCta} <ArrowRight size={17} aria-hidden="true" />
        </a>
      </div>
      <ul class="sitemap-list">
        {#each schedule.past.slice(0, 12) as event (event.slug)}
          <li>
            <a class="sitemap-link" href={eventPath(event.slug)}>{event.title}</a>
            <span class="sitemap-note">
              {dateFmt.format(Date.parse(event.startDate))} · {getVenueLabel(event, locale)}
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
      {copy.telegramButton} <ArrowUpRight size={17} aria-hidden="true" />
    </a>
  </aside>
</div>
