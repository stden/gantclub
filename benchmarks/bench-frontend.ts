import assert from 'node:assert/strict';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { dirname, extname, resolve as resolvePath } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { compile } from 'svelte/compiler';
import { render } from 'svelte/server';
import { buildLlmsFullTxt, buildRssXml } from '../src/lib/ai-feeds.ts';
import {
  normalizeArticleRecords,
  parseArticleBlocks,
  validateArticles,
  type ArticleRecord,
} from '../src/lib/articles.ts';
import { buildEventIcs, buildGoogleCalendarUrl } from '../src/lib/calendar.ts';
import {
  buildClubVenues,
  formatEventDate,
  formatEventTime,
  getEventDateParts,
  getEventStatus,
  getVenueLabel,
  groupEventsByTopic,
  normalizeEventRecords,
  sortEventsChronologically,
  tallinnCalendarDay,
  toTallinnIsoDateTime,
  validateEvents,
  type EventRecord,
} from '../src/lib/events.ts';
import {
  buildGarlandBulbs,
  buildGarlandCordPath,
  buildHangingOrnaments,
  buildPineNeedles,
  createSnowflakes,
  formatHolidayBadge,
  getHolidayPhase,
  stepSnowflakes,
} from '../src/lib/holiday-effects.ts';
import { isLoopbackOllamaUrl, normalizeOllamaResponses } from '../src/lib/ollama.ts';
import {
  absoluteUrl,
  articleListSchema,
  buildTicketUrl,
  eventSchema,
  homeAlternates,
  serializeJsonLd,
} from '../src/lib/site.ts';
import { buildSitemapXml } from '../src/lib/sitemap.ts';

interface SeedPayload {
  events: EventRecord[];
  articles: ArticleRecord[];
}

interface BenchmarkSpec {
  group: string;
  name: string;
  samples: number;
  opsPerSample: number;
  warmupOps: number;
  fn: () => number;
}

interface BenchmarkResult {
  group: string;
  name: string;
  iterations: number;
  meanUs: number;
  medianUs: number;
  p95Us: number;
  opsPerSec: number;
}

const VIRTUAL_APP_STATE = 'gant-bench://app/state';
const VIRTUAL_SITE_CLOCK = 'gant-bench://site-clock';
const VIRTUAL_EMPTY_CSS = 'gant-bench://empty.css';
const REPO_ROOT = resolvePath(dirname(fileURLToPath(import.meta.url)), '..');

function resolveExtensionlessRelative(specifier: string, parentURL?: string): string | null {
  if (!parentURL || (!specifier.startsWith('./') && !specifier.startsWith('../')) || extname(specifier)) {
    return null;
  }
  const basePath = resolvePath(dirname(fileURLToPath(parentURL)), specifier);
  for (const candidate of [`${basePath}.ts`, `${basePath}.js`, `${basePath}/index.ts`, `${basePath}/index.js`]) {
    if (existsSync(candidate) && statSync(candidate).isFile()) {
      return pathToFileURL(candidate).href;
    }
  }
  return null;
}

function registerSvelteSsrHooks(): void {
  registerHooks({
    resolve(specifier, context, nextResolve) {
      if (specifier === '$app/state') {
        return { url: VIRTUAL_APP_STATE, shortCircuit: true };
      }
      if (specifier.endsWith('/site-clock') || specifier.endsWith('/site-clock.ts')) {
        return { url: VIRTUAL_SITE_CLOCK, shortCircuit: true };
      }
      if (specifier.endsWith('.css')) {
        return { url: VIRTUAL_EMPTY_CSS, shortCircuit: true };
      }
      const resolvedRelative = resolveExtensionlessRelative(specifier, context.parentURL);
      if (resolvedRelative) {
        return { url: resolvedRelative, shortCircuit: true };
      }
      return nextResolve(specifier, context);
    },
    load(url, context, nextLoad) {
      if (url === VIRTUAL_APP_STATE) {
        return {
          format: 'module',
          shortCircuit: true,
          source: "export const page = { url: new URL('https://gantclub.ee/events/') };",
        };
      }
      if (url === VIRTUAL_SITE_CLOCK) {
        return {
          format: 'module',
          shortCircuit: true,
          source: "export const getSiteClock = () => () => new Date('2026-12-16T12:00:00Z');",
        };
      }
      if (url === VIRTUAL_EMPTY_CSS) {
        return {
          format: 'module',
          shortCircuit: true,
          source: 'export {};',
        };
      }
      if (url.startsWith('file:') && url.endsWith('.svelte')) {
        const filename = fileURLToPath(url);
        const source = readFileSync(filename, 'utf8');
        const compiled = compile(source, {
          filename,
          generate: 'server',
          css: 'injected',
        });
        return {
          format: 'module',
          shortCircuit: true,
          source: compiled.js.code,
        };
      }
      return nextLoad(url, context);
    },
  });
}

