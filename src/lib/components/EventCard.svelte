<script lang="ts">
  import EventMetaLink from './EventMetaLink.svelte';
  import { getEventCalendarUrl } from '../calendar';
  import { buildGoogleMapsUrl, eventPath, formatEventTime, formatTicketPrice, getEventDateParts, getTicketOffer, getVenueLabel, getEventStatus, type ClubEvent } from '../events';
  import { languageNames, statusLabels } from '../event-labels';
  import { buildTicketUrl } from '../site';

  let { event, now, variant = 'standard' }: {
    event: ClubEvent;
    now: Date;
    variant?: 'featured' | 'standard' | 'compact';
  } = $props();

  let date = $derived(getEventDateParts(event));
  let offer = $derived(getTicketOffer(event, now));
  let status = $derived(getEventStatus(event, now));
  let calendarHref = $derived(getEventCalendarUrl(event, now, 'ru', status));
  let timeLabel = $derived(formatEventTime(event));
  let venueLabel = $derived(getVenueLabel(event));
  let mapsHref = $derived(buildGoogleMapsUrl(event.venue));
</script>

{#snippet arrowUpRight()}
  <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M7 7h10v10" /><path d="M7 17 17 7" />
  </svg>
{/snippet}

<article class="event-card" class:featured={variant === 'featured'} class:compact={variant === 'compact'}>
  {#if event.image && variant !== 'compact'}
    <img class="event-cover" src={event.image.url} alt={event.image.alt} width={event.image.width}
      height={event.image.height} loading="lazy" decoding="async" />
  {/if}
  <time class="event-card-date" datetime={event.startDate}>
    <span class="event-card-day">{date.day}</span> <span>{date.month}</span>
    <span class="sr-only"> {date.year} года</span>
    {#if variant === 'compact' && status !== 'completed'}
      <span class="event-card-time"><EventMetaLink href={calendarHref} text={timeLabel} kind="calendar" /></span>
    {/if}
  </time>
  <div class="event-card-content">
    <p class="event-kicker">
      <span>{event.category}</span>
      <span class="event-status" data-status={status}>{statusLabels[status]}</span>
    </p>
    <h3><a href={eventPath(event.slug)}>{event.title}</a></h3>
    {#if variant !== 'compact'}
      <p class="event-card-description">{event.description}</p>
      <div class="event-card-meta">
        <EventMetaLink href={calendarHref} text={timeLabel} kind="calendar">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="10" /><path d="M12 6v6h4" /></svg>
        </EventMetaLink>
        <EventMetaLink href={mapsHref} text={venueLabel} kind="map">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0" /><circle cx="12" cy="10" r="3" /></svg>
        </EventMetaLink>
      </div>
      {#if event.speakers?.length || event.languages?.length}
        <p class="event-card-context">
          {event.speakers?.map((speaker) => speaker.name).join(', ')}
          {event.speakers?.length && event.languages?.length ? ' · ' : ''}
          {event.languages?.map((language) => languageNames[language]).join(', ')}
        </p>
      {/if}
    {:else if event.venue?.streetAddress || event.speakers?.length}
      <p class="event-card-compact-meta">
        {#if event.venue?.streetAddress}
          <EventMetaLink href={mapsHref} text={venueLabel} kind="map" />{event.speakers?.length ? ' · ' : ''}
        {/if}
        {event.speakers?.map((speaker) => speaker.name).join(', ')}
      </p>
    {/if}
  </div>
  {#if offer}
    <div class="event-card-action">
      <a
        class="button button-ticket"
        href={buildTicketUrl(offer.url, event.slug)}
        target="_blank"
        rel="noopener noreferrer"
        aria-label={`Билеты на Fienta — ${event.title}`}
      >
        Билеты{variant !== 'compact' ? ' на Fienta' : ''} {@render arrowUpRight()}
      </a>
      <span class="event-card-price">{event.ticketNote ? 'от ' : ''}{formatTicketPrice(offer)}</span>
    </div>
  {:else if event.registrationUrl && status === 'upcoming'}
    <div class="event-card-action">
      <a
        class="button button-ticket"
        href={event.registrationUrl}
        target="_blank"
        rel="noopener noreferrer"
        aria-label={`Запись в Telegram — ${event.title}`}
      >
        Запись{variant !== 'compact' ? ' в Telegram' : ''} {@render arrowUpRight()}
      </a>
    </div>
  {/if}
</article>
