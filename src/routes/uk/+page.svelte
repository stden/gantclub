<script module lang="ts">
  const dateUk = new Intl.DateTimeFormat('uk-UA', {
    timeZone: 'Europe/Tallinn',
    day: 'numeric',
    month: 'long',
    year: 'numeric',
  });
  const timeUk = new Intl.DateTimeFormat('uk-UA', {
    timeZone: 'Europe/Tallinn',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
  });
</script>

<script lang="ts">
  import { ArrowRight, ArrowUpRight, MapPin } from '@lucide/svelte';
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import ClubHero from '../../lib/components/ClubHero.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import EventMetaLink from '../../lib/components/EventMetaLink.svelte';
  import ImoLoungeGuide from '../../lib/components/ImoLoungeGuide.svelte';
  import { getEventCalendarUrl } from '../../lib/calendar';
  import { clubPlan } from '../../lib/membership';
  import {
    buildGoogleMapsUrl,
    eventPath,
    formatTicketPrice,
    getClubVenues,
    getSchedule,
    getTicketOffer,
    getVenueLabel,
    normalizeEventRecords,
    telegramUrl,
    type ClubEvent,
    type EventRecord,
  } from '../../lib/events';
  import { getSiteClock } from '../../lib/site-clock';
  import { resolveSiteText, type SiteTextsMap } from '../../lib/site-texts';
  import {
    breadcrumbsSchema,
    buildTicketUrl,
    faqPageSchema,
    homeAlternates,
    organizationSchema,
    sitePages,
    ukClubFaq,
  } from '../../lib/site';

  let { data }: { data: { events: ClubEvent[]; rawEvents?: EventRecord[]; siteTexts?: SiteTextsMap } } = $props();
  const now = getSiteClock();
  let t = $derived((key: Parameters<typeof resolveSiteText>[1]) => resolveSiteText(data.siteTexts, key, 'uk'));
  let eventsUk = $derived(data.rawEvents ? normalizeEventRecords(data.rawEvents, 'uk') : data.events);
  let schedule = $derived(getSchedule(now(), eventsUk));
  let venues = $derived(getClubVenues(eventsUk, now()));

  let breadcrumbs = $derived([
    { name: t('overview.breadcrumbHome'), path: sitePages.home },
    { name: 'Українська', path: sitePages.uk },
  ]);
</script>

<PageMeta
  title="GANT Club Таллінн — дискусійний клуб та лекції"
  description="Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження."
  path={sitePages.uk}
  locale="uk_UA"
  alternates={homeAlternates}
  structuredData={[organizationSchema, breadcrumbsSchema(breadcrumbs), faqPageSchema(ukClubFaq)]}
/>

<ClubHero locale="uk" featured={schedule.upcoming[0]} now={now()} eventsHref="#uk-upcoming-title" texts={data.siteTexts} />

