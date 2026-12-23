import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';
import { compile } from 'svelte/compiler';
import { render } from 'svelte/server';
import type { ClubEvent } from '../../src/lib/events.ts';

const MOCK_APP_STATE_URL = 'mock://sveltekit/app-state';
const MOCK_SITE_CLOCK_URL = 'mock://gantclub/site-clock';

const hooks = registerHooks({
  resolve(specifier, context, next) {
    if (specifier === '$app/state') {
      return { url: MOCK_APP_STATE_URL, shortCircuit: true };
    }
    if (specifier.endsWith('/site-clock') || specifier.endsWith('/site-clock.ts')) {
      return { url: MOCK_SITE_CLOCK_URL, shortCircuit: true };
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
        source: `export const page = { url: new URL('https://gantclub.ee/') };`,
        shortCircuit: true,
      };
    }
    if (url === MOCK_SITE_CLOCK_URL) {
      return {
        format: 'module',
        source: `export const getSiteClock = () => () => new Date('2027-01-10T10:00:00+02:00');`,
        shortCircuit: true,
      };
    }
    if (url.startsWith('file://') && url.endsWith('.css')) {
      return { format: 'module', source: '', shortCircuit: true };
    }
    if (url.startsWith('file://') && url.endsWith('.svelte')) {
      const filename = fileURLToPath(url);
      const { js } = compile(readFileSync(filename, 'utf8'), { filename, generate: 'server' });
      return { format: 'module', source: js.code, shortCircuit: true };
    }
    return next(url, context);
  },
});

const [
  { page },
  { default: Wordmark },
  { default: Breadcrumbs },
  { default: UpcomingEmpty },
  { default: SiteFooter },
  { default: EventCard },
  { default: SiteHeader },
  { default: AboutPage },
  { default: ClubHero },
  { default: ArchivePage },
] = await Promise.all([
  import(MOCK_APP_STATE_URL) as Promise<{ page: { url: URL } }>,
  import('../../src/lib/components/Wordmark.svelte'),
  import('../../src/lib/components/Breadcrumbs.svelte'),
  import('../../src/lib/components/UpcomingEmpty.svelte'),
  import('../../src/lib/components/SiteFooter.svelte'),
  import('../../src/lib/components/EventCard.svelte'),
  import('../../src/lib/components/SiteHeader.svelte'),
  import('../../src/routes/about/+page.svelte'),
  import('../../src/lib/components/ClubHero.svelte'),
  import('../../src/routes/events/archive/+page.svelte'),
]).finally(() => hooks.deregister());

const sampleEvent: ClubEvent = {
  id: 'gant-2027-02-12-test-evening',
  slug: 'test-evening',
  title: 'Вечер живых историй',
  description: 'Камерная дискуссия за одним столом в Таллинне.',
  category: 'Открытая дискуссия',
  startDate: '2027-02-12T18:30:00+02:00',
  endDate: '2027-02-12T20:30:00+02:00',
  status: 'scheduled',
  venue: {
    name: 'Кафе-галерея',
    streetAddress: 'Telliskivi 60',
    district: 'Kalamaja',
  },
  speakers: [{ name: 'Анна К.', role: 'Модератор' }],
  languages: ['ru'],
  image: {
    url: '/images/club-table.webp',
    alt: 'Стол для встречи клуба',
    width: 1050,
    height: 788,
  },
  ticketNote: 'Первые билеты дешевле',
  offers: [
    {
      url: 'https://fienta.com/ru/test-evening',
      price: 15,
      currency: 'EUR',
      availability: 'available',
    },
  ],
};

test('Wordmark renders accessible logo emblem and English lockup', () => {
  const { body } = render(Wordmark, { props: {} });
  assert.ok(body.includes('class="brand-emblem" aria-hidden="true"'));
  assert.ok(body.includes('/images/logo-mark.webp'));
  assert.ok(body.includes('class="brand-logo"'));
  assert.ok(body.includes('lang="en"'));
  assert.ok(body.includes('GANT'));
  assert.ok(body.includes('Discussion Club'));
});

