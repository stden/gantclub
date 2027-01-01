import assert from 'node:assert/strict';
import { test } from 'node:test';
import { loadSiteCatalog } from '../server/db.ts';
import { eventPath, type ClubEvent } from '../src/lib/events.ts';
import { resolveTestDatabaseUrl } from './pg-test-helper.ts';
import {
  absoluteUrl,
  breadcrumbsSchema,
  buildArticlePageTitle,
  buildEventPageTitle,
  buildMetaDescription,
  clampSeoText,
  buildTicketUrl,
  clubFaq,
  clubFounder,
  clubTechDirector,
  discussionIdeas,
  enClubFaq,
  etClubFaq,
  eventListSchema,
  eventSchema,
  eventsAlternates,
  faqPageSchema,
  fientaOrganizerUrl,
  getNavigationForLocale,
  homeAlternates,
  languageSwitcher,
  organizationSchema,
  resolveEventEndDate,
  resolveLocaleFromPath,
  serializeJsonLd,
  siteOrigin,
  sitePages,
  ukClubFaq,
  websiteSchema,
} from '../src/lib/site.ts';
import { articlePath, getPublishedArticles, type ClubArticle } from '../src/lib/articles.ts';
import { buildLlmsFullTxt, buildRssXml } from '../src/lib/ai-feeds.ts';
import { buildSitemapXml } from '../src/lib/sitemap.ts';
import { findTopicByCategory, findTopicBySlug, getTopicHubs, topicPath } from '../src/lib/topics.ts';
import { GET as getCalendarIcs } from '../src/routes/calendar.ics/+server.ts';
import { GET as getLlms } from '../src/routes/llms.txt/+server.ts';
import { GET as getLlmsFull } from '../src/routes/llms-full.txt/+server.ts';
import { GET as getRobots } from '../src/routes/robots.txt/+server.ts';
import { GET as getRss } from '../src/routes/rss.xml/+server.ts';
import { GET as getSitemap } from '../src/routes/sitemap.xml/+server.ts';
import { prerender as layoutPrerender, trailingSlash as layoutTrailingSlash } from '../src/routes/+layout.ts';
import { handle } from '../src/hooks.server.ts';
import { load as loadLayout } from '../src/routes/+layout.server.ts';
import { load as loadHomePage } from '../src/routes/+page.server.ts';
import { load as loadAboutPage } from '../src/routes/about/+page.server.ts';
import { load as loadEventsPage } from '../src/routes/events/+page.server.ts';
import { load as loadArchivePage } from '../src/routes/events/archive/+page.server.ts';
import { load as loadContactsPage } from '../src/routes/contacts/+page.server.ts';
import { load as loadEnPage } from '../src/routes/en/+page.server.ts';
import { load as loadEtPage } from '../src/routes/et/+page.server.ts';
import { load as loadUkPage } from '../src/routes/uk/+page.server.ts';
import { load as loadEnEventsPage } from '../src/routes/en/events/+page.server.ts';
import { load as loadEtEventsPage } from '../src/routes/et/events/+page.server.ts';
import { load as loadUkEventsPage } from '../src/routes/uk/events/+page.server.ts';
import { load as loadNewsListPage } from '../src/routes/news/+page.server.ts';
import { load as loadLearnPage } from '../src/routes/learn/+page.server.ts';
import { load as loadSitemapPage } from '../src/routes/sitemap/+page.server.ts';
import { entries as eventEntries, load as loadEventPage } from '../src/routes/events/[slug]/+page.server.ts';
import { entries as newsEntries, load as loadNewsPage } from '../src/routes/news/[slug]/+page.server.ts';
import { entries as topicEntries, load as loadTopicPage } from '../src/routes/events/topic/[topic]/+page.server.ts';

if (!process.env.DATABASE_URL?.trim()) {
  process.env.DATABASE_URL = resolveTestDatabaseUrl();
}
const { events } = await loadSiteCatalog({ connectionString: resolveTestDatabaseUrl() });
const beforeStart = new Date('2026-07-10T14:59:59Z');
const atStart = new Date('2026-07-10T15:00:00Z');
const afterEnd = new Date('2026-07-10T17:00:00Z');
const event: ClubEvent = {
  slug: 'test-event',
  title: 'Встреча для теста',
  description: 'Проверка структурированных данных.',
  startDate: '2026-07-10T18:00:00+03:00',
  endDate: '2026-07-10T20:00:00+03:00',
  status: 'scheduled',
  category: 'Дискуссия',
  offers: [{ price: 10, currency: 'EUR', url: 'https://example.com/tickets', availability: 'available' }],
};

