<script module lang="ts">
  import { buildCalendarSubscriptionLinks } from '../../lib/calendar';
  import { breadcrumbsSchema, eventListSchema, eventsAlternates, sitePages } from '../../lib/site';
  import { getTopicHubs, topicPath } from '../../lib/topics';

  const calendarLinks = buildCalendarSubscriptionLinks();

  const topicHubs = getTopicHubs();
  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Афиша', path: sitePages.events },
  ];
  const eventsBreadcrumbsSchema = breadcrumbsSchema(breadcrumbs);
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowRight, ArrowUpRight } from '@lucide/svelte';
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import EventCard from '../../lib/components/EventCard.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import UpcomingEmpty from '../../lib/components/UpcomingEmpty.svelte';
  import { getSchedule, telegramUrl, type ClubEvent } from '../../lib/events';
  import { getSiteClock } from '../../lib/site-clock';

  let { data }: { data: { events: ClubEvent[] } } = $props();
  const now = getSiteClock();
  let currentNow = $derived(now());
  let schedule = $derived(getSchedule(currentNow, data.events));
  let canFilter = $state(false);
  let selectedCategory = $state('');
  let categories = $derived([...new Set(schedule.upcoming.map((event) => event.category))]);
  let activeCategory = $derived(categories.includes(selectedCategory) ? selectedCategory : '');
  let visibleEvents = $derived(activeCategory
    ? schedule.upcoming.filter((event) => event.category === activeCategory)
    : schedule.upcoming);

  onMount(() => { canFilter = true; });
</script>

<PageMeta title="Афиша мероприятий в Таллинне: лекции и встречи — GANT Club"
  description="Куда сходить в Таллинне: ближайшие лекции, дискуссии и культурные встречи GANT Club на русском языке. Темы, даты, площадки, спикеры и билеты."
  path={sitePages.events} alternates={eventsAlternates} structuredData={[eventsBreadcrumbsSchema, eventListSchema(schedule.upcoming)]} />

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>Афиша GANT Club</h1>
    <p>Дискуссии, встречи со спикерами и культурные события в Таллинне.</p>
    <div class="page-links">
      <a class="text-link" href={sitePages.archive}>Архив встреч <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={telegramUrl}>Анонсы в Telegram <ArrowUpRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={calendarLinks.googleSubscribeUrl} target="_blank" rel="noopener noreferrer">
        Подключить Google Календарь <ArrowUpRight size={17} aria-hidden="true" />
      </a>
      <a class="text-link" href={calendarLinks.webcalUrl}>Подписка iCal / Apple</a>
    </div>
  </div>
  <section id="upcoming" aria-labelledby="list-title">
    <div class="section-heading">
      <h2 class="page-section-title" id="list-title">Ближайшие встречи</h2>
      {#if categories.length > 1}
        <label class="event-filter">
          Тема
          <select value={activeCategory} disabled={!canFilter}
            onchange={(event) => { selectedCategory = event.currentTarget.value; }}>
            <option value="">Все темы</option>
            {#each categories as category (category)}
              <option value={category}>{category}</option>
            {/each}
          </select>
        </label>
      {/if}
    </div>
    {#if visibleEvents.length}
      <p class="sr-only" aria-live="polite">Встреч в списке: {visibleEvents.length}</p>
      <ul class="event-list event-grid">
        {#each visibleEvents as event (event.slug)}
          <li><EventCard {event} now={currentNow} /></li>
        {/each}
      </ul>
    {:else}
      <UpcomingEmpty />
    {/if}
    <section class="related-events" aria-labelledby="topics-hub-title">
      <div class="section-heading">
        <h2 class="page-section-title" id="topics-hub-title">Тематические разделы клуба</h2>
        <a class="text-link" href={sitePages.archive}>Весь архив <ArrowRight size={17} aria-hidden="true" /></a>
      </div>
      <nav class="topic-nav" aria-label="Темы встреч GANT Club">
        {#each topicHubs as hub (hub.slug)}
          <a class="topic-pill" href={topicPath(hub.slug)}>{hub.category}</a>
        {/each}
      </nav>
    </section>
    <aside class="telegram-callout" aria-label="Анонсы клуба в Telegram">
      <div>
        <p class="eyebrow">Анонсы в Telegram</p>
        <p class="telegram-callout__text">Подпишитесь на @GantClub, чтобы не пропустить новые темы и раннюю запись на камерные встречи.</p>
      </div>
      <a class="button button-primary" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        Открыть @GantClub <ArrowUpRight size={17} aria-hidden="true" />
      </a>
    </aside>
  </section>
</div>
