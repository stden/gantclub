import { existsSync, readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { Window } from 'happy-dom';
import { flushSync, mount, tick, unmount } from 'svelte';
import { compile } from 'svelte/compiler';
import type { LeafletLike, LeafletMapLike, LeafletMarkerLike, LeafletTileLayerLike } from '../../src/lib/venues-map.ts';

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const MOCK_APP_STATE_URL = pathToFileURL(path.join(REPO_ROOT, '__bdd_virtual_app_state.mjs')).href;
const MOCK_CSS_URL = 'mock://gantclub/empty.css';
const MOCK_LUCIDE_URL = pathToFileURL(path.join(REPO_ROOT, '__bdd_virtual_lucide.mjs')).href;
const MOCK_LEAFLET_URL = 'mock://gantclub/leaflet';
const CLOCK_HOST_URL = pathToFileURL(path.join(REPO_ROOT, '__bdd_virtual_clock_host.svelte')).href;
const CLOCK_READER_URL = pathToFileURL(path.join(REPO_ROOT, '__bdd_virtual_clock_reader.svelte')).href;
const LAYOUT_CLOCK_HOST_URL = pathToFileURL(path.join(REPO_ROOT, '__bdd_virtual_layout_clock_host.svelte')).href;

const LUCIDE_EXPORTS = [
  'ArrowDown',
  'ArrowLeft',
  'ArrowRight',
  'ArrowUpRight',
  'BusFront',
  'Calendar',
  'CalendarPlus',
  'CarFront',
  'Check',
  'ChevronLeft',
  'Copy',
  'LockKeyhole',
  'LogOut',
  'MapPin',
  'Navigation',
  'RefreshCw',
  'Send',
  'TramFront',
];

export interface RecordedCanvasCall {
  op: string;
}

export interface MediaQueryController {
  query: string;
  matches: boolean;
  listeners: Set<(event: MediaQueryListEvent) => void>;
}

export interface LeafletTestControls {
  loadCalls: number;
  resetAllMocks(): void;
  fireTileError(): void;
  fireTileLoad(): void;
  triggerMarkerClick(index?: number): void;
  triggerIntersection(intersecting?: boolean): void;
  getDestroyedCount(): number;
  getFitBoundsCount(): number;
  getFlyToCount(): number;
}

export interface DomHarness {
  window: Window;
  document: Document;
  mountTarget: HTMLElement;
  canvasCalls: RecordedCanvasCall[];
  locationActions: Array<{ kind: 'assign' | 'replace' | 'reload'; url?: string }>;
  confirmPrompts: string[];
  confirmResult: boolean;
  clipboardWrites: string[];
  fetchHandler: (input: RequestInfo | URL, init?: RequestInit) => Promise<Response>;
  setUrl(url: string): void;
  setAppState(next: { url?: string; status?: number; error?: { message: string } | null }): void;
  setTestClock(date: Date): void;
  setDocumentHidden(hidden: boolean): void;
  setReducedMotion(matches: boolean): void;
  setDesktopMedia(matches: boolean): void;
  setCanvasContextNull(isNull: boolean): void;
  setIdleCallbackSupported(supported: boolean): void;
  setInnerSize(width: number, height: number, dpr?: number): void;
  flushRaf(timeMs: number): void;
  rafCount(): number;
  mount<P extends Record<string, unknown>>(Component: unknown, props: P): { unmount: () => void };
  mountWithClock<P extends Record<string, unknown>>(Component: unknown, props: P): { unmount: () => void };
  mountLayoutWithClockReader<P extends Record<string, unknown>>(data: P): { unmount: () => void };
  cleanup(): void;
  leaflet: LeafletTestControls;
}

function createWindowInstance(): Window {
  return new Window({
    url: 'https://gantclub.ee/',
    width: 1280,
    height: 900,
  });
}

const domWindow = createWindowInstance();
const domDoc = domWindow.document;

function installGlobalDomAliases(): void {
  const bindings: Record<string, unknown> = {
    window: domWindow,
    document: domDoc,
    navigator: domWindow.navigator,
    customElements: domWindow.customElements,
    getComputedStyle: domWindow.getComputedStyle.bind(domWindow),
    localStorage: domWindow.localStorage,
    matchMedia: (...args: Parameters<Window['matchMedia']>) => domWindow.matchMedia(...args),
    requestAnimationFrame: (cb: FrameRequestCallback) =>
      domWindow.requestAnimationFrame(cb as unknown as Parameters<Window['requestAnimationFrame']>[0]),
    cancelAnimationFrame: (id: number) =>
      domWindow.cancelAnimationFrame(id as unknown as Parameters<Window['cancelAnimationFrame']>[0]),
    Node: domWindow.Node,
    Element: domWindow.Element,
    HTMLElement: domWindow.HTMLElement,
    SVGElement: domWindow.SVGElement,
    HTMLInputElement: domWindow.HTMLInputElement,
    HTMLSelectElement: domWindow.HTMLSelectElement,
    HTMLOptionElement: domWindow.HTMLOptionElement,
    HTMLTextAreaElement: domWindow.HTMLTextAreaElement,
    HTMLFormElement: domWindow.HTMLFormElement,
    HTMLAnchorElement: domWindow.HTMLAnchorElement,
    HTMLButtonElement: domWindow.HTMLButtonElement,
    HTMLCanvasElement: domWindow.HTMLCanvasElement,
    HTMLDetailsElement: domWindow.HTMLDetailsElement,
    HTMLMediaElement: domWindow.HTMLMediaElement,
    MutationObserver: domWindow.MutationObserver,
    Text: domWindow.Text,
    Comment: domWindow.Comment,
    DocumentFragment: domWindow.DocumentFragment,
    Event: domWindow.Event,
    CustomEvent: domWindow.CustomEvent,
    KeyboardEvent: domWindow.KeyboardEvent,
    FocusEvent: domWindow.FocusEvent,
    MouseEvent: domWindow.MouseEvent,
    PointerEvent: domWindow.PointerEvent,
    SubmitEvent: domWindow.SubmitEvent,
    PageTransitionEvent: domWindow.Event,
  };
  for (const [key, value] of Object.entries(bindings)) {
    Object.defineProperty(globalThis, key, {
      configurable: true,
      writable: true,
      value,
    });
  }
}

installGlobalDomAliases();

const siteClockPath = pathToFileURL(path.join(REPO_ROOT, 'src', 'lib', 'site-clock.ts')).href;
const layoutComponentPath = pathToFileURL(path.join(REPO_ROOT, 'src', 'routes', '+layout.svelte')).href;
const clockHostSource = `<script>
  import { setSiteClock } from ${JSON.stringify(siteClockPath)};
  let { getClock, Child, childProps } = $props();
  setSiteClock(getClock());
</script>
<Child {...childProps} />
`;
const clockReaderSource = `<script>
  import { getSiteClock } from ${JSON.stringify(siteClockPath)};
  const readClock = getSiteClock();
</script>
<div data-bdd-child="true" data-bdd-clock={readClock().toISOString()}>Содержимое</div>
`;
const layoutClockHostSource = `<script>
  import LayoutPage from ${JSON.stringify(layoutComponentPath)};
  import ClockReader from ${JSON.stringify(CLOCK_READER_URL)};
  let { data } = $props();
</script>
<LayoutPage {data}><ClockReader /></LayoutPage>
`;

const iconStubSource = `<svg data-lucide-stub="true" aria-hidden="true"></svg>`;

function compileClientWithSourceMap(source: string, filename: string): string {
  const { js } = compile(source, { filename, generate: 'client' });
  const encodedMap = Buffer.from(JSON.stringify(js.map), 'utf8').toString('base64');
  return `${js.code}\n//# sourceMappingURL=data:application/json;base64,${encodedMap}`;
}

let leafletTileListeners: Record<'tileerror' | 'tileload', Array<() => void>> = {
  tileerror: [],
  tileload: [],
};
let leafletMarkerClickListeners: Array<() => void> = [];
let leafletObserverCallback: ((entries: Array<{ isIntersecting: boolean }>) => void) | null = null;
let leafletDestroyedCount = 0;
let leafletFitBoundsCount = 0;
let leafletFlyToCount = 0;
let leafletLoadCalls = 0;

function createMockLeafletModule(): LeafletLike {
  leafletLoadCalls += 1;
  return {
    map(): LeafletMapLike {
      return {
        setView() {},
        flyTo() {
          leafletFlyToCount += 1;
        },
        fitBounds() {
          leafletFitBoundsCount += 1;
        },
        remove() {
          leafletDestroyedCount += 1;
        },
      };
    },
    tileLayer(): LeafletTileLayerLike {
      const layer: LeafletTileLayerLike = {
        addTo() {
          return layer;
        },
        on(event, handler) {
          leafletTileListeners[event].push(handler);
        },
      };
      return layer;
    },
    marker(): LeafletMarkerLike {
      const marker: LeafletMarkerLike = {
        addTo() {
          return marker;
        },
        bindTooltip() {},
        on(_event, handler) {
          leafletMarkerClickListeners.push(handler);
        },
        setIcon() {},
        setZIndexOffset() {},
      };
      return marker;
    },
    divIcon(opts) {
      return opts;
    },
    latLngBounds(latlngs) {
      return { latlngs };
    },
  };
}

let hooksRegistered = false;
function ensureHooks(): void {
  if (hooksRegistered) return;
  hooksRegistered = true;

  registerHooks({
    resolve(specifier, context, next) {
      if (specifier === '$app/state' || specifier === MOCK_APP_STATE_URL) {
        return { url: MOCK_APP_STATE_URL, shortCircuit: true };
      }
      if (specifier === '@lucide/svelte' || specifier === MOCK_LUCIDE_URL) {
        return { url: MOCK_LUCIDE_URL, shortCircuit: true };
      }
      if (specifier === 'leaflet') {
        return { url: MOCK_LEAFLET_URL, shortCircuit: true };
      }
      if (specifier === CLOCK_HOST_URL) {
        return { url: CLOCK_HOST_URL, shortCircuit: true };
      }
      if (specifier === CLOCK_READER_URL) {
        return { url: CLOCK_READER_URL, shortCircuit: true };
      }
      if (specifier === LAYOUT_CLOCK_HOST_URL) {
        return { url: LAYOUT_CLOCK_HOST_URL, shortCircuit: true };
      }
      if (specifier.endsWith('.css')) {
        return { url: MOCK_CSS_URL, shortCircuit: true };
      }
      if (specifier.endsWith('?url')) {
        return {
          url: `mock://asset-url/${encodeURIComponent(specifier)}`,
          shortCircuit: true,
        };
      }
      if (
        (specifier.startsWith('./') || specifier.startsWith('../')) &&
        context.parentURL?.startsWith('file://') &&
        context.parentURL.endsWith('.svelte') &&
        path.extname(specifier) === ''
      ) {
        const parentPath = fileURLToPath(context.parentURL);
        const base = path.resolve(path.dirname(parentPath), specifier);
        for (const candidate of [`${base}.ts`, path.join(base, 'index.ts')]) {
          if (existsSync(candidate)) {
            return { url: pathToFileURL(candidate).href, shortCircuit: true };
          }
        }
      }
      return next(specifier, context);
    },
    load(url, context, next) {
      if (url === MOCK_APP_STATE_URL) {
        return {
          format: 'module',
          source: `
import { createSubscriber } from 'svelte/reactivity';
let currentUrl = new URL('https://gantclub.ee/');
let currentStatus = 404;
let currentError = { message: 'Страница не найдена' };
let notify = () => {};
const subscribe = createSubscriber((update) => {
  notify = update;
  return () => { notify = () => {}; };
});
export const page = {
  get url() { subscribe(); return currentUrl; },
  get status() { subscribe(); return currentStatus; },
  get error() { subscribe(); return currentError; },
};
export function setAppPage(next) {
  if (next.url !== undefined) currentUrl = new URL(next.url, 'https://gantclub.ee/');
  if (next.status !== undefined) currentStatus = next.status;
  if ('error' in next) currentError = next.error;
  notify();
}
`,
          shortCircuit: true,
        };
      }
      if (url === MOCK_LUCIDE_URL) {
        const compiledStub = compile(iconStubSource, {
          filename: 'lucide-stub.svelte',
          generate: 'client',
        }).js.code;
        const exportsCode = LUCIDE_EXPORTS.map((name) => `export const ${name} = StubIcon;`).join('\n');
        return {
          format: 'module',
          source: `${compiledStub.replace(/export default function\s+\w+/, 'function StubIcon')}
${exportsCode}
`,
          shortCircuit: true,
        };
      }
      if (url === MOCK_LEAFLET_URL) {
        return {
          format: 'module',
          source: `
const ref = globalThis.__gantLeafletFactory;
export default new Proxy({}, {
  get(_target, prop) {
    return (...args) => ref()[prop](...args);
  },
});
`,
          shortCircuit: true,
        };
      }
      if (url === CLOCK_HOST_URL) {
        return {
          format: 'module',
          source: compile(clockHostSource, { filename: 'clock-host.svelte', generate: 'client' }).js.code,
          shortCircuit: true,
        };
      }
      if (url === CLOCK_READER_URL) {
        return {
          format: 'module',
          source: compile(clockReaderSource, { filename: 'clock-reader.svelte', generate: 'client' }).js.code,
          shortCircuit: true,
        };
      }
      if (url === LAYOUT_CLOCK_HOST_URL) {
        return {
          format: 'module',
          source: compile(layoutClockHostSource, { filename: 'layout-clock-host.svelte', generate: 'client' }).js.code,
          shortCircuit: true,
        };
      }
      if (url === MOCK_CSS_URL) {
        return { format: 'module', source: 'export default {};', shortCircuit: true };
      }
      if (url.startsWith('mock://asset-url/')) {
        return { format: 'module', source: 'export default "/assets/mock.woff2";', shortCircuit: true };
      }
      if (url.startsWith('file://') && url.endsWith('.svelte')) {
        const filename = fileURLToPath(url);
        return {
          format: 'module',
          source: compileClientWithSourceMap(readFileSync(filename, 'utf8'), filename),
          shortCircuit: true,
        };
      }
      return next(url, context);
    },
  });
}

(globalThis as Record<string, unknown>).__gantLeafletFactory = createMockLeafletModule;

let appStateApi: {
  setAppPage(next: { url?: string; status?: number; error?: { message: string } | null }): void;
} | null = null;
let ClockHostComponent: unknown = null;
let LayoutClockHostComponent: unknown = null;

async function ensureBootstrapped(): Promise<void> {
  ensureHooks();
  if (!appStateApi) {
    appStateApi = (await import(MOCK_APP_STATE_URL)) as {
      setAppPage(next: { url?: string; status?: number; error?: { message: string } | null }): void;
    };
  }
  if (!ClockHostComponent) {
    const mod = (await import(CLOCK_HOST_URL)) as { default: unknown };
    ClockHostComponent = mod.default;
  }
  if (!LayoutClockHostComponent) {
    const mod = (await import(LAYOUT_CLOCK_HOST_URL)) as { default: unknown };
    LayoutClockHostComponent = mod.default;
  }
}

function createMock2DContext(calls: RecordedCanvasCall[]): CanvasRenderingContext2D {
  const grad = { addColorStop: () => {} };
  return new Proxy(
    {},
    {
      get(_target, prop) {
        if (prop === 'createRadialGradient') {
          return () => {
            calls.push({ op: 'createRadialGradient' });
            return grad;
          };
        }
        return () => {
          calls.push({ op: String(prop) });
        };
      },
      set() {
        return true;
      },
    },
  ) as unknown as CanvasRenderingContext2D;
}

export async function createDomHarness(): Promise<DomHarness> {
  await ensureBootstrapped();

  // Clear DOM root and reset head & documentElement state
  domDoc.head.replaceChildren();
  domDoc.body.replaceChildren();
  domDoc.documentElement.className = '';
  const mountTarget = domDoc.createElement('div');
  mountTarget.id = 'bdd-root';
  domDoc.body.appendChild(mountTarget);

  const canvasCalls: RecordedCanvasCall[] = [];
  const locationActions: Array<{ kind: 'assign' | 'replace' | 'reload'; url?: string }> = [];
  const confirmPrompts: string[] = [];
  const clipboardWrites: string[] = [];
  const mountedHandles: Array<Record<string, unknown>> = [];
  let hiddenFlag = false;
  let canvasNullFlag = false;
  let nextRafId = 1;
  const rafQueue = new Map<number, FrameRequestCallback>();
  let nextIdleId = 1;
  const idleCallbacks = new Map<number, () => void>();
  let testClockDate = new Date('2026-12-24T20:00:00+02:00');
  let idleSupported = true;

  const mediaControllers = new Map<string, MediaQueryController>();
  const getMediaController = (query: string): MediaQueryController => {
    let ctrl = mediaControllers.get(query);
    if (!ctrl) {
      ctrl = { query, matches: false, listeners: new Set() };
      mediaControllers.set(query, ctrl);
    }
    return ctrl;
  };

  Object.defineProperty(domDoc, 'hidden', {
    configurable: true,
    get: () => hiddenFlag,
  });

  Object.defineProperty(domWindow, 'matchMedia', {
    configurable: true,
    writable: true,
    value: (query: string) => {
      const ctrl = getMediaController(query);
      return {
        get matches() {
          return ctrl.matches;
        },
        media: query,
        addEventListener: (_type: string, fn: (e: MediaQueryListEvent) => void) => {
          ctrl.listeners.add(fn);
        },
        removeEventListener: (_type: string, fn: (e: MediaQueryListEvent) => void) => {
          ctrl.listeners.delete(fn);
        },
      };
    },
  });

  Object.defineProperty(domWindow, 'requestAnimationFrame', {
    configurable: true,
    writable: true,
    value: (cb: FrameRequestCallback) => {
      const id = nextRafId++;
      rafQueue.set(id, cb);
      return id;
    },
  });
  Object.defineProperty(domWindow, 'cancelAnimationFrame', {
    configurable: true,
    writable: true,
    value: (id: number) => {
      rafQueue.delete(id);
    },
  });

  const applyIdleApi = (supported: boolean) => {
    idleSupported = supported;
    if (supported) {
      Object.defineProperty(domWindow, 'requestIdleCallback', {
        configurable: true,
        writable: true,
        value: (cb: () => void) => {
          const id = nextIdleId++;
          idleCallbacks.set(id, cb);
          return id;
        },
      });
      Object.defineProperty(domWindow, 'cancelIdleCallback', {
        configurable: true,
        writable: true,
        value: (id: number) => {
          idleCallbacks.delete(id);
        },
      });
    } else {
      delete (domWindow as unknown as Record<string, unknown>).requestIdleCallback;
      delete (domWindow as unknown as Record<string, unknown>).cancelIdleCallback;
    }
  };
  applyIdleApi(true);

  const mock2d = createMock2DContext(canvasCalls);
  Object.defineProperty(domWindow.HTMLCanvasElement.prototype, 'getContext', {
    configurable: true,
    writable: true,
    value: () => (canvasNullFlag ? null : mock2d),
  });

  const locFacade = {
    href: 'https://gantclub.ee/',
    pathname: '/',
    search: '',
    hash: '',
    assign: (url: string) => {
      locationActions.push({ kind: 'assign', url });
    },
    replace: (url: string) => {
      locationActions.push({ kind: 'replace', url });
    },
    reload: () => {
      locationActions.push({ kind: 'reload' });
    },
  };

  Object.defineProperty(domWindow, 'location', {
    configurable: true,
    get: () => locFacade,
  });
  Object.defineProperty(globalThis, 'location', {
    configurable: true,
    get: () => locFacade,
  });

  const harness: DomHarness = {
    window: domWindow,
    document: domDoc as unknown as Document,
    mountTarget: mountTarget as unknown as HTMLElement,
    canvasCalls,
    locationActions,
    confirmPrompts,
    confirmResult: true,
    clipboardWrites,
    fetchHandler: async () => new Response(JSON.stringify({}), { status: 200 }),
    setUrl(url: string) {
      const parsed = new URL(url, 'https://gantclub.ee/');
      locFacade.href = parsed.href;
      locFacade.pathname = parsed.pathname;
      locFacade.search = parsed.search;
      locFacade.hash = parsed.hash;
      domWindow.happyDOM.setURL(parsed.href);
      appStateApi?.setAppPage({ url: parsed.href });
    },
    setAppState(next) {
      if (next.url !== undefined) {
        this.setUrl(next.url);
      }
      appStateApi?.setAppPage(next);
    },
    setTestClock(date: Date) {
      testClockDate = date;
    },
    setDocumentHidden(hidden: boolean) {
      hiddenFlag = hidden;
    },
    setReducedMotion(matches: boolean) {
      const ctrl = getMediaController('(prefers-reduced-motion: reduce)');
      ctrl.matches = matches;
      const evt = { matches, media: ctrl.query } as MediaQueryListEvent;
      for (const listener of ctrl.listeners) listener(evt);
    },
    setDesktopMedia(matches: boolean) {
      const ctrl = getMediaController('(min-width: 1080px)');
      ctrl.matches = matches;
      const evt = { matches, media: ctrl.query } as MediaQueryListEvent;
      for (const listener of ctrl.listeners) listener(evt);
    },
    setCanvasContextNull(isNull: boolean) {
      canvasNullFlag = isNull;
    },
    setIdleCallbackSupported(supported: boolean) {
      applyIdleApi(supported);
    },
    setInnerSize(width: number, height: number, dpr = 1) {
      Object.defineProperty(domWindow, 'innerWidth', { configurable: true, writable: true, value: width });
      Object.defineProperty(domWindow, 'innerHeight', { configurable: true, writable: true, value: height });
      Object.defineProperty(domWindow, 'devicePixelRatio', { configurable: true, writable: true, value: dpr });
    },
    flushRaf(timeMs: number) {
      const entries = [...rafQueue.entries()];
      rafQueue.clear();
      for (const [, cb] of entries) {
        cb(timeMs);
      }
    },
    rafCount() {
      return rafQueue.size;
    },
    mount(Component, props) {
      const handle = mount(Component as Parameters<typeof mount>[0], {
        target: mountTarget as unknown as Element,
        props,
      });
      flushSync();
      mountedHandles.push(handle);
      return {
        unmount: () => {
          void unmount(handle);
          flushSync();
        },
      };
    },
    mountWithClock(Component, props) {
      const handle = mount(ClockHostComponent as Parameters<typeof mount>[0], {
        target: mountTarget as unknown as Element,
        props: {
          getClock: () => () => testClockDate,
          Child: Component,
          childProps: props,
        },
      });
      flushSync();
      mountedHandles.push(handle);
      return {
        unmount: () => {
          void unmount(handle);
          flushSync();
        },
      };
    },
    mountLayoutWithClockReader(data) {
      const handle = mount(LayoutClockHostComponent as Parameters<typeof mount>[0], {
        target: mountTarget as unknown as Element,
        props: { data },
      });
      flushSync();
      mountedHandles.push(handle);
      return {
        unmount: () => {
          void unmount(handle);
          flushSync();
        },
      };
    },
    cleanup() {
      while (mountedHandles.length > 0) {
        const handle = mountedHandles.pop();
        if (handle) {
          void unmount(handle);
        }
      }
      flushSync();
      if (idleSupported) {
        for (const [, cb] of idleCallbacks) cb();
        idleCallbacks.clear();
      }
      rafQueue.clear();
      domDoc.documentElement.className = '';
      domWindow.localStorage.clear();
      domDoc.body.replaceChildren();
      this.leaflet.resetAllMocks();
    },
    leaflet: {
      get loadCalls() {
        return leafletLoadCalls;
      },
      resetAllMocks() {
        leafletTileListeners = { tileerror: [], tileload: [] };
        leafletMarkerClickListeners = [];
        leafletObserverCallback = null;
        leafletDestroyedCount = 0;
        leafletFitBoundsCount = 0;
        leafletFlyToCount = 0;
        leafletLoadCalls = 0;
      },
      fireTileError() {
        for (const fn of leafletTileListeners.tileerror) fn();
      },
      fireTileLoad() {
        for (const fn of leafletTileListeners.tileload) fn();
      },
      triggerMarkerClick(index = 0) {
        leafletMarkerClickListeners[index]?.();
      },
      triggerIntersection(intersecting = true) {
        leafletObserverCallback?.([{ isIntersecting: intersecting }]);
      },
      getDestroyedCount() {
        return leafletDestroyedCount;
      },
      getFitBoundsCount() {
        return leafletFitBoundsCount;
      },
      getFlyToCount() {
        return leafletFlyToCount;
      },
    },
  };

  Object.defineProperty(globalThis, 'fetch', {
    configurable: true,
    writable: true,
    value: (input: RequestInfo | URL, init?: RequestInit) => harness.fetchHandler(input, init),
  });
  Object.defineProperty(domWindow, 'fetch', {
    configurable: true,
    writable: true,
    value: (input: RequestInfo | URL, init?: RequestInit) => harness.fetchHandler(input, init),
  });

  Object.defineProperty(globalThis, 'confirm', {
    configurable: true,
    writable: true,
    value: (msg: string) => {
      confirmPrompts.push(msg);
      return harness.confirmResult;
    },
  });
  Object.defineProperty(domWindow, 'confirm', {
    configurable: true,
    writable: true,
    value: (msg: string) => {
      confirmPrompts.push(msg);
      return harness.confirmResult;
    },
  });

  Object.defineProperty(domWindow.navigator, 'clipboard', {
    configurable: true,
    writable: true,
    value: {
      writeText: async (text: string) => {
        clipboardWrites.push(text);
      },
    },
  });

  class MockIntersectionObserver {
    constructor(cb: (entries: Array<{ isIntersecting: boolean }>) => void) {
      leafletObserverCallback = cb;
    }
    observe() {}
    disconnect() {}
  }

  Object.defineProperty(domWindow, 'IntersectionObserver', {
    configurable: true,
    writable: true,
    value: MockIntersectionObserver,
  });

  harness.setInnerSize(1280, 900, 1);
  harness.setUrl('https://gantclub.ee/');
  harness.setDocumentHidden(false);
  harness.setCanvasContextNull(false);
  domWindow.localStorage.clear();
  return harness;
}

export async function loadSvelteComponent(relativePathFromRoot: string): Promise<unknown> {
  await ensureBootstrapped();
  const abs = path.join(REPO_ROOT, relativePathFromRoot);
  const mod = (await import(pathToFileURL(abs).href)) as { default: unknown };
  return mod.default;
}

export { flushSync, tick };
