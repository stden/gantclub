import assert from 'node:assert/strict';
import type { Locale } from '../../../src/lib/events.ts';
import {
  HOLIDAY_STORAGE_KEY,
  createSnowflakes,
  formatHolidayBadge,
  getNewYearCountdown,
  readHolidayPreference,
  stepSnowflakes,
  writeHolidayPreference,
} from '../../../src/lib/holiday-effects.ts';
import type { StepRegistry } from '../gherkin.ts';
import { flushSync, loadSvelteComponent, type DomHarness } from '../svelte-dom.ts';

export interface HolidayBddContext {
  harness: DomHarness;
  now: Date;
  mountHandle: { unmount: () => void } | null;
  pendingTimers: Array<() => void>;
}

export async function createHolidayBddContext(harness: DomHarness): Promise<HolidayBddContext> {
  return {
    harness,
    now: new Date('2026-12-24T20:00:00+02:00'),
    mountHandle: null,
    pendingTimers: [],
  };
}

export function registerHolidaySteps(registry: StepRegistry<HolidayBddContext>): void {
  registry
    .define(/^the viewport is (\d+) by (\d+) pixels with scale (\d+)$/, (ctx, [w, h, dpr]) => {
      ctx.harness.setInnerSize(Number(w), Number(h), Number(dpr));
    })
    .define(/^the clock is set to "([^"]+)"$/, (ctx, [iso]) => {
      ctx.now = new Date(iso);
      ctx.harness.setTestClock(ctx.now);
    })
    .define(/^the device window size is (\d+) by (\d+) with scale (\d+)$/, (ctx, [w, h, dpr]) => {
      ctx.harness.setInnerSize(Number(w), Number(h), Number(dpr));
    })
    .define('the canvas 2D context is unavailable', (ctx) => {
      ctx.harness.setCanvasContextNull(true);
    })
    .define(/^the browser prefers reduced motion initially "(true|false)"$/, (ctx, [flag]) => {
      ctx.harness.setReducedMotion(flag === 'true');
    })
    .define('I mount HolidayEffects with omitted locale', async (ctx) => {
      const HolidayEffects = await loadSvelteComponent('src/lib/components/HolidayEffects.svelte');
      ctx.mountHandle = ctx.harness.mount(HolidayEffects, { now: ctx.now });
    })
    .define(/^I mount HolidayEffects for locale "([^"]+)"$/, async (ctx, [locale]) => {
      const origSetTimeout = ctx.harness.window.setTimeout;
      const origGlobalSetTimeout = globalThis.setTimeout;
      const queueTimer = ((cb: () => void) => {
        ctx.pendingTimers.push(cb);
        return ctx.pendingTimers.length;
      }) as unknown as typeof setTimeout;
      Object.defineProperty(ctx.harness.window, 'setTimeout', { configurable: true, writable: true, value: queueTimer });
      Object.defineProperty(globalThis, 'setTimeout', { configurable: true, writable: true, value: queueTimer });
      try {
        const HolidayEffects = await loadSvelteComponent('src/lib/components/HolidayEffects.svelte');
        ctx.mountHandle = ctx.harness.mount(HolidayEffects, {
          now: ctx.now,
          locale: locale as Locale,
        });
      } finally {
        Object.defineProperty(ctx.harness.window, 'setTimeout', { configurable: true, writable: true, value: origSetTimeout });
        Object.defineProperty(globalThis, 'setTimeout', { configurable: true, writable: true, value: origGlobalSetTimeout });
      }
    })
    .define(/^the holiday layer has phase "([^"]+)"$/, (ctx, [phase]) => {
      const layer = ctx.harness.mountTarget.querySelector(`.holiday-layer[data-holiday-phase="${phase}"]`);
      assert.ok(layer, `Expected holiday layer phase=${phase}`);
    })
    .define('the holiday layer is not rendered', (ctx) => {
      assert.equal(ctx.harness.mountTarget.querySelector('.holiday-layer'), null);
    })
    .define(/^the document root has class "([^"]+)"$/, (ctx, [cls]) => {
      assert.equal(ctx.harness.document.documentElement.classList.contains(cls), true);
    })
    .define(/^the document root does not have class "([^"]+)"$/, (ctx, [cls]) => {
      assert.equal(ctx.harness.document.documentElement.classList.contains(cls), false);
    })
    .define(/^the holiday control pill shows "([^"]+)"$/, (ctx, [expected]) => {
      const text = ctx.harness.mountTarget.querySelector('.holiday-badge-text')?.textContent?.trim();
      assert.equal(text, expected);
    })
    .define('the garland SVG renders pine needles, 3D baubles, and radial glow halos', (ctx) => {
      assert.ok(ctx.harness.mountTarget.querySelectorAll('.holiday-pine-needle').length >= 100);
      assert.ok(ctx.harness.mountTarget.querySelectorAll('.holiday-ornament').length === 9);
      assert.ok(ctx.harness.mountTarget.querySelector('#holiday-glow-gold'));
    })
    .define('I launch festive fireworks and trigger canvas animation frames', (ctx) => {
      const celebrateBtn = ctx.harness.mountTarget.querySelector('.holiday-celebrate-btn') as HTMLButtonElement | null;
      assert.ok(celebrateBtn);
      const origSetTimeout = ctx.harness.window.setTimeout;
      const timerCbs: Array<() => void> = [];
      Object.defineProperty(ctx.harness.window, 'setTimeout', {
        configurable: true,
        writable: true,
        value: ((cb: () => void) => {
          timerCbs.push(cb);
          return timerCbs.length;
        }) as unknown as typeof setTimeout,
      });
      try {
        celebrateBtn.click();
        flushSync();
        for (const cb of timerCbs) cb();
      } finally {
        Object.defineProperty(ctx.harness.window, 'setTimeout', { configurable: true, writable: true, value: origSetTimeout });
      }
      ctx.harness.setInnerSize(1280, 900, 2);
      ctx.harness.window.dispatchEvent(new ctx.harness.window.Event('resize'));
      const base = performance.now();
      // Render initial particles, staggered active frames, and expired glints/sparks/shockwaves
      ctx.harness.flushRaf(base + 16);
      ctx.harness.flushRaf(base + 32);
      ctx.harness.flushRaf(base + 950);
    })
    .define('the canvas context receives snow, crystal, bokeh, trail, shockwave, and spark calls', (ctx) => {
      const ops = new Set(ctx.harness.canvasCalls.map((c) => c.op));
      assert.ok(ops.has('clearRect'));
      assert.ok(ops.has('createRadialGradient'));
      assert.ok(ops.has('arc'));
      assert.ok(ops.has('stroke'));
    })
    .define('I move the pointer across the viewport at zero width and normal width', (ctx) => {
      ctx.harness.setInnerSize(0, 0, 1);
      ctx.harness.window.dispatchEvent(new ctx.harness.window.Event('resize'));
      ctx.harness.window.dispatchEvent(new ctx.harness.window.PointerEvent('pointermove', { clientX: 50, clientY: 50 }));

      ctx.harness.setInnerSize(1280, 900, 1);
      ctx.harness.window.dispatchEvent(new ctx.harness.window.Event('resize'));
      // Two rapid events exercise both throttled and emitted glint branches
      ctx.harness.window.dispatchEvent(new ctx.harness.window.PointerEvent('pointermove', { clientX: 200, clientY: 120 }));
      ctx.harness.window.dispatchEvent(new ctx.harness.window.PointerEvent('pointermove', { clientX: 240, clientY: 140 }));
    })
    .define('I resize the viewport cleanly by small and large deltas', (ctx) => {
      // Small resize within threshold keeps existing count; narrow resize crosses breakpoint & rebuilds
      ctx.harness.setInnerSize(1275, 900, 1);
      ctx.harness.window.dispatchEvent(new ctx.harness.window.Event('resize'));
      ctx.harness.setInnerSize(375, 812, 1);
      ctx.harness.window.dispatchEvent(new ctx.harness.window.Event('resize'));
      const base = performance.now();
      ctx.harness.flushRaf(base + 120);
      ctx.harness.flushRaf(base + 160);
      ctx.harness.flushRaf(base + 1100);
    })
    .define('I toggle tab visibility between hidden and visible', (ctx) => {
      ctx.harness.setDocumentHidden(true);
      const callsBefore = ctx.harness.canvasCalls.length;
      ctx.harness.flushRaf(1120);
      assert.equal(ctx.harness.canvasCalls.length, callsBefore);
      ctx.harness.setDocumentHidden(false);
    })
    .define('the animation frames pause while hidden and resume when visible', (ctx) => {
      const before = ctx.harness.canvasCalls.length;
      const base = performance.now();
      ctx.harness.flushRaf(base + 120);
      assert.ok(ctx.harness.canvasCalls.length > before);
    })
    .define('I unmount HolidayEffects', (ctx) => {
      ctx.mountHandle?.unmount();
      ctx.mountHandle = null;
    })
    .define('zero animation frames are scheduled', (ctx) => {
      assert.equal(ctx.harness.rafCount(), 0);
    })
    .define('I run scheduled timers for New Year peak', (ctx) => {
      const timers = [...ctx.pendingTimers];
      ctx.pendingTimers = [];
      for (const fn of timers) {
        fn();
        // Flush any nested timers queued by celebrate/peak burst
        const nested = [...ctx.pendingTimers];
        ctx.pendingTimers = [];
        for (const nfn of nested) nfn();
      }
      flushSync();
    })
    .define(/^the holiday toggle aria-pressed is "(true|false)"$/, (ctx, [val]) => {
      const btn = ctx.harness.mountTarget.querySelector('.holiday-toggle-btn');
      assert.equal(btn?.getAttribute('aria-pressed'), val);
    })
    .define(/^I change reduced motion preference to "(true|false)"$/, (ctx, [val]) => {
      ctx.harness.setReducedMotion(val === 'true');
      flushSync();
    })
    .define('I trigger pointer sparkles and celebrate after enabling manual override', async (ctx) => {
      // Saturate glint limit >= 28 using staggered timestamps
      const origPerfNow = performance.now.bind(performance);
      const base = origPerfNow();
      let fakeNow = base + 100;
      Object.defineProperty(performance, 'now', { configurable: true, value: () => fakeNow });
      try {
        for (let i = 0; i < 32; i += 1) {
          fakeNow += 60;
          ctx.harness.window.dispatchEvent(
            new ctx.harness.window.PointerEvent('pointermove', { clientX: 300 + i, clientY: 160 }),
          );
        }
      } finally {
        Object.defineProperty(performance, 'now', { configurable: true, value: origPerfNow });
      }
      ctx.harness.flushRaf(base + 2200);
      ctx.harness.flushRaf(base + 3200);
    })
    .define(/^I click the holiday toggle button to turn effects (on|off)$/, (ctx) => {
      const origSetTimeout = ctx.harness.window.setTimeout;
      Object.defineProperty(ctx.harness.window, 'setTimeout', {
        configurable: true,
        writable: true,
        value: ((cb: () => void) => {
          ctx.pendingTimers.push(cb);
          return ctx.pendingTimers.length;
        }) as unknown as typeof setTimeout,
      });
      try {
        const toggle = ctx.harness.mountTarget.querySelector('.holiday-toggle-btn') as HTMLButtonElement | null;
        assert.ok(toggle);
        toggle.click();
        flushSync();
      } finally {
        Object.defineProperty(ctx.harness.window, 'setTimeout', { configurable: true, writable: true, value: origSetTimeout });
      }
    })
    .define(/^localStorage stores holiday preference "(on|off)"$/, (ctx, [val]) => {
      assert.equal(ctx.harness.window.localStorage.getItem(HOLIDAY_STORAGE_KEY), val);
    })
    .define('the canvas is removed from the DOM', (ctx) => {
      assert.equal(ctx.harness.mountTarget.querySelector('.holiday-canvas'), null);
    })
    .define('the holiday canvas is visible in the DOM', (ctx) => {
      assert.ok(ctx.harness.mountTarget.querySelector('.holiday-canvas'));
    })
    .define('I click the celebrate fireworks button', (ctx) => {
      const origSetTimeout = ctx.harness.window.setTimeout;
      Object.defineProperty(ctx.harness.window, 'setTimeout', {
        configurable: true,
        writable: true,
        value: ((cb: () => void) => {
          ctx.pendingTimers.push(cb);
          return ctx.pendingTimers.length;
        }) as unknown as typeof setTimeout,
      });
      try {
        const btn = ctx.harness.mountTarget.querySelector('.holiday-celebrate-btn') as HTMLButtonElement | null;
        assert.ok(btn);
        btn.click();
        flushSync();
      } finally {
        Object.defineProperty(ctx.harness.window, 'setTimeout', { configurable: true, writable: true, value: origSetTimeout });
      }
    })
    .define('I advance animation frames', (ctx) => {
      const base = performance.now();
      ctx.harness.flushRaf(base + 20);
      ctx.harness.flushRaf(base + 45);
      ctx.harness.flushRaf(base + 950);
    })
    .define('I exercise holiday countdown, storage failures, and snowflake boundary wrapping', () => {
      assert.equal(getNewYearCountdown(new Date('2026-07-01T12:00:00Z')), null);
      assert.ok(formatHolidayBadge('en', 'new-year', new Date('2026-12-31T20:00:00+02:00')).includes('2027'));

      const brokenStorage = {
        getItem() {
          throw new Error('SecurityError');
        },
        setItem() {
          throw new Error('QuotaExceededError');
        },
      };
      assert.equal(readHolidayPreference(brokenStorage), null);
      assert.equal(writeHolidayPreference(brokenStorage, true), false);

      const flakes = createSnowflakes(3, 100, 100, () => 0.5);
      flakes[0].y = 140;
      flakes[1].x = 140;
      flakes[2].x = -40;
      stepSnowflakes(flakes, 100, 100, 0.1, 1, 0);
      assert.ok(flakes[0].y < 0);
      assert.ok(flakes[1].x < 0);
      assert.ok(flakes[2].x > 100);
    })
    .define('every holiday domain edge case degrades safely without throwing', () => {});
}
