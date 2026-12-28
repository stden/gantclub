<script lang="ts">
  import { ArrowRight, ArrowUpRight } from '@lucide/svelte';
  import Breadcrumbs from '../../../../lib/components/Breadcrumbs.svelte';
  import EventCard from '../../../../lib/components/EventCard.svelte';
  import PageMeta from '../../../../lib/components/PageMeta.svelte';
  import { getSchedule, telegramUrl, type ClubEvent } from '../../../../lib/events';
  import { getSiteClock } from '../../../../lib/site-clock';
  import { breadcrumbsSchema, eventListSchema, faqPageSchema, sitePages } from '../../../../lib/site';
  import { getTopicHubs, topicPath, type TopicHub } from '../../../../lib/topics';

  let { data }: { data: { topic: TopicHub; events: ClubEvent[]; clubUpcoming: ClubEvent[] } } = $props();
  const now = getSiteClock();
  let topic = $derived(data.topic);
  let schedule = $derived(getSchedule(now(), data.events));
  let listedForSchema = $derived(
    schedule.upcoming.length > 0 ? schedule.upcoming : schedule.past.slice(0, 6),
  );
  let otherTopics = $derived(getTopicHubs().filter((item) => item.slug !== topic.slug));
  let breadcrumbs = $derived([
    { name: 'Главная', path: sitePages.home },
    { name: 'Афиша', path: sitePages.events },
    { name: topic.category, path: topicPath(topic.slug) },
  ]);
  let structuredData = $derived([
    breadcrumbsSchema(breadcrumbs),
    ...(listedForSchema.length > 0 ? [eventListSchema(listedForSchema)] : []),
    faqPageSchema(topic.faq),
  ]);
</script>

<PageMeta
  title={topic.title}
  description={topic.description}
  path={topicPath(topic.slug)}
  {structuredData}
/>

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>{topic.heading}</h1>
    {#each topic.intro as paragraph, idx (idx)}
      <p>{paragraph}</p>
    {/each}
    <div class="page-links">
      <a class="text-link" href={sitePages.events}>Вся афиша <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={sitePages.archive}>Архив встреч <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">Анонсы в Telegram <ArrowUpRight size={17} aria-hidden="true" /></a>
    </div>
  </div>

  {#if schedule.upcoming.length > 0}
    <section id="topic-upcoming" aria-labelledby="topic-upcoming-title">
      <div class="section-heading">
        <h2 class="page-section-title" id="topic-upcoming-title">Ближайшие встречи по теме ({schedule.upcoming.length})</h2>
        <a class="text-link" href={sitePages.events}>Вся афиша <ArrowRight size={17} aria-hidden="true" /></a>
      </div>
      <ul class="event-list event-grid">
        {#each schedule.upcoming as event (event.slug)}
          <li><EventCard {event} now={now()} /></li>
        {/each}
      </ul>
    </section>
  {:else if data.clubUpcoming.length > 0}
    <section id="topic-club-upcoming" aria-labelledby="topic-club-upcoming-title">
      <div class="section-heading">
        <h2 class="page-section-title" id="topic-club-upcoming-title">Ближайшие встречи GANT Club</h2>
        <a class="text-link" href={sitePages.events}>Вся афиша <ArrowRight size={17} aria-hidden="true" /></a>
      </div>
      <ul class="event-list compact-list">
        {#each data.clubUpcoming as event (event.slug)}
          <li><EventCard {event} now={now()} variant="compact" /></li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if schedule.past.length > 0}
    <section class="related-events" id="topic-archive" aria-labelledby="topic-archive-title">
      <div class="section-heading">
        <h2 class="page-section-title" id="topic-archive-title">Прошедшие встречи по теме ({schedule.past.length})</h2>
        <a class="text-link" href={sitePages.archive}>Весь архив <ArrowRight size={17} aria-hidden="true" /></a>
      </div>
      <ul class="event-list compact-list">
        {#each schedule.past as event (event.slug)}
          <li><EventCard {event} now={now()} variant="compact" /></li>
        {/each}
      </ul>
    </section>
  {/if}

  <section class="detail-block faq-section" id="topic-faq" aria-labelledby="topic-faq-title">
    <h2 id="topic-faq-title">Частые вопросы по теме</h2>
    <div class="faq-list">
      {#each topic.faq as item (item.question)}
        <details class="faq-item">
          <summary>{item.question}</summary>
          <p>{item.answer}</p>
        </details>
      {/each}
    </div>
  </section>

  <section class="related-events" aria-labelledby="other-topics-title">
    <div class="section-heading">
      <h2 class="page-section-title" id="other-topics-title">Другие темы клуба</h2>
      <a class="text-link" href={sitePages.events}>Афиша <ArrowRight size={17} aria-hidden="true" /></a>
    </div>
    <nav class="topic-nav" aria-label="Темы встреч GANT Club">
      {#each otherTopics as item (item.slug)}
        <a class="topic-pill" href={topicPath(item.slug)}>{item.category}</a>
      {/each}
    </nav>
  </section>

  <aside class="telegram-callout" aria-label="Анонсы клуба в Telegram">
    <div>
      <p class="eyebrow">Анонсы в Telegram</p>
      <p class="telegram-callout__text">Подпишитесь на @GantClub, чтобы не пропустить новые встречи по теме «{topic.category}» и другие события клуба в Таллинне.</p>
    </div>
    <a class="button button-primary" href={telegramUrl} target="_blank" rel="noopener noreferrer">
      Открыть @GantClub <ArrowUpRight size={17} aria-hidden="true" />
    </a>
  </aside>
</div>
