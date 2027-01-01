<script lang="ts">
  import { onMount } from 'svelte';
  import { RefreshCw } from '@lucide/svelte';
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import {
    capabilityLabel,
    fetchLiveLlmCatalog,
    filterLocalModels,
    formatContextLength,
    formatModelSize,
    type LocalLlmCatalog,
  } from '../../lib/ollama';
  import { breadcrumbsSchema, sitePages } from '../../lib/site';

  let { data }: { data: { catalog: LocalLlmCatalog } } = $props();
  let liveCatalog = $state<LocalLlmCatalog | null>(null);
  let catalog = $derived(liveCatalog ?? data.catalog);
  let query = $state('');
  let capability = $state('');
  let runningOnly = $state(false);
  let refreshing = $state(false);
  let syncError = $state('');

  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Локальные LLM-модели', path: sitePages.models },
  ];

  let allCapabilities = $derived(
    Array.from(new Set(catalog.models.flatMap((m) => m.capabilities))).sort(),
  );
  let visibleModels = $derived(
    filterLocalModels(catalog.models, { query, capability, runningOnly }),
  );

  async function refreshModels() {
    refreshing = true;
    syncError = '';
    const live = await fetchLiveLlmCatalog();
    refreshing = false;
    if (live.available) {
      liveCatalog = live;
    } else if (live.error) {
      syncError = live.error;
    }
  }

  onMount(() => {
    void refreshModels();
  });
</script>

<PageMeta
  title="Локальные LLM-модели — GANT Club"
  description="Установленные локальные LLM-модели сервера GANT Club на Ollama: активный статус в памяти, размеры, параметры, квантизация, контекстное окно и возможности."
  path={sitePages.models}
  noindex={true}
  structuredData={breadcrumbsSchema(breadcrumbs)}
/>

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>Локальные LLM-модели</h1>
    <p>
      Все локальные языковые и embedding-модели, установленные на сервере через Ollama (удалённые
      <code>:cloud</code> модели исключены). Статус загрузки в память обновляется в реальном времени через
      <code>/api/mcp</code>.
    </p>
    <div class="page-links">
      <button class="button button-outline" type="button" onclick={refreshModels} disabled={refreshing}>
        <RefreshCw size={16} aria-hidden="true" />
        {refreshing ? 'Обновление…' : 'Обновить статус'}
      </button>
    </div>
  </div>

  <section class="llm-summary" aria-label="Сводка по локальным моделям">
    <div class="detail-block llm-stat-card">
      <span class="llm-stat-label">Установлено локально</span>
      <strong class="llm-stat-value">{catalog.totalLocal}</strong>
    </div>
    <div class="detail-block llm-stat-card">
      <span class="llm-stat-label">Сейчас в памяти</span>
      <strong class="llm-stat-value">{catalog.runningCount}</strong>
    </div>
    <div class="detail-block llm-stat-card">
      <span class="llm-stat-label">Объём на диске</span>
      <strong class="llm-stat-value">{formatModelSize(catalog.totalSizeBytes)}</strong>
    </div>
  </section>

  {#if syncError}
    <p class="llm-notice" role="status">{`Показан последний снимок каталога (${syncError}).`}</p>
  {/if}

  <section class="detail-block llm-toolbar" aria-label="Фильтр локальных моделей">
    <label class="llm-search-field">
      <span>Поиск модели</span>
      <input
        type="search"
        bind:value={query}
        placeholder="Например: qwen3, gemma, embedding…"
      />
    </label>
    <label class="llm-toggle">
      <input type="checkbox" bind:checked={runningOnly} />
      <span>{`Только в памяти (${catalog.runningCount})`}</span>
    </label>
    {#if allCapabilities.length > 0}
      <div class="llm-cap-filters" role="group" aria-label="Фильтр по возможностям">
        <button
          type="button"
          class="llm-pill {capability === '' ? 'is-active' : ''}"
          onclick={() => (capability = '')}
        >
          {`Все (${catalog.models.length})`}
        </button>
        {#each allCapabilities as cap (cap)}
          <button
            type="button"
            class="llm-pill {capability === cap ? 'is-active' : ''}"
            onclick={() => (capability = capability === cap ? '' : cap)}
          >
            {capabilityLabel(cap)}
          </button>
        {/each}
      </div>
    {/if}
  </section>

  {#if !catalog.available && catalog.models.length === 0}
    <section class="detail-block">
      <h2>Локальный сервер Ollama недоступен</h2>
      <p>{`Не удалось получить список установленных моделей (${catalog.error ?? 'нет подключения'}).`}</p>
    </section>
  {:else if visibleModels.length === 0}
    <section class="detail-block">
      <h2>Модели не найдены</h2>
      <p>По выбранному фильтру локальные модели не найдены. Сбросьте поиск или фильтр возможностей.</p>
    </section>
  {:else}
    <section class="llm-grid" aria-label="Список установленных локальных моделей">
      {#each visibleModels as model (model.name)}
        <article class="detail-block llm-card {model.running ? 'is-running' : ''}">
          <div class="llm-card-head">
            <h2>{model.name}</h2>
            {#if model.running}
              <span class="llm-badge-running">В памяти</span>
            {/if}
          </div>
          {#if model.capabilities.length > 0}
            <ul class="llm-caps" aria-label="Возможности модели">
              {#each model.capabilities as cap (cap)}
                <li>{capabilityLabel(cap)}</li>
              {/each}
            </ul>
          {/if}
          <dl class="detail-list llm-specs">
            <div>
              <dt>Параметры</dt>
              <dd>{model.parameterSize ?? '—'}</dd>
            </div>
            <div>
              <dt>Размер на диске</dt>
              <dd>{formatModelSize(model.sizeBytes)}</dd>
            </div>
            <div>
              <dt>Квантизация</dt>
              <dd>{model.quantization ?? '—'}</dd>
            </div>
            <div>
              <dt>Контекст</dt>
              <dd>{formatContextLength(model.contextLength)}</dd>
            </div>
            <div>
              <dt>Семейство</dt>
              <dd>{model.family ?? '—'}</dd>
            </div>
            {#if model.runner}
              <div>
                <dt>Движок</dt>
                <dd>{model.runner}</dd>
              </div>
            {/if}
          </dl>
        </article>
      {/each}
    </section>
  {/if}
</div>
