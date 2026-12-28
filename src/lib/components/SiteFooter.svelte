<script lang="ts">
  import { ArrowUpRight } from '@lucide/svelte';
  import { page } from '$app/state';
  import { contactEmail, contactPhone, telegramUrl } from '../events';
  import { languageSwitcher, resolveLocaleFromPath, sitePages } from '../site';
  import { resolveSiteText, type SiteTextsMap } from '../site-texts';
  import Wordmark from './Wordmark.svelte';

  let { texts }: { texts?: SiteTextsMap } = $props();
  const phoneHref = `tel:${contactPhone.replace(/\s/g, '')}`;
  let activeLocale = $derived(resolveLocaleFromPath(page.url.pathname));
  let headingLines = $derived(resolveSiteText(texts, 'footer.heading', activeLocale).split('\n'));
</script>

<footer class="site-footer" id="contacts" aria-labelledby="contact-title" lang={activeLocale}>
  <div class="shell">
    <div class="footer-main">
      <div>
        <p class="eyebrow footer-label">{resolveSiteText(texts, 'footer.eyebrow', activeLocale)}</p>
        <h2 id="contact-title">
          {#each headingLines as line, idx (idx)}{#if idx > 0}<br />{/if}{line}{/each}
        </h2>
      </div>
      <div class="footer-actions">
        <a class="button button-ticket" href={telegramUrl}>
          {resolveSiteText(texts, 'footer.telegramCta', activeLocale)} <ArrowUpRight size={17} aria-hidden="true" />
        </a>
        <a href={`mailto:${contactEmail}`}>{contactEmail}</a>
        <a href={phoneHref}>{contactPhone}</a>
      </div>
    </div>
    <div class="footer-bottom">
      <a class="brand" href={activeLocale === 'en' ? sitePages.en : activeLocale === 'et' ? sitePages.et : activeLocale === 'uk' ? sitePages.uk : sitePages.home} aria-label="GANT Discussion Club">
        <Wordmark />
      </a>
      <div class="footer-meta">
        {#each languageSwitcher as item (item.code)}
          <a class="footer-sitemap-link" href={item.href} hreflang={item.code} lang={item.code}>{item.label}</a>
        {/each}
        <a class="footer-sitemap-link" href={sitePages.sitemap}>{resolveSiteText(texts, 'footer.sitemapLink', activeLocale)}</a>
        <a class="footer-sitemap-link" href={sitePages.models}>LLM-модели</a>
        <a class="footer-sitemap-link" href="https://tbcest.eu/ru" target="_blank" rel="noopener">
          {resolveSiteText(texts, 'footer.partnerLabel', activeLocale)}
        </a>
        <p>{resolveSiteText(texts, 'footer.techCredit', activeLocale)}</p>
        <p>{resolveSiteText(texts, 'footer.location', activeLocale)}</p>
      </div>
    </div>
  </div>
</footer>
