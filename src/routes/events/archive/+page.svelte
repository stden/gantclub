<script module lang="ts">
  import { breadcrumbsSchema, sitePages } from '../../../lib/site';

  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Афиша', path: sitePages.events },
    { name: 'Архив встреч', path: sitePages.archive },
  ];
  const archiveStructuredData = breadcrumbsSchema(breadcrumbs);
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowRight, ArrowUpRight } from '@lucide/svelte';
  import Breadcrumbs from '../../../lib/components/Breadcrumbs.svelte';
  import EventCard from '../../../lib/components/EventCard.svelte';
  import PageMeta from '../../../lib/components/PageMeta.svelte';
  import { getSchedule, groupEventsByTopic, telegramUrl, type ClubEvent } from '../../../lib/events';
  import { getSiteClock } from '../../../lib/site-clock';
  import { findTopicByCategory, topicPath } from '../../../lib/topics';

  let { data }: { data: { events: ClubEvent[] } } = $props();
  const now = getSiteClock();
  let currentNow = $derived(now());
  let canFilter = $state(false);
  let selectedTopic = $state('');
  let schedule = $derived(getSchedule(currentNow, data.events));
  let topicGroups = $derived(
    groupEventsByTopic(schedule.past).map((group) => ({
      ...group,
      topicHub: findTopicByCategory(group.topic),
    })),
  );
  let activeTopic = $derived(topicGroups.some((g) => g.slug === selectedTopic) ? selectedTopic : '');
  let visibleGroups = $derived(activeTopic ? topicGroups.filter((g) => g.slug === activeTopic) : topicGroups);

  onMount(() => { canFilter = true; });
</script>

<PageMeta title="Архив встреч и лекций в Таллинне — GANT Club"
  description="Прошедшие лекции, дебаты и дискуссии GANT Club в Таллинне: темы, спикеры, вопросы вечера и переход к ближайшим событиям клуба."
  path={sitePages.archive} structuredData={archiveStructuredData} />

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>Архив встреч</h1>
    <p>О чём говорили на прошлых встречах GANT Club — события сгруппированы по темам.</p>
    <div class="page-links">
      <a class="text-link" href={sitePages.events}>Ближайшие встречи <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">Анонсы в Telegram <ArrowUpRight size={17} aria-hidden="true" /></a>
    </div>
  </div>
  <section aria-labelledby="archive-list-title">
    <h2 class="sr-only" id="archive-list-title">Прошедшие встречи по темам</h2>
    {#if topicGroups.length > 1}
      <div class="topic-nav" role="group" aria-label="Фильтр по темам">
        <button
          type="button"
          class={['topic-pill', { 'is-active': !activeTopic }]}
          aria-pressed={!activeTopic}
          disabled={!canFilter}
          onclick={() => { selectedTopic = ''; }}
        >
          Все темы <span class="topic-count">{schedule.past.length}</span>
        </button>
        {#each topicGroups as group (group.slug)}
          <button
            type="button"
            class={['topic-pill', { 'is-active': activeTopic === group.slug }]}
            aria-pressed={activeTopic === group.slug}
            disabled={!canFilter}
            onclick={() => { selectedTopic = group.slug; }}
          >
            {group.topic} <span class="topic-count">{group.events.length}</span>
          </button>
        {/each}
      </div>
    {/if}
    {#each visibleGroups as group (group.slug)}
      <section class="archive-topic-group" id={group.slug} aria-labelledby={`${group.slug}-title`}>
        <div class="archive-topic-header">
          <h3 id={`${group.slug}-title`}>{group.topic}</h3>
          <span class="topic-count">{group.events.length}</span>
          {#if group.topicHub}
            <a class="text-link archive-topic-link" href={topicPath(group.topicHub.slug)}>Все встречи темы <ArrowRight size={16} aria-hidden="true" /></a>
          {/if}
        </div>
        <ul class="event-list compact-list">
          {#each group.events as event (event.slug)}
            <li><EventCard {event} now={currentNow} variant="compact" /></li>
          {/each}
        </ul>
      </section>
    {/each}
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
