<script lang="ts">
  import { ArrowRight, ArrowUpRight, MapPin } from '@lucide/svelte';
  import ClubHero from '../lib/components/ClubHero.svelte';
  import EventCard from '../lib/components/EventCard.svelte';
  import PageMeta from '../lib/components/PageMeta.svelte';
  import UpcomingEmpty from '../lib/components/UpcomingEmpty.svelte';
  import VenuesMap from '../lib/components/VenuesMap.svelte';
  import { getClubVenues, getSchedule, telegramUrl, type ClubEvent } from '../lib/events';
  import { getSiteClock } from '../lib/site-clock';
  import { eventListSchema, homeAlternates, organizationSchema, sitePages, websiteSchema } from '../lib/site';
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

<ClubHero locale="ru" {featured} now={now()} eventsHref="#events" />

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
