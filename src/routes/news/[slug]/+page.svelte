<script lang="ts">
  import { ArrowLeft, ArrowUpRight } from '@lucide/svelte';
  import Breadcrumbs from '../../../lib/components/Breadcrumbs.svelte';
  import PageMeta from '../../../lib/components/PageMeta.svelte';
  import {
    articleKindLabels,
    articlePath,
    formatArticleDate,
    splitArticleParagraphs,
    type ClubArticle,
  } from '../../../lib/articles';
  import { articleSchema, breadcrumbsSchema, siteName, sitePages } from '../../../lib/site';

  let { data }: { data: { article: ClubArticle } } = $props();
  let article = $derived(data.article);
  let paragraphs = $derived(splitArticleParagraphs(article.body));
  let breadcrumbs = $derived([
    { name: 'Главная', path: sitePages.home },
    { name: 'Новости и статьи', path: sitePages.news },
    { name: article.title, path: articlePath(article.slug) },
  ]);
</script>

<PageMeta
  title={`${article.title} — ${siteName}`}
  description={article.summary}
  path={articlePath(article.slug)}
  image={article.image}
  structuredData={[breadcrumbsSchema(breadcrumbs), articleSchema(article)]}
/>

<article class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <p class="news-card-meta">
      <span class="news-kind-badge">{articleKindLabels[article.kind]}</span>
      <time datetime={article.publishedAt}>{formatArticleDate(article.publishedAt)}</time>
      {#if article.author}
        <span>· {article.author}</span>
      {/if}
    </p>
    <h1>{article.title}</h1>
    <p>{article.summary}</p>
  </div>

  {#if article.image}
    <figure class="news-article-cover">
      <img
        src={article.image.url}
        alt={article.image.alt}
        width={article.image.width}
        height={article.image.height}
        decoding="async"
      />
    </figure>
  {/if}

  <div class="detail-block news-article-body">
    {#each paragraphs as paragraph, idx (idx)}
      <p>{paragraph}</p>
    {/each}

    {#if article.tags?.length}
      <ul class="news-tags" aria-label="Теги">
        {#each article.tags as tag (tag)}
          <li>#{tag}</li>
        {/each}
      </ul>
    {/if}

    <div class="page-links">
      <a class="text-link" href={sitePages.news}>
        <ArrowLeft size={17} aria-hidden="true" /> Все новости и статьи
      </a>
      {#if article.sourceUrl}
        <a class="text-link" href={article.sourceUrl} target="_blank" rel="noopener noreferrer">
          Источник <ArrowUpRight size={17} aria-hidden="true" />
        </a>
      {/if}
    </div>
  </div>
</article>