test('Breadcrumbs renders links for ancestors and marks the current page', () => {
  const { body } = render(Breadcrumbs, {
    props: {
      items: [
        { name: 'Главная', path: '/' },
        { name: 'Новости', path: '/news/' },
        { name: 'Идеи дискуссий', path: '/news/discussion-ideas/' },
      ],
    },
  });
  assert.ok(body.includes('aria-label="Навигационная цепочка"'));
  assert.ok(body.includes('href="/"'));
  assert.ok(body.includes('href="/news/"'));
  assert.ok(body.includes('aria-current="page">Идеи дискуссий</li>'));
  assert.match(body, /aria-hidden="true">\/<\/span>/);
});

test('UpcomingEmpty points visitors to the club Telegram channel', () => {
  const { body } = render(UpcomingEmpty, { props: {} });
  assert.ok(body.includes('https://t.me/GantClub'));
  assert.ok(body.includes('Следить за анонсами'));
});

test('SiteFooter renders club contacts, 3-language switcher, sitemap link, and localized EN/ET copy', () => {
  page.url = new URL('https://gantclub.ee/');
  const { body } = render(SiteFooter, { props: {} });
  assert.ok(body.includes('https://t.me/GantClub'));
  assert.ok(body.includes('mailto:discussiongant@gmail.com'));
  assert.ok(body.includes('href="tel:+37253520479"'));
  assert.ok(body.includes('href="/et/" hreflang="et" lang="et">ET</a>'));
  assert.ok(body.includes('href="/" hreflang="ru" lang="ru">RU</a>'));
  assert.ok(body.includes('href="/en/" hreflang="en" lang="en">EN</a>'));
  assert.ok(body.includes('href="/sitemap/"'));
  assert.ok(body.includes('Разработка и техническая поддержка — Денис Степулёнок, Технический директор'));

  page.url = new URL('https://gantclub.ee/en/');
  const en = render(SiteFooter, { props: {} }).body;
  assert.ok(en.includes('GANT Club on Telegram'));
  assert.ok(en.includes('Sitemap'));
  assert.ok(en.includes('Tallinn, Estonia'));
  assert.ok(!en.includes('Карта сайта'));

  page.url = new URL('https://gantclub.ee/et/');
  const et = render(SiteFooter, { props: {} }).body;
  assert.ok(et.includes('GANT Club Telegramis'));
  assert.ok(et.includes('Sisukaart'));
  assert.ok(et.includes('Tallinn, Eesti'));
  page.url = new URL('https://gantclub.ee/');
});

test('EventCard handles standard ticketed, featured Telegram, and compact completed variants', () => {
  const beforeEvent = new Date('2027-01-10T10:00:00+02:00');
  const afterEvent = new Date('2027-02-20T10:00:00+02:00');

  const standard = render(EventCard, { props: { event: sampleEvent, now: beforeEvent } }).body;
  assert.ok(standard.includes('data-status="registration-open"'));
  assert.ok(standard.includes('src="/images/club-table.webp"'));
  assert.ok(standard.includes('fienta.com/ru/test-evening'));
  assert.ok(standard.includes('utm_source=gantclub'));
  assert.ok(standard.includes('от 15'));
  assert.ok(standard.includes('Анна К.'));

  const featuredEvent: ClubEvent = {
    ...sampleEvent,
    offers: undefined,
    registrationUrl: 'https://t.me/GantClub',
  };
  const featured = render(EventCard, {
    props: { event: featuredEvent, now: beforeEvent, variant: 'featured' },
  }).body;
  assert.ok(featured.includes('data-status="upcoming"'));
  assert.ok(featured.includes('class="event-card featured"'));
  assert.ok(featured.includes('Запись в Telegram'));
  assert.ok(featured.includes('href="https://t.me/GantClub"'));

  const compact = render(EventCard, {
    props: { event: sampleEvent, now: afterEvent, variant: 'compact' },
  }).body;
  assert.ok(compact.includes('class="event-card compact"'));
  assert.ok(compact.includes('data-status="completed"'));
  assert.doesNotMatch(compact, /<img /);
  assert.doesNotMatch(compact, /Билеты/);
});

