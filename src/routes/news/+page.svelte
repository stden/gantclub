<script module lang="ts">
  import { articleListSchema, breadcrumbsSchema, sitePages } from '../../lib/site';

  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Новости и статьи', path: sitePages.news },
  ];
  const newsBreadcrumbsSchema = breadcrumbsSchema(breadcrumbs);
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowRight, ArrowUpRight } from '@lucide/svelte';
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import {
    articleKindLabels,
    articlePath,
    filterArticlesByKind,
    formatArticleDate,
    getPublishedArticles,
    type ArticleKind,
    type ClubArticle,
  } from '../../lib/articles';
  import { telegramUrl } from '../../lib/events';

  let { data }: { data: { articles: ClubArticle[] } } = $props();

  let published = $derived(getPublishedArticles(data.articles));
  let canFilter = $state(false);
  let selectedKind = $state<ArticleKind | ''>('');
  let visibleArticles = $derived(filterArticlesByKind(published, selectedKind));

  onMount(() => {
    canFilter = true;
  });
</script>

<PageMeta
  title="Новости и статьи — GANT Club в Таллинне"
  description="Новости, анонсы и статьи дискуссионного клуба GANT Club в Таллинне: заметки о встречах, форматах и жизни клуба."
  path={sitePages.news}
  structuredData={[newsBreadcrumbsSchema, articleListSchema(published)]}
/>

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>Новости и статьи</h1>
    <p>Анонсы, обновления афиши и заметки дискуссионного клуба GANT Club в Таллинне.</p>
    <div class="page-links">
      <a class="text-link" href={sitePages.events}>Смотреть афишу <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={telegramUrl}>Анонсы в Telegram <ArrowUpRight size={17} aria-hidden="true" /></a>
    </div>
  </div>

  <section aria-labelledby="news-list-title">
    <div class="section-heading">
      <h2 class="page-section-title" id="news-list-title">Публикации</h2>
      {#if published.length > 0}
        <label class="event-filter">
          Раздел
          <select
            value={selectedKind}
            disabled={!canFilter}
            onchange={(event) => {
              selectedKind = event.currentTarget.value as ArticleKind | '';
            }}
          >
            <option value="">Все публикации</option>
            <option value="news">Новости</option>
            <option value="article">Статьи</option>
          </select>
        </label>
      {/if}
    </div>

    {#if visibleArticles.length > 0}
      <ul class="news-grid">
        {#each visibleArticles as article (article.slug)}
          <li class="news-card">
            {#if article.image}
              <a class="news-card-media" href={articlePath(article.slug)}>
                <img
                  src={article.image.url}
                  alt={article.image.alt}
                  width={article.image.width}
                  height={article.image.height}
                  loading="lazy"
                  decoding="async"
                />
              </a>
            {/if}
            <div class="news-card-body">
              <p class="news-card-meta">
                <span class="news-kind-badge">{articleKindLabels[article.kind]}</span>
                <time datetime={article.publishedAt}>{formatArticleDate(article.publishedAt)}</time>
              </p>
              <h3><a href={articlePath(article.slug)}>{article.title}</a></h3>
              <p class="news-card-summary">{article.summary}</p>
              <a class="text-link" href={articlePath(article.slug)}>
                Читать дальше <ArrowRight size={16} aria-hidden="true" />
              </a>
            </div>
          </li>
        {/each}
      </ul>
    {:else}
      <div class="detail-block">
        <p>В этом разделе пока нет публикаций.</p>
      </div>
    {/if}
  </section>
</div>