test('event schema retains actual time, status and known offers, and provides Tallinn/image fallbacks', () => {
  const schema = eventSchema(event, beforeStart);
  assert.equal(schema.url, `${siteOrigin}${eventPath(event.slug)}`);
  assert.equal(schema.startDate, '2026-07-10T18:00:00+03:00');
  assert.equal(schema.eventStatus, 'https://schema.org/EventScheduled');
  assert.deepEqual(schema.location, {
    '@type': 'Place',
    name: 'Таллинн',
    address: {
      '@type': 'PostalAddress',
      addressLocality: 'Tallinn',
      addressCountry: 'EE',
    },
  });
  assert.deepEqual(schema.image, [`${siteOrigin}/images/og-cover.jpg`]);
  assert.deepEqual(schema.offers, [{
    '@type': 'Offer',
    price: 10,
    priceCurrency: 'EUR',
    url: 'https://example.com/tickets',
    validFrom: '2026-06-10T15:00:00Z',
    availability: 'https://schema.org/InStock',
  }]);
  assert.equal(organizationSchema.logo, `${siteOrigin}/images/logo-512.png`);
  assert.ok(organizationSchema.sameAs.includes(fientaOrganizerUrl));
  assert.deepEqual(eventSchema(event, beforeStart).performer, [
    {
      '@type': 'Organization',
      '@id': `${siteOrigin}/#organization`,
      name: 'GANT Club',
      url: `${siteOrigin}/`,
    },
  ]);
});

test('event schema keeps offers accurate across lifecycle statuses, online format, and fallbacks', () => {
  assert.equal(eventSchema(event, atStart).offers?.[0]?.availability, 'https://schema.org/SoldOut');
  assert.equal(eventSchema(event, afterEnd).eventStatus, 'https://schema.org/EventScheduled');
  const completedSchema = eventSchema({ ...event, status: 'completed' }, beforeStart);
  assert.equal(completedSchema.eventStatus, 'https://schema.org/EventScheduled');
  assert.equal(completedSchema.offers?.[0]?.availability, 'https://schema.org/SoldOut');
  assert.equal(eventSchema({ ...event, status: 'cancelled' }, beforeStart).eventStatus, 'https://schema.org/EventCancelled');
  assert.equal(eventSchema({ ...event, status: 'postponed' }, beforeStart).offers, undefined);

  const tgUpcoming = eventSchema(
    { ...event, offers: undefined, registrationUrl: 'https://t.me/GantClub' },
    beforeStart,
  );
  assert.equal(tgUpcoming.offers?.[0]?.price, 0);
  assert.equal(tgUpcoming.offers?.[0]?.url, 'https://t.me/GantClub');
  assert.equal(tgUpcoming.offers?.[0]?.availability, 'https://schema.org/InStock');

  const urlFallbackUpcoming = eventSchema(
    { ...event, offers: undefined, registrationUrl: undefined },
    beforeStart,
  );
  assert.equal(urlFallbackUpcoming.offers?.[0]?.url, `${siteOrigin}${eventPath(event.slug)}`);
  assert.equal(urlFallbackUpcoming.offers?.[0]?.priceCurrency, 'EUR');

  const pastNoOffers = eventSchema(
    { ...event, status: 'completed', offers: undefined, registrationUrl: undefined },
    beforeStart,
  );
  assert.equal(pastNoOffers.offers?.[0]?.price, 0);
  assert.equal(pastNoOffers.offers?.[0]?.availability, 'https://schema.org/SoldOut');

  const onlineSchema = eventSchema(
    { ...event, venue: undefined, format: 'Онлайн · Google Meet', offers: undefined, registrationUrl: 'https://t.me/GantClub' },
    beforeStart,
  );
  assert.equal(onlineSchema.eventAttendanceMode, 'https://schema.org/OnlineEventAttendanceMode');
  assert.deepEqual(onlineSchema.location, {
    '@type': 'VirtualLocation',
    url: 'https://t.me/GantClub',
  });

  const mixedOffers = eventSchema(
    {
      ...event,
      offers: [
        { price: 10, currency: 'EUR', url: 'https://fienta.com/x', availability: 'available' },
        { price: 20, currency: 'EUR', url: 'https://fienta.com/y' },
      ],
    },
    beforeStart,
  );
  assert.equal(mixedOffers.offers?.length, 1);
});

