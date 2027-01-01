import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  classifyLinkClick,
  createPageviewTracker,
  installClickMetrics,
  METRICS_ENDPOINT,
  normalizeTrackedPath,
  sendSiteMetric,
  type SiteMetricPayload,
} from '../src/lib/site-metrics.ts';

test('normalizeTrackedPath cleans URLs, enforces trailing slashes, and excludes admin', () => {
  assert.equal(normalizeTrackedPath('/'), '/');
  assert.equal(normalizeTrackedPath('/about'), '/about/');
  assert.equal(normalizeTrackedPath(' /events/love-market/?utm=1#details '), '/events/love-market/');
  assert.equal(normalizeTrackedPath('/news/'), '/news/');
  assert.equal(normalizeTrackedPath(''), null);
  assert.equal(normalizeTrackedPath('about'), null);
  assert.equal(normalizeTrackedPath('/admin'), null);
  assert.equal(normalizeTrackedPath('/admin/metrics'), null);
});

test('classifyLinkClick detects tickets, Telegram, calendar, and maps links', () => {
  assert.deepEqual(classifyLinkClick('https://fienta.com/ru/love-market?utm_source=site'), {
    kind: 'ticket_click',
    target: 'https://fienta.com/ru/love-market',
  });
  assert.deepEqual(classifyLinkClick('https://t.me/GantClub'), {
    kind: 'telegram_click',
    target: 'https://t.me/GantClub',
  });
  assert.deepEqual(classifyLinkClick('https://calendar.google.com/calendar/render?action=TEMPLATE'), {
    kind: 'calendar_click',
    target: 'https://calendar.google.com',
  });
  assert.deepEqual(classifyLinkClick('data:text/calendar;charset=utf-8,BEGIN:VCALENDAR'), {
    kind: 'calendar_click',
    target: 'ics-download',
  });
  assert.deepEqual(classifyLinkClick('webcal://gantclub.ee/api/member/calendar.ics'), {
    kind: 'calendar_click',
    target: 'webcal-subscribe',
  });
  assert.deepEqual(classifyLinkClick('https://outlook.live.com/calendar/0/addfromweb?url=x'), {
    kind: 'calendar_click',
    target: 'https://outlook.live.com',
  });
  assert.deepEqual(classifyLinkClick('/events/test.ics'), {
    kind: 'calendar_click',
    target: 'https://gantclub.ee',
  });
  assert.deepEqual(classifyLinkClick('https://www.google.com/maps/search/?api=1&query=Lootsi+8'), {
    kind: 'map_click',
    target: 'https://maps.google.com',
  });
  assert.deepEqual(classifyLinkClick('https://maps.google.com/?q=Tallinn'), {
    kind: 'map_click',
    target: 'https://maps.google.com',
  });
  assert.equal(classifyLinkClick('https://gantclub.ee/about/'), null);
  assert.equal(classifyLinkClick(''), null);
  assert.equal(classifyLinkClick('http://[::1'), null);
});

test('sendSiteMetric prefers sendBeacon, falls back to fetch, and swallows errors', async () => {
  const payload: SiteMetricPayload = { kind: 'pageview', path: '/about/' };
  const beaconCalls: Array<{ url: string; data?: BodyInit | null }> = [];
  sendSiteMetric(payload, {
    sendBeacon: (url, data) => {
      beaconCalls.push({ url, data });
      return true;
    },
    fetch: async () => {
      throw new Error('fetch should not be called');
    },
  });
  assert.equal(beaconCalls.length, 1);
  assert.equal(beaconCalls[0].url, METRICS_ENDPOINT);
  assert.ok(beaconCalls[0].data instanceof Blob);

  const fetchCalls: Array<{ url: string; init?: RequestInit }> = [];
  sendSiteMetric(payload, {
    sendBeacon: () => false,
    fetch: async (url, init) => {
      fetchCalls.push({ url: String(url), init });
      throw new Error('network down');
    },
  });
  assert.equal(fetchCalls.length, 1);
  assert.equal(fetchCalls[0].url, METRICS_ENDPOINT);
  assert.equal(fetchCalls[0].init?.method, 'POST');
  assert.equal(fetchCalls[0].init?.keepalive, true);

  // Webdriver suppression skips network dispatch unless explicitly overridden.
  let webdriverSkipped = true;
  sendSiteMetric(payload, {
    webdriver: true,
    sendBeacon: () => {
      webdriverSkipped = false;
      return true;
    },
    fetch: async () => {
      webdriverSkipped = false;
      return new Response(null, { status: 204 });
    },
  });
  assert.equal(webdriverSkipped, true);

  let webdriverOverridden = false;
  sendSiteMetric(payload, {
    webdriver: false,
    sendBeacon: () => {
      webdriverOverridden = true;
      return true;
    },
  });
  assert.equal(webdriverOverridden, true);

  const origNavWd = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  let globalWdSkipped = true;
  Object.defineProperty(globalThis, 'navigator', {
    configurable: true,
    value: {
      webdriver: true,
      sendBeacon: () => {
        globalWdSkipped = false;
        return true;
      },
    },
  });
  try {
    sendSiteMetric(payload);
    assert.equal(globalWdSkipped, true);
  } finally {
    if (origNavWd) Object.defineProperty(globalThis, 'navigator', origNavWd);
    else delete (globalThis as { navigator?: unknown }).navigator;
  }

  // Explicit undefined transports are a safe no-op.
  sendSiteMetric(payload, { sendBeacon: undefined, fetch: undefined });

  // Default global navigator.sendBeacon branch.
  const origNav = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  let globalBeaconCalled = false;
  Object.defineProperty(globalThis, 'navigator', {
    configurable: true,
    value: {
      sendBeacon: () => {
        globalBeaconCalled = true;
        return true;
      },
    },
  });
  try {
    sendSiteMetric(payload);
    assert.equal(globalBeaconCalled, true);
  } finally {
    if (origNav) Object.defineProperty(globalThis, 'navigator', origNav);
    else delete (globalThis as { navigator?: unknown }).navigator;
  }

  // Default global fetch branch when navigator.sendBeacon is absent.
  const origNav2 = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  const origFetch = globalThis.fetch;
  let globalFetchCalled = false;
  Object.defineProperty(globalThis, 'navigator', {
    configurable: true,
    value: {},
  });
  globalThis.fetch = (async () => {
    globalFetchCalled = true;
    return new Response(null, { status: 204 });
  }) as typeof fetch;
  try {
    sendSiteMetric(payload);
    assert.equal(globalFetchCalled, true);
  } finally {
    globalThis.fetch = origFetch;
    if (origNav2) Object.defineProperty(globalThis, 'navigator', origNav2);
    else delete (globalThis as { navigator?: unknown }).navigator;
  }

  // Default global branch with neither sendBeacon nor fetch available.
  const origNav3 = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  const origFetch2 = globalThis.fetch;
  Object.defineProperty(globalThis, 'navigator', {
    configurable: true,
    value: {},
  });
  Object.defineProperty(globalThis, 'fetch', {
    configurable: true,
    writable: true,
    value: undefined,
  });
  try {
    sendSiteMetric(payload);
  } finally {
    Object.defineProperty(globalThis, 'fetch', {
      configurable: true,
      writable: true,
      value: origFetch2,
    });
    if (origNav3) Object.defineProperty(globalThis, 'navigator', origNav3);
    else delete (globalThis as { navigator?: unknown }).navigator;
  }

  await Promise.resolve();
});

