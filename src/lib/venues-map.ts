import type { ClubVenueSummary } from './events.ts';

export interface LeafletTileLayerLike {
  addTo(map: LeafletMapLike): LeafletTileLayerLike;
  on(event: 'tileerror' | 'tileload', handler: () => void): void;
}

export interface LeafletMarkerLike {
  addTo(map: LeafletMapLike): LeafletMarkerLike;
  bindTooltip(content: unknown, options: { direction: string; offset: [number, number] }): void;
  on(event: 'click', handler: () => void): void;
  setIcon(icon: unknown): void;
  setZIndexOffset(offset: number): void;
}

export interface LeafletMapLike {
  setView(center: [number, number], zoom: number): void;
  flyTo(latlng: [number, number], zoom: number, options: { duration: number }): void;
  fitBounds(bounds: unknown, options: { padding: [number, number]; maxZoom: number }): void;
  remove(): void;
}

export interface LeafletLike {
  map(
    el: unknown,
    options: { scrollWheelZoom: boolean; zoomControl: boolean; attributionControl: boolean },
  ): LeafletMapLike;
  tileLayer(url: string, options: { maxZoom: number; attribution: string }): LeafletTileLayerLike;
  marker(latlng: [number, number], options: { title: string; alt: string }): LeafletMarkerLike;
  divIcon(options: {
    className: string;
    html: string;
    iconSize: [number, number];
    iconAnchor: [number, number];
  }): unknown;
  latLngBounds(latlngs: [number, number][]): unknown;
}

export type LeafletModuleInput = LeafletLike | { default: LeafletLike };

export interface DomElementLike {
  textContent: string | null;
  append(...nodes: unknown[]): void;
}

export interface DomDocumentLike {
  createElement(tag: string): DomElementLike;
}

export interface IntersectionObserverInstanceLike {
  observe(target: unknown): void;
  disconnect(): void;
}

export interface IntersectionObserverWindowLike {
  IntersectionObserver?: new (
    callback: (entries: Array<{ isIntersecting: boolean }>) => void,
    options: { rootMargin: string },
  ) => IntersectionObserverInstanceLike;
}

export interface VenuesMapController {
  selectVenue(venue: ClubVenueSummary, fly: boolean): void;
  showAllVenues(): void;
  destroy(): void;
}

export function resolveActiveVenueKey(
  venues: readonly ClubVenueSummary[],
  selectedKey: string,
  initialVenueKey: string | undefined,
): string {
  if (selectedKey && venues.some((v) => v.key === selectedKey)) return selectedKey;
  if (initialVenueKey && venues.some((v) => v.key === initialVenueKey)) return initialVenueKey;
  return venues[0]?.key ?? '';
}

