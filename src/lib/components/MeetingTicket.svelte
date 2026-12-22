<script lang="ts">
  import {
    eventPath, eventTimezone, formatTicketPrice, getEventStatus, getTicketOffer,
    type ClubEvent, type Locale,
  } from '../events';
  import { buildTicketUrl } from '../site';

  let { event, now, locale }: { event: ClubEvent; now: Date; locale: Locale } = $props();

  const labels = {
    ru: {
      next: 'Ближайшая встреча', buy: 'Купить билет за', from: 'Билеты от', free: 'Бесплатный билет',
      register: 'Записаться', more: 'Подробнее', 'sold-out': 'Билетов нет', 'in-progress': 'Встреча уже идёт',
    },
    en: {
      next: 'Next event', buy: 'Buy a ticket for', from: 'Tickets from', free: 'Free ticket',
      register: 'Register', more: 'Event details', 'sold-out': 'Sold out', 'in-progress': 'In progress',
    },
    et: {
      next: 'Järgmine kohtumine', buy: 'Osta pilet', from: 'Piletid alates', free: 'Tasuta pilet',
      register: 'Registreeru', more: 'Vaata lähemalt', 'sold-out': 'Välja müüdud', 'in-progress': 'Üritus on alanud',
    },
  };
  let copy = $derived(labels[locale]);
  let status = $derived(getEventStatus(event, now));
  let offer = $derived(getTicketOffer(event, now));
  let registration = $derived(status === 'upcoming' && event.registrationUrl);
  let details = $derived(eventPath(event.slug));
  let date = $derived(new Intl.DateTimeFormat(locale === 'en' ? 'en-GB' : locale, {
    timeZone: eventTimezone, day: 'numeric', month: 'long',
  }).format(Date.parse(event.startDate)));
  let place = $derived([event.venue?.name, event.venue?.streetAddress].filter(Boolean).join(', '));
  let party = $derived(event.category === 'Вечеринка');
  let cover = $derived(party ? '/images/party.webp' : event.image?.url || '/images/club-table-small.webp');
  let title = $derived(party && /^[A-Z ]+$/.test(event.title)
    ? event.title.toLowerCase().replace(/\b[a-z]/g, letter => letter.toUpperCase())
    : event.title);
</script>

