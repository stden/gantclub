import assert from 'node:assert/strict';
import test from 'node:test';
import {
  buildVenuePinHtml,
  createVenueTooltipElement,
  fitAllVenuesBounds,
  formatVenueTooltipAddress,
  initVenuesMap,
  observeMapMount,
  parseRequestedVenueKey,
  resolveActiveVenueKey,
  syncVenueMarkerIcons,
  venueMarkerZIndex,
  type DomDocumentLike,
  type DomElementLike,
  type LeafletLike,
  type LeafletMarkerLike,
} from '../src/lib/venues-map.ts';
import type { ClubEvent, ClubVenueSummary } from '../src/lib/events.ts';

function sampleEvent(slug: string): ClubEvent {
  return {
    slug,
    title: slug,
    description: slug,
    category: 'Дискуссия',
    startDate: '2027-01-17T16:00:00+02:00',
    status: 'scheduled',
  };
}

function makeVenues(): ClubVenueSummary[] {
  return [
    {
      key: 'roseni-10',
      title: 'Art Gallery',
      streetAddress: 'Roseni 10',
      district: 'Kesklinn',
      lat: 59.44,
      lon: 24.75,
      googleMapsUrl: 'https://maps.example/1',
      osmUrl: 'https://osm.example/1',
      upcomingEvents: [sampleEvent('love-market')],
      pastEvents: [],
    },
    {
      key: 'tondi-27',
      title: 'Tondi Club',
      streetAddress: 'Tondi 27',
      lat: 59.41,
      lon: 24.73,
      googleMapsUrl: 'https://maps.example/2',
      osmUrl: 'https://osm.example/2',
      upcomingEvents: [],
      pastEvents: [sampleEvent('travel-stories')],
    },
  ];
}

function createFakeDom() {
  const doc: DomDocumentLike = {
    createElement(tag: string) {
      const node: DomElementLike & { tag: string; children: unknown[] } = {
        tag,
        textContent: null,
        children: [],
        append(...nodes: unknown[]) {
          this.children.push(...nodes);
        },
      };
      return node;
    },
  };
  return doc;
}

function createMockLeaflet() {
  const calls = {
    setView: [] as Array<[number, number, number]>,
    flyTo: [] as Array<[number, number, number]>,
    fitBounds: [] as unknown[],
    removed: 0,
    tileHandlers: new Map<string, () => void>(),
    markerHandlers: new Map<string, () => void>(),
    icons: [] as Array<{ className: string; html: string }>,
    zIndices: [] as number[],
  };

  const L: LeafletLike = {
    map() {
      return {
        setView(center, zoom) {
          calls.setView.push([center[0], center[1], zoom]);
        },
        flyTo(latlng, zoom) {
          calls.flyTo.push([latlng[0], latlng[1], zoom]);
        },
        fitBounds(bounds, options) {
          calls.fitBounds.push({ bounds, options });
        },
        remove() {
          calls.removed += 1;
        },
      };
    },
    tileLayer() {
      return {
        addTo() {
          return this;
        },
        on(event, handler) {
          calls.tileHandlers.set(event, handler);
        },
      };
    },
    marker(_latlng, options) {
      const m: LeafletMarkerLike = {
        addTo() {
          return m;
        },
        bindTooltip() {},
        on(event, handler) {
          calls.markerHandlers.set(`${options.title}:${event}`, handler);
        },
        setIcon(icon) {
          calls.icons.push(icon as { className: string; html: string });
        },
        setZIndexOffset(offset) {
          calls.zIndices.push(offset);
        },
      };
      return m;
    },
    divIcon(opts) {
      return opts;
    },
    latLngBounds(latlngs) {
      return latlngs;
    },
  };

  return { L, calls };
}

test('venues-map pure selection, query parsing, pin HTML, tooltip, and icon helpers cover all branches', () => {
  const venues = makeVenues();

  assert.equal(resolveActiveVenueKey([], '', undefined), '');
  assert.equal(resolveActiveVenueKey(venues, 'tondi-27', 'roseni-10'), 'tondi-27');
  assert.equal(resolveActiveVenueKey(venues, 'missing', 'tondi-27'), 'tondi-27');
  assert.equal(resolveActiveVenueKey(venues, 'missing', 'also-missing'), 'roseni-10');

  assert.equal(parseRequestedVenueKey('?venue=tondi-27', '#venue-roseni-10', venues), 'tondi-27');
  assert.equal(parseRequestedVenueKey('', '#venue-roseni-10', venues), 'roseni-10');
  assert.equal(parseRequestedVenueKey('', '#venue-%E0%A4%A', venues), undefined);
  assert.equal(parseRequestedVenueKey('', '#venue-unknown', venues), undefined);
  const imo = { ...venues[0], key: 'lootsi-8', title: 'IMO Lounge', streetAddress: 'Lootsi 8' };
  assert.equal(parseRequestedVenueKey('', '#venue-lootsi-6', [imo]), 'lootsi-8');
  assert.equal(parseRequestedVenueKey('?venue=lootsi-6', '', venues), undefined);
  assert.equal(parseRequestedVenueKey('', '', venues), undefined);

  assert.match(buildVenuePinHtml(true, true), /gant-map-pin is-selected has-upcoming/);
  assert.match(buildVenuePinHtml(false, false), /class="gant-map-pin"/);

  assert.equal(venueMarkerZIndex(true, false), 1000);
  assert.equal(venueMarkerZIndex(false, true), 300);
  assert.equal(venueMarkerZIndex(false, false), 0);

  assert.equal(formatVenueTooltipAddress(venues[0]), 'Roseni 10 · Kesklinn');
  assert.equal(formatVenueTooltipAddress(venues[1]), 'Tondi 27');

  const tooltip = createVenueTooltipElement(createFakeDom(), venues[0]) as DomElementLike & {
    children: Array<{ textContent: string | null }>;
  };
  assert.equal(tooltip.children[0].textContent, 'Art Gallery');
  assert.equal(tooltip.children[2].textContent, 'Roseni 10 · Kesklinn');

  const { L, calls } = createMockLeaflet();
  const partialMarkers = new Map<string, LeafletMarkerLike>();
  partialMarkers.set('roseni-10', L.marker([59.44, 24.75], { title: 'A', alt: 'A' }));
  syncVenueMarkerIcons(L, venues, partialMarkers, 'roseni-10');
  assert.equal(calls.icons.length, 1);
  assert.deepEqual(calls.zIndices, [1000]);

  const map = L.map(null, { scrollWheelZoom: false, zoomControl: true, attributionControl: true });
  fitAllVenuesBounds(map, L, []);
  assert.equal(calls.fitBounds.length, 0);
  fitAllVenuesBounds(map, L, venues);
  assert.equal(calls.fitBounds.length, 1);
});

