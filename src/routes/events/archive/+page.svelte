<script lang="ts">
  import { ArrowRight, ArrowUpRight } from '@lucide/svelte';
  import Breadcrumbs from '../../../lib/components/Breadcrumbs.svelte';
  import EventCard from '../../../lib/components/EventCard.svelte';
  import PageMeta from '../../../lib/components/PageMeta.svelte';
  import { getSchedule, telegramUrl, type ClubEvent } from '../../../lib/events';
  import { breadcrumbsSchema, sitePages } from '../../../lib/site';
  import { getSiteClock } from '../../../lib/site-clock';

  let { data }: { data: { events: ClubEvent[] } } = $props();
  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Афиша', path: sitePages.events },
    { name: 'Архив встреч', path: sitePages.archive },
  ];
  const now = getSiteClock();
  let schedule = $derived(getSchedule(now(), data.events));
</script>

<PageMeta title="Архив встреч и лекций в Таллинне — GANT Club"
  description="Прошедшие лекции, дебаты и дискуссии GANT Club в Таллинне: темы, спикеры, вопросы вечера и переход к ближайшим событиям клуба."
  path={sitePages.archive} structuredData={breadcrumbsSchema(breadcrumbs)} />

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>Архив встреч</h1>
    <p>О чём говорили на прошлых встречах GANT Club.</p>
    <div class="page-links">
      <a class="text-link" href={sitePages.events}>Ближайшие встречи <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">Анонсы в Telegram <ArrowUpRight size={17} aria-hidden="true" /></a>
    </div>
  </div>
  <section aria-labelledby="archive-list-title">
    <h2 class="sr-only" id="archive-list-title">Прошедшие встречи</h2>
    <ul class="event-list compact-list">
      {#each schedule.past as event (event.slug)}
        <li><EventCard {event} now={now()} variant="compact" /></li>
      {/each}
    </ul>
    <aside class="telegram-callout" aria-label="Анонсы клуба в Telegram">
      <div>
        <p class="eyebrow">Анонсы в Telegram</p>
        <p class="telegram-callout__text">Смотрите расписание ближайших встреч в афише или подпишитесь на @GantClub, чтобы не пропустить новые темы.</p>
      </div>
      <a class="button button-primary" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        Открыть @GantClub <ArrowUpRight size={17} aria-hidden="true" />
      </a>
    </aside>
  </section>
</div>