test('rescheduling and sold-out offers are preserved alongside a verified venue', () => {
  const rescheduled: ClubEvent = {
    ...event,
    status: 'rescheduled',
    previousStartDate: '2026-07-08T18:00:00+03:00',
    venue: { name: 'Test Venue', streetAddress: 'Test 1' },
    offers: [{ price: 10, currency: 'EUR', url: 'https://example.com/tickets', availability: 'sold-out' }],
  };

  const schema = eventSchema(rescheduled, beforeStart);
  assert.equal(schema.eventStatus, 'https://schema.org/EventRescheduled');
  assert.equal(schema.previousStartDate, rescheduled.previousStartDate);
  assert.equal(schema.location['@type'], 'Place');
  if (schema.location['@type'] === 'Place') {
    assert.equal(schema.location.address.streetAddress, 'Test 1');
  }
  assert.equal(schema.offers?.[0]?.availability, 'https://schema.org/SoldOut');
});

test('sitemap returns every canonical site and event URL once with valid metadata', async () => {
  const response = await getSitemap();
  assert.match(response.headers.get('content-type') ?? '', /application\/xml/);
  const xml = await response.text();
  const listed = [...xml.matchAll(/<loc>(.*?)<\/loc>/g)].map((match) => match[1]);
  const { articles } = await loadSiteCatalog();
  const topicHubs = getTopicHubs();
  const paths = [
    ...Object.values(sitePages).filter((path) => path !== sitePages.sitemap && path !== sitePages.models),
    ...topicHubs.map((hub) => topicPath(hub.slug)),
    ...events.map((item) => eventPath(item.slug)),
    ...getPublishedArticles(articles).map((item) => articlePath(item.slug)),
  ];
  assert.deepEqual(listed, paths.map((path) => `${siteOrigin}${path}`));
  assert.equal(new Set(listed).size, listed.length);

  const lastmods = [...xml.matchAll(/<lastmod>(.*?)<\/lastmod>/g)].map((match) => match[1]);
  assert.equal(lastmods.length, listed.length);
  for (const day of lastmods) {
    assert.match(day, /^\d{4}-\d{2}-\d{2}$/);
  }
  assert.ok(xml.includes('xmlns:image="http://www.google.com/schemas/sitemap-image/1.1"'));
  assert.ok(xml.includes(`${siteOrigin}/images/hero-tallinn-evening.webp`));
  assert.ok(listed.includes(`${siteOrigin}/en/`));
  assert.ok(listed.includes(`${siteOrigin}/et/`));
  assert.ok(listed.includes(`${siteOrigin}/uk/`));
  assert.ok(listed.includes(`${siteOrigin}/en/events/`));
  assert.ok(listed.includes(`${siteOrigin}/et/events/`));
  assert.ok(listed.includes(`${siteOrigin}/uk/events/`));
  assert.ok(listed.includes(`${siteOrigin}/events/topic/psychology/`));
  assert.ok(!listed.includes(`${siteOrigin}/sitemap/`));
  assert.ok(!listed.includes(`${siteOrigin}/models/`));

  const emptyXml = buildSitemapXml([], beforeStart);
  assert.ok(emptyXml.includes('<lastmod>2026-07-10</lastmod>'));
  assert.ok(emptyXml.includes(`${siteOrigin}/events/topic/psychology/`));
});

test('robots.txt allows public routes and names the canonical sitemap', async () => {
  const response = getRobots();
  assert.match(response.headers.get('content-type') ?? '', /text\/plain/);
  const text = await response.text();
  assert.ok(text.includes('User-agent: *\nAllow: /'));
  assert.ok(text.includes('Disallow: /admin/'));
  assert.ok(text.includes('Disallow: /api/admin/'));
  assert.ok(text.includes('Disallow: /api/mcp'));
  assert.ok(text.includes('Disallow: /*__data.json'));
  assert.ok(text.includes(`Sitemap: ${siteOrigin}/sitemap.xml`));
});

test('JSON-LD data cannot close a script element and round trips as JSON', () => {
  const data = [organizationSchema, { name: '</script><img src=x>' }];
  const content = serializeJsonLd(data);
  assert.ok(!content.includes('<'));
  assert.deepEqual(JSON.parse(content), data);
});

test('website and search breadcrumbs use the same publisher and canonical paths as the HTML', () => {
  assert.equal(websiteSchema.publisher['@id'], organizationSchema['@id']);
  assert.equal(websiteSchema.url, `${siteOrigin}/`);

  const items = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Афиша', path: sitePages.events },
    { name: event.title, path: eventPath(event.slug) },
  ];
  const breadcrumbs = breadcrumbsSchema(items);
  assert.equal(breadcrumbs['@type'], 'BreadcrumbList');
  assert.deepEqual(breadcrumbs.itemListElement.map((item) => item.position), [1, 2, 3]);
  assert.deepEqual(breadcrumbs.itemListElement.map((item) => item.item), items.map((item) => `${siteOrigin}${item.path}`));
});

