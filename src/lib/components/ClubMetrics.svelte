<script lang="ts">
  import {
    buildClubMetricItems,
    getClubMetricsCopy,
    type ClubMetricItem,
    type ClubMetricsSummary,
  } from '../club-metrics';
  import type { Locale } from '../events';

  let {
    metrics,
    locale = 'ru',
    compact = false,
  }: {
    metrics: ClubMetricsSummary;
    locale?: Locale;
    compact?: boolean;
  } = $props();

  let copy = $derived(getClubMetricsCopy(locale));
  let items = $derived(buildClubMetricItems(metrics, locale));
</script>

{#snippet metricCardBody(item: ClubMetricItem)}
  <span class="club-metric-card__value">{item.value}</span>
  <span class="club-metric-card__label">{item.label}</span>
  <span class="club-metric-card__detail">{item.detail}</span>
{/snippet}

<section
  class={compact ? 'club-metrics is-compact' : 'club-metrics'}
  aria-labelledby="club-metrics-title"
  lang={locale}
>
  <div class={compact ? 'club-metrics__inner' : 'shell club-metrics__inner'}>
    <div class="club-metrics__header">
      <div>
        <p class="eyebrow section-label"><span class="label-dot"></span>{copy.kicker}</p>
        <h2 id="club-metrics-title">{copy.heading}</h2>
      </div>
      <p class="club-metrics__note">{copy.note}</p>
    </div>

    <ul class="club-metrics__grid">
      {#each items as item (item.id)}
        <li>
          {#if item.external}
            <a
              class="club-metric-card"
              href={item.href}
              target="_blank"
              rel="noopener noreferrer"
            >
              {@render metricCardBody(item)}
            </a>
          {:else}
            <a class="club-metric-card" href={item.href}>
              {@render metricCardBody(item)}
            </a>
          {/if}
        </li>
      {/each}
    </ul>
  </div>
</section>
