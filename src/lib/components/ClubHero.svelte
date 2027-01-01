<script lang="ts">
  import EventMetaLink from './EventMetaLink.svelte';
  import { getEventCalendarUrl } from '../calendar';
  import {
    buildGoogleMapsUrl,
    eventPath,
    formatLocalizedDate,
    formatTicketPrice,
    getTicketOffer,
    type ClubEvent,
    type Locale,
  } from '../events';
  import { buildTicketUrl, sitePages } from '../site';
  import { resolveSiteText, type SiteTextsMap } from '../site-texts';
  import '../styles/club-hero.css';

  let {
    locale = 'ru',
    featured,
    now,
    eventsHref = '#events',
    texts,
  }: {
    locale?: Locale;
    featured?: ClubEvent;
    now: Date;
    eventsHref?: string;
    texts?: SiteTextsMap;
  } = $props();

  function t(key: Parameters<typeof resolveSiteText>[1]) {
    return resolveSiteText(texts, key, locale);
  }
  function formatFeaturedDate(event: ClubEvent, lang: Locale): string {
    return `${formatLocalizedDate(event.startDate, lang, false)} · ${event.startDate.slice(11, 16)}`;
  }
</script>

<svelte:head>
  <link
    rel="preload"
    as="image"
    href="/images/hero-tallinn-evening-1200.webp"
    imagesrcset="/images/hero-tallinn-evening-480.webp 480w, /images/hero-tallinn-evening-800.webp 800w, /images/hero-tallinn-evening-1200.webp 1200w, /images/hero-tallinn-evening.webp 1600w"
    imagesizes="100vw"
    fetchpriority="high"
  />
</svelte:head>

<div class="hero-stage" lang={locale}>
  <div class="hero-backdrop" aria-hidden="true">
    <img
      class="hero-photo"
      src="/images/hero-tallinn-evening.webp"
      srcset="/images/hero-tallinn-evening-480.webp 480w, /images/hero-tallinn-evening-800.webp 800w, /images/hero-tallinn-evening-1200.webp 1200w, /images/hero-tallinn-evening.webp 1600w"
      sizes="100vw"
      alt=""
      width="1600"
      height="900"
      fetchpriority="high"
    />
    <div class="hero-scrim"></div>
  </div>

  <section class="shell hero" aria-labelledby="hero-title">
    <div class="hero-center">
      <p class="hero-eyebrow">{t('hero.eyebrow')}</p>
      <h1 id="hero-title"><span>{t('hero.titleLine1')}</span> <em>{t('hero.titleAccent')}</em></h1>
      <p class="hero-subtitle">{t('hero.subtitle')}</p>
      <div class="hero-actions">
        <a class="button button-gold hero-cta" href={eventsHref}>
          {t('hero.choose')} <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 5v14" /><path d="m19 12-7 7-7-7" /></svg>
        </a>
        <a class="text-link hero-secondary-link" href="/account/">
          {t('hero.join')} <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 7h10v10" /><path d="M7 17 17 7" /></svg>
        </a>
      </div>
    </div>

    {#if featured}
      {@const featuredOffer = getTicketOffer(featured, now)}
      {@const featuredVenue =
        [featured.venue?.name, featured.venue?.streetAddress].filter(Boolean).join(', ') || t('hero.cityFallback')}
      {@const featuredDateLabel = formatFeaturedDate(featured, locale)}
      <article class="hero-ticket" aria-label={`${t('hero.nextLabel')}: ${featured.title}`}>
        <a class="hero-ticket__media" href={eventPath(featured.slug)} tabindex="-1" aria-hidden="true">
          <img
            src={featured.image?.url ?? '/images/club-table.webp'}
            alt=""
            width={featured.image?.width ?? 1050}
            height={featured.image?.height ?? 788}
            loading="eager"
            decoding="async"
          />
        </a>
        <div class="hero-ticket__body">
          <p class="hero-ticket__kicker">{t('hero.nextLabel')}</p>
          <h2 class="hero-ticket__title"><a href={eventPath(featured.slug)} lang={locale}>{featured.title}</a></h2>
          <div class="hero-ticket__meta">
            <EventMetaLink href={getEventCalendarUrl(featured, now, locale)} text={featuredDateLabel} kind="calendar" {locale}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 2v4" /><path d="M16 2v4" /><rect width="18" height="18" x="3" y="4" rx="2" /><path d="M3 10h18" /></svg>
            </EventMetaLink>
            <EventMetaLink href={buildGoogleMapsUrl(featured.venue)} text={featuredVenue} kind="map" {locale}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0" /><circle cx="12" cy="10" r="3" /></svg>
            </EventMetaLink>
          </div>
        </div>
        <div class="hero-ticket__cta">
          {#if featuredOffer && featuredOffer.price > 0}
            <a
              class="button hero-ticket__button"
              href={buildTicketUrl(featuredOffer.url, featured.slug)}
              target="_blank"
              rel="noopener noreferrer"
            >
              {t('hero.buyPrefix')} {formatTicketPrice(featuredOffer)} <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 7h10v10" /><path d="M7 17 17 7" /></svg>
            </a>
          {:else if featuredOffer}
            <a
              class="button hero-ticket__button"
              href={buildTicketUrl(featuredOffer.url, featured.slug)}
              target="_blank"
              rel="noopener noreferrer"
            >
              {t('hero.freeReg')} <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 7h10v10" /><path d="M7 17 17 7" /></svg>
            </a>
          {:else if featured.registrationUrl}
            <a
              class="button hero-ticket__button"
              href={featured.registrationUrl}
              target="_blank"
              rel="noopener noreferrer"
            >
              {t('hero.register')} <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 7h10v10" /><path d="M7 17 17 7" /></svg>
            </a>
          {:else}
            <a class="button hero-ticket__button" href={eventPath(featured.slug)}>
              {t('hero.details')} <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14" /><path d="m12 5 7 7-7 7" /></svg>
            </a>
          {/if}
        </div>
      </article>
    {/if}

    <div class="hero-footer-link">
      <a class="text-link hero-all-link" href={sitePages.events}>
        {t('hero.allEvents')} <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 7h10v10" /><path d="M7 17 17 7" /></svg>
      </a>
    </div>
  </section>
</div>
