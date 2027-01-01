<script module lang="ts">
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import { articleListSchema, breadcrumbsSchema, sitePages } from '../../lib/site';

  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Учебники и обучение', path: sitePages.learn },
  ];
  const learnBreadcrumbsSchema = breadcrumbsSchema(breadcrumbs);
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { articlePath, getPublishedArticles, type ClubArticle } from '../../lib/articles';
  import { ANTHOLOGY_PDF_PATH, articlePdfPath, REPO_DOC_PDFS, repoDocPdfPath } from '../../lib/pdf-catalog';
  import {
    ARCHITECTURE_DIAGRAMS,
    buildLearningModules,
    LEARNING_TRACKS,
    readCompletedModules,
    toggleCompletedModule,
    type LearningTrackId,
  } from '../../lib/learning';

  let { data }: { data: { articles: ClubArticle[] } } = $props();

  let published = $derived(getPublishedArticles(data.articles));
  let selectedTrack = $state<LearningTrackId | ''>('');
  let allGroups = $derived(buildLearningModules(published));
  let visibleGroups = $derived(buildLearningModules(published, selectedTrack));
  let totalModules = $derived(allGroups.reduce((sum, g) => sum + g.modules.length, 0));
  let totalChapters = $derived(
    allGroups.reduce(
      (sum, g) => sum + g.modules.reduce((acc, m) => acc + m.chaptersCount, 0),
      0,
    ),
  );
  let completed = $state<string[]>([]);

  onMount(() => {
    completed = readCompletedModules(globalThis.localStorage);
  });

  function toggleModule(slug: string) {
    completed = toggleCompletedModule(completed, slug, globalThis.localStorage);
  }
</script>

<PageMeta
  title="Учебники и обучение: AI, Cloud-Native, Data, Rust и безопасность — GANT Club"
  description="Подробные иллюстрированные учебники и архитектурные схемы по самым востребованным технологиям: AI Agents & Hybrid RAG, Kubernetes & GitOps, PostgreSQL & Iceberg, OpenTelemetry, Rust и Lean 4."
  path={sitePages.learn}
  structuredData={[learnBreadcrumbsSchema, articleListSchema(published)]}
