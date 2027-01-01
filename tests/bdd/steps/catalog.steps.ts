import assert from 'node:assert/strict';
import { buildLlmsFullTxt, buildRssXml } from '../../../src/lib/ai-feeds.ts';
import {
  formatArticleDate,
  getPublishedArticles,
  normalizeArticleRecords,
  parseArticleBlocks,
  splitArticleParagraphs,
  toArticleSummary,
  validateArticles,
  type ArticleRecord,
  type ClubArticle,
} from '../../../src/lib/articles.ts';
import { buildEventIcs, buildEventIcsDataUri, getEventCalendarUrl } from '../../../src/lib/calendar.ts';
import {
  filterEventDetailNeighbors,
  formatEventTime,
  formatLocalizedDate,
  getEventStatus,
  getSameTopicEvents,
  getVenueLabel,
  resolveEventTitleTag,
  toEventSummary,
  toTallinnIsoDateTime,
  validateEvents,
  type ClubEvent,
} from '../../../src/lib/events.ts';
import { fientaPaymentUrl } from '../../../src/lib/membership.ts';
import {
  capabilityLabel,
  fetchLiveLlmCatalog,
  formatContextLength,
  formatModelSize,
  isLoopbackOllamaUrl,
  loadLocalLlmCatalog,
  normalizeOllamaResponses,
  type LocalLlmCatalog,
} from '../../../src/lib/ollama.ts';
import { buildTicketUrl, eventSchema, resolveEventEndDate } from '../../../src/lib/site.ts';
import { buildSitemapXml } from '../../../src/lib/sitemap.ts';
import { findTopicBySlug, getTopicHubs } from '../../../src/lib/topics.ts';
import { buildEventMatrix } from '../fixtures.ts';
import type { StepRegistry } from '../gherkin.ts';

export interface CatalogBddContext {
  events: ClubEvent[];
  articles: ClubArticle[];
  now: Date;
  sitemapXml: string;
  rssXml: string;
  llmsFullTxt: string;
  normalizedCatalog: LocalLlmCatalog | null;
}

export function createCatalogBddContext(): CatalogBddContext {
  return {
    events: [],
    articles: [],
    now: new Date('2027-01-10T10:00:00+02:00'),
    sitemapXml: '',
    rssXml: '',
    llmsFullTxt: '',
    normalizedCatalog: null,
  };
}

function buildSampleArticleRecords(): ArticleRecord[] {
  return [
    {
      id: 'art-full',
      slug: 'full-article',
      kind: 'article',
      status: 'published',
      publishedAt: '2026-12-20T10:00:00+02:00',
      updatedAt: '2026-12-21T11:00:00+02:00',
      author: 'Станислав Круз',
      tags: ['тайм-менеджмент', 'диалог'],
      title: { ru: 'Полная статья', en: 'Full article' },
      summary: { ru: 'Короткое описание статьи.' },
      body: { ru: '## Раздел\n\nАбзац.\n\n```ts\nconst x = 1;' },
      image: { url: '/images/club-table.webp', alt: 'Стол', width: 1050, height: 788 },
      sourceUrl: 'https://gantclub.ee/about/',
    },
    {
      id: 'art-draft',
      slug: 'draft-note',
      kind: 'news',
      status: 'draft',
      publishedAt: '2026-12-18T10:00:00+02:00',
      title: { ru: 'Черновик' },
      summary: { ru: 'Не должен попасть в ленты.' },
      body: { ru: 'Текст черновика.' },
    },
  ];
}

