<script module lang="ts">
  const dateEn = new Intl.DateTimeFormat('en-GB', {
    timeZone: 'Europe/Tallinn',
    day: 'numeric',
    month: 'long',
  });
  const dateEt = new Intl.DateTimeFormat('et-EE', {
    timeZone: 'Europe/Tallinn',
    day: 'numeric',
    month: 'long',
  });
  const dateUk = new Intl.DateTimeFormat('uk-UA', {
    timeZone: 'Europe/Tallinn',
    day: 'numeric',
    month: 'long',
  });
</script>

<script lang="ts">
  import { ArrowDown, ArrowRight, ArrowUpRight, Calendar, MapPin } from '@lucide/svelte';
  import EventMetaLink from './EventMetaLink.svelte';
  import { getEventCalendarUrl } from '../calendar';
  import {
    buildGoogleMapsUrl,
    eventPath,
    formatTicketPrice,
    getEventDateParts,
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

  let t = $derived((key: Parameters<typeof resolveSiteText>[1]) => resolveSiteText(texts, key, locale));
  let featuredOffer = $derived(featured ? getTicketOffer(featured, now) : undefined);
  let featuredVenue = $derived(
    featured
      ? ([featured.venue?.name, featured.venue?.streetAddress].filter(Boolean).join(', ') || t('hero.cityFallback'))
      : '',
  );
  let featuredDateLabel = $derived.by(() => {
    if (!featured) return '';
    if (locale === 'en') return `${dateEn.format(Date.parse(featured.startDate))} · ${featured.startDate.slice(11, 16)}`;
    if (locale === 'et') return `${dateEt.format(Date.parse(featured.startDate))} · ${featured.startDate.slice(11, 16)}`;
    if (locale === 'uk') return `${dateUk.format(Date.parse(featured.startDate))} · ${featured.startDate.slice(11, 16)}`;
    const parts = getEventDateParts(featured);
    return `${parts.day} ${parts.month} · ${featured.startDate.slice(11, 16)}`;
  });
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
          {t('hero.choose')} <ArrowDown size={17} aria-hidden="true" />
        </a>
        <a class="text-link hero-secondary-link" href="/account/">
          {t('hero.join')} <ArrowUpRight size={16} aria-hidden="true" />
        </a>
      </div>
    </div>

    {#if featured}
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
              <Calendar size={16} aria-hidden="true" />
            </EventMetaLink>
            <EventMetaLink href={buildGoogleMapsUrl(featured.venue)} text={featuredVenue} kind="map" {locale}>
              <MapPin size={16} aria-hidden="true" />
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
              {t('hero.buyPrefix')} {formatTicketPrice(featuredOffer)} <ArrowUpRight size={17} aria-hidden="true" />
            </a>
          {:else if featuredOffer}
            <a
              class="button hero-ticket__button"
              href={buildTicketUrl(featuredOffer.url, featured.slug)}
              target="_blank"
              rel="noopener noreferrer"
            >
              {t('hero.freeReg')} <ArrowUpRight size={17} aria-hidden="true" />
            </a>
          {:else if featured.registrationUrl}
            <a
              class="button hero-ticket__button"
              href={featured.registrationUrl}
              target="_blank"
              rel="noopener noreferrer"
            >
              {t('hero.register')} <ArrowUpRight size={17} aria-hidden="true" />
            </a>
          {:else}
            <a class="button hero-ticket__button" href={eventPath(featured.slug)}>
              {t('hero.details')} <ArrowRight size={17} aria-hidden="true" />
            </a>
          {/if}
        </div>
      </article>
    {/if}

    <div class="hero-footer-link">
      <a class="text-link hero-all-link" href={sitePages.events}>
        {t('hero.allEvents')} <ArrowUpRight size={16} aria-hidden="true" />
      </a>
    </div>
  </section>
</div>
