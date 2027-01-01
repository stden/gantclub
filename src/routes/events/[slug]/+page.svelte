<script lang="ts">
  import { ArrowRight, ArrowUpRight, CalendarPlus, MapPin } from '@lucide/svelte';
  import Breadcrumbs from '../../../lib/components/Breadcrumbs.svelte';
  import EventCard from '../../../lib/components/EventCard.svelte';
  import EventMetaLink from '../../../lib/components/EventMetaLink.svelte';
  import ImoLoungeGuide from '../../../lib/components/ImoLoungeGuide.svelte';
  import PageMeta from '../../../lib/components/PageMeta.svelte';
  import { buildCalendarSubscriptionLinks, buildEventIcsDataUri, getEventCalendarUrl } from '../../../lib/calendar';
  const clubCalendarLinks = buildCalendarSubscriptionLinks();
  import { buildGoogleMapsUrl, eventPath, formatEventDate, formatEventTime, formatTicketPrice, getEventStatus, getSchedule, getTicketOffer, getVenueKey, getVenueLabel, telegramUrl, type ClubEvent } from '../../../lib/events';
  import { languageNames, statusLabels } from '../../../lib/event-labels';
  import { breadcrumbsSchema, buildEventPageTitle, buildMetaDescription, buildTicketUrl, eventSchema, sitePages } from '../../../lib/site';
  import { getSiteClock } from '../../../lib/site-clock';
  import { findTopicByCategory, topicPath } from '../../../lib/topics';

  let { data }: { data: { event: ClubEvent; events: ClubEvent[]; sameTopicEvents?: ClubEvent[]; titleTag?: string } } = $props();
  const now = getSiteClock();
  let currentNow = $derived(now());
  let event = $derived(data.event);
  let status = $derived(getEventStatus(event, currentNow));
  let offer = $derived(getTicketOffer(event, currentNow));
  let schedule = $derived(getSchedule(currentNow, data.events));
  let archived = $derived(schedule.past.some(({ slug }) => slug === event.slug));
  let related = $derived(schedule.upcoming.filter(({ slug }) => slug !== event.slug).slice(0, 3));
  let sameTopic = $derived(data.sameTopicEvents ?? []);
  let topicHub = $derived(findTopicByCategory(event.category));
  let venueKey = $derived(getVenueKey(event.venue));
  let hasImoGuide = $derived(venueKey === 'lootsi-8' && event.venue?.name === 'IMO Lounge');
  let hasVenueCoords = $derived(event.venue?.lat !== undefined && event.venue?.lon !== undefined);
  let clubMapHref = $derived(venueKey && hasVenueCoords ? `/#venue-${encodeURIComponent(venueKey)}` : '/#venues');
  let icsHref = $derived(buildEventIcsDataUri(event));
  let googleCalHref = $derived(getEventCalendarUrl(event, currentNow, 'ru', status));
  let mapQueryUrl = $derived(buildGoogleMapsUrl(event.venue));
  let breadcrumbs = $derived([
    { name: 'Главная', path: sitePages.home },
    { name: 'Афиша', path: sitePages.events },
    ...(archived ? [{ name: 'Архив встреч', path: sitePages.archive }] : []),
    { name: event.title, path: eventPath(event.slug) },
  ]);
</script>

<PageMeta title={buildEventPageTitle(event, data.titleTag)} description={buildMetaDescription(event.description)} path={eventPath(event.slug)}
  image={event.image} structuredData={[eventSchema(event, currentNow), breadcrumbsSchema(breadcrumbs)]} />

