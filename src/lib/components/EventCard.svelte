<script lang="ts">
  import { ArrowUpRight, Clock3, MapPin } from '@lucide/svelte';
  import { eventPath, formatEventTime, formatTicketPrice, getEventDateParts, getTicketOffer, getVenueLabel, getEventStatus, type ClubEvent } from '../events';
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
</script>

<article class="event-card" class:featured={variant === 'featured'} class:compact={variant === 'compact'}>
  {#if event.image && variant !== 'compact'}
    <img class="event-cover" src={event.image.url} alt={event.image.alt} width={event.image.width}
      height={event.image.height} loading="lazy" decoding="async" />
  {/if}
  <time class="event-card-date" datetime={event.startDate}>
    <span class="event-card-day">{date.day}</span> <span>{date.month}</span>
    <span class="sr-only"> {date.year} года</span>
    {#if variant === 'compact' && status !== 'completed'}
      <span class="event-card-time">{formatEventTime(event)}</span>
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
        <span><Clock3 size={16} aria-hidden="true" /> {formatEventTime(event)}</span>
        <span><MapPin size={16} aria-hidden="true" /> {getVenueLabel(event)}</span>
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
        {[
          event.venue?.streetAddress ? getVenueLabel(event) : undefined,
          event.speakers?.length ? event.speakers.map((speaker) => speaker.name).join(', ') : undefined,
        ]
          .filter(Boolean)
          .join(' · ')}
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
        Билеты{variant !== 'compact' ? ' на Fienta' : ''} <ArrowUpRight size={17} aria-hidden="true" />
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
        Запись{variant !== 'compact' ? ' в Telegram' : ''} <ArrowUpRight size={17} aria-hidden="true" />
      </a>
    </div>
  {/if}
</article>