export function parseRequestedVenueKey(
  search: string,
  hash: string,
  venues: readonly ClubVenueSummary[],
): string | undefined {
  const fromQuery = new URLSearchParams(search).get('venue');
  const hashMatch = hash.match(/^#venue-(.+)$/);
  let fromHash: string | null = null;
  if (hashMatch) {
    try {
      fromHash = decodeURIComponent(hashMatch[1]);
    } catch {
      fromHash = null;
    }
  }
  const requested = fromQuery || fromHash;
  if (requested && venues.some((v) => v.key === requested)) return requested;
  // Keep previously shared links to IMO Lounge working after the address correction.
  if (requested === 'lootsi-6') return venues.find((v) => v.key === 'lootsi-8' && v.title === 'IMO Lounge')?.key;
  return undefined;
}

export function buildVenuePinHtml(isSelected: boolean, hasUpcoming: boolean): string {
  const cls = [
    'gant-map-pin',
    isSelected ? 'is-selected' : '',
    hasUpcoming ? 'has-upcoming' : '',
  ]
    .filter(Boolean)
    .join(' ');
  return `<span class="${cls}" aria-hidden="true"><svg viewBox="0 0 32 32" width="20" height="20"><circle cx="16" cy="18" r="10" fill="#183ea8"/><path d="M7.2 21.5A10 10 0 0 0 24.8 21.5A11.5 11.5 0 0 1 7.2 21.5Z" fill="#f5c84c"/><polygon points="16,2 17.9,11.2 25,7.2 19.6,13.6 28,15.5 19.3,16.9 22.2,23 16,18.2 9.8,23 12.7,16.9 4,15.5 12.4,13.6 7,7.2 14.1,11.2" fill="#fff7d6"/></svg></span>`;
}

export function venueMarkerZIndex(isSelected: boolean, hasUpcoming: boolean): number {
  if (isSelected) return 1000;
  return hasUpcoming ? 300 : 0;
}

export function formatVenueTooltipAddress(
  venue: Pick<ClubVenueSummary, 'streetAddress' | 'district'>,
): string {
  return `${venue.streetAddress}${venue.district ? ` · ${venue.district}` : ''}`;
}

export function createVenueTooltipElement(
  doc: DomDocumentLike,
  venue: Pick<ClubVenueSummary, 'title' | 'streetAddress' | 'district'>,
): DomElementLike {
  const tooltipEl = doc.createElement('div');
  const titleEl = doc.createElement('strong');
  titleEl.textContent = venue.title;
  const addrEl = doc.createElement('span');
  addrEl.textContent = formatVenueTooltipAddress(venue);
  tooltipEl.append(titleEl, doc.createElement('br'), addrEl);
  return tooltipEl;
}

export function syncVenueMarkerIcons(
  L: LeafletLike,
  venues: readonly ClubVenueSummary[],
  markersByKey: ReadonlyMap<string, LeafletMarkerLike>,
  activeKey: string,
): void {
  for (const venue of venues) {
    const marker = markersByKey.get(venue.key);
    if (!marker) continue;
    const isSelected = venue.key === activeKey;
    const hasUpcoming = venue.upcomingEvents.length > 0;
    marker.setIcon(
      L.divIcon({
        className: 'gant-map-div-icon',
        html: buildVenuePinHtml(isSelected, hasUpcoming),
        iconSize: [38, 38],
        iconAnchor: [19, 19],
      }),
    );
    marker.setZIndexOffset(venueMarkerZIndex(isSelected, hasUpcoming));
  }
}

export function fitAllVenuesBounds(
  map: LeafletMapLike,
  L: LeafletLike,
  venues: readonly ClubVenueSummary[],
): void {
  if (venues.length === 0) return;
  const bounds = L.latLngBounds(venues.map((v) => [v.lat, v.lon] as [number, number]));
  map.fitBounds(bounds, { padding: [44, 44], maxZoom: 14 });
}

export async function initVenuesMap(options: {
  canvas: unknown;
  venues: readonly ClubVenueSummary[];
  initialVenueKey: string | undefined;
  urlVenueKey: string | undefined;
  loadLeaflet: () => Promise<LeafletModuleInput>;
  doc: DomDocumentLike;
  getActiveKey: () => string;
  onSelectVenue: (venue: ClubVenueSummary, fly: boolean) => void;
  onTileErrorChange: (hasError: boolean) => void;
}): Promise<VenuesMapController> {
  const mod = await options.loadLeaflet();
  const L = 'default' in mod ? mod.default : mod;
  const markersByKey = new Map<string, LeafletMarkerLike>();

  const map = L.map(options.canvas, {
    scrollWheelZoom: false,
    zoomControl: true,
    attributionControl: true,
  });

  const tiles = L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
    maxZoom: 19,
    attribution: '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>',
  }).addTo(map);
  tiles.on('tileerror', () => {
    options.onTileErrorChange(true);
  });
  tiles.on('tileload', () => {
    options.onTileErrorChange(false);
  });

  for (const venue of options.venues) {
    const marker = L.marker([venue.lat, venue.lon], {
      title: `${venue.title} — ${venue.streetAddress}`,
      alt: `${venue.title}, ${venue.streetAddress}`,
    }).addTo(map);

    const tooltipEl = createVenueTooltipElement(options.doc, venue);
    marker.bindTooltip(tooltipEl, { direction: 'top', offset: [0, -14] });
    marker.on('click', () => {
      options.onSelectVenue(venue, true);
    });
    markersByKey.set(venue.key, marker);
  }

  const syncIcons = () => {
    syncVenueMarkerIcons(L, options.venues, markersByKey, options.getActiveKey());
  };
  syncIcons();

  const startVenueKey = options.initialVenueKey || options.urlVenueKey;
  const target = startVenueKey ? options.venues.find((v) => v.key === startVenueKey) : undefined;
  if (target) {
    map.setView([target.lat, target.lon], 15);
  } else {
    fitAllVenuesBounds(map, L, options.venues);
  }

  return {
    selectVenue(venue: ClubVenueSummary, fly: boolean) {
      syncIcons();
      if (fly) {
        map.flyTo([venue.lat, venue.lon], 15, { duration: 0.55 });
      }
    },
    showAllVenues() {
      fitAllVenuesBounds(map, L, options.venues);
    },
    destroy() {
      map.remove();
      markersByKey.clear();
    },
  };
}

export function observeMapMount(
  wrapper: unknown,
  win: IntersectionObserverWindowLike,
  onVisible: () => void,
): () => void {
  if (win.IntersectionObserver) {
    const observer = new win.IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          observer.disconnect();
          onVisible();
        }
      },
      { rootMargin: '320px' },
    );
    observer.observe(wrapper);
    return () => {
      observer.disconnect();
    };
  }
  onVisible();
  return () => {};
}
