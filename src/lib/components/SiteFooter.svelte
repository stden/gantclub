<script module lang="ts">
  import { contactEmail, contactPhone, telegramUrl } from '../events';
  import { clubTechDirector, languageSwitcher, resolveLocaleFromPath, sitePages } from '../site';

  const phoneHref = `tel:${contactPhone.replace(/\s/g, '')}`;
  const mailtoHref = `mailto:${contactEmail}`;
  const HOME_BY_LOCALE = {
    ru: sitePages.home,
    en: sitePages.en,
    et: sitePages.et,
    uk: sitePages.uk,
  } as const;
</script>

<script lang="ts">
  import { page } from '$app/state';
  import { resolveSiteText, type SiteTextsMap } from '../site-texts';
  import Wordmark from './Wordmark.svelte';

  let { texts }: { texts?: SiteTextsMap } = $props();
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
          {resolveSiteText(texts, 'footer.telegramCta', activeLocale)} <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 7h10v10" /><path d="M7 17 17 7" /></svg>
        </a>
        <a href={mailtoHref}>{contactEmail}</a>
        <a href={phoneHref}>{contactPhone}</a>
      </div>
    </div>
    <div class="footer-bottom">
      <a class="brand" href={HOME_BY_LOCALE[activeLocale]} aria-label="GANT Discussion Club">
        <Wordmark />
      </a>
      <div class="footer-meta">
        {#each languageSwitcher as item (item.code)}
          <a class="footer-sitemap-link" href={item.href} hreflang={item.code} lang={item.code}>{item.label}</a>
        {/each}
        <a class="footer-sitemap-link" href={sitePages.learn}>Обучение</a>
        <a class="footer-sitemap-link" href={sitePages.sitemap}>{resolveSiteText(texts, 'footer.sitemapLink', activeLocale)}</a>
        <a class="footer-sitemap-link" href={sitePages.models}>LLM-модели</a>
        <a class="footer-sitemap-link" href="https://creatorslab.ee/ru" target="_blank" rel="noopener">
          {resolveSiteText(texts, 'footer.partnerLabel', activeLocale)}
        </a>
        <p>
          {resolveSiteText(texts, 'footer.techCredit', activeLocale)} ·
          <a
            class="footer-sitemap-link"
            href={clubTechDirector.telegramUrl}
            target="_blank"
            rel="noopener noreferrer">{clubTechDirector.telegramHandle}</a
          >
        </p>
        <p>{resolveSiteText(texts, 'footer.location', activeLocale)}</p>
      </div>
    </div>
  </div>
</footer>