function percentile(sorted: readonly number[], p: number): number {
  if (sorted.length === 0) return 0;
  const idx = Math.min(sorted.length - 1, Math.floor((sorted.length - 1) * p));
  return sorted[idx];
}

function measure(spec: BenchmarkSpec): { result: BenchmarkResult; sink: number } {
  let sink = 0;
  for (let i = 0; i < spec.warmupOps; i += 1) {
    sink = (sink + spec.fn()) | 0;
  }

  const sampleUsPerOp: number[] = [];
  for (let s = 0; s < spec.samples; s += 1) {
    const startNs = process.hrtime.bigint();
    for (let i = 0; i < spec.opsPerSample; i += 1) {
      sink = (sink + spec.fn()) | 0;
    }
    const elapsedNs = Number(process.hrtime.bigint() - startNs);
    sampleUsPerOp.push(elapsedNs / 1000 / spec.opsPerSample);
  }

  const sorted = [...sampleUsPerOp].sort((a, b) => a - b);
  const sum = sampleUsPerOp.reduce((acc, value) => acc + value, 0);
  const meanUs = sum / sampleUsPerOp.length;
  const medianUs = percentile(sorted, 0.5);
  const p95Us = percentile(sorted, 0.95);
  const opsPerSec = meanUs > 0 ? 1_000_000 / meanUs : 0;

  return {
    sink,
    result: {
      group: spec.group,
      name: spec.name,
      iterations: spec.samples * spec.opsPerSample,
      meanUs,
      medianUs,
      p95Us,
      opsPerSec,
    },
  };
}

function formatUs(value: number): string {
  if (value >= 1000) return `${(value / 1000).toFixed(2)} ms`;
  if (value >= 100) return `${value.toFixed(1)} us`;
  return `${value.toFixed(2)} us`;
}

function formatOps(ops: number): string {
  return Math.round(ops).toLocaleString('en-US');
}

function printMarkdown(results: readonly BenchmarkResult[], quick: boolean): void {
  const lines = [
    `### Frontend & Svelte 5 SSR Benchmarks (Node ${process.version}, ${quick ? 'quick' : 'standard'})`,
    '',
    '| Group | Benchmark | Iterations | Mean | Median | P95 | Throughput (ops/s) |',
    '| --- | --- | ---: | ---: | ---: | ---: | ---: |',
    ...results.map(
      (r) =>
        `| ${r.group} | \`${r.name}\` | ${r.iterations} | ${formatUs(r.meanUs)} | ${formatUs(r.medianUs)} | ${formatUs(r.p95Us)} | ${formatOps(r.opsPerSec)} |`,
    ),
    '',
  ];
  process.stdout.write(`${lines.join('\n')}\n`);
}

