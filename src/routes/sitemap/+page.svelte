<script lang="ts">
  import { ArrowUpRight } from '@lucide/svelte';
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import { articleKindLabels, articlePath, formatArticleDate, getPublishedArticles, type ClubArticle } from '../../lib/articles';
  import { eventPath, formatEventDate, formatEventTime, getEventStatus, getSchedule, type ClubEvent } from '../../lib/events';
  import { statusLabels } from '../../lib/event-labels';
  import { breadcrumbsSchema, sitePages } from '../../lib/site';
  import { getSiteClock } from '../../lib/site-clock';
  import { getTopicHubs, topicPath } from '../../lib/topics';

  let { data }: { data: { events: ClubEvent[]; articles: ClubArticle[] } } = $props();
  const topicHubs = getTopicHubs();
  const now = getSiteClock();
  let schedule = $derived(getSchedule(now(), data.events));
  let publishedArticles = $derived(getPublishedArticles(data.articles));

  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Карта сайта', path: sitePages.sitemap },
  ];

  const mainSections = [
    { href: sitePages.home, label: 'Главная страница', note: 'О клубе, ближайшая встреча и обзор программы' },
    { href: sitePages.events, label: 'Афиша мероприятий', note: 'Предстоящие дискуссии и билеты в Таллинне' },
    { href: sitePages.archive, label: 'Архив встреч', note: 'Все состоявшиеся разговоры и темы клуба' },
    { href: sitePages.news, label: 'Новости и статьи', note: 'Анонсы, обновления и заметки клуба' },
    { href: sitePages.learn, label: 'Учебники и обучение', note: 'Иллюстрированные курсы и учебники по самым востребованным технологиям' },
    { href: sitePages.about, label: 'О клубе GANT', note: 'Форматы встреч и как прийти впервые' },
    { href: sitePages.contacts, label: 'Контакты', note: 'Telegram, электронная почта и телефон' },
    { href: sitePages.en, label: 'English overview', note: 'Summary, schedule and FAQ in English' },
    { href: sitePages.enEvents, label: 'Events schedule (EN)', note: 'Upcoming talks and recent archive in English' },
    { href: sitePages.et, label: 'Eesti ülevaade', note: 'Klubi ülevaade ja kava eesti keeles' },
    { href: sitePages.etEvents, label: 'Ürituste kava (ET)', note: 'Tulevased ja varasemad kohtumised eesti keeles' },
    { href: sitePages.uk, label: 'Український огляд', note: 'Огляд клубу, розклад і FAQ українською' },
    { href: sitePages.ukEvents, label: 'Афіша подій (UK)', note: 'Найближчі та попередні зустрічі українською' },
  ];

  const machineIndexes = [
    { href: '/sitemap.xml', label: 'sitemap.xml', note: 'XML-карта сайта для поисковых систем (Google, Bing, Яндекс)' },
    { href: '/robots.txt', label: 'robots.txt', note: 'Правила индексации для поисковых роботов' },
    { href: '/llms.txt', label: 'llms.txt', note: 'Структурированное описание клуба и встреч для ИИ-агентов' },
    { href: '/llms-full.txt', label: 'llms-full.txt', note: 'Полный текст программ ближайших встреч, площадок и FAQ для ИИ' },
    { href: '/rss.xml', label: 'rss.xml', note: 'RSS 2.0 лента новостей и афиши клуба' },
    { href: '/api/mcp', label: 'MCP API (/api/mcp)', note: 'Model Context Protocol (JSON-RPC 2.0) для ИИ-агентов' },
  ];
</script>

<PageMeta
  title="Карта сайта — GANT Club в Таллинне"
  description="Полный перечень разделов, ближайших мероприятий и архивных встреч дискуссионного клуба GANT Club в Таллинне."
  path={sitePages.sitemap}
  noindex={true}
  structuredData={breadcrumbsSchema(breadcrumbs)}
/>

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>Карта сайта</h1>
    <p>Все публичные страницы дискуссионного клуба GANT Club, отдельные страницы мероприятий в Таллинне и технические индексы.</p>
  </div>

  <div class="sitemap-sections">
    <section class="detail-block" aria-labelledby="sitemap-pages-title">
      <h2 id="sitemap-pages-title">Основные разделы</h2>
      <ul class="sitemap-list">
        {#each mainSections as item (item.href)}
          <li>
            <a class="sitemap-link" href={item.href}>{item.label}</a>
            <span class="sitemap-note">{item.note}</span>
          </li>
        {/each}
      </ul>
    </section>

    <section class="detail-block" aria-labelledby="sitemap-topics-title">
      <h2 id="sitemap-topics-title">Темы дискуссий ({topicHubs.length})</h2>
      <ul class="sitemap-list">
        {#each topicHubs as hub (hub.slug)}
          <li>
            <a class="sitemap-link" href={topicPath(hub.slug)}>{hub.category}</a>
            <span class="sitemap-note">{hub.description}</span>
          </li>
        {/each}
      </ul>
    </section>

    {#if schedule.upcoming.length > 0}
      <section class="detail-block" aria-labelledby="sitemap-upcoming-title">
        <h2 id="sitemap-upcoming-title">Ближайшие встречи ({schedule.upcoming.length})</h2>
        <ul class="sitemap-list">
          {#each schedule.upcoming as event (event.slug)}
            {@const status = getEventStatus(event, now())}
            <li>
              <a class="sitemap-link" href={eventPath(event.slug)}>{event.title}</a>
              <span class="sitemap-note">
                {formatEventDate(event)} · {formatEventTime(event)} · {event.category} · {statusLabels[status]}
              </span>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if schedule.past.length > 0}
      <section class="detail-block" aria-labelledby="sitemap-past-title">
        <h2 id="sitemap-past-title">Архив прошедших встреч ({schedule.past.length})</h2>
        <ul class="sitemap-list">
          {#each schedule.past as event (event.slug)}
            <li>
              <a class="sitemap-link" href={eventPath(event.slug)}>{event.title}</a>
              <span class="sitemap-note">
                {formatEventDate(event)} · {event.category}
              </span>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if publishedArticles.length > 0}
      <section class="detail-block" aria-labelledby="sitemap-news-title">
        <h2 id="sitemap-news-title">Новости и статьи ({publishedArticles.length})</h2>
        <ul class="sitemap-list">
          {#each publishedArticles as article (article.slug)}
            <li>
              <a class="sitemap-link" href={articlePath(article.slug)}>{article.title}</a>
              <span class="sitemap-note">
                {formatArticleDate(article.publishedAt)} · {articleKindLabels[article.kind]}
              </span>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <section class="detail-block" aria-labelledby="sitemap-tech-title">
      <h2 id="sitemap-tech-title">Индексы для поисковых систем</h2>
      <ul class="sitemap-list">
        {#each machineIndexes as item (item.href)}
          <li>
            <a class="sitemap-link" href={item.href} rel="external">
              {item.label} <ArrowUpRight size={15} aria-hidden="true" />
            </a>
            <span class="sitemap-note">{item.note}</span>
          </li>
        {/each}
      </ul>
    </section>
  </div>
</div>
