<script lang="ts">
  import { onMount, untrack, type Snippet } from 'svelte';
  import '@fontsource/manrope/cyrillic-800.css';
  import '@fontsource/manrope/latin-800.css';
  import '@fontsource/golos-text/cyrillic-400.css';
  import '@fontsource/golos-text/latin-400.css';
  import '@fontsource/golos-text/cyrillic-600.css';
  import '@fontsource/golos-text/latin-600.css';
  import '@fontsource/playfair-display/cyrillic-600.css';
  import '@fontsource/playfair-display/latin-600.css';
  import '@fontsource/playfair-display/cyrillic-500-italic.css';
  import '@fontsource/playfair-display/latin-500-italic.css';
  import bodyCyrillic400 from '@fontsource/golos-text/files/golos-text-cyrillic-400-normal.woff2?url';
  import bodyLatin400 from '@fontsource/golos-text/files/golos-text-latin-400-normal.woff2?url';
  import bodyCyrillic600 from '@fontsource/golos-text/files/golos-text-cyrillic-600-normal.woff2?url';
  import bodyLatin600 from '@fontsource/golos-text/files/golos-text-latin-600-normal.woff2?url';
  import headingCyrillic800 from '@fontsource/manrope/files/manrope-cyrillic-800-normal.woff2?url';
  import headingLatin800 from '@fontsource/manrope/files/manrope-latin-800-normal.woff2?url';
  import serifCyrillic600 from '@fontsource/playfair-display/files/playfair-display-cyrillic-600-normal.woff2?url';
  import serifLatin600 from '@fontsource/playfair-display/files/playfair-display-latin-600-normal.woff2?url';
  import serifCyrillic500Italic from '@fontsource/playfair-display/files/playfair-display-cyrillic-500-italic.woff2?url';
  import serifLatin500Italic from '@fontsource/playfair-display/files/playfair-display-latin-500-italic.woff2?url';
  import { page } from '$app/state';
  import { resolveLocaleFromPath } from '../lib/site';
  import { resolveSiteText, type SiteTextsMap } from '../lib/site-texts';
  import { setSiteClock } from '../lib/site-clock';
  import { createPageviewTracker, installClickMetrics } from '../lib/site-metrics';
  import SiteHeader from '../lib/components/SiteHeader.svelte';
  import SiteFooter from '../lib/components/SiteFooter.svelte';
  import HolidayEffects from '../lib/components/HolidayEffects.svelte';
  import './site.css';

  let { data, children }: { data: { initialTime?: number; siteTexts?: SiteTextsMap }; children: Snippet } = $props();
  let now = $state(untrack(() => new Date(data.initialTime ?? Date.now())));
  setSiteClock(() => now);
  let activeLocale = $derived(resolveLocaleFromPath(page.url.pathname));
  let skipLabel = $derived(resolveSiteText(data.siteTexts, 'footer.skipLink', activeLocale));
  const trackPageview = createPageviewTracker();

  $effect(() => {
    trackPageview(page.url.pathname);
  });

  onMount(() => {
    const stopClickMetrics = installClickMetrics(document);
    const refresh = () => { now = new Date(); };
    const idle = 'requestIdleCallback' in window
      ? window.requestIdleCallback(refresh)
      : globalThis.setTimeout(refresh, 0);
    const timer = window.setInterval(refresh, 60_000);
    document.addEventListener('visibilitychange', refresh);
    return () => {
      stopClickMetrics();
      if ('cancelIdleCallback' in window) window.cancelIdleCallback(idle as number);
      else globalThis.clearTimeout(idle);
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', refresh);
    };
  });
</script>

<svelte:head>
  {#if activeLocale === 'en' || activeLocale === 'et'}
    <link rel="preload" href={bodyLatin400} as="font" type="font/woff2" crossorigin="anonymous" />
    <link rel="preload" href={bodyLatin600} as="font" type="font/woff2" crossorigin="anonymous" />
    <link rel="preload" href={headingLatin800} as="font" type="font/woff2" crossorigin="anonymous" />
    <link rel="preload" href={serifLatin600} as="font" type="font/woff2" crossorigin="anonymous" />
    <link rel="preload" href={serifLatin500Italic} as="font" type="font/woff2" crossorigin="anonymous" />
  {:else}
    <link rel="preload" href={bodyCyrillic400} as="font" type="font/woff2" crossorigin="anonymous" />
    <link rel="preload" href={bodyCyrillic600} as="font" type="font/woff2" crossorigin="anonymous" />
    <link rel="preload" href={headingCyrillic800} as="font" type="font/woff2" crossorigin="anonymous" />
    <link rel="preload" href={serifCyrillic600} as="font" type="font/woff2" crossorigin="anonymous" />
    <link rel="preload" href={serifCyrillic500Italic} as="font" type="font/woff2" crossorigin="anonymous" />
  {/if}
  <link rel="alternate" type="application/rss+xml" title="GANT Club — афиша встреч в Таллинне" href="https://gantclub.ee/rss.xml" />
</svelte:head>

<a class="skip-link" href="#main">{skipLabel}</a>
<SiteHeader />
<HolidayEffects {now} locale={activeLocale} />
<main id="main" tabindex="-1">
  {@render children()}
</main>
<SiteFooter texts={data.siteTexts} />