function printTable(results: readonly BenchmarkResult[], quick: boolean): void {
  const header = `GANT Club Frontend Benchmarks — Node ${process.version} (${quick ? 'quick' : 'standard'})`;
  const rows = results.map((r) => ({
    group: r.group,
    name: r.name,
    iters: String(r.iterations),
    mean: formatUs(r.meanUs),
    median: formatUs(r.medianUs),
    p95: formatUs(r.p95Us),
    ops: formatOps(r.opsPerSec),
  }));
  const widths = {
    group: Math.max(5, ...rows.map((r) => r.group.length)),
    name: Math.max(9, ...rows.map((r) => r.name.length)),
    iters: Math.max(5, ...rows.map((r) => r.iters.length)),
    mean: Math.max(4, ...rows.map((r) => r.mean.length)),
    median: Math.max(6, ...rows.map((r) => r.median.length)),
    p95: Math.max(3, ...rows.map((r) => r.p95.length)),
    ops: Math.max(5, ...rows.map((r) => r.ops.length)),
  };
  const padL = (s: string, w: number) => s.padStart(w, ' ');
  const padR = (s: string, w: number) => s.padEnd(w, ' ');
  const line = [
    padR('Group', widths.group),
    padR('Benchmark', widths.name),
    padL('Iters', widths.iters),
    padL('Mean', widths.mean),
    padL('Median', widths.median),
    padL('P95', widths.p95),
    padL('Ops/s', widths.ops),
  ].join('  ');

  process.stdout.write(`${header}\n${line}\n${'-'.repeat(line.length)}\n`);
  for (const r of rows) {
    process.stdout.write(
      `${[
        padR(r.group, widths.group),
        padR(r.name, widths.name),
        padL(r.iters, widths.iters),
        padL(r.mean, widths.mean),
        padL(r.median, widths.median),
        padL(r.p95, widths.p95),
        padL(r.ops, widths.ops),
      ].join('  ')}\n`,
    );
  }
}

