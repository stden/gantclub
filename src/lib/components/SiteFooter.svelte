<script lang="ts">
  import { ArrowUpRight } from '@lucide/svelte';
  import { contactEmail, contactPhone, telegramUrl } from '../events';
  import { clubTechDirector, languageSwitcher, sitePages } from '../site';
  import Wordmark from './Wordmark.svelte';

  const phoneHref = `tel:${contactPhone.replace(/\s/g, '')}`;
</script>

<footer class="site-footer" id="contacts" aria-labelledby="contact-title">
  <div class="shell">
    <div class="footer-main">
      <div>
        <p class="eyebrow footer-label">Контакты</p>
        <h2 id="contact-title">Увидимся<br />на встрече.</h2>
      </div>
      <div class="footer-actions">
        <a class="button button-ticket" href={telegramUrl}>GANT Club в Telegram <ArrowUpRight size={17} aria-hidden="true" /></a>
        <a href={`mailto:${contactEmail}`}>{contactEmail}</a>
        <a href={phoneHref}>{contactPhone}</a>
      </div>
    </div>
    <div class="footer-bottom">
      <a class="brand" href={sitePages.home} aria-label="GANT Discussion Club — главная"><Wordmark /></a>
      <div class="footer-meta">
        {#each languageSwitcher as item (item.code)}
          <a class="footer-sitemap-link" href={item.href} hreflang={item.code} lang={item.code}>{item.label}</a>
        {/each}
        <a class="footer-sitemap-link" href={sitePages.sitemap}>Карта сайта</a>
        <a class="footer-sitemap-link" href="https://tbcest.eu/ru" target="_blank" rel="noopener">Партнёр: TBC EST</a>
        <p>{clubTechDirector.responsibility} — {clubTechDirector.name}, {clubTechDirector.role}</p>
        <p>Таллинн, Эстония</p>
      </div>
    </div>
  </div>
</footer>