<article class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <p class="event-kicker">
      {#if topicHub}
        <a class="text-link" href={topicPath(topicHub.slug)}>{event.category}</a>
      {:else}
        <span>{event.category}</span>
      {/if}
      <span class="event-status" data-status={status}>{statusLabels[status]}</span>
    </p>
    <h1>{event.title}</h1>
    <p>{event.description}</p>
    {#if hasImoGuide}
      <a class="text-link" href="#venue-guide"><MapPin size={16} aria-hidden="true" /> Как добраться до IMO Lounge</a>
    {/if}
  </div>

  <div class="event-detail">
    {#if event.image}
      <img class="event-cover" src={event.image.url} alt={event.image.alt} width={event.image.width} height={event.image.height} />
    {/if}

    {#if event.gallery?.length}
      <section class="detail-block event-gallery-block" aria-labelledby="gallery-title">
        <h2 id="gallery-title">Атмосфера встречи</h2>
        <div class="event-gallery">
          {#each event.gallery as photo (photo.url)}
            <figure class="event-gallery__item">
              <img
                src={photo.url}
                alt={photo.alt}
                width={photo.width}
                height={photo.height}
                loading="lazy"
                decoding="async"
              />
              <figcaption>{photo.alt}</figcaption>
            </figure>
          {/each}
        </div>
      </section>
    {/if}

    {#if event.paragraphs?.length || event.topics?.length || event.topicSections?.length || event.audience?.length || event.keyQuestion}
      <section class="detail-block event-program" aria-labelledby="program-title">
        <h2 id="program-title">О теме вечера</h2>

        {#if event.paragraphs?.length}
          <div class="event-prose">
            {#each event.paragraphs as paragraph, idx (idx)}
              <p>{paragraph}</p>
            {/each}
          </div>
        {/if}

        {#if event.topicSections?.length}
          <div class="event-topics">
            <h3>{event.topicsTitle ?? 'О чём поговорим?'}</h3>
            <div class="event-topic-sections">
              {#each event.topicSections as block (block.title)}
                <div class="event-topic-card">
                  <h4>{block.title}</h4>
                  <ul>
                    {#each block.items as item (item)}
                      <li>{item}</li>
                    {/each}
                  </ul>
                </div>
              {/each}
            </div>
          </div>
        {/if}

        {#if event.topics?.length}
          <div class="event-topics">
            <h3>{event.topicsTitle ?? 'О чём будем говорить'}</h3>
            <ul>
              {#each event.topics as topic (topic)}
                <li>{topic}</li>
              {/each}
            </ul>
          </div>
        {/if}

        {#if event.audience?.length}
          <div class="event-audience">
            <h3>{event.audienceTitle ?? 'Для кого эта встреча?'}</h3>
            <div class="event-prose">
              {#each event.audience as line, idx (idx)}
                <p>{line}</p>
              {/each}
            </div>
          </div>
        {/if}

        {#if event.keyQuestion}
          <blockquote class="event-key-question">
            <p class="eyebrow">Главный вопрос вечера</p>
            <p class="event-key-question__text">{event.keyQuestion}</p>
            {#if event.closingNote}
              <p class="event-key-question__note">{event.closingNote}</p>
            {/if}
          </blockquote>
        {/if}
      </section>
    {/if}

    <section class="detail-block" aria-labelledby="visit-title">
      <h2 id="visit-title">О встрече</h2>
      <dl class="detail-list">
        <div>
          <dt>{status === 'postponed' ? 'Изначальная дата' : 'Дата и время'}</dt>
          <dd><time datetime={event.startDate}><EventMetaLink href={googleCalHref} text={`${formatEventDate(event, true)} · ${formatEventTime(event)}`} kind="calendar" /></time></dd>
        </div>
        <div>
          <dt>Место</dt>
          <dd>
            <EventMetaLink href={mapQueryUrl} text={getVenueLabel(event)} kind="map" />{#if !event.venue?.streetAddress && (offer || event.registrationUrl)}&#32;· адрес уточняйте у организатора{/if}
            {#if event.venue?.streetAddress}
              <div class="venue-inline-links">
                <a class="text-link" href={clubMapHref}>
                  <MapPin size={15} aria-hidden="true" /> Показать на карте клуба
                </a>
                {#if mapQueryUrl}
                  <a class="text-link" href={buildGoogleMapsUrl(event.venue, 'directions')} target="_blank" rel="noopener noreferrer">
                    Маршрут в Google Maps <ArrowUpRight size={15} aria-hidden="true" />
                  </a>
                {/if}
              </div>
            {/if}
          </dd>
        </div>
        {#if event.format}
          <div><dt>Формат</dt><dd>{event.format}</dd></div>
        {/if}
        {#if event.languages?.length}
          <div><dt>Язык</dt><dd>{event.languages.map((language) => languageNames[language]).join(', ')}</dd></div>
        {/if}
        {#if event.speakers?.length}
          <div>
            <dt>{event.speakers.length === 1 ? 'Спикер' : 'Спикеры'}</dt>
            <dd>{event.speakers.map((speaker) => speaker.role ? `${speaker.name}, ${speaker.role}` : speaker.name).join(' · ')}</dd>
          </div>
        {/if}
        {#if offer}
          <div>
            <dt>Стоимость</dt>
            <dd>{event.ticketNote ? 'от ' : ''}{formatTicketPrice(offer)}{event.ticketNote ? ` · ${event.ticketNote}` : ''}</dd>
          </div>
        {:else if event.registrationNote}
          <div>
            <dt>Регистрация</dt>
            <dd>{event.registrationNote}</dd>
          </div>
        {/if}
      </dl>
      {#if offer || (event.registrationUrl && !archived)}
        <div class="page-links">
          {#if offer}
            <a
              class="button button-primary"
              href={buildTicketUrl(offer.url, event.slug)}
              target="_blank"
              rel="noopener noreferrer"
            >
              Билеты на Fienta <ArrowUpRight size={17} aria-hidden="true" />
            </a>
          {:else if event.registrationUrl && !archived}
            <a
              class="button button-primary"
              href={event.registrationUrl}
              target="_blank"
              rel="noopener noreferrer"
            >
              Записаться в Telegram <ArrowUpRight size={17} aria-hidden="true" />
            </a>
          {/if}
        </div>
      {/if}
      {#if googleCalHref}
        <div class="event-calendar-links">
          <a class="text-link" href={icsHref} download={`${event.slug}.ics`}>
            <CalendarPlus size={16} aria-hidden="true" /> Добавить в календарь (.ics)
          </a>
          <a class="text-link" href={googleCalHref} target="_blank" rel="noopener noreferrer">
            Google Календарь <ArrowUpRight size={15} aria-hidden="true" />
          </a>
          <a class="text-link" href={clubCalendarLinks.webcalUrl}>
            Подписаться на весь календарь клуба
          </a>
        </div>
      {/if}
    </section>
    {#if hasImoGuide}
      <ImoLoungeGuide />
    {/if}
  </div>
  {#if related.length}
    <section class="related-events" aria-labelledby="related-title">
      <div class="section-heading">
        <h2 class="page-section-title" id="related-title">{archived ? 'Ближайшие встречи клуба' : 'Другие встречи'}</h2>
        <a class="text-link" href={sitePages.events}>Вся афиша <ArrowRight size={17} aria-hidden="true" /></a>
      </div>
      <ul class="event-list compact-list">
        {#each related as item (item.slug)}
          <li><EventCard event={item} now={now()} variant="compact" /></li>
        {/each}
      </ul>
    </section>
  {/if}
  {#if sameTopic.length}
    <section class="related-events" aria-labelledby="same-topic-title">
      <div class="section-heading">
        <h2 class="page-section-title" id="same-topic-title">Ещё по теме «{event.category}»</h2>
        {#if topicHub}
          <a class="text-link" href={topicPath(topicHub.slug)}>Все встречи темы <ArrowRight size={17} aria-hidden="true" /></a>
        {/if}
      </div>
      <ul class="event-list compact-list">
        {#each sameTopic as item (item.slug)}
          <li><EventCard event={item} now={now()} variant="compact" /></li>
        {/each}
      </ul>
    </section>
  {/if}
  <aside class="telegram-callout" aria-label="Анонсы клуба в Telegram">
    <div>
      <p class="eyebrow">Анонсы в Telegram</p>
      <p class="telegram-callout__text">
        {archived
          ? 'Эта встреча уже прошла. Подпишитесь на @GantClub, чтобы не пропустить новые лекции и дискуссии в Таллинне.'
          : 'Подпишитесь на @GantClub, чтобы первыми узнавать о новых встречах, спикерах и ранней записи в Таллинне.'}
      </p>
    </div>
    <a class="button button-primary" href={telegramUrl} target="_blank" rel="noopener noreferrer">
      Открыть @GantClub <ArrowUpRight size={17} aria-hidden="true" />
    </a>
  </aside>
</article>
