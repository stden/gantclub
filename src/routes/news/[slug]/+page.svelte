<script lang="ts">
  import { articlePdfPath } from '../../../lib/pdf-catalog';
  import Breadcrumbs from '../../../lib/components/Breadcrumbs.svelte';
  import PageMeta from '../../../lib/components/PageMeta.svelte';
  import {
    articleKindLabels,
    articlePath,
    formatArticleDate,
    parseArticleBlocks,
    type ArticleBlock,
    type ClubArticle,
  } from '../../../lib/articles';
  import { articleSchema, breadcrumbsSchema, buildArticlePageTitle, buildMetaDescription, sitePages } from '../../../lib/site';

  let { data }: { data: { article: ClubArticle } } = $props();
  let article = $derived(data.article);
  let canonicalPath = $derived(articlePath(article.slug));
  let blocks = $derived(parseArticleBlocks(article.body));
  let tocItems = $derived(
    blocks.filter(
      (block): block is Extract<ArticleBlock, { type: 'heading' }> =>
        block.type === 'heading' && block.level === 2,
    ),
  );
  let breadcrumbs = $derived([
    { name: 'Главная', path: sitePages.home },
    { name: 'Новости и статьи', path: sitePages.news },
    { name: article.title, path: canonicalPath },
  ]);
</script>

<PageMeta
  title={buildArticlePageTitle(article)}
  description={buildMetaDescription(article.summary)}
  path={canonicalPath}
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
        <span>{`· ${article.author}`}</span>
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
    {#if tocItems.length >= 3}
      <nav class="article-toc" aria-label="Оглавление">
        <p class="article-toc__title">Оглавление</p>
        <ol>
          {#each tocItems as item (item.id)}
            <li><a href={`#${item.id}`}>{item.text}</a></li>
          {/each}
        </ol>
      </nav>
    {/if}

    {#each blocks as block, idx (idx)}
      {#if block.type === 'heading'}
        {#if block.level === 2}
          <h2 id={block.id}>{block.text}</h2>
        {:else}
          <h3 id={block.id}>{block.text}</h3>
        {/if}
      {:else if block.type === 'list'}
        <ul class="news-article-list">
          {#each block.items as item, itemIdx (itemIdx)}
            <li>{item}</li>
          {/each}
        </ul>
      {:else if block.type === 'code'}
        <pre class="article-code"><code>{block.code}</code></pre>
      {:else if block.type === 'image'}
        <figure class="article-inline-figure">
          <img
            src={block.src}
            alt={block.alt}
            width={block.src.endsWith('.svg') ? 1040 : 1200}
            height={block.src.endsWith('.svg') ? 540 : 675}
            loading="lazy"
            decoding="async"
          />
          <figcaption>{block.alt}</figcaption>
        </figure>
      {:else}
        <p>{block.text}</p>
      {/if}
    {/each}

    {#if article.tags?.length}
      <ul class="news-tags" aria-label="Теги">
        {#each article.tags as tag (tag)}
          <li>{`#${tag}`}</li>
        {/each}
      </ul>
    {/if}

    <div class="page-links">
      <a class="text-link" href={sitePages.news}>
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m12 19-7-7 7-7" /><path d="M19 12H5" /></svg> Все новости и статьи
      </a>
      {#if article.kind === 'article'}
        <a class="text-link" href={articlePdfPath(article.slug)} download>
          Скачать учебник в PDF ↓
        </a>
      {/if}
      {#if article.sourceUrl}
        <a class="text-link" href={article.sourceUrl} target="_blank" rel="noopener noreferrer">
          Источник <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 7h10v10" /><path d="M7 17 17 7" /></svg>
        </a>
      {/if}
    </div>
  </div>
</article>