async function main(): Promise<void> {
  const args = new Set(process.argv.slice(2));
  const quick = args.has('--quick');
  const markdown = args.has('--markdown');
  const jsonOut = args.has('--json');

  registerSvelteSsrHooks();

  const [
    { default: PageMeta },
    { default: EventCard },
    { default: SiteHeader },
    { default: AboutPage },
    { default: SiteFooter },
    { default: Breadcrumbs },
    { default: Wordmark },
    { default: NewsArticlePage },
    { default: LocalizedEventsPage },
    { default: HolidayEffects },
  ] = await Promise.all([
    import('../src/lib/components/PageMeta.svelte'),
    import('../src/lib/components/EventCard.svelte'),
    import('../src/lib/components/SiteHeader.svelte'),
    import('../src/routes/about/+page.svelte'),
    import('../src/lib/components/SiteFooter.svelte'),
    import('../src/lib/components/Breadcrumbs.svelte'),
    import('../src/lib/components/Wordmark.svelte'),
    import('../src/routes/news/[slug]/+page.svelte'),
    import('../src/lib/components/LocalizedEventsPage.svelte'),
    import('../src/lib/components/HolidayEffects.svelte'),
  ]);

  const seedRaw = readFileSync(resolvePath(REPO_ROOT, 'db/seed.json'), 'utf8');
  const seed = JSON.parse(seedRaw) as SeedPayload;
  const now = new Date('2026-12-16T12:00:00Z');
  const events = normalizeEventRecords(seed.events);
  const articles = normalizeArticleRecords(seed.articles, 'ru');
  const sampleEvent = events[events.length - 1];
  assert.ok(sampleEvent, 'seed.json must contain at least one event');
  assert.ok(articles.length > 0, 'seed.json must contain at least one article');

  const sampleSchema = eventSchema(sampleEvent, now);
  const sampleGuideArticle =
    articles.find((article) => article.slug === 'modern-web-and-gantclub-stack') ?? articles[0];
  const holidayNow = new Date('2026-12-24T18:00:00+02:00');
  const ollamaTags = {
    models: [
      {
        name: 'qwen2.5:7b',
        size: 4_700_000_000,
        modified_at: '2026-12-20T10:00:00Z',
        details: { family: 'qwen2', parameter_size: '7.6B', quantization_level: 'Q4_K_M' },
        capabilities: ['completion', 'tools'],
      },
      {
        name: 'gemma3:4b',
        size: 3_350_000_000,
        modified_at: '2026-12-19T10:00:00Z',
        details: { family: 'gemma3', parameter_size: '4.3B', quantization_level: 'Q4_K_M' },
        capabilities: ['completion', 'vision'],
      },
      {
        name: 'remote-proxy:latest',
        size: 0,
        remote_host: 'https://cloud.example.invalid',
      },
    ],
  };
  const ollamaPs = {
    models: [{ name: 'qwen2.5:7b', size_vram: 4_900_000_000, context_length: 8192, runner: 'llama' }],
  };

  const pureSamples = quick ? 8 : 30;
  const pureOps = quick ? 15 : 80;
  const feedSamples = quick ? 8 : 25;
  const feedOps = quick ? 10 : 40;
  const ssrSamples = quick ? 6 : 20;
  const ssrOps = quick ? 5 : 20;

  const specs: BenchmarkSpec[] = [
    {
      group: 'events',
      name: 'normalizeEventRecords',
      samples: pureSamples,
      opsPerSample: pureOps,
      warmupOps: quick ? 10 : 100,
      fn: () => normalizeEventRecords(seed.events).length,
    },
    {
      group: 'events',
      name: 'validateEvents',
      samples: pureSamples,
      opsPerSample: pureOps,
      warmupOps: quick ? 10 : 100,
      fn: () => {
        validateEvents(events);
        return events.length;
      },
    },
    {
      group: 'events',
      name: 'sortEventsChronologically',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => sortEventsChronologically(events).length,
    },
    {
      group: 'events',
      name: 'getEventStatus_all',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => {
        let count = 0;
        for (const ev of events) {
          count += getEventStatus(ev, now).length;
        }
        return count;
      },
    },
    {
      group: 'events',
      name: 'toTallinnIsoDateTime',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => toTallinnIsoDateTime('2026-07-15', '18:30:45').length,
    },
    {
      group: 'events',
      name: 'tallinnCalendarDay',
      samples: pureSamples,
      opsPerSample: pureOps * 4,
      warmupOps: quick ? 20 : 300,
      fn: () => tallinnCalendarDay(now).length,
    },
    {
      group: 'events',
      name: 'formatEventDate_all',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => {
        let count = 0;
        for (const ev of events) {
          count += formatEventDate(ev, true).length;
        }
        return count;
      },
    },
    {
      group: 'events',
      name: 'formatEventTime_all',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => {
        let count = 0;
        for (const ev of events) {
          count += formatEventTime(ev).length;
        }
        return count;
      },
    },
    {
      group: 'events',
      name: 'getEventDateParts_all',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => {
        let count = 0;
        for (const ev of events) {
          const parts = getEventDateParts(ev);
          count += parts.day.length + parts.month.length + parts.year.length;
        }
        return count;
      },
    },
    {
      group: 'events',
      name: 'buildClubVenues',
      samples: pureSamples,
      opsPerSample: pureOps,
      warmupOps: quick ? 10 : 100,
      fn: () => buildClubVenues(events, now).length,
    },
    {
      group: 'calendar',
      name: 'buildEventIcs',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => buildEventIcs(sampleEvent).length,
    },
    {
      group: 'calendar',
      name: 'buildGoogleCalendarUrl',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => buildGoogleCalendarUrl(sampleEvent).length,
    },
    {
      group: 'site',
      name: 'absoluteUrl',
      samples: pureSamples,
      opsPerSample: pureOps * 4,
      warmupOps: quick ? 20 : 300,
      fn: () => absoluteUrl('/events/love-market/').length,
    },
    {
      group: 'site',
      name: 'buildTicketUrl',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => buildTicketUrl('https://fienta.com/et/talk?ticket=42', sampleEvent.slug).length,
    },
    {
      group: 'articles',
      name: 'normalizeArticleRecords',
      samples: pureSamples,
      opsPerSample: pureOps,
      warmupOps: quick ? 10 : 100,
      fn: () => normalizeArticleRecords(seed.articles, 'ru').length,
    },
    {
      group: 'articles',
      name: 'validateArticles',
      samples: pureSamples,
      opsPerSample: pureOps,
      warmupOps: quick ? 10 : 100,
      fn: () => {
        validateArticles(seed.articles);
        return seed.articles.length;
      },
    },
    {
      group: 'seo-feeds',
      name: 'buildSitemapXml',
      samples: feedSamples,
      opsPerSample: feedOps,
      warmupOps: quick ? 8 : 60,
      fn: () => buildSitemapXml(events, now, articles).length,
    },
    {
      group: 'seo-feeds',
      name: 'buildRssXml',
      samples: feedSamples,
      opsPerSample: feedOps,
      warmupOps: quick ? 8 : 60,
      fn: () => buildRssXml(events, now, articles).length,
    },
    {
      group: 'seo-feeds',
      name: 'buildLlmsFullTxt',
      samples: feedSamples,
      opsPerSample: feedOps,
      warmupOps: quick ? 8 : 60,
      fn: () => buildLlmsFullTxt(events, now, articles).length,
    },
    {
      group: 'json-ld',
      name: 'eventSchema',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => eventSchema(sampleEvent, now).name.length,
    },
    {
      group: 'json-ld',
      name: 'serializeJsonLd',
      samples: pureSamples,
      opsPerSample: pureOps * 4,
      warmupOps: quick ? 20 : 300,
      fn: () => serializeJsonLd(sampleSchema).length,
    },
    {
      group: 'json-ld',
      name: 'articleListSchema',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 20 : 200,
      fn: () => articleListSchema(articles).itemListElement.length,
    },
    {
      group: 'svelte-ssr',
      name: 'PageMeta',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 4 : 30,
      fn: () =>
        render(PageMeta, {
          props: {
            title: 'GANT Club — Дискуссионный клуб в Таллинне',
            description: sampleEvent.description,
            path: '/',
            alternates: homeAlternates,
            structuredData: sampleSchema,
          },
        }).head.length,
    },
    {
      group: 'svelte-ssr',
      name: 'EventCard',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 4 : 30,
      fn: () =>
        render(EventCard, {
          props: {
            event: sampleEvent,
            now,
            variant: 'standard',
          },
        }).body.length,
    },
    {
      group: 'svelte-ssr',
      name: 'SiteHeader',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 4 : 30,
      fn: () => render(SiteHeader).body.length,
    },
    {
      group: 'svelte-ssr',
      name: 'AboutPage',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 4 : 25,
      fn: () => render(AboutPage).body.length,
    },
    {
      group: 'svelte-ssr',
      name: 'SiteFooter',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 4 : 30,
      fn: () => render(SiteFooter).body.length,
    },
    {
      group: 'svelte-ssr',
      name: 'Breadcrumbs',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 4 : 30,
      fn: () =>
        render(Breadcrumbs, {
          props: {
            items: [
              { name: 'Главная', path: '/' },
              { name: 'Афиша', path: '/events/' },
              { name: sampleEvent.title, path: `/events/${sampleEvent.slug}/` },
            ],
          },
        }).body.length,
    },
    {
      group: 'svelte-ssr',
      name: 'Wordmark',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 4 : 30,
      fn: () => render(Wordmark).body.length,
    },
    {
      group: 'articles',
      name: 'parseArticleBlocks_all',
      samples: pureSamples,
      opsPerSample: pureOps,
      warmupOps: quick ? 5 : 40,
      fn: () => articles.reduce((sum, art) => sum + parseArticleBlocks(art.body).length, 0),
    },
    {
      group: 'events',
      name: 'getVenueLabel_all',
      samples: pureSamples,
      opsPerSample: pureOps * 2,
      warmupOps: quick ? 10 : 80,
      fn: () =>
        events.reduce((sum, ev) => sum + getVenueLabel(ev, 'ru').length + getVenueLabel(ev, 'en').length, 0),
    },
    {
      group: 'events',
      name: 'groupEventsByTopic',
      samples: pureSamples,
      opsPerSample: pureOps,
      warmupOps: quick ? 10 : 80,
      fn: () => groupEventsByTopic(events).length,
    },
    {
      group: 'holiday',
      name: 'buildHolidayScene',
      samples: pureSamples,
      opsPerSample: Math.max(2, Math.floor(pureOps / 2)),
      warmupOps: quick ? 3 : 20,
      fn: () => {
        const phase = getHolidayPhase(holidayNow);
        const badge = phase === 'off' ? '' : formatHolidayBadge('ru', phase, holidayNow);
        const cord = buildGarlandCordPath(48);
        const needles = buildPineNeedles(64);
        const bulbs = buildGarlandBulbs(20);
        const ornaments = buildHangingOrnaments(7);
        let seedVal = 17;
        const rng = () => {
          seedVal = (seedVal * 1_103_515_245 + 12_345) & 0x7fffffff;
          return seedVal / 0x7fffffff;
        };
        const flakes = createSnowflakes(48, 1280, 720, rng);
        stepSnowflakes(flakes, 1280, 720, 0.016, 1.0, 0.2);
        return badge.length + cord.length + needles.length + bulbs.length + ornaments.length + flakes.length;
      },
    },
    {
      group: 'ollama',
      name: 'normalizeOllamaResponses',
      samples: pureSamples,
      opsPerSample: pureOps,
      warmupOps: quick ? 10 : 80,
      fn: () => {
        const ok = isLoopbackOllamaUrl('http://127.0.0.1:11434') ? 1 : 0;
        const catalog = normalizeOllamaResponses(ollamaTags, ollamaPs);
        return ok + catalog.totalLocal + catalog.runningCount;
      },
    },
    {
      group: 'svelte-ssr',
      name: 'NewsArticlePage',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 3 : 15,
      fn: () => render(NewsArticlePage, { props: { data: { article: sampleGuideArticle } } }).body.length,
    },
    {
      group: 'svelte-ssr',
      name: 'LocalizedEventsPage',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 3 : 15,
      fn: () => render(LocalizedEventsPage, { props: { locale: 'en', events } }).body.length,
    },
    {
      group: 'svelte-ssr',
      name: 'HolidayEffects',
      samples: ssrSamples,
      opsPerSample: ssrOps,
      warmupOps: quick ? 3 : 15,
      fn: () => render(HolidayEffects, { props: { now: holidayNow, locale: 'ru' } }).body.length,
    },
  ];

  // Smoke-verify outputs before timing.
  assert.ok(buildSitemapXml(events, now, articles).includes('<urlset'));
  assert.ok(buildRssXml(events, now, articles).includes('<rss'));
  assert.ok(buildLlmsFullTxt(events, now, articles).includes('# GANT Club'));
  assert.ok(buildEventIcs(sampleEvent).includes('BEGIN:VCALENDAR'));
  assert.ok(buildGoogleCalendarUrl(sampleEvent).includes('calendar.google.com'));
  assert.ok(parseArticleBlocks(sampleGuideArticle.body).length > 0);
  assert.ok(groupEventsByTopic(events).length > 0);
  assert.ok(getVenueLabel(sampleEvent, 'ru').length > 0);
  assert.equal(normalizeOllamaResponses(ollamaTags, ollamaPs).totalLocal, 2);
  assert.ok(render(AboutPage).body.includes('GANT'));
  assert.ok(render(SiteFooter).body.includes('/sitemap/'));
  assert.ok(render(Breadcrumbs, { props: { items: [{ name: 'Главная', path: '/' }] } }).body.includes('breadcrumbs'));
  assert.ok(render(Wordmark).body.includes('Discussion Club'));
  assert.ok(render(NewsArticlePage, { props: { data: { article: sampleGuideArticle } } }).body.includes('article-toc'));
  assert.ok(render(LocalizedEventsPage, { props: { locale: 'en', events } }).body.includes('Upcoming Events'));
  assert.ok(render(HolidayEffects, { props: { now: holidayNow, locale: 'ru' } }).body.includes('holiday-layer'));

  let totalSink = 0;
  const results: BenchmarkResult[] = [];
  for (const spec of specs) {
    const { result, sink } = measure(spec);
    totalSink = (totalSink + sink) | 0;
    results.push(result);
  }
  assert.ok(Number.isInteger(totalSink));

  if (jsonOut) {
    process.stdout.write(
      `${JSON.stringify({ mode: quick ? 'quick' : 'standard', runtime: `node ${process.version}`, results }, null, 2)}\n`,
    );
  } else if (markdown) {
    printMarkdown(results, quick);
  } else {
    printTable(results, quick);
  }
}

await main();
