export const METRICS_ENDPOINT = '/api/member/metrics';

export type MetricEventKind =
  | 'pageview'
  | 'ticket_click'
  | 'telegram_click'
  | 'calendar_click'
  | 'map_click';

export interface SiteMetricPayload {
  kind: MetricEventKind;
  path: string;
  target?: string;
}

export interface MetricsTransportEnv {
  sendBeacon?: (url: string, data?: BodyInit | null) => boolean;
  fetch?: typeof globalThis.fetch;
  webdriver?: boolean;
}

export function normalizeTrackedPath(pathname: string): string | null {
  const trimmed = pathname.trim();
  const clean = trimmed.split(/[?#]/, 1)[0];
  if (!clean || !clean.startsWith('/')) return null;
  if (clean === '/admin' || clean.startsWith('/admin/')) return null;
  if (clean === '/' || clean.endsWith('/')) return clean;
  return `${clean}/`;
}

export function classifyLinkClick(
  href: string,
): { kind: MetricEventKind; target: string } | null {
  const trimmed = href.trim();
  if (!trimmed) return null;
  if (trimmed.startsWith('data:text/calendar')) {
    return { kind: 'calendar_click', target: 'ics-download' };
  }
  if (trimmed.toLowerCase().startsWith('webcal://')) {
    return { kind: 'calendar_click', target: 'webcal-subscribe' };
  }
  let parsed: URL;
  try {
    parsed = new URL(trimmed, 'https://gantclub.ee');
  } catch {
    return null;
  }
  const host = parsed.hostname.toLowerCase();
  if (host === 'fienta.com' || host.endsWith('.fienta.com')) {
    return { kind: 'ticket_click', target: `https://fienta.com${parsed.pathname}` };
  }
  if (host === 't.me' || host.endsWith('.t.me')) {
    return { kind: 'telegram_click', target: `https://t.me${parsed.pathname}` };
  }
  if (
    host === 'calendar.google.com' ||
    host === 'outlook.live.com' ||
    parsed.pathname.toLowerCase().endsWith('.ics')
  ) {
    return { kind: 'calendar_click', target: `https://${host}` };
  }
  if (
    host === 'maps.google.com' ||
    ((host === 'google.com' || host === 'www.google.com') &&
      parsed.pathname.startsWith('/maps'))
  ) {
    return { kind: 'map_click', target: 'https://maps.google.com' };
  }
  return null;
}

export function sendSiteMetric(
  payload: SiteMetricPayload,
  env?: MetricsTransportEnv,
): void {
  const isWebdriver =
    env && 'webdriver' in env
      ? Boolean(env.webdriver)
      : typeof navigator !== 'undefined' && navigator.webdriver === true;
  if (isWebdriver) return;

  const body = JSON.stringify(payload);
  const beaconFn =
    env && 'sendBeacon' in env
      ? env.sendBeacon
      : typeof navigator !== 'undefined' && typeof navigator.sendBeacon === 'function'
        ? navigator.sendBeacon.bind(navigator)
        : undefined;

  if (beaconFn) {
    const blob = new Blob([body], { type: 'application/json' });
    if (beaconFn(METRICS_ENDPOINT, blob)) {
      return;
    }
  }

  const fetchFn =
    env && 'fetch' in env
      ? env.fetch
      : typeof globalThis.fetch === 'function'
        ? globalThis.fetch
        : undefined;
  if (!fetchFn) return;

  Promise.resolve(
    fetchFn(METRICS_ENDPOINT, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body,
      keepalive: true,
    }),
  ).catch(() => {});
}

export function createPageviewTracker(
  send: (payload: SiteMetricPayload) => void = sendSiteMetric,
): (pathname: string) => boolean {
  let lastPath: string | null = null;
  return (pathname: string) => {
    const normalized = normalizeTrackedPath(pathname);
    if (!normalized || normalized === lastPath) return false;
    lastPath = normalized;
    send({ kind: 'pageview', path: normalized });
    return true;
  };
}

export function installClickMetrics(
  doc: Document,
  getPath: () => string = () => doc.defaultView?.location?.pathname ?? '/',
  send: (payload: SiteMetricPayload) => void = sendSiteMetric,
): () => void {
  const onClick = (event: Event) => {
    const target = event.target as { closest?: (selector: string) => Element | null } | null;
    const anchor = target?.closest?.('a[href]');
    const href = anchor?.getAttribute('href');
    if (!href) return;
    const classified = classifyLinkClick(href);
    const pagePath = normalizeTrackedPath(getPath());
    if (!classified || !pagePath) return;
    send({
      kind: classified.kind,
      path: pagePath,
      target: classified.target,
    });
  };
  doc.addEventListener('click', onClick, true);
  return () => doc.removeEventListener('click', onClick, true);
}