test('SiteHeader adapts active language, navigation, and account label for RU, EN, and ET', () => {
  page.url = new URL('https://gantclub.ee/');
  const ru = render(SiteHeader, { props: {} }).body;
  assert.ok(ru.includes('href="/" hreflang="ru" lang="ru" class="is-active" aria-current="true"'));
  assert.ok(ru.includes('href="/news/"'));
  assert.ok(ru.includes('Новости'));
  assert.ok(ru.includes('<span>Кабинет</span>'));

  page.url = new URL('https://gantclub.ee/en/');
  const en = render(SiteHeader, { props: {} }).body;
  assert.ok(en.includes('href="/en/" hreflang="en" lang="en" class="is-active" aria-current="true"'));
  assert.ok(en.includes('News'));
  assert.ok(en.includes('<span>Account</span>'));

  page.url = new URL('https://gantclub.ee/et/');
  const et = render(SiteHeader, { props: {} }).body;
  assert.ok(et.includes('href="/et/" hreflang="et" lang="et" class="is-active" aria-current="true"'));
  assert.ok(et.includes('Uudised'));
  assert.ok(et.includes('<span>Konto</span>'));

  page.url = new URL('https://gantclub.ee/uk/');
  const uk = render(SiteHeader, { props: {} }).body;
  assert.ok(uk.includes('href="/uk/" hreflang="uk" lang="uk" class="is-active" aria-current="true"'));
  assert.ok(uk.includes('Новини'));
  assert.ok(uk.includes('<span>Кабінет</span>'));

  page.url = new URL('https://gantclub.ee/');
});

test('About page renders club philosophy, dialogue principles, and 15 discussion ideas', () => {
  const { body, head } = render(AboutPage, { props: {} });
  assert.ok(head.includes('<title>О дискуссионном клубе в Таллинне — GANT Club</title>'));
  assert.ok(body.includes('<h1>О клубе GANT</h1>'));
  assert.ok(body.includes('Форматы встреч и направления'));
  assert.ok(body.includes('Киновечера и камерные форматы'));
  assert.ok(body.includes('Сообщество в Telegram @GantClub'));
  assert.ok(body.includes('Как устроен типичный вечер GANT Club'));
  assert.ok(body.includes('Принципы и культура диалога'));
  assert.ok(body.includes('Идеи дискуссий для будущих встреч'));
  assert.ok(body.includes('Жизнь, переезд и идентичность в Эстонии'));
  assert.ok(body.includes('Культура, вкус и личные истории'));
  assert.ok(body.includes('href="/news/discussion-ideas/"'));
  assert.ok(body.includes('href="https://t.me/GantClub"'));
  assert.ok(body.includes('45 € за 12 месяцев'));
  assert.ok(body.includes('приоритетная посадка'));
  assert.ok(body.includes('Станислав Круз — CEO и главный организатор'));
  assert.ok(body.includes('Разработка и техническая поддержка'));
  assert.ok(body.includes('Денис Степулёнок'));
  assert.ok(body.includes('Технический директор'));
});

test('inline SVG icons and AboutPage structured data render cleanly without dynamic Lucide wrappers', () => {
  const beforeEvent = new Date('2027-01-10T10:00:00+02:00');
  const overnightEvent: ClubEvent = {
    ...sampleEvent,
    startDate: '2027-02-12T22:30:00+02:00',
    endDate: '2027-02-13T01:15:00+02:00',
  };
  const header = render(SiteHeader, { props: {} }).body;
  const card = render(EventCard, { props: { event: overnightEvent, now: beforeEvent } }).body;
  const about = render(AboutPage, { props: {} });

  for (const html of [header, card, about.body]) {
    assert.ok(html.includes('viewBox="0 0 24 24"'));
    assert.ok(html.includes('aria-hidden="true"'));
    assert.ok(!html.includes('lucide-icon'));
  }

  assert.ok(card.includes('<span class="event-card-day">12</span>'));
  assert.ok(card.includes('<span>февраля</span>'));
  assert.ok(card.includes('2027 года'));
  assert.ok(card.includes('22:30 — 13 февраля, 01:15'));

  const jsonLdMatch = about.head.match(/<script type="application\/ld\+json">(.*?)<\/script>/s);
  assert.ok(jsonLdMatch);
  const schemas = JSON.parse(jsonLdMatch[1]) as Array<{ '@type': string }>;
  assert.deepEqual(
    schemas.map((s) => s['@type']),
    ['Organization', 'BreadcrumbList', 'FAQPage'],
  );
});

