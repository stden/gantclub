<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowUpRight, MapPin } from '@lucide/svelte';
  import { eventPath, formatEventDate, type ClubVenueSummary } from '../events';
  import ImoLoungeGuide from './ImoLoungeGuide.svelte';
  import {
    initVenuesMap,
    observeMapMount,
    parseRequestedVenueKey,
    resolveActiveVenueKey,
    type LeafletModuleInput,
    type VenuesMapController,
  } from '../venues-map';
  import 'leaflet/dist/leaflet.css';

  interface Props {
    venues: readonly ClubVenueSummary[];
    initialVenueKey?: string;
  }

  let { venues, initialVenueKey }: Props = $props();

  let selectedKey = $state<string>('');
  let activeKey = $derived(resolveActiveVenueKey(venues, selectedKey, initialVenueKey));
  let activeVenue = $derived(venues.find((v) => v.key === activeKey) ?? venues[0]);

  let mapWrapper: HTMLDivElement | undefined = $state();
  let mapCanvas: HTMLDivElement | undefined = $state();
  let mapReady = $state(false);
  let tileError = $state(false);
  let urlVenueKey: string | undefined;
  let controller: VenuesMapController | undefined;

  function selectVenue(venue: ClubVenueSummary, fly = true) {
    selectedKey = venue.key;
    controller?.selectVenue(venue, fly);
  }

  function showAllVenues() {
    if (venues.length === 0) return;
    controller?.showAllVenues();
  }

  async function initMap() {
    if (controller || !mapCanvas || venues.length === 0) return;
    controller = await initVenuesMap({
      canvas: mapCanvas,
      venues,
      initialVenueKey,
      urlVenueKey,
      loadLeaflet: () => import('leaflet') as unknown as Promise<LeafletModuleInput>,
      doc: document,
      getActiveKey: () => activeKey,
      onSelectVenue: selectVenue,
      onTileErrorChange: (hasError) => {
        tileError = hasError;
      },
    });
    mapReady = true;
  }

  onMount(() => {
    const requestedVenue = parseRequestedVenueKey(
      window.location.search,
      window.location.hash,
      venues,
    );
    if (requestedVenue) {
      urlVenueKey = requestedVenue;
      selectedKey = requestedVenue;
    }

    if (!mapWrapper) return;
    const stopObserving = observeMapMount(mapWrapper, window, () => {
      void initMap();
    });

    return () => {
      stopObserving();
      controller?.destroy();
      controller = undefined;
    };
  });
</script>

<div class="venues-explorer" bind:this={mapWrapper}>
  <div class="venues-sidebar">
    <div class="venues-list" role="group" aria-label="Площадки встреч GANT Club в Таллинне">
      {#each venues as venue (venue.key)}
        {@const isSelected = venue.key === activeKey}
        <button
          type="button"
          id={`venue-${venue.key}`}
          aria-pressed={isSelected}
          class="venue-item"
          class:is-selected={isSelected}
          onclick={() => selectVenue(venue, true)}
        >
          <span class="venue-item__top">
            <span class="venue-item__title">
              <MapPin size={16} aria-hidden="true" />
              {venue.title}
            </span>
            {#if venue.upcomingEvents.length > 0}
              <span class="venue-badge venue-badge--upcoming">
                {venue.upcomingEvents.length === 1
                  ? '1 встреча впереди'
                  : `${venue.upcomingEvents.length} встречи впереди`}
              </span>
            {:else}
              <span class="venue-badge">Архив ({venue.pastEvents.length})</span>
            {/if}
          </span>
          <span class="venue-item__address">
            {venue.streetAddress !== venue.title ? `${venue.streetAddress}, ` : ''}Таллинн{venue.district ? ` · ${venue.district}` : ''}
          </span>
        </button>
      {/each}
    </div>
  </div>

  <div class="venues-stage">
    <div class="venues-map-frame">
      <div
        class="venues-map-canvas"
        role="region"
        bind:this={mapCanvas}
        aria-label="Интерактивная карта площадок GANT Club в Таллинне"
      >
        {#if !mapReady}
          <div class="venues-map-placeholder">
            <MapPin size={22} aria-hidden="true" />
            <span>Карта площадок в Таллинне ({venues.length} адресов)</span>
          </div>
        {/if}
      </div>

      {#if mapReady && venues.length > 1}
        <button type="button" class="venues-reset-btn" onclick={showAllVenues}>
          Показать весь Таллинн
        </button>
      {/if}

      {#if tileError}
        <div class="venues-tile-warning" role="status">
          Слой OpenStreetMap временно недоступен — выберите площадку из списка ниже и откройте маршрут в Google Maps.
        </div>
      {/if}
    </div>

    {#if activeVenue}
      <div class="venue-detail-card" aria-live="polite">
        <div class="venue-detail-card__head">
          <div>
            <p class="eyebrow venue-detail-card__district">
              {activeVenue.district ?? 'Таллинн'}{activeVenue.postalCode ? ` · ${activeVenue.postalCode}` : ''}
            </p>
            <h3>{activeVenue.title}</h3>
            <p class="venue-detail-card__addr">{activeVenue.streetAddress}, Таллинн</p>
          </div>
          <div class="venue-detail-card__links">
            <a class="button button-outline" href={activeVenue.googleMapsUrl} target="_blank" rel="noopener noreferrer">
              Google Maps <ArrowUpRight size={16} aria-hidden="true" />
            </a>
            <a class="text-link" href={activeVenue.osmUrl} target="_blank" rel="noopener noreferrer">
              OpenStreetMap <ArrowUpRight size={15} aria-hidden="true" />
            </a>
          </div>
        </div>

        {#if activeVenue.key === 'lootsi-8' && activeVenue.title === 'IMO Lounge'}
          <ImoLoungeGuide compact />
        {/if}

        {#if activeVenue.upcomingEvents.length > 0}
          <div class="venue-events-group">
            <p class="eyebrow">Предстоящие встречи здесь</p>
            <ul>
              {#each activeVenue.upcomingEvents as ev (ev.slug)}
                <li>
                  <a href={eventPath(ev.slug)}>{ev.title}</a>
                  <span>{formatEventDate(ev)}</span>
                </li>
              {/each}
            </ul>
          </div>
        {/if}

        {#if activeVenue.pastEvents.length > 0}
          <div class="venue-events-group">
            <p class="eyebrow">Состоявшиеся встречи</p>
            <ul>
              {#each activeVenue.pastEvents as ev (ev.slug)}
                <li>
                  <a href={eventPath(ev.slug)}>{ev.title}</a>
                  <span>{formatEventDate(ev)}</span>
                </li>
              {/each}
            </ul>
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>