test('llms.txt links to every event and advertises MCP, llms-full.txt, and RSS', async () => {
  const text = await (await getLlms()).text();
  for (const event of events) {
    assert.ok(text.includes(`[${event.title}](${siteOrigin}${eventPath(event.slug)})`));
  }
  assert.ok(text.includes(`${siteOrigin}/api/mcp`));
  assert.ok(text.includes(`${siteOrigin}/llms-full.txt`));
  assert.ok(text.includes(`${siteOrigin}/rss.xml`));
  assert.ok(text.includes(`${siteOrigin}/en/`));
  assert.ok(text.includes(`${siteOrigin}/et/`));
  assert.ok(!text.includes('https://fienta.com'));
});

test('llms-full.txt, rss.xml, Entity SEO fields, and hreflang alternates render cleanly', async () => {
  const fullRes = await getLlmsFull();
  assert.match(fullRes.headers.get('content-type') ?? '', /text\/plain/);
  const fullText = await fullRes.text();
  assert.ok(fullText.includes('Станислав Круз — CEO и главный организатор'));
  assert.ok(fullText.includes(clubTechDirector.name));
  assert.ok(fullText.includes('## Частые вопросы (FAQ)'));
  assert.ok(fullText.includes('https://gantclub.ee/api/mcp'));

  // Cover empty schedule branches and speaker without role in buildLlmsFullTxt
  const emptyFull = buildLlmsFullTxt([], beforeStart);
  assert.ok(emptyFull.includes('Новые даты готовятся'));
  assert.ok(emptyFull.includes('Архив пока пуст'));

  const customFull = buildLlmsFullTxt(
    [
      {
        ...event,
        speakers: [{ name: 'Спикер без роли' }],
        offers: undefined,
        registrationUrl: undefined,
        paragraphs: undefined,
        topics: undefined,
        topicSections: undefined,
        audience: undefined,
        keyQuestion: undefined,
      },
      {
        ...event,
        slug: 'venue-no-district',
        venue: { streetAddress: 'Narva mnt 1', lat: 59.437, lon: 24.76 },
        audience: ['Всем интересующимся'],
        topics: ['Первый тезис'],
        topicSections: [{ title: 'Блок 1', items: ['Пункт'] }],
        paragraphs: ['Первый абзац'],
        keyQuestion: 'Ключевой вопрос?',
      },
    ],
    beforeStart,
  );
  assert.ok(customFull.includes('Спикер: Спикер без роли'));
  assert.ok(customFull.includes('**О чём будем говорить:**'));
  assert.ok(customFull.includes('**О чём поговорим?:**'));
  assert.ok(customFull.includes('**Для кого эта встреча?:**'));
  assert.ok(customFull.includes('Главный вопрос вечера: Ключевой вопрос?'));

  const noRoleSchema = eventSchema({ ...event, speakers: [{ name: 'Спикер без роли' }] }, beforeStart);
  assert.deepEqual(noRoleSchema.performer, [{ '@type': 'Person', name: 'Спикер без роли' }]);

  const rssRes = await getRss();
  assert.match(rssRes.headers.get('content-type') ?? '', /application\/rss\+xml/);
  const rssText = await rssRes.text();
  assert.ok(rssText.includes('<rss version="2.0"'));

  const calRes = await getCalendarIcs();
  assert.match(calRes.headers.get('content-type') ?? '', /text\/calendar/);
  const calText = await calRes.text();
  assert.ok(calText.includes('BEGIN:VCALENDAR'));
  assert.ok(calText.includes('X-WR-CALNAME:GANT Club Tallinn'));
  assert.ok(rssText.includes(`href="${siteOrigin}/rss.xml"`));
  assert.ok(rssText.includes(`${siteOrigin}/events/love-market/`));

  const customRss = buildRssXml([{ ...event, title: 'A & B <C> "D" \'E\'' }], beforeStart);
  assert.ok(customRss.includes('A &amp; B &lt;C&gt; &quot;D&quot; &apos;E&apos;'));

  const sampleArticles: ClubArticle[] = [
    {
      id: 'gant-news-test',
      slug: 'news-test',
      kind: 'news',
      status: 'published',
      publishedAt: '2026-07-09T10:00:00+03:00',
      updatedAt: '2026-07-11T10:00:00+03:00',
      title: 'Тестовая новость',
      summary: 'Описание новости.',
      body: 'Полный текст новости.',
      image: { url: '/images/og-cover.jpg', alt: 'Cover', width: 1200, height: 630 },
    },
    {
      id: 'gant-article-no-img',
      slug: 'article-no-img',
      kind: 'article',
      status: 'published',
      publishedAt: '2026-07-05T10:00:00+03:00',
      title: 'Статья без обложки',
      summary: 'Описание статьи.',
      body: 'Текст.',
    },
  ];
  const fullWithArticles = buildLlmsFullTxt([event], beforeStart, sampleArticles);
  assert.ok(fullWithArticles.includes('## Новости и статьи (2)'));
  assert.ok(fullWithArticles.includes(`${siteOrigin}/news/news-test/`));

  const rssWithArticles = buildRssXml([event], beforeStart, sampleArticles);
  assert.ok(rssWithArticles.includes(`${siteOrigin}/news/news-test/`));
  assert.ok(rssWithArticles.includes('<category>Новость</category>'));

  const sitemapWithArticles = buildSitemapXml([event], new Date('2027-01-01T10:00:00Z'), [
    ...sampleArticles,
    { ...sampleArticles[1], slug: 'recent-article', publishedAt: '2026-12-20T10:00:00+02:00' },
    { ...sampleArticles[1], slug: 'future-article', publishedAt: '2028-01-01T10:00:00+02:00' },
  ]);
  assert.ok(sitemapWithArticles.includes(`${siteOrigin}/news/`));
  assert.ok(sitemapWithArticles.includes(`${siteOrigin}/news/news-test/`));
  assert.ok(sitemapWithArticles.includes(`${siteOrigin}/news/article-no-img/`));
  assert.ok(sitemapWithArticles.includes(`${siteOrigin}/news/recent-article/`));
  assert.ok(sitemapWithArticles.includes(`${siteOrigin}/news/future-article/`));

  assert.deepEqual(languageSwitcher.map((item) => item.label), ['ET', 'RU', 'EN', 'UK']);
  assert.equal(resolveLocaleFromPath('/et'), 'et');
  assert.equal(resolveLocaleFromPath('/et/'), 'et');
  assert.equal(resolveLocaleFromPath('/en/about'), 'en');
  assert.equal(resolveLocaleFromPath('/uk'), 'uk');
  assert.equal(resolveLocaleFromPath('/uk/'), 'uk');
  assert.equal(resolveLocaleFromPath('/events/'), 'ru');
  assert.equal(getNavigationForLocale('et')[0].label, 'Kava');
  assert.equal(getNavigationForLocale('et')[0].href, sitePages.etEvents);
  assert.equal(getNavigationForLocale('en')[0].label, 'Events');
  assert.equal(getNavigationForLocale('en')[0].href, sitePages.enEvents);
  assert.equal(getNavigationForLocale('uk')[0].label, 'Афіша');
  assert.equal(getNavigationForLocale('uk')[0].href, sitePages.ukEvents);
  assert.equal(getNavigationForLocale('ru')[0].label, 'Афиша');
  assert.equal(getNavigationForLocale('ru')[0].href, sitePages.events);
  assert.equal(eventsAlternates.length, 5);

  assert.equal(organizationSchema.alternateName, 'GANT Discussion Club');
  assert.equal(organizationSchema.founder.name, clubFounder.name);
  assert.equal(organizationSchema.founder.jobTitle, clubFounder.role);
  assert.equal(organizationSchema.member.name, clubTechDirector.name);
  assert.equal(organizationSchema.member.jobTitle, clubTechDirector.role);
  assert.deepEqual(organizationSchema.knowsLanguage, ['ru', 'en', 'et', 'uk']);
  assert.equal(homeAlternates.length, 5);
  assert.ok(enClubFaq.length >= 4);
  assert.ok(etClubFaq.length >= 4);
  assert.ok(ukClubFaq.length >= 4);
});

