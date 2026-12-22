<script lang="ts">
  import { ArrowDown, ArrowRight, ArrowUpRight, Calendar, MapPin } from '@lucide/svelte';
  import EventCard from '../lib/components/EventCard.svelte';
  import EventMetaLink from '../lib/components/EventMetaLink.svelte';
  import { getEventCalendarUrl } from '../lib/calendar';
  import PageMeta from '../lib/components/PageMeta.svelte';
  import UpcomingEmpty from '../lib/components/UpcomingEmpty.svelte';
  import VenuesMap from '../lib/components/VenuesMap.svelte';
  import {
    buildGoogleMapsUrl,
    eventPath,
    formatTicketPrice,
    getClubVenues,
    getEventDateParts,
    getSchedule,
    getTicketOffer,
    telegramUrl,
    type ClubEvent,
  } from '../lib/events';
  import { getSiteClock } from '../lib/site-clock';
  import {
    buildTicketUrl,
    eventListSchema,
    homeAlternates,
    organizationSchema,
    sitePages,
    websiteSchema,
  } from '../lib/site';
  import './homepage.css';

  let { data }: { data: { events: ClubEvent[] } } = $props();
  const now = getSiteClock();
  let schedule = $derived(getSchedule(now(), data.events));
  let featured = $derived(schedule.upcoming[0]);
  let featuredDate = $derived(featured ? getEventDateParts(featured) : null);
  let featuredOffer = $derived(featured ? getTicketOffer(featured, now()) : undefined);
  let featuredVenue = $derived(
    featured
      ? ([featured.venue?.name, featured.venue?.streetAddress].filter(Boolean).join(', ') || 'Таллинн')
      : '',
  );
  let venues = $derived(getClubVenues(data.events, now()));
</script>

<PageMeta
  title="GANT Club — дискуссионный клуб и лекции в Таллинне"
  description="GANT Discussion Club — дискуссионный клуб в Таллинне на русском языке. Лекции, дебаты, нетворкинг, афиша мероприятий, карта площадок и билеты."
  path={sitePages.home}
  alternates={homeAlternates}
  structuredData={[
    organizationSchema,
    websiteSchema,
    ...(schedule.upcoming.length ? [eventListSchema(schedule.upcoming)] : []),
  ]}
/>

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