test('event card exposes native links and leaves unavailable metadata as plain text', () => {
  const now = new Date('2027-01-10T10:00:00+02:00');
  const body = render(EventCard, { props: { event: sampleEvent, now } }).body;
  assert.match(body, /<a[^>]+data-event-meta="calendar"[^>]+href="https:\/\/calendar\.google\.com\/calendar\/render\?/);
  assert.match(body, /<a[^>]+data-event-meta="map"[^>]+href="https:\/\/www\.google\.com\/maps\/search\/\?/);
  assert.ok(body.includes('aria-label="18:30–20:30: Добавить в Google Календарь"'));
  assert.ok(body.includes('aria-label="Кафе-галерея, Telliskivi 60, Таллинн: Открыть в Google Maps"'));

  const compact = render(EventCard, { props: { event: sampleEvent, now, variant: 'compact' } }).body;
  assert.ok(compact.includes('data-event-meta="calendar"'));
  assert.ok(compact.includes('data-event-meta="map"'));

  const unavailable = render(EventCard, {
    props: { event: { ...sampleEvent, status: 'postponed', venue: undefined }, now },
  }).body;
  assert.doesNotMatch(unavailable, /data-event-meta="(?:calendar|map)"/);
  assert.ok(unavailable.includes('18:30–20:30'));
  assert.ok(unavailable.includes('Таллинн'));
});

test('ClubHero renders localized new slogan and dynamic EventMetaLink ticket stub for RU, EN, and ET', () => {
  const now = new Date('2027-01-10T10:00:00+02:00');
  const cases = [
    { locale: 'ru' as const, line1: 'GANT — место,', accent: 'где встречаются идеи и люди!', btn: 'Купить билет за' },
    { locale: 'en' as const, line1: 'GANT — a place', accent: 'where ideas and people meet!', btn: 'Buy ticket for' },
    { locale: 'et' as const, line1: 'GANT — koht,', accent: 'kus kohtuvad ideed ja inimesed!', btn: 'Osta pilet:' },
    { locale: 'uk' as const, line1: 'GANT — місце,', accent: 'де зустрічаються ідеї та люди!', btn: 'Купити квиток за' },
  ];
  for (const item of cases) {
    const { body } = render(ClubHero, { props: { locale: item.locale, featured: sampleEvent, now } });
    assert.equal((body.match(/<h1\b/g) ?? []).length, 1);
    assert.ok(body.includes(item.line1));
    assert.ok(body.includes(item.accent));
    assert.ok(body.includes(item.btn));
    assert.ok(body.includes('data-event-meta="calendar"'));
    assert.ok(body.includes('data-event-meta="map"'));
    assert.ok(body.includes('hero-tallinn-evening.webp'));
  }
});

test('ArchivePage groups past events by topic with filter pills and counts', () => {
  const pastEvents: ClubEvent[] = [
    { ...sampleEvent, slug: 'p1', category: 'Культура и искусство', status: 'completed', startDate: '2025-05-01T18:00:00+03:00', endDate: '2025-05-01T20:00:00+03:00' },
    { ...sampleEvent, slug: 'p2', category: 'Психология и саморазвитие', status: 'completed', startDate: '2025-06-01T18:00:00+03:00', endDate: '2025-06-01T20:00:00+03:00' },
    { ...sampleEvent, slug: 'p3', category: 'Культура и искусство', status: 'completed', startDate: '2025-07-01T18:00:00+03:00', endDate: '2025-07-01T20:00:00+03:00' },
  ];
  const { body } = render(ArchivePage, { props: { data: { events: pastEvents } } });
  assert.ok(body.includes('Фильтр по темам'));
  assert.ok(body.includes('Все темы <span class="topic-count">3</span>'));
  assert.ok(body.includes('id="topic-kultura-i-iskusstvo-title">Культура и искусство</h3>'));
  assert.ok(body.includes('id="topic-psihologiya-i-samorazvitie-title">Психология и саморазвитие</h3>'));
});