test('initVenuesMap and observeMapMount cover default/named Leaflet exports, tiles, click, fly, initial view, and observers', async () => {
  const venues = makeVenues();
  const doc = createFakeDom();
  let activeKey = 'tondi-27';
  const tileErrors: boolean[] = [];
  const selectedCalls: Array<[string, boolean]> = [];

  // 1. Module with default export + unknown startKey -> fitAllVenuesBounds
  const m1 = createMockLeaflet();
  const ctrl1 = await initVenuesMap({
    canvas: { id: 'canvas-1' },
    venues,
    initialVenueKey: 'unknown-venue',
    urlVenueKey: undefined,
    loadLeaflet: async () => ({ default: m1.L }),
    doc,
    getActiveKey: () => activeKey,
    onSelectVenue: (v, fly) => {
      activeKey = v.key;
      selectedCalls.push([v.key, fly]);
    },
    onTileErrorChange: (err) => tileErrors.push(err),
  });

  assert.equal(m1.calls.setView.length, 0);
  assert.equal(m1.calls.fitBounds.length, 1);

  m1.calls.tileHandlers.get('tileerror')?.();
  m1.calls.tileHandlers.get('tileload')?.();
  assert.deepEqual(tileErrors, [true, false]);

  m1.calls.markerHandlers.get('Art Gallery — Roseni 10:click')?.();
  assert.deepEqual(selectedCalls, [['roseni-10', true]]);

  ctrl1.selectVenue(venues[0], true);
  ctrl1.selectVenue(venues[1], false);
  assert.equal(m1.calls.flyTo.length, 1);

  ctrl1.showAllVenues();
  assert.equal(m1.calls.fitBounds.length, 2);

  ctrl1.destroy();
  assert.equal(m1.calls.removed, 1);

  // 2. Direct Leaflet export + urlVenueKey matching target -> setView
  const m2 = createMockLeaflet();
  await initVenuesMap({
    canvas: { id: 'canvas-2' },
    venues,
    initialVenueKey: undefined,
    urlVenueKey: 'tondi-27',
    loadLeaflet: async () => m2.L,
    doc,
    getActiveKey: () => 'tondi-27',
    onSelectVenue: () => {},
    onTileErrorChange: () => {},
  });
  assert.deepEqual(m2.calls.setView, [[59.41, 24.73, 15]]);

  // 3. No initialVenueKey and no urlVenueKey -> fitAllVenuesBounds
  const m3 = createMockLeaflet();
  await initVenuesMap({
    canvas: { id: 'canvas-3' },
    venues,
    initialVenueKey: undefined,
    urlVenueKey: undefined,
    loadLeaflet: async () => m3.L,
    doc,
    getActiveKey: () => 'roseni-10',
    onSelectVenue: () => {},
    onTileErrorChange: () => {},
  });
  assert.equal(m3.calls.setView.length, 0);
  assert.equal(m3.calls.fitBounds.length, 1);

  // observeMapMount with IntersectionObserver
  let callbackRef: ((entries: Array<{ isIntersecting: boolean }>) => void) | undefined;
  let disconnected = 0;
  let observedTarget: unknown;
  let visibleCount = 0;
  const cleanupObserver = observeMapMount(
    { id: 'wrapper' },
    {
      IntersectionObserver: class {
        constructor(cb: (entries: Array<{ isIntersecting: boolean }>) => void) {
          callbackRef = cb;
        }
        observe(target: unknown) {
          observedTarget = target;
        }
        disconnect() {
          disconnected += 1;
        }
      },
    },
    () => {
      visibleCount += 1;
    },
  );
  assert.deepEqual(observedTarget, { id: 'wrapper' });
  callbackRef?.([{ isIntersecting: false }]);
  assert.equal(visibleCount, 0);
  callbackRef?.([{ isIntersecting: true }]);
  assert.equal(visibleCount, 1);
  assert.equal(disconnected, 1);
  cleanupObserver();
  assert.equal(disconnected, 2);

  // observeMapMount without IntersectionObserver
  let fallbackCalls = 0;
  const cleanupFallback = observeMapMount({}, {}, () => {
    fallbackCalls += 1;
  });
  assert.equal(fallbackCalls, 1);
  cleanupFallback();
});
