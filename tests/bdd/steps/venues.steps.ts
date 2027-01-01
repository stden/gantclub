import assert from 'node:assert/strict';
import { getClubVenues } from '../../../src/lib/events.ts';
import { observeMapMount, parseRequestedVenueKey } from '../../../src/lib/venues-map.ts';
import { buildEventMatrix } from '../fixtures.ts';
import type { StepRegistry } from '../gherkin.ts';
import { flushSync, loadSvelteComponent, type DomHarness } from '../svelte-dom.ts';

export interface VenuesBddContext {
  harness: DomHarness;
  mountHandle: { unmount: () => void } | null;
}

export function registerVenuesSteps(registry: StepRegistry<VenuesBddContext>): void {
  registry
    .define(/^the clock is set to "([^"]+)"$/, (ctx, [iso]) => {
      ctx.harness.setTestClock(new Date(iso));
    })
    .define(/^the page URL is "([^"]+)"$/, (ctx, [url]) => {
      ctx.harness.setUrl(url);
    })
    .define('I mount VenuesMap with IMO Lounge multi-event, single-event districtless, and archive-only venues', async (ctx) => {
      const m = buildEventMatrix();
      const secondImoEvent = {
        ...m.freeTicket,
        id: 'gant-2027-03-01-imo-2',
        slug: 'imo-2',
        venue: m.richPostponed.venue,
      };
      const venues = getClubVenues(
        [m.richPostponed, secondImoEvent, m.freeTicket, m.techTelegram, m.pastTopicA, m.pastTopicB],
        new Date('2027-01-10T10:00:00+02:00'),
      );
      // Mix venues: IMO Lounge (with IMO guide, district, upcoming+past), Solaris Hall (2nd venue w/o district), Loft Hub (1 upcoming, no district), Narva mnt 5 (archive-only)
      const VenuesMap = await loadSvelteComponent('src/lib/components/VenuesMap.svelte');
      // Patch one venue with district-free address === name edge case too
      const extraVenue = {
        ...venues[venues.length - 1],
        key: 'same-title-addr',
        title: 'Telliskivi 60',
        streetAddress: 'Telliskivi 60',
        district: undefined,
        postalCode: undefined,
      };
      ctx.mountHandle = ctx.harness.mount(VenuesMap, {
        venues: [...venues, extraVenue],
        initialVenueKey: venues[0]?.key,
      });
    })
    .define(/^the requested venue "([^"]+)" is active with IMO Lounge guide$/, (ctx, [title]) => {
      const cardTitle = ctx.harness.mountTarget.querySelector('.venue-detail-card h3')?.textContent?.trim();
      assert.equal(cardTitle, title);
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Как добраться до IMO Lounge'));
    })
    .define('the IntersectionObserver fires intersecting then non-intersecting', (ctx) => {
      ctx.harness.leaflet.triggerIntersection(false);
      ctx.harness.leaflet.triggerIntersection(true);
      flushSync();
    })
    .define('the interactive Leaflet map initializes and shows "Показать весь Таллинн"', async (ctx) => {
      // Wait for async import('leaflet') promise inside initMap()
      await new Promise((resolve) => setTimeout(resolve, 15));
      flushSync();
      const btn = ctx.harness.mountTarget.querySelector('.venues-reset-btn');
      assert.ok(btn?.textContent?.includes('Показать весь Таллинн'));
    })
    .define('a Leaflet tileerror occurs and then tileload recovers', (ctx) => {
      ctx.harness.leaflet.fireTileError();
      flushSync();
      assert.ok(ctx.harness.mountTarget.querySelector('.venues-tile-warning'));
      ctx.harness.leaflet.fireTileLoad();
      flushSync();
    })
    .define('the OpenStreetMap warning appears on outage and clears on recovery', (ctx) => {
      assert.equal(ctx.harness.mountTarget.querySelector('.venues-tile-warning'), null);
    })
    .define('I click the second venue and click a Leaflet marker', (ctx) => {
      const buttons = ctx.harness.mountTarget.querySelectorAll('.venue-item') as NodeListOf<HTMLButtonElement>;
      assert.ok(buttons.length >= 3);
      // Select a districtless single-event venue
      const targetBtn = Array.from(buttons).find((b) => b.textContent?.includes('Loft Hub'));
      assert.ok(targetBtn);
      targetBtn.click();
      flushSync();
      ctx.harness.leaflet.triggerMarkerClick(0);
      flushSync();
    })
    .define('the active venue detail updates without a district prefix when absent', (ctx) => {
      const district = ctx.harness.mountTarget.querySelector('.venue-detail-card__district')?.textContent?.trim();
      assert.ok(district?.startsWith('IMO Lounge') === false);
      // Also select Telliskivi 60 (districtless street===title)
      const sameBtn = ctx.harness.mountTarget.querySelector('#venue-same-title-addr') as HTMLButtonElement | null;
      sameBtn?.click();
      flushSync();
      const d2 = ctx.harness.mountTarget.querySelector('.venue-detail-card__district')?.textContent?.trim();
      assert.equal(d2, 'Таллинн');
    })
    .define('I click the reset map button', (ctx) => {
      const resetBtn = ctx.harness.mountTarget.querySelector('.venues-reset-btn') as HTMLButtonElement | null;
      assert.ok(resetBtn);
      resetBtn.click();
      flushSync();
    })
    .define('fitBounds is invoked on the Leaflet map', (ctx) => {
      assert.ok(ctx.harness.leaflet.getFitBoundsCount() >= 1);
    })
    .define('I unmount VenuesMap', (ctx) => {
      ctx.mountHandle?.unmount();
      ctx.mountHandle = null;
    })
    .define('the Leaflet map controller is destroyed', (ctx) => {
      assert.equal(ctx.harness.leaflet.getDestroyedCount(), 1);
    })
    .define('I mount VenuesMap with zero venues', async (ctx) => {
      const VenuesMap = await loadSvelteComponent('src/lib/components/VenuesMap.svelte');
      ctx.mountHandle = ctx.harness.mount(VenuesMap, { venues: [] });
      ctx.harness.leaflet.triggerIntersection(true);
      await new Promise((resolve) => setTimeout(resolve, 15));
      flushSync();
    })
    .define('no reset button or venue detail card is rendered', (ctx) => {
      assert.equal(ctx.harness.mountTarget.querySelector('.venues-reset-btn'), null);
      assert.equal(ctx.harness.mountTarget.querySelector('.venue-detail-card'), null);
    })
    .define('unmounting leaves destroyed count at 0', (ctx) => {
      ctx.mountHandle?.unmount();
      ctx.mountHandle = null;
      assert.equal(ctx.harness.leaflet.getDestroyedCount(), 0);
    })
    .define('I resolve venue hashes including valid, malformed, and legacy IMO Lounge links', () => {
      const m = buildEventMatrix();
      const venues = getClubVenues([m.richPostponed, m.freeTicket], new Date('2027-01-10T10:00:00+02:00'));
      assert.equal(parseRequestedVenueKey('', '#venue-lootsi-8', venues), 'lootsi-8');
      assert.equal(parseRequestedVenueKey('', '#venue-%E0%A4%A', venues), undefined);
      assert.equal(parseRequestedVenueKey('', '#venue-lootsi-6', venues), 'lootsi-8');
    })
    .define('I mount VenuesMap without IntersectionObserver or preselected venue', async (ctx) => {
      const m = buildEventMatrix();
      const venues = getClubVenues([m.richPostponed, m.freeTicket], new Date('2027-01-10T10:00:00+02:00'));
      let mounted = false;
      const stop = observeMapMount(ctx.harness.mountTarget, {} as Window & typeof globalThis, () => {
        mounted = true;
      });
      assert.equal(mounted, true);
      stop();

      const origIO = ctx.harness.window.IntersectionObserver;
      Object.defineProperty(ctx.harness.window, 'IntersectionObserver', {
        configurable: true,
        writable: true,
        value: undefined,
      });
      try {
        ctx.harness.setUrl('https://gantclub.ee/');
        const VenuesMap = await loadSvelteComponent('src/lib/components/VenuesMap.svelte');
        ctx.mountHandle = ctx.harness.mount(VenuesMap, { venues });
        await new Promise((resolve) => setTimeout(resolve, 15));
        flushSync();
      } finally {
        Object.defineProperty(ctx.harness.window, 'IntersectionObserver', {
          configurable: true,
          writable: true,
          value: origIO,
        });
      }
    })
    .define('the Leaflet map fits all venue bounds immediately', (ctx) => {
      assert.ok(ctx.harness.leaflet.getFitBoundsCount() >= 1);
      ctx.mountHandle?.unmount();
      ctx.mountHandle = null;
    });
}