test('buildTicketUrl, serializeJsonLd, faqPageSchema, eventListSchema, and venue name fallback work properly', () => {
  const fientaUrl = buildTicketUrl('https://fienta.com/et/duhi-vne-pravil', 'perfume-beyond-rules');
  assert.equal(
    fientaUrl,
    'https://fienta.com/et/duhi-vne-pravil?utm_source=gantclub.ee&utm_medium=site&utm_campaign=perfume-beyond-rules',
  );
  assert.equal(
    buildTicketUrl('https://fienta.com/et/duhi-vne-pravil?ticket=42', 'perfume-beyond-rules'),
    'https://fienta.com/et/duhi-vne-pravil?ticket=42&utm_source=gantclub.ee&utm_medium=site&utm_campaign=perfume-beyond-rules',
  );
  assert.equal(
    buildTicketUrl('https://fienta.com/et/talk#top', 'talk'),
    'https://fienta.com/et/talk?utm_source=gantclub.ee&utm_medium=site&utm_campaign=talk#top',
  );
  assert.equal(buildTicketUrl('http://fienta.com/et/talk?utm_source=manual', 'talk'), 'http://fienta.com/et/talk?utm_source=manual');
  assert.equal(buildTicketUrl('https://sub.fienta.com/et/talk', 'talk'), 'https://sub.fienta.com/et/talk');
  assert.equal(buildTicketUrl(fientaUrl, 'other'), fientaUrl);
  assert.equal(buildTicketUrl('https://example.com/tickets', 'slug'), 'https://example.com/tickets');
  assert.equal(absoluteUrl('https://example.com/path'), 'https://example.com/path');
  assert.equal(serializeJsonLd({ ok: 'plain' }), '{"ok":"plain"}');
  assert.equal(serializeJsonLd({ xss: '<script>' }), '{"xss":"\\u003cscript>"}');

  const faqSchema = faqPageSchema(clubFaq);
  assert.equal(faqSchema['@type'], 'FAQPage');
  assert.equal(faqSchema.mainEntity.length, clubFaq.length);

  const listSchema = eventListSchema([event]);
  assert.equal(listSchema['@type'], 'ItemList');
  assert.equal(listSchema.itemListElement[0].url, `${siteOrigin}${eventPath(event.slug)}`);

  const namedVenueSchema = eventSchema({ ...event, venue: { name: 'Secret Studio' } }, beforeStart);
  assert.equal(namedVenueSchema.location['@type'], 'Place');
  if (namedVenueSchema.location['@type'] === 'Place') {
    assert.equal(namedVenueSchema.location.name, 'Secret Studio');
  }
});