/>

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>Учебники и обучение</h1>
    <p>
      Структурированная программа обучения по самым востребованным технологиям 2026–2027 годов:
      подробные учебники, иллюстрированные архитектурные схемы, разбор реального стека и чек-листы.
    </p>
    <div class="page-links">
      <a class="text-link" href="#curriculum">Программа курсов ↓</a>
      <a class="text-link" href="#pdf-library">Библиотека PDF ↓</a>
      <a class="text-link" href={ANTHOLOGY_PDF_PATH} download>Скачать полный сборник (PDF) ↓</a>
      <a class="text-link" href="#diagrams">Атлас архитектурных схем ↓</a>
      <a class="text-link" href={sitePages.news}>Все публикации сайта →</a>
    </div>
  </div>

  <section class="learn-kpis" aria-label="Сводка программы обучения">
    <div class="learn-kpi">
      <strong>{totalModules}</strong>
      <span>Учебников в программе</span>
    </div>
    <div class="learn-kpi">
      <strong>{totalChapters}</strong>
      <span>Подробных глав</span>
    </div>
    <div class="learn-kpi">
      <strong>{ARCHITECTURE_DIAGRAMS.length}</strong>
      <span>Архитектурных схем</span>
    </div>
    <div class="learn-kpi">
      <strong>{completed.length} / {totalModules}</strong>
      <span>Изучено вами</span>
    </div>
  </section>

  <section id="curriculum" class="learn-curriculum" aria-labelledby="learn-curriculum-title">
    <div class="section-heading">
      <div>
        <p class="eyebrow section-label"><span class="label-dot"></span>Трек обучения</p>
        <h2 id="learn-curriculum-title">Программа по направлениям</h2>
      </div>
      <div class="learn-filters" role="group" aria-label="Фильтр направлений">
        <button
          type="button"
          class={selectedTrack === '' ? 'learn-filter-btn is-active' : 'learn-filter-btn'}
          onclick={() => {
            selectedTrack = '';
          }}
        >
          Все направления
        </button>
        {#each LEARNING_TRACKS as track (track.id)}
          <button
            type="button"
            class={selectedTrack === track.id ? 'learn-filter-btn is-active' : 'learn-filter-btn'}
            onclick={() => {
              selectedTrack = track.id;
            }}
          >
            {track.title}
          </button>
        {/each}
      </div>
    </div>

    {#if visibleGroups.length > 0}
      <div class="learn-tracks">
        {#each visibleGroups as group (group.id)}
          <section class="learn-track-section" aria-labelledby={`track-${group.id}`}>
            <div class="learn-track-head">
              <h3 id={`track-${group.id}`}>{group.title}</h3>
              <p>{group.description}</p>
            </div>
            <ul class="learn-grid">
              {#each group.modules as mod (mod.slug)}
                <li class={completed.includes(mod.slug) ? 'learn-card is-done' : 'learn-card'}>
                  {#if mod.image}
                    <a class="learn-card__media" href={articlePath(mod.slug)}>
                      <img
                        src={mod.image.url}
                        alt={mod.image.alt}
                        width={mod.image.width}
                        height={mod.image.height}
                        loading="lazy"
                        decoding="async"
                      />
                    </a>
                  {/if}
                  <div class="learn-card__body">
                    <p class="learn-card__meta">
                      <span>{mod.chaptersCount} глав</span>
                      <span>{`~${mod.readingMinutes} мин чтения`}</span>
                    </p>
                    <h4><a href={articlePath(mod.slug)}>{mod.title}</a></h4>
                    <p class="learn-card__summary">{mod.summary}</p>
                    <div class="learn-card__actions">
                      <a class="button button-primary" href={articlePath(mod.slug)}>Открыть учебник →</a>
                      <a class="button button-secondary" href={articlePdfPath(mod.slug)} download>Скачать PDF ↓</a>
                      <button
                        type="button"
                        class={completed.includes(mod.slug) ? 'learn-done-btn is-done' : 'learn-done-btn'}
                        aria-pressed={completed.includes(mod.slug)}
                        onclick={() => toggleModule(mod.slug)}
                      >
                        {completed.includes(mod.slug) ? 'Изучено ✓' : 'Отметить изученным'}
                      </button>
                    </div>
                  </div>
                </li>
              {/each}
            </ul>
          </section>
        {/each}
      </div>
    {:else}
      <div class="detail-block">
        <p>Учебные материалы по выбранному направлению скоро появятся.</p>
      </div>
    {/if}
  </section>

  <section id="diagrams" class="learn-diagrams" aria-labelledby="learn-diagrams-title">
    <div class="section-heading">
      <div>
        <p class="eyebrow section-label"><span class="label-dot"></span>Визуальные схемы</p>
        <h2 id="learn-diagrams-title">Атлас архитектурных схем</h2>
      </div>
      <a class="text-link" href={sitePages.sitemap}>Карта сайта →</a>
    </div>
    <ul class="learn-diagram-grid">
      {#each ARCHITECTURE_DIAGRAMS as item (item.id)}
        <li class="learn-diagram-card">
          <a href={articlePath(item.articleSlug)}>
            <figure>
              <img
                src={item.src}
                alt={item.title}
                width="1040"
                height="540"
                loading="lazy"
                decoding="async"
              />
              <figcaption>
                <strong>{item.title}</strong>
                <span>{item.caption}</span>
              </figcaption>
            </figure>
          </a>
        </li>
      {/each}
    </ul>
  </section>

  <section id="pdf-library" class="learn-pdf-library" aria-labelledby="learn-pdf-title">
    <div class="section-heading">
      <div>
        <p class="eyebrow section-label"><span class="label-dot"></span>PDF-сборка</p>
        <h2 id="learn-pdf-title">Учебники и руководства в PDF</h2>
      </div>
      <a class="text-link" href={ANTHOLOGY_PDF_PATH} download>Скачать полный сборник (PDF) ↓</a>
    </div>

    <article class="learn-pdf-hero">
      <div class="learn-pdf-hero__media">
        <img
          src="/images/gallery/gantclub-pdf-anthology-cover.webp"
          alt="Иллюстрация полного сборника учебников GANT Club в формате PDF"
          width="1200"
          height="675"
          loading="lazy"
          decoding="async"
        />
      </div>
      <div class="learn-pdf-hero__body">
        <p class="eyebrow section-label"><span class="label-dot"></span>Полное издание A4</p>
        <h3>Полный сборник учебников GANT Club</h3>
        <p>
          Единый PDF-том для офлайн-чтения и печати: руководство по уязвимостям и перечням CVE, 38 классов веб-атак, AI Agents &amp; Hybrid RAG, Cloud-Native &amp; Kubernetes, Data Engineering, Rust &amp; Lean 4.
        </p>
        <a class="button button-primary" href={ANTHOLOGY_PDF_PATH} download>
          Скачать общий сборник PDF ↓
        </a>
      </div>
    </article>

    <ul class="learn-pdf-grid">
      {#each REPO_DOC_PDFS as doc (doc.slug)}
        <li class="learn-pdf-card">
          <p class="learn-pdf-card__cat">{doc.category}</p>
          <h4>{doc.title}</h4>
          <p class="learn-pdf-card__summary">{doc.summary}</p>
          <div class="learn-pdf-card__actions">
            <a class="button button-secondary" href={repoDocPdfPath(doc.slug)} download>
              Скачать PDF ↓
            </a>
          </div>
        </li>
      {/each}
    </ul>
  </section>
</div>
