<script lang="ts">
  import { ArrowRight, ArrowUpRight, MapPin } from '@lucide/svelte';
  import ClubHero from '../lib/components/ClubHero.svelte';
  import ClubMetrics from '../lib/components/ClubMetrics.svelte';
  import EventCard from '../lib/components/EventCard.svelte';
  import PageMeta from '../lib/components/PageMeta.svelte';
  import UpcomingEmpty from '../lib/components/UpcomingEmpty.svelte';
  import VenuesMap from '../lib/components/VenuesMap.svelte';
  import { computeClubMetrics } from '../lib/club-metrics';
  import { getClubVenues, getSchedule, telegramUrl, type ClubEvent } from '../lib/events';
  import { getSiteClock } from '../lib/site-clock';
  import { resolveSiteText, type SiteTextsMap } from '../lib/site-texts';
  import { eventListSchema, homeAlternates, organizationSchema, sitePages, websiteSchema } from '../lib/site';
  import './homepage.css';

  let {
    data,
  }: { data: { events: ClubEvent[]; publishedArticlesCount?: number; siteTexts?: SiteTextsMap } } = $props();
  const now = getSiteClock();
  let currentNow = $derived(now());
  function t(key: Parameters<typeof resolveSiteText>[1]) {
    return resolveSiteText(data.siteTexts, key, 'ru');
  }
  let schedule = $derived(getSchedule(currentNow, data.events));
  let featured = $derived(schedule.upcoming[0]);
  let venues = $derived(getClubVenues(data.events, currentNow));
  let metrics = $derived(computeClubMetrics(data.events, data.publishedArticlesCount ?? 0, currentNow));
</script>

<PageMeta
  title={t('home.metaTitle')}
  description={t('home.metaDescription')}
  path={sitePages.home}
  alternates={homeAlternates}
  structuredData={[
    organizationSchema,
    websiteSchema,
    ...(schedule.upcoming.length ? [eventListSchema(schedule.upcoming)] : []),
  ]}
/>

<ClubHero locale="ru" {featured} now={currentNow} eventsHref="#events" texts={data.siteTexts} />

<ClubMetrics {metrics} />

<section class="events-section" id="events" aria-labelledby="events-title">
  <div class="shell">
    <div class="section-heading">
      <h2 id="events-title">{t('home.eventsHeading')}</h2>
      <a class="text-link" href="#venues">
        <MapPin size={16} aria-hidden="true" /> {t('home.venuesMapLink')}
      </a>
    </div>
    {#if featured}
      <EventCard event={featured} now={currentNow} variant="featured" />
      {#if schedule.upcoming.length > 1}
        <ul class="event-list compact-list" aria-label="Другие предстоящие встречи">
          {#each schedule.upcoming.slice(1) as event (event.slug)}
            <li><EventCard {event} now={currentNow} variant="compact" /></li>
          {/each}
        </ul>
      {/if}
    {:else}
      <UpcomingEmpty />
    {/if}
    <a class="text-link schedule-link" href={sitePages.events}>Вся афиша ({schedule.upcoming.length}) <ArrowRight size={17} aria-hidden="true" /></a>

    <aside class="telegram-callout" aria-label="Анонсы клуба в Telegram">
      <div>
        <p class="eyebrow">{t('home.telegramKicker')}</p>
        <p class="telegram-callout__text">{t('home.telegramText')}</p>
      </div>
      <a class="button button-primary" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        {t('home.telegramCta')} <ArrowUpRight size={17} aria-hidden="true" />
      </a>
    </aside>

    <section class="archive-preview" aria-labelledby="archive-title">
      <div class="section-heading">
        <h2 id="archive-title">{t('home.archiveHeading')}</h2>
        <a class="text-link" href={sitePages.archive}>{t('home.archiveLink')} <ArrowRight size={17} aria-hidden="true" /></a>
      </div>
      <ul class="event-list compact-list">
        {#each schedule.past.slice(0, 3) as event (event.slug)}
          <li><EventCard {event} now={currentNow} variant="compact" /></li>
        {/each}
      </ul>
    </section>
  </div>
</section>

{#if venues.length > 0}
  <section class="venues-section" id="venues" aria-labelledby="venues-title">
    <div class="shell">
      <div class="section-heading">
        <div>
          <p class="eyebrow section-label"><span class="label-dot"></span>{t('home.venuesKicker')}</p>
          <h2 id="venues-title">{t('home.venuesHeading')}</h2>
        </div>
        <a class="text-link" href={sitePages.contacts + '#venues'}>
          {t('home.venuesLink')} <ArrowRight size={17} aria-hidden="true" />
        </a>
      </div>
      <VenuesMap {venues} />
    </div>
  </section>
{/if}

<section class="about-band" id="about" aria-labelledby="about-title">
  <div class="shell about">
    <img class="about-photo" src="/images/club-table.webp"
      srcset="/images/club-table-480.webp 480w, /images/club-table-small.webp 680w, /images/club-table.webp 1050w"
      sizes="(max-width: 759px) calc(100vw - 40px), (max-width: 1330px) 48vw, 622px"
      alt="Иллюстрация: чашки и блокнот на столе у окна с видом на Таллинн"
      width="1050" height="788" loading="lazy" decoding="async" />
    <div class="about-content">
      <p class="eyebrow section-label"><span class="label-dot"></span>{t('home.aboutKicker')}</p>
      <h2 id="about-title">{t('home.aboutHeading')}</h2>
      <p>{t('home.aboutParagraph1')}</p>
      <p>{t('home.aboutParagraph2')}</p>
      <a class="text-link" href={sitePages.about}>{t('home.aboutLink')} <ArrowRight size={17} aria-hidden="true" /></a>
    </div>
  </div>
</section>