<div class="hero-stage">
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
      <p class="hero-eyebrow">Дискуссионный клуб в Таллинне</p>
      <h1 id="hero-title"><span>Хороший разговор</span> <em>меняет всё.</em></h1>
      <p class="hero-subtitle">Вечерние встречи о культуре, отношениях и жизни.</p>
      <div class="hero-actions">
        <a class="button button-gold hero-cta" href="#events">
          Выбрать встречу <ArrowDown size={17} aria-hidden="true" />
        </a>
        <a class="text-link hero-secondary-link" href="/account/">
          Вступить в клуб <ArrowUpRight size={16} aria-hidden="true" />
        </a>
      </div>
    </div>

    {#if featured && featuredDate}
      <article class="hero-ticket" aria-label={`Ближайшая встреча: ${featured.title}`}>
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
          <p class="hero-ticket__kicker">Ближайшая встреча</p>
          <h2 class="hero-ticket__title"><a href={eventPath(featured.slug)}>{featured.title}</a></h2>
          <div class="hero-ticket__meta">
            <EventMetaLink href={getEventCalendarUrl(featured, now())} text={`${featuredDate.day} ${featuredDate.month} · ${featured.startDate.slice(11, 16)}`} kind="calendar">
              <Calendar size={16} aria-hidden="true" />
            </EventMetaLink>
            <EventMetaLink href={buildGoogleMapsUrl(featured.venue)} text={featuredVenue} kind="map">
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
              Купить билет за {formatTicketPrice(featuredOffer)} <ArrowUpRight size={17} aria-hidden="true" />
            </a>
          {:else if featuredOffer}
            <a
              class="button hero-ticket__button"
              href={buildTicketUrl(featuredOffer.url, featured.slug)}
              target="_blank"
              rel="noopener noreferrer"
            >
              Бесплатная регистрация <ArrowUpRight size={17} aria-hidden="true" />
            </a>
          {:else if featured.registrationUrl}
            <a
              class="button hero-ticket__button"
              href={featured.registrationUrl}
              target="_blank"
              rel="noopener noreferrer"
            >
              Записаться <ArrowUpRight size={17} aria-hidden="true" />
            </a>
          {:else}
            <a class="button hero-ticket__button" href={eventPath(featured.slug)}>
              Подробнее <ArrowRight size={17} aria-hidden="true" />
            </a>
          {/if}
        </div>
      </article>
    {/if}

    <div class="hero-footer-link">
      <a class="text-link hero-all-link" href={sitePages.events}>
        Вся афиша <ArrowUpRight size={16} aria-hidden="true" />
      </a>
    </div>
  </section>
</div>

<section class="events-section" id="events" aria-labelledby="events-title">
  <div class="shell">
    <div class="section-heading">
      <h2 id="events-title">Ближайшие встречи</h2>
      <a class="text-link" href="#venues">
        <MapPin size={16} aria-hidden="true" /> Карта площадок
      </a>
    </div>
    {#if featured}
      <EventCard event={featured} now={now()} variant="featured" />
      {#if schedule.upcoming.length > 1}
        <ul class="event-list compact-list" aria-label="Другие предстоящие встречи">
          {#each schedule.upcoming.slice(1) as event (event.slug)}
            <li><EventCard {event} now={now()} variant="compact" /></li>
          {/each}
        </ul>
      {/if}
    {:else}
      <UpcomingEmpty />
    {/if}
    <a class="text-link schedule-link" href={sitePages.events}>Вся афиша ({schedule.upcoming.length}) <ArrowRight size={17} aria-hidden="true" /></a>

    <aside class="telegram-callout" aria-label="Анонсы клуба в Telegram">
      <div>
        <p class="eyebrow">Следить за новыми датами</p>
        <p class="telegram-callout__text">Не подошла ближайшая дата? Публикуем свежие темы, открытые регистрации и напоминания о встречах в Telegram.</p>
      </div>
      <a class="button button-primary" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        Подписаться на @GantClub <ArrowUpRight size={17} aria-hidden="true" />
      </a>
    </aside>

    <section class="archive-preview" aria-labelledby="archive-title">
      <div class="section-heading">
        <h2 id="archive-title">Прошедшие встречи</h2>
        <a class="text-link" href={sitePages.archive}>Весь архив <ArrowRight size={17} aria-hidden="true" /></a>
      </div>
      <ul class="event-list compact-list">
        {#each schedule.past.slice(0, 3) as event (event.slug)}
          <li><EventCard {event} now={now()} variant="compact" /></li>
        {/each}
      </ul>
    </section>
  </div>
</section>

{#if venues.length > 0}
  <section class="venues-section" id="venues" aria-labelledby="venues-title">
    <div class="shell">
      <div class="section-heading">
        <div>
          <p class="eyebrow section-label"><span class="label-dot"></span>География клуба в Таллинне</p>
          <h2 id="venues-title">Где проходят встречи</h2>
        </div>
        <a class="text-link" href={sitePages.contacts + '#venues'}>
          Контакты и маршруты <ArrowRight size={17} aria-hidden="true" />
        </a>
      </div>
      <VenuesMap {venues} />
    </div>
  </section>
{/if}

<section class="about-band" id="about" aria-labelledby="about-title">
  <div class="shell about">
    <img class="about-photo" src="/images/club-table.webp"
      srcset="/images/club-table-480.webp 480w, /images/club-table-small.webp 680w, /images/club-table.webp 1050w"
      sizes="(max-width: 759px) calc(100vw - 40px), (max-width: 1330px) 48vw, 622px"
      alt="Иллюстрация: чашки и блокнот на столе у окна с видом на Таллинн"
      width="1050" height="788" loading="lazy" decoding="async" />
    <div class="about-content">
      <p class="eyebrow section-label"><span class="label-dot"></span>О клубе</p>
      <h2 id="about-title">Есть о чём<br />поговорить.</h2>
      <p>GANT Club собирает людей разных поколений и взглядов. На встречах мы говорим о культуре, отношениях, технологиях и личном опыте, приглашаем спикеров и пробуем новые форматы.</p>
      <p>Можно прийти одному, послушать разговор или поделиться своей историей.</p>
      <a class="text-link" href={sitePages.about}>Как устроены встречи <ArrowRight size={17} aria-hidden="true" /></a>
    </div>
  </div>
</section>