test('eventSchema includes GeoCoordinates, image, speakers, and SvelteKit server loaders resolve routes or 404', async () => {
  const fullEvent: ClubEvent = {
    ...event,
    status: 'rescheduled',
    previousStartDate: '2026-07-08T18:00:00+03:00',
    venue: { name: 'Art Gallery', streetAddress: 'Roseni 10', postalCode: '10111', lat: 59.439437, lon: 24.755928 },
    speakers: [{ name: 'Станислав Круз', role: 'Основатель клуба' }],
    languages: ['ru'],
    image: { url: '/images/test.webp', alt: 'Alt', width: 800, height: 600 },
  };
  const schema = eventSchema(fullEvent, beforeStart);
  assert.equal(schema.location['@type'], 'Place');
  if (schema.location['@type'] === 'Place') {
    assert.deepEqual(schema.location.geo, {
      '@type': 'GeoCoordinates',
      latitude: 59.439437,
      longitude: 24.755928,
    });
  }
  assert.deepEqual(schema.inLanguage, ['ru']);
  assert.deepEqual(schema.image, [`${siteOrigin}/images/test.webp`]);
  assert.deepEqual(schema.performer, [{ '@type': 'Person', name: 'Станислав Круз', jobTitle: 'Основатель клуба' }]);

  const customXml = buildSitemapXml([fullEvent], beforeStart);
  assert.ok(customXml.includes(`<image:loc>${siteOrigin}/images/test.webp</image:loc>`));

  const escapedXml = buildSitemapXml(
    [{ ...fullEvent, image: { ...fullEvent.image!, alt: 'A & B', url: '/images/test.webp', width: 800, height: 600 }, title: 'A & B <C> "D" \'E\'' }],
    beforeStart,
  );
  assert.ok(escapedXml.includes('<image:title>A &amp; B &lt;C&gt; &quot;D&quot; &apos;E&apos;</image:title>'));

  const layoutData = await loadLayout();
  assert.ok(Number.isFinite(layoutData.initialTime) && layoutData.initialTime > 0);
  assert.equal('events' in layoutData, false);

  const [homeData, aboutData, eventsData, archiveData, contactsData, enData, etData, ukData, enEventsData, etEventsData, ukEventsData, newsListData, learnData, sitemapData] = await Promise.all([
    loadHomePage(),
    loadAboutPage(),
    loadEventsPage(),
    loadArchivePage(),
    loadContactsPage(),
    loadEnPage(),
    loadEtPage(),
    loadUkPage(),
    loadEnEventsPage(),
    loadEtEventsPage(),
    loadUkEventsPage(),
    loadNewsListPage(),
    loadLearnPage(),
    loadSitemapPage(),
  ]);
  assert.equal(homeData.events.length, events.length);
  assert.equal(homeData.events.every((item) => item.paragraphs === undefined), true);
  assert.equal(aboutData.metrics.totalEvents, events.length);
  assert.ok(aboutData.metrics.publishedArticlesCount > 0);
  assert.equal(homeData.publishedArticlesCount, aboutData.metrics.publishedArticlesCount);
  assert.equal(enData.publishedArticlesCount, aboutData.metrics.publishedArticlesCount);
  assert.equal(etData.publishedArticlesCount, aboutData.metrics.publishedArticlesCount);
  assert.equal(ukData.publishedArticlesCount, aboutData.metrics.publishedArticlesCount);
  assert.equal(eventsData.events.length, events.length);
  assert.equal(archiveData.events.length, events.length);
  assert.ok(contactsData.events.length > 0);
  assert.ok(contactsData.events.every((item) => item.venue?.streetAddress && item.venue.lat !== undefined && item.venue.lon !== undefined));
  assert.equal(enData.events.length, events.length);
  assert.equal(etData.events.length, events.length);
  assert.equal(ukData.events.length, events.length);
  assert.equal(enEventsData.events.length, events.length);
  assert.equal(etEventsData.events.length, events.length);
  assert.equal(ukEventsData.events.length, events.length);
  assert.ok(newsListData.articles.length > 0 && newsListData.articles.every((item) => item.body === ''));
  assert.equal(learnData.articles.length, newsListData.articles.length);
  assert.equal(sitemapData.events.length, events.length);
  assert.equal(sitemapData.articles.length, newsListData.articles.length);

  assert.equal(layoutPrerender, true);
  assert.equal(layoutTrailingSlash, 'always');

  const noGeoSchema = eventSchema({ ...event, languages: [], venue: { streetAddress: 'Tondi 27' }, offers: [{ price: 10, currency: 'EUR', url: 'https://fienta.com/x' }] }, beforeStart);
  assert.equal(noGeoSchema.location['@type'], 'Place');
  if (noGeoSchema.location['@type'] === 'Place') {
    assert.equal(noGeoSchema.location.geo, undefined);
  }
  assert.equal(noGeoSchema.inLanguage, undefined);
  assert.equal(noGeoSchema.offers?.[0]?.availability, 'https://schema.org/InStock');
  assert.equal(noGeoSchema.offers?.[0]?.url, `${'https://fienta.com/x'}?utm_source=gantclub.ee&utm_medium=site&utm_campaign=test-event`);

  const slugs = (await eventEntries()).map((entry: { slug: string }) => entry.slug);
  assert.deepEqual(slugs, events.map((ev) => ev.slug));
  const found = await loadEventPage({ params: { slug: 'love-market' } });
  assert.equal(found.event.slug, 'love-market');
  assert.ok(Array.isArray(found.sameTopicEvents));
  await assert.rejects(
    () => loadEventPage({ params: { slug: 'does-not-exist' } }),
    (err: unknown) => (err as { status?: number })?.status === 404,
  );

  const hubSlugs = (await topicEntries()).map((entry: { topic: string }) => entry.topic);
  assert.equal(hubSlugs.length, getTopicHubs().length);
  assert.ok(hubSlugs.includes('psychology'));
  assert.equal(findTopicBySlug('psychology')?.category, 'Психология и саморазвитие');
  assert.equal(findTopicByCategory('Психология и саморазвитие')?.slug, 'psychology');
  assert.equal(findTopicByCategory('Несуществующая категория'), undefined);
  const psychTopic = await loadTopicPage({ params: { topic: 'psychology' } });
  assert.equal(psychTopic.topic.slug, 'psychology');
  assert.ok(Array.isArray(psychTopic.events));
  const partiesTopic = await loadTopicPage({ params: { topic: 'parties' } });
  assert.equal(partiesTopic.topic.slug, 'parties');
  assert.ok(partiesTopic.events.length > 0);
  await assert.rejects(
    () => loadTopicPage({ params: { topic: 'no-such-topic' } }),
    (err: unknown) => (err as { status?: number })?.status === 404,
  );

  const newsSlugs = (await newsEntries()).map((entry: { slug: string }) => entry.slug);
  assert.ok(newsSlugs.includes('welcome-to-gant-club-tallinn'));
  assert.ok(newsSlugs.includes('discussion-ideas'));
  assert.equal(discussionIdeas.length, 5);
  assert.equal(discussionIdeas.reduce((sum, cluster) => sum + cluster.topics.length, 0), 15);
  const foundArticle = await loadNewsPage({ params: { slug: 'welcome-to-gant-club-tallinn' } });
  assert.equal(foundArticle.article.slug, 'welcome-to-gant-club-tallinn');
  await assert.rejects(
    () => loadNewsPage({ params: { slug: 'missing-article' } }),
    (err: unknown) => (err as { status?: number })?.status === 404,
  );
});