export function registerCatalogSteps(registry: StepRegistry<CatalogBddContext>): void {
  registry
    .define('a mixed catalog of upcoming, past, online, and archived events with published and draft articles', (ctx) => {
      const m = buildEventMatrix();
      const onlineEvent: ClubEvent = {
        ...m.freeTicket,
        id: 'gant-2027-02-20-online',
        slug: 'online-talk',
        title: 'Онлайн встреча; «Тест, \\ путь»\nстрока 2',
        description: 'Живой диалог онлайн, без суеты; и спешки\\',
        format: 'Online (Google Meet)',
        venue: { name: 'Google Meet' },
        startDate: '2027-02-20T23:30:00+02:00',
        endDate: '2027-02-21T00:45:00+02:00',
        offers: undefined,
        registrationUrl: 'https://t.me/GantClub',
      };
      const duplicateTitleA: ClubEvent = {
        ...m.pastTopicA,
        id: 'gant-2026-10-01-dup-a',
        slug: 'dup-talk-a',
        title: 'Повторяющаяся тема',
        startDate: '2026-10-01T19:00:00+03:00',
        endDate: '2026-10-01T21:00:00+03:00',
      };
      const duplicateTitleB: ClubEvent = {
        ...m.pastTopicA,
        id: 'gant-2026-10-01-dup-b',
        slug: 'dup-talk-b',
        title: 'Повторяющаяся тема',
        startDate: '2026-10-01T19:00:00+03:00',
        endDate: '2026-10-01T21:00:00+03:00',
      };
      const duplicateTitleLater: ClubEvent = {
        ...m.pastTopicA,
        id: 'gant-2026-10-15-dup-c',
        slug: 'dup-talk-c',
        title: 'Повторяющаяся тема',
        startDate: '2026-10-15T19:00:00+03:00',
        endDate: '2026-10-15T21:00:00+03:00',
      };
      const soldOutEvent: ClubEvent = {
        ...m.richPostponed,
        id: 'gant-2027-03-10-sold-out',
        slug: 'sold-out-night',
        title: 'Аншлаг: вечерний диалог',
        status: 'scheduled',
        startDate: '2027-03-10T19:00:00+02:00',
        endDate: '2027-03-10T21:00:00+02:00',
        offers: [{ price: 15, currency: 'EUR', availability: 'sold-out', url: 'https://fienta.com/ru/sold-out' }],
      };
      ctx.events = [
        m.richPostponed,
        m.freeTicket,
        m.techTelegram,
        m.pastTopicA,
        m.pastTopicB,
        onlineEvent,
        duplicateTitleA,
        duplicateTitleB,
        duplicateTitleLater,
        soldOutEvent,
      ];
      ctx.articles = normalizeArticleRecords(buildSampleArticleRecords(), 'ru');
    })
    .define('I generate the sitemap XML, RSS XML, and llms-full.txt feeds', (ctx) => {
      ctx.sitemapXml = buildSitemapXml(ctx.events, ctx.now, ctx.articles);
      ctx.rssXml = buildRssXml(ctx.events, ctx.now, ctx.articles);
      ctx.llmsFullTxt = buildLlmsFullTxt(ctx.events, ctx.now, ctx.articles);
    })
    .define('all three feeds include active events, published articles, and exclude draft articles', (ctx) => {
      assert.ok(ctx.sitemapXml.includes('/news/full-article/'));
      assert.ok(!ctx.sitemapXml.includes('draft-note'));
      assert.ok(ctx.rssXml.includes('full-article'));
      assert.ok(!ctx.rssXml.includes('draft-note'));
      assert.ok(ctx.llmsFullTxt.includes('online-talk'));
      assert.ok(!ctx.llmsFullTxt.includes('draft-note'));
      assert.equal(getPublishedArticles(ctx.articles).length, 1);
    })
    .define('I exercise event validation rules, Tallinn DST conversion, summaries, and topic neighbors', (ctx) => {
      const valid = ctx.events[0];
      assert.doesNotThrow(() => validateEvents(ctx.events));
      assert.throws(() => validateEvents([{ ...valid, id: 'BAD ID' }]), /event id/);
      assert.throws(() => validateEvents([{ ...valid, id: 'dup-id' }, { ...valid, id: 'dup-id', slug: 'other-slug' }]), /event id/);
      assert.throws(() => validateEvents([{ ...valid, slug: 'BAD SLUG' }]), /event slug/);
      assert.throws(() => validateEvents([{ ...valid, slug: 'dup' }, { ...valid, id: 'other-id', slug: 'dup' }]), /event slug/);
      assert.throws(() => validateEvents([{ ...valid, title: ' ' }]), /missing title/);
      assert.throws(() => validateEvents([{ ...valid, description: '' }]), /missing description/);
      assert.throws(() => validateEvents([{ ...valid, category: '' }]), /missing category/);
      assert.throws(() => validateEvents([{ ...valid, startDate: '2026-02-30T19:00:00+02:00' }]), /startDate/);
      assert.throws(() => validateEvents([{ ...valid, startDate: '2026-07-14T19:00:00+02:00' }]), /startDate/);
      assert.throws(() => validateEvents([{ ...valid, endDate: '2026-01-01T10:00:00+02:00' }]), /endDate/);
      assert.throws(() => validateEvents([{ ...valid, previousStartDate: 'bad-date' }]), /previousStartDate/);
      assert.throws(() => validateEvents([{ ...valid, sourceUrl: 'http://insecure.example/x' }]), /sourceUrl/);
      assert.throws(() => validateEvents([{ ...valid, sourceUrl: 'https://bad url with spaces' }]), /sourceUrl/);
      assert.throws(() => validateEvents([{ ...valid, registrationUrl: 'ftp://insecure.example/reg' }]), /registrationUrl/);
      assert.throws(() => validateEvents([{ ...valid, offers: [{ price: -5, currency: 'EUR', availability: 'available', url: 'https://fienta.com/x' }] }]), /ticket offer/);
      assert.throws(() => validateEvents([{ ...valid, offers: [{ price: 10, currency: 'EUR', availability: 'available', url: 'http://fienta.com/x' }] }]), /ticket offer/);

      assert.equal(toTallinnIsoDateTime('2026-12-23', '19:00'), '2026-12-23T19:00:00+02:00');
      assert.equal(toTallinnIsoDateTime('2026-07-14', '19:00:30'), '2026-07-14T19:00:30+03:00');
      assert.throws(() => toTallinnIsoDateTime('23-12-2026', '19:00'), /Invalid Tallinn date/);
      assert.throws(() => toTallinnIsoDateTime('2026-12-23', '7pm'), /Invalid Tallinn time/);
      assert.throws(() => toTallinnIsoDateTime('2026-03-29', '03:30'), /nonexistent/);

      const summary = toEventSummary(valid);
      assert.equal(summary.paragraphs, undefined);
      assert.equal(summary.topics, undefined);

      const online = ctx.events.find((e) => e.slug === 'online-talk')!;
      assert.equal(formatEventTime(online), '23:30 — 21 февраля, 00:45');
      assert.equal(getVenueLabel(online), 'Google Meet, Таллинн');

      const soldOut = ctx.events.find((e) => e.slug === 'sold-out-night')!;
      assert.equal(getEventStatus(soldOut, ctx.now), 'sold-out');
      assert.equal(getEventStatus({ ...soldOut, status: 'cancelled' }, ctx.now), 'cancelled');

      const dupA = ctx.events.find((e) => e.slug === 'dup-talk-a')!;
      const dupLater = ctx.events.find((e) => e.slug === 'dup-talk-c')!;
      assert.equal(resolveEventTitleTag(ctx.events, valid), undefined);
      assert.equal(resolveEventTitleTag(ctx.events, dupA), '01.10.2026 #1');
      assert.equal(resolveEventTitleTag(ctx.events, dupLater), '15.10.2026');
      assert.ok(getSameTopicEvents(ctx.events, dupA, ctx.now, 2).length >= 1);
      assert.ok(filterEventDetailNeighbors(ctx.events, dupA.slug, ctx.now.getTime()).length >= 1);
      assert.equal(getEventStatus({ ...dupA, status: 'completed' }, ctx.now), 'completed');
    })
    .define('invalid event records are rejected with clear errors and valid helpers preserve Tallinn offsets', () => {})
    .define('I generate ICS calendars, ticket links, online event schema, Fienta payment URLs, and topic lookups', (ctx) => {
      const online = ctx.events.find((e) => e.slug === 'online-talk')!;
      const ics = buildEventIcs(online);
      assert.ok(ics.includes('Онлайн встреча\\;'));
      assert.ok(buildEventIcsDataUri(online).startsWith('data:text/calendar;charset=utf-8,'));
      assert.ok(getEventCalendarUrl(online, ctx.now, 'ru', 'upcoming'));
      assert.equal(getEventCalendarUrl(online, ctx.now, 'ru', 'completed'), undefined);

      assert.equal(
        buildTicketUrl('https://fienta.com/et/talk?utm_source=partner', 'talk'),
        'https://fienta.com/et/talk?utm_source=partner',
      );
      assert.equal(
        buildTicketUrl('https://fienta.com/et/talk', 'talk'),
        'https://fienta.com/et/talk?utm_source=gantclub.ee&utm_medium=site&utm_campaign=talk',
      );
      assert.equal(
        buildTicketUrl('https://fienta.com/et/talk?ref=abc', 'talk'),
        'https://fienta.com/et/talk?ref=abc&utm_source=gantclub.ee&utm_medium=site&utm_campaign=talk',
      );
      assert.ok(buildTicketUrl('https://fienta.com/et/talk#top', 'talk').includes('utm_source=gantclub.ee'));
      assert.equal(
        buildTicketUrl('https://example.org/ticket', 'talk'),
        'https://example.org/ticket',
      );
      assert.equal(resolveEventEndDate('2027-02-20T18:00:00Z'), '2027-02-20T20:00:00Z');
      assert.equal(resolveEventEndDate('2027-02-20T18:00:00+02:00'), '2027-02-20T20:00:00+02:00');
      assert.equal(resolveEventEndDate('2027-02-20T18:00:00+02:00', '2027-02-20T19:30:00+02:00'), '2027-02-20T19:30:00+02:00');

      const ld = eventSchema(online, ctx.now) as { location?: { '@type'?: string } };
      assert.equal(ld.location?.['@type'], 'VirtualLocation');

      assert.ok(fientaPaymentUrl('https://fienta.com/ru/club', 56, 'a@b.ee').includes('step=payment'));
      assert.ok(fientaPaymentUrl('https://fienta.com/ru/club', 56, '').includes('step=contacts'));
      const firstSlug = getTopicHubs()[0].slug;
      assert.ok(findTopicBySlug(firstSlug));
      assert.equal(findTopicBySlug('missing-topic-slug'), undefined);
    })
    .define('calendar escaping, UTM parameters, VirtualLocation schema, and topic slugs match club contracts', () => {})
    .define('I validate invalid and valid article records and normalize optional metadata', () => {
      const [valid] = buildSampleArticleRecords();
      assert.doesNotThrow(() => validateArticles([valid]));
      assert.throws(() => validateArticles([{ ...valid, id: 'BAD' }]), /article id/);
      assert.throws(() => validateArticles([{ ...valid, slug: 'BAD' }]), /article slug/);
      assert.throws(() => validateArticles([{ ...valid, id: 'dup' }, { ...valid, id: 'dup', slug: 'other' }]), /Duplicate article id/);
      assert.throws(() => validateArticles([{ ...valid, slug: 'dup' }, { ...valid, id: 'other', slug: 'dup' }]), /Duplicate article slug/);
      assert.throws(() => validateArticles([{ ...valid, kind: 'bad' as ArticleRecord['kind'] }]), /article kind/);
      assert.throws(() => validateArticles([{ ...valid, status: 'bad' as ArticleRecord['status'] }]), /article status/);
      assert.throws(() => validateArticles([{ ...valid, publishedAt: 'invalid' }]), /publishedAt/);
      assert.throws(() => validateArticles([{ ...valid, updatedAt: 'invalid' }]), /updatedAt/);
      assert.throws(() => validateArticles([{ ...valid, title: { ru: ' ' } }]), /title/);
      assert.throws(() => validateArticles([{ ...valid, summary: { ru: '' } }]), /summary/);
      assert.throws(() => validateArticles([{ ...valid, body: { ru: '' } }]), /body/);
      assert.throws(() => validateArticles([{ ...valid, sourceUrl: 'ftp://example.org/x' }]), /sourceUrl/);

      const normalized = normalizeArticleRecords(buildSampleArticleRecords(), 'en');
      assert.equal(normalized[0].title, 'Full article');
      assert.equal(toArticleSummary(normalized[0]).body, '');
      assert.deepEqual(splitArticleParagraphs('One\n\nTwo\n\n'), ['One', 'Two']);
      assert.equal(formatArticleDate('2026-12-20T10:00:00+02:00'), '20 декабря 2026 г.');
      assert.equal(formatLocalizedDate('2026-12-20T10:00:00+02:00', 'uk'), '20 грудня 2026 р.');

      const blocks = parseArticleBlocks('## H\n\n```js\nlet a = 1;');
      assert.equal(blocks[blocks.length - 1].type, 'code');
    })
    .define('malformed articles throw errors and parsed blocks include unclosed code fences', () => {})
    .define('I validate loopback Ollama URLs, format sizes and contexts, and normalize mock tags and running processes', (ctx) => {
      assert.equal(isLoopbackOllamaUrl('http://127.0.0.1:11434'), true);
      assert.equal(isLoopbackOllamaUrl('http://localhost:11434'), true);
      assert.equal(isLoopbackOllamaUrl('http://[::1]:11434'), true);
      assert.equal(isLoopbackOllamaUrl('https://127.0.0.1:11434'), false);
      assert.equal(isLoopbackOllamaUrl('http://example.org:11434'), false);
      assert.equal(isLoopbackOllamaUrl('not-a-url'), false);

      assert.equal(formatModelSize(512), '512 Б');
      assert.equal(formatModelSize(4_000), '4 КБ');
      assert.equal(formatModelSize(8_000_000), '8 МБ');
      assert.equal(formatModelSize(5_000_000_000), '5.0 ГБ');
      assert.equal(formatContextLength(0), '—');
      assert.equal(formatContextLength(512), '512');
      assert.equal(formatContextLength(8192), '8K');
      assert.equal(formatContextLength(1_048_576), '1M');
      assert.equal(capabilityLabel('thinking'), 'Рассуждение');
      assert.equal(capabilityLabel('custom-cap'), 'custom-cap');

      ctx.normalizedCatalog = normalizeOllamaResponses(
        {
          models: [
            { name: '' },
            { name: 'remote:7b', remote_host: 'https://cloud.example' },
            { name: 'gpt:cloud' },
            { name: 'b-model:7b', size: 2_000_000, details: { family: 'llama', parameter_size: '7B', quantization_level: 'Q4_K_M' }, capabilities: ['completion', 'Completion', ' '] },
            { name: 'a-running:8b', size: 1_000_000, modified_at: '2026-12-28T10:00:00Z' },
          ],
        },
        {
          models: [{ name: 'a-running:8b', size_vram: 512_000, context_length: 8192, runner: 'mlx' }],
        },
      );
    })
    .define('cloud and remote models are excluded and running models sort first', (ctx) => {
      assert.equal(ctx.normalizedCatalog?.totalLocal, 2);
      assert.equal(ctx.normalizedCatalog?.runningCount, 1);
      assert.equal(ctx.normalizedCatalog?.models[0].name, 'a-running:8b');
      assert.equal(ctx.normalizedCatalog?.models[0].running, true);
      assert.equal(ctx.normalizedCatalog?.models[0].runner, 'mlx');
    })
    .define('I fetch local and MCP LLM catalogs under success, HTTP error, and network failure conditions', async () => {
      const okLocal = await loadLocalLlmCatalog({
        baseUrl: 'http://127.0.0.1:11434/',
        fetchImpl: async (url) => {
          const s = String(url);
          if (s.endsWith('/api/tags')) {
            return new Response(JSON.stringify({ models: [{ name: 'qwen3:8b', size: 100 }] }), { status: 200 });
          }
          return new Response(JSON.stringify({ models: [] }), { status: 200 });
        },
      });
      assert.equal(okLocal.available, true);
      assert.equal(okLocal.totalLocal, 1);

      const badHttpLocal = await loadLocalLlmCatalog({
        baseUrl: 'https://evil.example',
        fetchImpl: async () => new Response('err', { status: 503 }),
      });
      assert.equal(badHttpLocal.available, false);

      const netErrLocal = await loadLocalLlmCatalog({
        fetchImpl: async () => {
          throw new Error('ECONNREFUSED');
        },
      });
      assert.equal(netErrLocal.available, false);

      const jsonErrLocal = await loadLocalLlmCatalog({
        fetchImpl: async (url) => {
          if (String(url).endsWith('/api/tags')) {
            return new Response('not-json', { status: 200 });
          }
          return new Response('{}', { status: 200 });
        },
      });
      assert.equal(jsonErrLocal.available, false);

      const okMcp = await fetchLiveLlmCatalog({
        fetchImpl: async () =>
          new Response(JSON.stringify({ result: { structuredContent: okLocal } }), { status: 200 }),
      });
      assert.equal(okMcp.available, true);

      const badMcpHttp = await fetchLiveLlmCatalog({
        fetchImpl: async () => new Response('fail', { status: 500 }),
      });
      assert.equal(badMcpHttp.available, false);

      const badMcpPayload = await fetchLiveLlmCatalog({
        fetchImpl: async () => new Response(JSON.stringify({ result: {} }), { status: 200 }),
      });
      assert.equal(badMcpPayload.available, false);

      const errMcp = await fetchLiveLlmCatalog({
        fetchImpl: async () => {
          throw new Error('offline');
        },
      });
      assert.equal(errMcp.available, false);
    })
    .define('unavailable backends degrade gracefully to empty catalogs', () => {});
}
