import { articlePath, getPublishedArticles, type ClubArticle } from './articles.ts';
import { eventPath, getEventStatus, tallinnCalendarDay, type ClubEvent } from './events.ts';
import { absoluteUrl, sitePages } from './site.ts';
import { getTopicHubs, topicPath } from './topics.ts';

interface SitemapImage {
  url: string;
  title: string;
}

interface SitemapUrlEntry {
  loc: string;
  lastmod: string;
  changefreq: 'daily' | 'weekly' | 'monthly';
  priority: string;
  images?: readonly SitemapImage[];
}

const XML_ESCAPE_MAP: Record<string, string> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&apos;',
};

function escapeXml(value: string): string {
  return /[&<>"']/.test(value) ? value.replace(/[&<>"']/g, (ch) => XML_ESCAPE_MAP[ch]) : value;
}

function eventLastMod(event: ClubEvent, releaseDay: string): string {
  const eventDay = (event.endDate ?? event.startDate).slice(0, 10);
  // Never emit a future <lastmod>; cap at current release date in Europe/Tallinn.
  return eventDay <= releaseDay ? eventDay : releaseDay;
}

function renderEntryXml(entry: SitemapUrlEntry): string {
  const imageXml = (entry.images ?? [])
    .map(
      (img) =>
        `\n    <image:image>\n      <image:loc>${escapeXml(img.url)}</image:loc>\n      <image:title>${escapeXml(img.title)}</image:title>\n    </image:image>`,
    )
    .join('');

  return `  <url>
    <loc>${escapeXml(entry.loc)}</loc>
    <lastmod>${escapeXml(entry.lastmod)}</lastmod>
    <changefreq>${entry.changefreq}</changefreq>
    <priority>${entry.priority}</priority>${imageXml}
  </url>`;
}

export const STATIC_PAGES_LASTMOD = '2026-12-16';

export function buildSitemapXml(
  allEvents: readonly ClubEvent[],
  now: Date = new Date(),
  allArticles: readonly ClubArticle[] = [],
): string {
  const releaseDay = tallinnCalendarDay(now);

  const eventEntries: SitemapUrlEntry[] = allEvents.map((event) => {
    const status = getEventStatus(event, now);
    const completed = status === 'completed';
    return {
      loc: absoluteUrl(eventPath(event.slug)),
      lastmod: eventLastMod(event, releaseDay),
      changefreq: completed ? 'monthly' : 'weekly',
      priority: completed ? '0.6' : '0.8',
      images: event.image
        ? [{ url: absoluteUrl(event.image.url), title: event.title }]
        : undefined,
    };
  });

  const publishedArticles = getPublishedArticles(allArticles);
  const articleEntries: SitemapUrlEntry[] = publishedArticles.map((article) => {
    const articleDay = tallinnCalendarDay(new Date(article.updatedAt ?? article.publishedAt));
    return {
      loc: absoluteUrl(articlePath(article.slug)),
      lastmod: articleDay <= releaseDay ? articleDay : releaseDay,
      changefreq: 'monthly',
      priority: '0.7',
      images: article.image
        ? [{ url: absoluteUrl(article.image.url), title: article.title }]
        : undefined,
    };
  });

  const scheduleLastMod = eventEntries.reduce(
    (latest, entry) => (entry.lastmod > latest ? entry.lastmod : latest),
    eventEntries.length > 0 ? eventEntries[0].lastmod : releaseDay,
  );
  const newsLastMod = articleEntries.reduce(
    (latest, entry) => (entry.lastmod > latest ? entry.lastmod : latest),
    STATIC_PAGES_LASTMOD,
  );

  type SitemapStaticPath = Exclude<
    (typeof sitePages)[keyof typeof sitePages],
    typeof sitePages.sitemap | typeof sitePages.models
  >;

  const pageMeta: Record<
    SitemapStaticPath,
    { lastmod: string; changefreq: SitemapUrlEntry['changefreq']; priority: string; images?: readonly SitemapImage[] }
  > = {
    [sitePages.home]: {
      lastmod: scheduleLastMod,
      changefreq: 'daily',
      priority: '1.0',
      images: [
        {
          url: absoluteUrl('/images/hero-tallinn-evening.webp'),
          title: 'Вечерняя встреча GANT Discussion Club в Таллинне',
        },
      ],
    },
    [sitePages.events]: { lastmod: scheduleLastMod, changefreq: 'daily', priority: '0.9' },
    [sitePages.archive]: { lastmod: scheduleLastMod, changefreq: 'weekly', priority: '0.7' },
    [sitePages.news]: { lastmod: newsLastMod, changefreq: 'weekly', priority: '0.8' },
    [sitePages.learn]: { lastmod: newsLastMod, changefreq: 'weekly', priority: '0.9' },
    [sitePages.about]: {
      lastmod: STATIC_PAGES_LASTMOD,
      changefreq: 'monthly',
      priority: '0.8',
      images: [
        {
          url: absoluteUrl('/images/club-table.webp'),
          title: 'Камерная обстановка встреч GANT Club в Таллинне',
        },
      ],
    },
    [sitePages.contacts]: { lastmod: STATIC_PAGES_LASTMOD, changefreq: 'monthly', priority: '0.7' },
    [sitePages.en]: { lastmod: scheduleLastMod, changefreq: 'weekly', priority: '0.8' },
    [sitePages.et]: { lastmod: scheduleLastMod, changefreq: 'weekly', priority: '0.8' },
    [sitePages.uk]: { lastmod: scheduleLastMod, changefreq: 'weekly', priority: '0.8' },
    [sitePages.enEvents]: { lastmod: scheduleLastMod, changefreq: 'daily', priority: '0.8' },
    [sitePages.etEvents]: { lastmod: scheduleLastMod, changefreq: 'daily', priority: '0.8' },
    [sitePages.ukEvents]: { lastmod: scheduleLastMod, changefreq: 'daily', priority: '0.8' },
  };

  const staticPaths: readonly SitemapStaticPath[] = [
    sitePages.home,
    sitePages.events,
    sitePages.archive,
    sitePages.news,
    sitePages.learn,
    sitePages.about,
    sitePages.contacts,
    sitePages.en,
    sitePages.et,
    sitePages.uk,
    sitePages.enEvents,
    sitePages.etEvents,
    sitePages.ukEvents,
  ];

  const staticEntries: SitemapUrlEntry[] = staticPaths.map((path) => {
    const meta = pageMeta[path];
    return {
      loc: absoluteUrl(path),
      lastmod: meta.lastmod,
      changefreq: meta.changefreq,
      priority: meta.priority,
      images: meta.images,
    };
  });

  const topicEntries: SitemapUrlEntry[] = getTopicHubs().map((hub) => {
    const hubDates = allEvents
      .filter((event) => event.category === hub.category)
      .map((event) => eventLastMod(event, releaseDay))
      .sort();
    return {
      loc: absoluteUrl(topicPath(hub.slug)),
      lastmod: hubDates.length > 0 ? hubDates[hubDates.length - 1] : STATIC_PAGES_LASTMOD,
      changefreq: 'weekly',
      priority: '0.8',
    };
  });

  const entries = [...staticEntries, ...topicEntries, ...eventEntries, ...articleEntries];
  return `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"
        xmlns:image="http://www.google.com/schemas/sitemap-image/1.1">
${entries.map(renderEntryXml).join('\n')}
</urlset>
`;
}