<article class="meeting-ticket">
  <img class="ticket-image" src={cover} alt="" width="900" height="506" decoding="async" />
  <div class="ticket-info">
    <p class="ticket-label">
      {status === 'sold-out' || status === 'in-progress' ? copy[status] : copy.next}
    </p>
    <h2 class={{ 'long-title': title.length > 18 }}><a href={details}>{title}</a></h2>
    <div class="ticket-meta">
      <time datetime={event.startDate}>
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <rect x="3" y="5" width="18" height="17" rx="2" /><path d="M7 2v6m10-6v6M3 11h18" />
        </svg>
        {date} · {event.startDate.slice(11, 16)}
      </time>
      {#if place}
        <span>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M20 10c0 5-8 12-8 12S4 15 4 10a8 8 0 1 1 16 0Z" /><circle cx="12" cy="10" r="2.8" />
          </svg>
          {place}
        </span>
      {/if}
    </div>
  </div>
  <div class="ticket-stub">
    <a class="button ticket-action"
      href={offer ? buildTicketUrl(offer.url, event.slug) : registration || details}
      target={offer || registration ? '_blank' : undefined}
      rel={offer || registration ? 'noopener noreferrer' : undefined}>
      {#if offer}
        {offer.price === 0 ? copy.free : (event.ticketNote ? copy.from : copy.buy) + ' ' + formatTicketPrice(offer)}
      {:else}
        {registration ? copy.register : copy.more}
      {/if}
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 19 19 5M6 5h13v13" /></svg>
    </a>
  </div>
</article>

<style>
  .meeting-ticket {
    --stub: 27.3%;
    --cut: clamp(9px, 1vw, 17px);
    display: grid;
    grid-template-columns: 27.2% minmax(0, 1fr) var(--stub);
    min-block-size: min(13.9vw, 252px);
    background: #fcf1df;
    color: #0e0e0e;
    border-radius: clamp(16px, 1.6vw, 28px);
    overflow: hidden;
    text-align: start;
    mask:
      radial-gradient(circle at calc(100% - var(--stub)) top, transparent var(--cut), black calc(var(--cut) + 1px)) top / 100% 51% no-repeat,
      radial-gradient(circle at calc(100% - var(--stub)) bottom, transparent var(--cut), black calc(var(--cut) + 1px)) bottom / 100% 51% no-repeat;
  }
  .ticket-image {
    width: 100%;
    height: 100%;
    min-height: 0;
    object-fit: cover;
    border: 2px solid #f7d787;
    border-right: 0;
    border-radius: inherit;
    border-start-end-radius: 0;
    border-end-end-radius: 0;
  }
  .ticket-info { padding: clamp(18px, 1.4vw, 27px) min(2.2vw, 42px); align-self: center; }
  .ticket-label {
    color: #874709;
    font: 600 clamp(12px, 1.28vw, 23px)/1.3 'Golos Text', sans-serif;
    text-transform: uppercase;
    letter-spacing: .16em;
  }
  h2 {
    margin: 0 0 .17em;
    font: 600 clamp(34px, 4.9vw, 88px)/1 var(--salon-serif);
    letter-spacing: -.016em;
    overflow-wrap: anywhere;
  }
  h2.long-title { font-size: clamp(29px, 3.2vw, 58px); margin-block: .17em .3em; }
  h2 a:hover { color: #874709; }
  .ticket-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px min(2.7vw, 48px);
    font-size: clamp(14px, 1.47vw, 26px);
    letter-spacing: -.01em;
  }
  .ticket-meta :is(time, span) { display: flex; gap: .52em; align-items: center; overflow-wrap: anywhere; }
  svg {
    width: 1.32em;
    height: 1.32em;
    flex-shrink: 0;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .ticket-stub {
    display: grid;
    place-items: center;
    margin-block: calc(var(--cut) + 9px);
    padding-inline: 5%;
    background: repeating-linear-gradient(to bottom, #50473c 0 10px, transparent 10px 16px) left / 1.5px 100% no-repeat;
  }
  .ticket-action {
    color: #fff7e7;
    background: #051723;
    font-size: clamp(15px, 1.48vw, 27px);
    border-radius: 80px;
    min-height: clamp(48px, 4.25vw, 76px);
    padding-inline: 1.32em;
    text-align: center;
    letter-spacing: -.025em;
    gap: .4em;
  }
  .ticket-action svg { width: 1.05em; }
  .ticket-action:hover { background: #193b55; }
  @media (max-width: 1040px) {
    .meeting-ticket { --stub: 30%; grid-template-columns: 23% minmax(0, 1fr) var(--stub); }
    .ticket-meta { gap: 5px 12px; }
    .ticket-action { padding-inline: .6em; letter-spacing: -.025em; font-size: 14px; }
  }
  @media (max-width: 759px) {
    .meeting-ticket {
      --stub: 82px;
      grid-template-columns: 32% minmax(0, 1fr);
      grid-template-rows: auto var(--stub);
      mask:
        radial-gradient(circle at left calc(100% - var(--stub)), transparent var(--cut), black calc(var(--cut) + 1px)) left / 51% 100% no-repeat,
        radial-gradient(circle at right calc(100% - var(--stub)), transparent var(--cut), black calc(var(--cut) + 1px)) right / 51% 100% no-repeat;
    }
    .ticket-image { border: 0; border-end-start-radius: 0; }
    .ticket-info { padding: 18px 14px; }
    .ticket-label { font-size: clamp(10px, 2.45vw, 12px); letter-spacing: .1em; }
    h2 { font-size: clamp(26px, 7.5vw, 40px); margin-block: 4px 10px; }
    h2.long-title { font-size: clamp(23px, 5.6vw, 30px); }
    .ticket-meta { font-size: clamp(13px, 3.25vw, 16px); }
    .ticket-stub {
      grid-column: 1 / -1;
      margin: 0 15px;
      padding: 0;
      background: repeating-linear-gradient(to right, #776a58 0 8px, transparent 8px 14px) top / 100% 1px no-repeat;
    }
    .ticket-action { inline-size: 100%; font-size: 16px; }
  }
</style>
