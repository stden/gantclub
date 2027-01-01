import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';
import { createRawSnippet } from 'svelte';
import { compile } from 'svelte/compiler';
import { render } from 'svelte/server';
import { normalizeArticleRecords, type ArticleRecord, type ClubArticle } from '../../src/lib/articles.ts';
import { getClubVenues, type ClubEvent } from '../../src/lib/events.ts';

const MOCK_APP_STATE_URL = 'mock://sveltekit/app-state';
const MOCK_SITE_CLOCK_URL = 'mock://gantclub/site-clock';
const MOCK_CSS_URL = 'mock://gantclub/empty.css';

const hooks = registerHooks({
  resolve(specifier, context, next) {
    if (specifier === '$app/state') {
      return { url: MOCK_APP_STATE_URL, shortCircuit: true };
    }
    if (specifier.endsWith('/site-clock') || specifier.endsWith('/site-clock.ts')) {
      return { url: MOCK_SITE_CLOCK_URL, shortCircuit: true };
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
        source: `export const page = { url: new URL('https://gantclub.ee/'), status: 404, error: { message: 'Страница не найдена' } };`,
        shortCircuit: true,
      };
    }
    if (url === MOCK_SITE_CLOCK_URL) {
      return {
        format: 'module',
        source: `export const setSiteClock = () => {}; export const getSiteClock = () => () => new Date('2027-01-10T10:00:00+02:00');`,
        shortCircuit: true,
      };
    }
    if (url === MOCK_CSS_URL) {
      return { format: 'module', source: 'export default {};', shortCircuit: true };
    }
    if (url.startsWith('mock://asset-url/')) {
      return { format: 'module', source: 'export default "/assets/mock.woff2";', shortCircuit: true };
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
  { default: ImoLoungeGuide },
  { default: VenuesMap },
  { default: LayoutPage },
  { default: ErrorPage },
  { default: HomePage },
  { default: EnPage },
  { default: EtPage },
  { default: UkPage },
  { default: AboutPage },
  { default: ContactsPage },
  { default: EventsPage },
  { default: NewsPage },
  { default: LearnPage },
  { default: SitemapPage },
  { default: AccountPage },
  { default: ClubHero },
  { default: ArchivePage },
  { default: EventDetailPage },
  { default: TopicPage },
  { default: EnEventsPage },
  { default: EtEventsPage },
  { default: UkEventsPage },
  { default: NewsArticlePage },
  { default: ModelsPage },
  { default: HolidayEffects },
] = await Promise.all([
  import(MOCK_APP_STATE_URL) as Promise<{ page: { url: URL; status: number; error: { message: string } } }>,
  import('../../src/lib/components/Wordmark.svelte'),
  import('../../src/lib/components/Breadcrumbs.svelte'),
  import('../../src/lib/components/UpcomingEmpty.svelte'),
  import('../../src/lib/components/SiteFooter.svelte'),
  import('../../src/lib/components/EventCard.svelte'),
  import('../../src/lib/components/SiteHeader.svelte'),
  import('../../src/lib/components/ImoLoungeGuide.svelte'),
  import('../../src/lib/components/VenuesMap.svelte'),
  import('../../src/routes/+layout.svelte'),
  import('../../src/routes/+error.svelte'),
  import('../../src/routes/+page.svelte'),
  import('../../src/routes/en/+page.svelte'),
  import('../../src/routes/et/+page.svelte'),
  import('../../src/routes/uk/+page.svelte'),
  import('../../src/routes/about/+page.svelte'),
  import('../../src/routes/contacts/+page.svelte'),
  import('../../src/routes/events/+page.svelte'),
  import('../../src/routes/news/+page.svelte'),
  import('../../src/routes/learn/+page.svelte'),
  import('../../src/routes/sitemap/+page.svelte'),
  import('../../src/routes/account/+page.svelte'),
  import('../../src/lib/components/ClubHero.svelte'),
  import('../../src/routes/events/archive/+page.svelte'),
  import('../../src/routes/events/[slug]/+page.svelte'),
  import('../../src/routes/events/topic/[topic]/+page.svelte'),
  import('../../src/routes/en/events/+page.svelte'),
  import('../../src/routes/et/events/+page.svelte'),
  import('../../src/routes/uk/events/+page.svelte'),
  import('../../src/routes/news/[slug]/+page.svelte'),
  import('../../src/routes/models/+page.svelte'),
  import('../../src/lib/components/HolidayEffects.svelte'),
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
  assert.ok(body.includes('href="/learn/"'));
  assert.ok(body.includes('href="https://creatorslab.ee/ru"'));
  assert.ok(body.includes('Партнёр: Creators Lab'));
  assert.ok(body.includes('Разработка - Денис Степулёнок'));
  assert.ok(body.includes('https://t.me/StDenX'));
  assert.ok(body.includes('@StDenX'));

  page.url = new URL('https://gantclub.ee/en/');
  const en = render(SiteFooter, { props: {} }).body;
  assert.ok(en.includes('GANT Club on Telegram'));
  assert.ok(en.includes('Partner: Creators Lab'));

  const learn = render(LearnPage, { props: { data: { articles: [] } } }).body;
  assert.ok(learn.includes('<h1>Учебники и обучение</h1>'));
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
  assert.ok(body.includes('class="about-gallery"'));
  assert.ok(body.includes('/images/gallery/article-club-philosophy.webp'));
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
  assert.ok(body.includes('Разработка'));
  assert.ok(body.includes('Денис Степулёнок'));
  assert.ok(body.includes('https://t.me/StDenX'));
  assert.ok(body.includes('@StDenX'));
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
  const about = render(AboutPage, {
    props: {
      data: {
        metrics: {
          totalEvents: 143,
          pastEvents: 140,
          upcomingEvents: 3,
          venuesCount: 8,
          topicsCount: 9,
          publishedArticlesCount: 12,
          telegramMembersLabel: '3000+',
        },
      },
    },
  });

  assert.ok(about.body.includes('Измеряемые метрики GANT Club'));
  assert.ok(about.body.includes('143'));
  assert.ok(about.body.includes('3000+'));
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

test('ClubHero, EventCard, and SiteFooter cover remaining SSR variants', () => {
  const now = new Date('2027-01-10T10:00:00+02:00');
  // ClubHero with no featured event
  const noFeatured = render(ClubHero, { props: { locale: 'ru', now } }).body;
  assert.ok(!noFeatured.includes('hero-ticket'));

  // ClubHero with free offer, registration-only, and details-only fallback
  const freeOffer = render(ClubHero, {
    props: {
      locale: 'en',
      now,
      featured: {
        ...sampleEvent,
        image: undefined,
        venue: undefined,
        offers: [{ price: 0, currency: 'EUR', url: 'https://fienta.com/free', availability: 'available' }],
      },
    },
  }).body;
  assert.ok(freeOffer.includes('Free registration'));
  assert.ok(freeOffer.includes('club-table.webp'));

  const regOnly = render(ClubHero, {
    props: {
      locale: 'ru',
      now,
      featured: {
        ...sampleEvent,
        offers: undefined,
        registrationUrl: 'https://t.me/GantClub',
      },
    },
  }).body;
  assert.ok(regOnly.includes('https://t.me/GantClub'));

  const detailsOnly = render(ClubHero, {
    props: {
      locale: 'ru',
      now,
      featured: {
        ...sampleEvent,
        offers: undefined,
        registrationUrl: undefined,
      },
    },
  }).body;
  assert.ok(detailsOnly.includes(`/events/${sampleEvent.slug}/`));

  // EventCard with registrationUrl (default and compact) and ticketNote
  const regDefault = render(EventCard, {
    props: {
      event: { ...sampleEvent, offers: undefined, registrationUrl: 'https://t.me/GantClub' },
      now,
    },
  }).body;
  assert.ok(regDefault.includes('Запись в Telegram'));
  const regCompact = render(EventCard, {
    props: {
      event: { ...sampleEvent, offers: undefined, registrationUrl: 'https://t.me/GantClub' },
      now,
      variant: 'compact',
    },
  }).body;
  assert.ok(regCompact.includes('Запись'));

  // SiteFooter on EN, ET, UK, RU routes
  for (const pathname of ['/', '/en/', '/et/', '/uk/']) {
    page.url = new URL(`https://gantclub.ee${pathname}`);
    const footer = render(SiteFooter, { props: {} }).body;
    assert.ok(footer.includes('GANT Discussion Club'));
  }
  page.url = new URL('https://gantclub.ee/');

  const withGallery = render(EventDetailPage, {
    props: {
      data: {
        event: {
          ...sampleEvent,
          gallery: [
            {
              url: '/images/gallery/christmas-speakeasy-bar.webp',
              alt: 'Атмосфера клуба',
              width: 1200,
              height: 675,
            },
          ],
        },
        events: [sampleEvent],
      },
    },
  }).body;
  assert.ok(withGallery.includes('class="event-gallery"'));
  assert.ok(withGallery.includes('/images/gallery/christmas-speakeasy-bar.webp'));

  const textbookHtml = render(NewsArticlePage, {
    props: {
      data: {
        article: {
          id: 'gant-article-ssr-textbook',
          slug: 'ssr-textbook',
          kind: 'article',
          status: 'published',
          publishedAt: '2026-12-24T12:00:00+02:00',
          title: 'Учебник для теста',
          summary: 'Краткий анонс',
          body: [
            '## Первая глава',
            'Вводный текст.',
            '### Подраздел',
            '- Пункт списка',
            '## Вторая глава',
            '```',
            'X-Frame-Options: SAMEORIGIN',
            '```',
            '## Третья глава',
            'Итоги.',
          ].join('\n'),
        },
      },
    },
  }).body;
  assert.ok(textbookHtml.includes('class="article-toc"'));
  assert.ok(textbookHtml.includes('id="section-1">Первая глава</h2>'));
  assert.ok(textbookHtml.includes('id="section-2">Подраздел</h3>'));
  assert.ok(textbookHtml.includes('<ul class="news-article-list">'));
  assert.ok(textbookHtml.includes('<li>Пункт списка</li>'));
  assert.ok(textbookHtml.includes('<pre class="article-code"><code>X-Frame-Options: SAMEORIGIN</code></pre>'));

  const modelsPopulated = render(ModelsPage, {
    props: {
      data: {
        catalog: {
          available: true,
          totalLocal: 2,
          runningCount: 1,
          totalSizeBytes: 21_900_000_000,
          models: [
            {
              name: 'qwen3:30b-a3b',
              sizeBytes: 18_556_699_314,
              modifiedAt: '2026-12-20T00:00:00Z',
              family: 'qwen3moe',
              parameterSize: '30.5B',
              quantization: 'Q4_K_M',
              contextLength: 262144,
              capabilities: ['completion', 'tools', 'thinking'],
              running: true,
              runner: 'llamacpp',
            },
            {
              name: 'gemma3:4b',
              sizeBytes: 3_350_272_403,
              modifiedAt: '2026-12-20T00:00:00Z',
              capabilities: ['completion'],
              running: false,
            },
          ],
        },
      },
    },
  }).body;
  assert.ok(modelsPopulated.includes('Локальные LLM-модели'));
  assert.ok(modelsPopulated.includes('qwen3:30b-a3b'));
  assert.ok(modelsPopulated.includes('class="llm-badge-running">В памяти</span>'));
  assert.ok(modelsPopulated.includes('30.5B'));

  const modelsOffline = render(ModelsPage, {
    props: {
      data: {
        catalog: {
          available: false,
          totalLocal: 0,
          runningCount: 0,
          totalSizeBytes: 0,
          models: [],
          error: 'Ollama unreachable',
        },
      },
    },
  }).body;
  assert.ok(modelsOffline.includes('Локальный сервер Ollama недоступен'));

  const modelsEmpty = render(ModelsPage, {
    props: {
      data: {
        catalog: {
          available: true,
          totalLocal: 0,
          runningCount: 0,
          totalSizeBytes: 0,
          models: [],
        },
      },
    },
  }).body;
  assert.ok(modelsEmpty.includes('По выбранному фильтру локальные модели не найдены'));
});

test('all remaining Svelte components and routes render cleanly across locales and edge states', () => {
  const richEvent: ClubEvent = {
    ...sampleEvent,
    id: 'gant-2027-02-20-rich-debate',
    slug: 'rich-debate',
    title: 'Большая дискуссия в IMO Lounge',
    status: 'postponed',
    previousStartDate: '2027-02-15T19:00:00+02:00',
    format: 'Офлайн · круглый стол',
    languages: ['ru', 'et'],
    ticketNote: 'Количество мест ограничено',
    registrationUrl: 'https://t.me/GantClub',
    registrationNote: 'Через Telegram',
    venue: {
      name: 'IMO Lounge',
      streetAddress: 'Lootsi 8',
      district: 'Kesklinn',
      postalCode: '10151',
      lat: 59.4426,
      lon: 24.7654,
    },
    speakers: [
      { name: 'Мария Иванова', role: 'Модератор' },
      { name: 'Алексей Смирнов' },
    ],
    paragraphs: ['Первый абзац программы.', 'Второй абзац программы.'],
    topicsTitle: 'Основные темы',
    topics: ['Диалог', 'Практика'],
    topicSections: [{ title: '1. Блок первый', items: ['Вопрос 1', 'Вопрос 2'] }],
    audienceTitle: 'Кому подойдёт встреча',
    audience: ['Всем, кто ценит живое общение.'],
    keyQuestion: 'Как сохранить любопытство?',
    closingNote: 'Открытый финал.',
    gallery: [
      {
        url: '/images/events/gallery-1.webp',
        alt: 'Фото встречи',
        width: 1200,
        height: 800,
      },
    ],
  };

  const pastEvent: ClubEvent = {
    ...sampleEvent,
    id: 'gant-2026-01-10-past-talk',
    slug: 'past-talk',
    startDate: '2026-01-10T18:00:00+02:00',
    endDate: '2026-01-10T20:00:00+02:00',
    offers: undefined,
    registrationUrl: 'https://t.me/GantClub',
  };

  const telegramOnlyEvent: ClubEvent = {
    ...sampleEvent,
    id: 'gant-2027-02-25-tg-only',
    slug: 'tg-only',
    title: 'Вечер без билетов',
    category: 'Технологии',
    startDate: '2027-02-25T19:00:00+02:00',
    endDate: '2027-02-25T21:00:00+02:00',
    ticketNote: undefined,
    offers: undefined,
    registrationUrl: 'https://t.me/GantClub',
    registrationNote: 'Через Telegram',
    venue: {
      name: 'Loft Hub',
      streetAddress: 'Pärnu mnt 10',
    },
  };

  const freeEvent: ClubEvent = {
    ...sampleEvent,
    id: 'gant-2027-02-28-free-imo',
    slug: 'free-imo',
    title: 'Бесплатная встреча в IMO Lounge',
    startDate: '2027-02-28T19:00:00+02:00',
    endDate: '2027-02-28T21:00:00+02:00',
    venue: richEvent.venue,
    ticketNote: undefined,
    offers: [
      {
        url: 'https://fienta.com/ru/free-evening',
        price: 0,
        currency: 'EUR',
        availability: 'available',
      },
    ],
  };

  const pastImoEvent: ClubEvent = {
    ...pastEvent,
    id: 'gant-2026-02-01-past-imo',
    slug: 'past-imo',
    venue: richEvent.venue,
  };

  const sampleArticles: ClubArticle[] = [
    {
      id: 'gant-article-seo-sample',
      slug: 'seo-sample',
      kind: 'article',
      status: 'published',
      publishedAt: '2026-12-24T12:00:00+02:00',
      author: 'Редакция',
      tags: ['SEO', 'GANT'],
      title: 'Тестовая статья',
      summary: 'Краткое описание.',
      sourceUrl: 'https://t.me/GantClub/1',
      image: { url: '/images/events/hero.webp', alt: 'Обложка', width: 800, height: 450 },
      body: '## Глава 1\nТекст.\n> Важная цитата.\n## Глава 2\nЕщё текст.\n## Глава 3\nФинал.',
    },
    {
      id: 'gant-news-short',
      slug: 'short-news',
      kind: 'news',
      status: 'published',
      publishedAt: '2026-12-20T12:00:00+02:00',
      tags: ['клуб'],
      title: 'Короткая новость',
      summary: 'Событие недели.',
      body: 'Один абзац текста.',
    },
  ];

  // ImoLoungeGuide across locales & compact mode
  for (const locale of ['ru', 'en', 'et', 'uk'] as const) {
    const html = render(ImoLoungeGuide, { props: { locale, compact: locale === 'uk' } }).body;
    assert.ok(html.includes('Lootsi 8'));
  }

  // VenuesMap with venues + IMO Lounge initial selection (upcoming + past + districtless venue)
  const clubVenues = getClubVenues(
    [richEvent, freeEvent, pastImoEvent, telegramOnlyEvent],
    new Date('2027-01-10T10:00:00+02:00'),
  );
  const imoVenueKey = clubVenues.find((venue) => venue.title === 'IMO Lounge')?.key ?? clubVenues[0]?.key;
  const mapHtml = render(VenuesMap, {
    props: {
      venues: clubVenues,
      initialVenueKey: imoVenueKey,
    },
  }).body;
  assert.ok(mapHtml.includes('IMO Lounge'));
  assert.ok(mapHtml.includes('Состоявшиеся встречи'));

  // Compact & default registration cards + UK hero
  const compactTg = render(EventCard, {
    props: { event: pastEvent, variant: 'compact', now: new Date('2026-01-01T00:00:00+02:00') },
  }).body;
  assert.ok(compactTg.includes('Запись'));

  const defaultTg = render(EventCard, {
    props: { event: telegramOnlyEvent, now: new Date('2027-01-10T10:00:00+02:00') },
  }).body;
  assert.ok(defaultTg.includes('Запись в Telegram'));

  const ukHero = render(ClubHero, {
    props: { locale: 'uk', featured: richEvent, now: new Date('2027-01-10T10:00:00+02:00') },
  }).body;
  assert.ok(ukHero.includes(richEvent.title));

  // EventDetail & NewsArticle rich/archived/telegram-only/free variants
  const richDetailHtml = render(EventDetailPage, {
    props: { data: { event: richEvent, events: [richEvent, pastEvent] } },
  }).body;
  assert.ok(richDetailHtml.includes('Мария Иванова, Модератор'));
  assert.ok(richDetailHtml.includes('IMO Lounge'));
  assert.ok(richDetailHtml.includes('/images/events/gallery-1.webp'));

  const tgDetailHtml = render(EventDetailPage, {
    props: { data: { event: telegramOnlyEvent, events: [telegramOnlyEvent] } },
  }).body;
  assert.ok(tgDetailHtml.includes('Записаться в Telegram'));
  assert.ok(tgDetailHtml.includes('Через Telegram'));

  const freeDetailHtml = render(EventDetailPage, {
    props: { data: { event: freeEvent, events: [freeEvent] } },
  }).body;
  assert.ok(freeDetailHtml.includes('Стоимость'));

  const pastDetailHtml = render(EventDetailPage, {
    props: { data: { event: pastEvent, events: [pastEvent] } },
  }).body;
  assert.ok(pastDetailHtml.includes('О встрече'));

  const fullNewsHtml = render(NewsArticlePage, {
    props: { data: { article: sampleArticles[0] } },
  }).body;
  assert.ok(fullNewsHtml.includes('Редакция'));
  assert.ok(fullNewsHtml.includes('article-toc'));

  // All SvelteKit routes: Layout, Error (404 & 500), Home RU/EN/ET/UK, Contacts, Events, News, Sitemap, Account, Archive
  const children = createRawSnippet(() => ({ render: () => '<main>Основной контент</main>' }));
  const layoutHtml = render(LayoutPage, {
    props: { data: { initialTime: Date.UTC(2027, 0, 10) }, children },
  }).body;
  assert.ok(layoutHtml.includes('Основной контент'));

  page.status = 404;
  assert.ok(render(ErrorPage).body.includes('Страница не найдена'));
  page.status = 500;
  assert.ok(render(ErrorPage).body.includes('Страница недоступна'));
  page.status = 404;

  assert.ok(render(HomePage, { props: { data: { events: [richEvent, sampleEvent, pastEvent] } } }).body.includes('Вся афиша (2)'));
  assert.ok(render(HomePage, { props: { data: { events: [] } } }).body.includes('Вся афиша (0)'));

  for (const Page of [EnPage, EtPage, UkPage]) {
    assert.ok(
      render(Page, { props: { data: { events: [richEvent, freeEvent, telegramOnlyEvent, pastEvent] } } }).body.includes('GANT'),
    );
    assert.ok(render(Page, { props: { data: { events: [] } } }).body.includes('GANT'));
  }

  assert.ok(render(ContactsPage, { props: { data: { events: [richEvent] } } }).body.includes('Контакты'));
  assert.ok(render(EventsPage, { props: { data: { events: [richEvent, telegramOnlyEvent, pastEvent] } } }).body.includes('Афиша'));
  assert.ok(render(EventsPage, { props: { data: { events: [] } } }).body.includes('Афиша'));
  assert.ok(render(ArchivePage, { props: { data: { events: [] } } }).body.includes('Архив'));
  assert.ok(render(NewsPage, { props: { data: { articles: sampleArticles } } }).body.includes('Тестовая статья'));
  assert.ok(render(NewsPage, { props: { data: { articles: [] } } }).body.includes('Новости и статьи'));
  assert.ok(
    render(SitemapPage, { props: { data: { events: [richEvent, pastEvent], articles: sampleArticles } } }).body.includes(
      'sitemap.xml',
    ),
  );
  assert.ok(render(AccountPage).body.includes('Клубная карта'));

  const psychHubRender = render(TopicPage, {
    props: {
      data: {
        topic: {
          slug: 'psychology',
          category: 'Психология и саморазвитие',
          title: 'Психология и саморазвитие в Таллинне | GANT Club',
          heading: 'Психология и саморазвитие в Таллинне',
          description: 'Описание темы.',
          intro: ['Первый абзац.'],
          faq: [{ question: 'Вопрос?', answer: 'Ответ.' }],
        },
        events: [richEvent, pastEvent],
        clubUpcoming: [sampleEvent],
      },
    },
  });
  assert.ok(psychHubRender.body.includes('Психология и саморазвитие в Таллинне'));
  assert.ok(psychHubRender.body.includes('Другие темы клуба'));

  for (const Page of [EnEventsPage, EtEventsPage, UkEventsPage]) {
    const populated = render(Page, {
      props: { data: { events: [richEvent, freeEvent, telegramOnlyEvent, pastEvent] } },
    });
    assert.ok(populated.body.includes('@GantClub'));
    assert.ok(populated.head.includes('hreflang="uk"'));
    assert.ok(render(Page, { props: { data: { events: [] } } }).body.includes('@GantClub'));
  }

  const sameTopicDetailHtml = render(EventDetailPage, {
    props: {
      data: {
        event: { ...richEvent, category: 'Психология и саморазвитие' },
        events: [richEvent],
        sameTopicEvents: [sampleEvent],
        titleTag: '20.02.2027',
      },
    },
  }).body;
  assert.ok(sameTopicDetailHtml.includes('Ещё по теме «Психология и саморазвитие»'));
  assert.ok(sameTopicDetailHtml.includes('/events/topic/psychology/'));

  const modelsRender = render(ModelsPage, {
    props: {
      data: { catalog: { available: false, totalLocal: 0, runningCount: 0, totalSizeBytes: 0, models: [] } },
    },
  });
  assert.ok(modelsRender.head.includes('name="robots" content="noindex, follow"'));

  const christmasHtml = render(HolidayEffects, {
    props: { now: new Date('2026-12-24T20:00:00+02:00'), locale: 'ru' },
  }).body;
  assert.ok(christmasHtml.includes('data-holiday-phase="christmas"'));
  assert.ok(christmasHtml.includes('holiday-garland-svg'));
  assert.ok(christmasHtml.includes('holiday-ornament'));
  assert.ok(christmasHtml.includes('holiday-glow-gold'));
  assert.ok(christmasHtml.includes('holiday-pine-needle'));
  assert.ok(christmasHtml.includes('holiday-canvas'));
  assert.ok(christmasHtml.includes('С Рождеством! · 7 дн. до 2027'));

  for (const [locale, expected] of [
    ['en', 'Happy New Year 2027!'],
    ['et', 'Head uut 2027. aastat!'],
    ['uk', 'З Новим 2027 роком!'],
  ] as const) {
    const newYearHtml = render(HolidayEffects, {
      props: { now: new Date('2027-01-01T12:00:00+02:00'), locale },
    }).body;
    assert.ok(newYearHtml.includes('data-holiday-phase="new-year"'));
    assert.ok(newYearHtml.includes(expected));
  }

  const offSeasonHtml = render(HolidayEffects, {
    props: { now: new Date('2026-07-01T12:00:00+03:00'), locale: 'ru' },
  }).body;
  assert.equal(offSeasonHtml.includes('holiday-layer'), false);
});

test('NewsArticlePage SSR renders all five new technical guide articles with TOC and WebP covers', () => {
  const targetSlugs = [
    'modern-web-and-gantclub-stack',
    'rust-and-svelte-profiling',
    'ai-agents-security-and-design',
    'local-llm-ollama-and-mcp',
    'llm-providers-and-docker',
  ];
  const seed = JSON.parse(readFileSync(path.resolve('db/seed.json'), 'utf8')) as {
    articles: ArticleRecord[];
  };
  const normalized = normalizeArticleRecords(
    seed.articles.filter((article) => targetSlugs.includes(article.slug)),
  );
  assert.equal(normalized.length, targetSlugs.length);

  for (const article of normalized) {
    const html = render(NewsArticlePage, { props: { data: { article } } }).body;
    assert.ok(html.includes('class="article-toc"'), `Missing TOC on ${article.slug}`);
    assert.ok(html.includes('<h1'), `Missing h1 on ${article.slug}`);
    assert.ok(html.includes('<h2'), `Missing h2 on ${article.slug}`);
    assert.ok(article.image && html.includes(`src="${article.image.url}"`), `Missing cover src on ${article.slug}`);
    assert.ok(html.includes('width="1200"') && html.includes('height="675"'), `Missing cover dimensions on ${article.slug}`);
    assert.ok(html.includes(`/pdf/articles/${article.slug}.pdf`), `Missing PDF download link on ${article.slug}`);
    assert.equal(html.includes('**'), false, `Raw ** rendered on ${article.slug}`);
  }
});
