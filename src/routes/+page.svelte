<script lang="ts">
  import { ArrowDown, ArrowRight, ArrowUpRight, MapPin } from '@lucide/svelte';
  import EventCard from '../lib/components/EventCard.svelte';
  import PageMeta from '../lib/components/PageMeta.svelte';
  import UpcomingEmpty from '../lib/components/UpcomingEmpty.svelte';
  import VenuesMap from '../lib/components/VenuesMap.svelte';
  import { getClubVenues, getSchedule, telegramUrl, type ClubEvent } from '../lib/events';
  import { getSiteClock } from '../lib/site-clock';
  import { eventListSchema, homeAlternates, organizationSchema, sitePages, websiteSchema } from '../lib/site';
  import { clubPlan } from '../lib/membership';
  import './homepage.css';

  let { data }: { data: { events: ClubEvent[] } } = $props();
  const now = getSiteClock();
  let schedule = $derived(getSchedule(now(), data.events));
  let featured = $derived(schedule.upcoming[0]);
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
    href="/images/gant-cosmic-hero-660.webp"
    imagesrcset="/images/gant-cosmic-hero-480.webp 480w, /images/gant-cosmic-hero-660.webp 660w, /images/gant-cosmic-hero-800.webp 800w, /images/gant-cosmic-hero.webp 1248w"
    imagesizes="(max-width: 759px) calc(100vw - 40px), (max-width: 1330px) 52vw, 660px"
    fetchpriority="high"
  />
</svelte:head>

<div class="hero-stage">
  <section class="shell hero" aria-labelledby="hero-title">
    <div class="hero-content">
      <p class="eyebrow hero-kicker">
        <span class="hero-star" aria-hidden="true">✦</span>
        <span lang="en">GANT Discussion Club</span> · Таллинн
      </p>
      <h1 id="hero-title"><span>Дискуссионный</span> <span>клуб <em>в Таллинне</em></span></h1>
      <p class="hero-slogan">Хороший разговор меняет всё.</p>
      <p class="hero-description">
        Камерные вечерние встречи о культуре, отношениях, технологиях и личном опыте — для тех, кто ценит живой диалог, атмосферу и интересных собеседников.
      </p>
      <p class="hero-description"><strong>{clubPlan.amount / 100} € за год</strong> — все мероприятия клуба, включая вечеринки.</p>
      <div class="hero-actions">
        <a class="button button-gold" href="#events">
          Ближайшие мероприятия <ArrowDown size={18} aria-hidden="true" />
        </a>
        <a class="text-link hero-secondary-link" href="/account/">
          Вступить в клуб <ArrowRight size={16} aria-hidden="true" />
        </a>
      </div>
    </div>

    <div class="hero-visual">
      <div class="hero-frame">
        <img
          class="hero-photo"
          src="/images/gant-cosmic-hero.webp"
          srcset="/images/gant-cosmic-hero-480.webp 480w, /images/gant-cosmic-hero-660.webp 660w, /images/gant-cosmic-hero-800.webp 800w, /images/gant-cosmic-hero.webp 1248w"
          sizes="(max-width: 759px) calc(100vw - 40px), (max-width: 1330px) 52vw, 660px"
          alt="Вечерняя встреча GANT Discussion Club при свечах на фоне звёздного неба"
          width="1248"
          height="832"
          fetchpriority="high"
        />
        <div class="hero-crest" aria-hidden="true">
          <svg viewBox="0 0 64 64" width="34" height="34" focusable="false">
            <circle cx="32" cy="36" r="20" fill="#1b49c4" />
            <path d="M14.2 44.5A20 20 0 0 0 49.8 44.5A22.5 22.5 0 0 1 14.2 44.5Z" fill="#f5c644" />
            <polygon
              points="32,3 35.4,21.5 49,13.5 38.6,26.2 57,30 38.2,32.6 44,44 32,34.8 20,44 25.8,32.6 7,30 25.4,26.2 15,13.5 28.6,21.5"
              fill="#fff8dc"
            />
          </svg>
          <div class="hero-crest__text" lang="en">
            <strong>GANT</strong>
            <span>Discussion Club</span>
          </div>
        </div>
      </div>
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