test('createPageviewTracker deduplicates consecutive routes and skips excluded paths', () => {
  const sent: SiteMetricPayload[] = [];
  const track = createPageviewTracker((p) => sent.push(p));

  assert.equal(track('/'), true);
  assert.equal(track('/'), false);
  assert.equal(track('/about'), true);
  assert.equal(track('/about/'), false);
  assert.equal(track('/admin/'), false);
  assert.equal(track('invalid'), false);
  assert.equal(track('/contacts/'), true);
  assert.deepEqual(sent, [
    { kind: 'pageview', path: '/' },
    { kind: 'pageview', path: '/about/' },
    { kind: 'pageview', path: '/contacts/' },
  ]);
});

test('installClickMetrics tracks outbound clicks and cleans up listener', () => {
  const listeners = new Map<string, Array<(e: Event) => void>>();
  const fakeDoc = {
    addEventListener(name: string, fn: (e: Event) => void) {
      listeners.set(name, [...(listeners.get(name) ?? []), fn]);
    },
    removeEventListener(name: string, fn: (e: Event) => void) {
      listeners.set(name, (listeners.get(name) ?? []).filter((item) => item !== fn));
    },
  } as unknown as Document;

  const sent: SiteMetricPayload[] = [];
  let currentPath = '/events/love-market';
  const stop = installClickMetrics(fakeDoc, () => currentPath, (p) => sent.push(p));
  const fire = (target: unknown) => {
    for (const fn of listeners.get('click') ?? []) {
      fn({ target } as Event);
    }
  };

  fire(null);
  fire({ closest: () => null });
  fire({ closest: () => ({ getAttribute: () => null }) });
  fire({ closest: () => ({ getAttribute: () => '/about/' }) });
  fire({ closest: () => ({ getAttribute: () => 'https://fienta.com/ru/love-market' }) });

  currentPath = '/admin/';
  fire({ closest: () => ({ getAttribute: () => 'https://t.me/GantClub' }) });

  assert.deepEqual(sent, [
    {
      kind: 'ticket_click',
      path: '/events/love-market/',
      target: 'https://fienta.com/ru/love-market',
    },
  ]);

  stop();
  assert.equal((listeners.get('click') ?? []).length, 0);

  // Default getPath resolves from doc.defaultView.location.pathname or '/'.
  const sentDefault: SiteMetricPayload[] = [];
  const docWithView = {
    defaultView: { location: { pathname: '/contacts' } },
    addEventListener(name: string, fn: (e: Event) => void) {
      listeners.set(name, [...(listeners.get(name) ?? []), fn]);
    },
    removeEventListener(name: string, fn: (e: Event) => void) {
      listeners.set(name, (listeners.get(name) ?? []).filter((item) => item !== fn));
    },
  } as unknown as Document;
  const stopDefault = installClickMetrics(docWithView, undefined, (p) => sentDefault.push(p));
  fire({ closest: () => ({ getAttribute: () => 'https://t.me/GantClub' }) });
  stopDefault();

  const docNoView = {
    addEventListener(name: string, fn: (e: Event) => void) {
      listeners.set(name, [...(listeners.get(name) ?? []), fn]);
    },
    removeEventListener(name: string, fn: (e: Event) => void) {
      listeners.set(name, (listeners.get(name) ?? []).filter((item) => item !== fn));
    },
  } as unknown as Document;
  const stopNoView = installClickMetrics(docNoView, undefined, (p) => sentDefault.push(p));
  fire({ closest: () => ({ getAttribute: () => 'https://t.me/GantClub' }) });
  stopNoView();

  assert.deepEqual(sentDefault, [
    { kind: 'telegram_click', path: '/contacts/', target: 'https://t.me/GantClub' },
    { kind: 'telegram_click', path: '/', target: 'https://t.me/GantClub' },
  ]);
});