<div class="shell content-page" lang="uk">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h2>{t('overview.heading')}</h2>
    <p>{t('overview.lead')}</p>
    <p><a class="text-link" href="/account/">Річна клубна картка — {clubPlan.amount / 100} € на всі події клубу, включно з вечірками.</a></p>
    <div class="page-links">
      <a class="button button-primary" href={sitePages.events}>{t('overview.scheduleCta')} <ArrowRight size={17} aria-hidden="true" /></a>
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">
        Telegram @GantClub <ArrowUpRight size={16} aria-hidden="true" />
      </a>
    </div>
  </div>

  <section class="detail-block" aria-labelledby="uk-facts-title">
    <h2 id="uk-facts-title">{t('overview.factsHeading')}</h2>
    <dl class="detail-list">
      <div><dt>Клуб</dt><dd>GANT Discussion Club (GANT Club)</dd></div>
      <div><dt>Місто</dt><dd>Таллінн, Естонія (Kristiine, Kitseküla, Kalamaja, Rotermanni, Vanalinn)</dd></div>
      <div><dt>Засновник</dt><dd>Станіслав Круз — CEO та головний організатор</dd></div>
      <div><dt>Розробка та технічна підтримка</dt><dd>Денис Степульонок — Технічний директор</dd></div>
      <div><dt>Мова зустрічей</dt><dd>Російська (огляди: <a class="text-link" href={sitePages.home} lang="ru">Русский</a>, <a class="text-link" href={sitePages.en} lang="en">English</a> та <a class="text-link" href={sitePages.et} lang="et">Eesti</a>)</dd></div>
      <div><dt>Квитки</dt><dd>Зазвичай 10–25 € через Fienta або реєстрація в Telegram @GantClub</dd></div>
    </dl>
  </section>

  <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="uk-philosophy-title">
    <h2 id="uk-philosophy-title">{t('overview.philosophyHeading')}</h2>
    <dl class="detail-list">
      <div><dt>Навіщо клуб</dt><dd>Спокійна камерна альтернатива стрічці соцмереж та формальному нетворкінгу — спільний стіл для змістовної розмови між різними поколіннями та професіями.</dd></div>
      <div><dt>Без тиску</dt><dd>Можна активно говорити, ставити питання або просто слухати. Приходити самому цілком природно — більшість гостей робить саме так.</dd></div>
      <div><dt>Ідеї, а не люди</dt><dd>Ми сперечаємося з ідеями, а не з людьми. Особисті історії, якими діляться за столом, залишаються у довірливому просторі вечора.</dd></div>
    </dl>
  </section>

  {#if schedule.upcoming.length > 0}
    <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="uk-upcoming-title">
      <h2 id="uk-upcoming-title">{t('overview.upcomingHeading')} ({schedule.upcoming.length})</h2>
      <dl class="detail-list">
        {#each schedule.upcoming as event (event.slug)}
          {@const offer = getTicketOffer(event, now())}
          <div>
            <dt>
              <EventMetaLink href={getEventCalendarUrl(event, now(), 'uk')} text={`${dateUk.format(Date.parse(event.startDate))} · ${timeUk.format(Date.parse(event.startDate))}`} kind="calendar" locale="uk" />
            </dt>
            <dd>
              <strong><a class="text-link" href={eventPath(event.slug)}>{event.title}</a></strong>
              <div><EventMetaLink href={buildGoogleMapsUrl(event.venue)} text={getVenueLabel(event, 'uk')} kind="map" locale="uk" /></div>
              <div class="page-links">
                {#if offer}
                  <a
                    class="button button-ticket"
                    href={buildTicketUrl(offer.url, event.slug)}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {offer.price > 0 ? `Квитки (${formatTicketPrice(offer)})` : t('hero.freeReg')} <ArrowUpRight size={16} aria-hidden="true" />
                  </a>
                {:else if event.registrationUrl}
                  <a class="button button-ticket" href={event.registrationUrl} target="_blank" rel="noopener noreferrer">
                    Реєстрація в Telegram <ArrowUpRight size={16} aria-hidden="true" />
                  </a>
                {/if}
              </div>
            </dd>
          </div>
        {/each}
      </dl>
    </section>
  {/if}

  {#if venues.length > 0}
    <section class="detail-block" style="margin-block-start: 22px;" aria-labelledby="uk-venues-title">
      <h2 id="uk-venues-title">{t('overview.venuesHeading')}</h2>
      <dl class="detail-list">
        {#each venues as venue (venue.key)}
          <div>
            <dt>{venue.title}</dt>
            <dd>
              {venue.streetAddress}, Таллінн{venue.district ? ` · ${venue.district}` : ''}
              <div class="venue-inline-links">
                <a class="text-link" href={`/#venue-${encodeURIComponent(venue.key)}`}>
                  <MapPin size={15} aria-hidden="true" /> Показати на карті клубу
                </a>
                <a class="text-link" href={venue.googleMapsUrl} target="_blank" rel="noopener noreferrer">
                  Google Maps <ArrowUpRight size={15} aria-hidden="true" />
                </a>
              </div>
              {#if venue.key === 'lootsi-8' && venue.title === 'IMO Lounge'}
                <ImoLoungeGuide compact locale="uk" />
              {/if}
            </dd>
          </div>
        {/each}
      </dl>
    </section>
  {/if}

  <section class="detail-block faq-section" id="faq" aria-labelledby="uk-faq-title">
    <h2 id="uk-faq-title">{t('overview.faqHeading')}</h2>
    <div class="faq-list">
      {#each ukClubFaq as item (item.question)}
        <details class="faq-item">
          <summary>{item.question}</summary>
          <p>{item.answer}</p>
        </details>
      {/each}
    </div>
  </section>
</div>