test('resolveEventEndDate and buildEventPageTitle cover explicit, offset, UTC, speaker, and category fallbacks', () => {
  assert.equal(resolveEventEndDate('2026-07-10T18:00:00+03:00', '2026-07-10T21:00:00+03:00'), '2026-07-10T21:00:00+03:00');
  assert.equal(resolveEventEndDate('2027-01-17T16:00:00+02:00'), '2027-01-17T18:00:00+02:00');
  assert.equal(resolveEventEndDate('2027-01-17T16:00:00-05:00'), '2027-01-17T18:00:00-05:00');
  assert.equal(resolveEventEndDate('2027-01-17T16:00:00Z'), '2027-01-17T18:00:00Z');

  const noEndSchema = eventSchema({ ...event, endDate: undefined }, beforeStart);
  assert.equal(noEndSchema.endDate, '2026-07-10T20:00:00+03:00');

  assert.equal(
    buildEventPageTitle({ ...event, speakers: [{ name: 'Андрей Кедрин' }] }),
    'Встреча для теста — Андрей Кедрин, Таллинн | GANT Club',
  );
  assert.equal(
    buildEventPageTitle({ ...event, speakers: [] }),
    'Встреча для теста — дискуссия в Таллинне | GANT Club',
  );
  assert.equal(
    buildEventPageTitle({ ...event, speakers: undefined }),
    'Встреча для теста — дискуссия в Таллинне | GANT Club',
  );
  const compactTitle = buildEventPageTitle({
    ...event,
    title: 'Рынок любви. Мужчины выходят из игры?',
    speakers: [{ name: 'Станислав Круз' }],
  });
  assert.equal(compactTitle, 'Рынок любви. Мужчины выходят из игры? | GANT Club');
  assert.ok(compactTitle.length <= 60);

  const clampedLongTitle = buildEventPageTitle({
    ...event,
    title: 'Искусственный интеллект: как стать нужным на рынке труда?',
    speakers: [{ name: 'Денис Степулёнок' }],
  });
  assert.ok(clampedLongTitle.length <= 60);
  assert.ok(clampedLongTitle.endsWith(' | GANT Club'));

  assert.equal(
    clampSeoText('Короткое описание.', 155),
    'Короткое описание.',
  );
  assert.ok(
    clampSeoText('Очень длинное описание встречи в дискуссионном клубе GANT в Таллинне, которое превышает допустимый лимит в сто пятьдесят пять символов и должно обрезаться по границе слова.', 155).length <= 155,
  );
  assert.equal(clampSeoText('A'.repeat(30), 10), 'AAAAAAAAA…');
  assert.equal(buildMetaDescription('Краткий текст.'), 'Краткий текст.');
  assert.equal(buildMetaDescription('Короткое описание статьи.', 14), 'Короткое…');
  assert.ok(buildArticlePageTitle({ title: 'Короткая статья' }).length <= 60);
  assert.ok(
    buildArticlePageTitle({ title: 'Очень длинный заголовок учебника по безопасности и поисковому продвижению' }).length <= 60,
  );
  const taggedDup = buildEventPageTitle({ ...event, speakers: undefined }, '12.01.2026');
  assert.ok(taggedDup.includes('(12.01.2026) | GANT Club'));
  assert.ok(taggedDup.length <= 60);
  const longTaggedDup = buildEventPageTitle(
    { ...event, title: 'Дискуссионный вечер "Зависимость и созависимость"', speakers: undefined },
    '12.01.2026',
  );
  assert.ok(longTaggedDup.endsWith('(12.01.2026) | GANT Club'));
  assert.ok(longTaggedDup.length <= 60);
});

test('hooks.server handle sets html lang attribute for ru, en, et, and uk routes', async () => {
  const cases: Array<[string, string]> = [
    ['/', 'ru'],
    ['/events/love-market', 'ru'],
    ['/en', 'en'],
    ['/en/events', 'en'],
    ['/et', 'et'],
    ['/et/events', 'et'],
    ['/uk', 'uk'],
    ['/uk/events', 'uk'],
  ];

  for (const [pathname, expectedLang] of cases) {
    let transformed = '';
    const response = await handle({
      event: { url: new URL(`https://gantclub.ee${pathname}`) } as Parameters<typeof handle>[0]['event'],
      resolve: (async (_ev: unknown, opts?: { transformPageChunk?: (arg: { html: string; done: boolean }) => string }) => {
        transformed = opts?.transformPageChunk?.({ html: '<html lang="ru"><body>ok</body></html>', done: true }) ?? '';
        return new Response(transformed);
      }) as Parameters<typeof handle>[0]['resolve'],
    });
    assert.equal(await response.text(), `<html lang="${expectedLang}"><body>ok</body></html>`);
  }
});
