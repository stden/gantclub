<script module lang="ts">
  const labels = {
    ru: { calendar: 'Добавить в Google Календарь', map: 'Открыть в Google Maps' },
    en: { calendar: 'Add to Google Calendar', map: 'Open in Google Maps' },
    et: { calendar: 'Lisa Google kalendrisse', map: 'Ava Google Mapsis' },
    uk: { calendar: 'Додати до Google Календаря', map: 'Відкрити в Google Maps' },
  };
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Locale } from '../events';

  let { href, text, kind, locale = 'ru', children }: {
    href?: string;
    text: string;
    kind: 'calendar' | 'map';
    locale?: Locale;
    children?: Snippet;
  } = $props();

  let action = $derived(labels[locale][kind]);
</script>

{#if href}
  <a
    class="event-meta-link"
    data-event-meta={kind}
    {href}
    target="_blank"
    rel="noopener noreferrer"
    aria-label={`${text}: ${action}`}
    title={action}
  >
    {@render children?.()}{text}
  </a>
{:else}
  <span>{@render children?.()}{text}</span>
{/if}
