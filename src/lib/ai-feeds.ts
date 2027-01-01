import { articleKindLabels, articlePath, getPublishedArticles, type ClubArticle } from './articles.ts';
import { statusLabels } from './event-labels.ts';
import {
  buildClubVenues,
  contactEmail,
  contactPhone,
  eventPath,
  formatEventDate,
  formatEventTime,
  formatTicketPrice,
  getEventStatus,
  getTicketOffer,
  getVenueLabel,
  partitionSchedule,
  sortEventsChronologically,
  telegramUrl,
  type ClubEvent,
} from './events.ts';
import {
  absoluteUrl,
  buildTicketUrl,
  clubFaq,
  clubFormats,
  clubFounder,
  clubTechDirector,
  siteName,
  sitePages,
} from './site.ts';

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

function formatEventMarkdown(event: ClubEvent, now: Date, includeProgram: boolean): string {
  const status = getEventStatus(event, now);
  const offer = getTicketOffer(event, now);
  const url = absoluteUrl(eventPath(event.slug));

  const lines: string[] = [
    `### ${event.title}`,
    `- URL: ${url}`,
    `- Категория: ${event.category} | Статус: ${statusLabels[status]}`,
    `- Дата и время: ${formatEventDate(event)} · ${formatEventTime(event)} (Europe/Tallinn)`,
    `- Площадка: ${getVenueLabel(event)}`,
  ];

  if (event.speakers?.length) {
    const speakerList = event.speakers
      .map((s) => (s.role ? `${s.name} (${s.role})` : s.name))
      .join(', ');
    lines.push(`- Спикер: ${speakerList}`);
  }

  if (offer) {
    lines.push(`- Билеты: ${formatTicketPrice(offer)} — ${buildTicketUrl(offer.url, event.slug)}`);
  } else if (event.registrationUrl && status === 'upcoming') {
    lines.push(`- Регистрация: ${event.registrationUrl}`);
  }

  lines.push('', event.description);

  if (includeProgram) {
    if (event.paragraphs?.length) {
      lines.push('', ...event.paragraphs);
    }
    if (event.topics?.length) {
      lines.push('', `**${event.topicsTitle ?? 'О чём будем говорить'}:**`);
      for (const topic of event.topics) {
        lines.push(`- ${topic}`);
      }
    }
    if (event.topicSections?.length) {
      lines.push('', `**${event.topicsTitle ?? 'О чём поговорим?'}:**`);
      for (const section of event.topicSections) {
        lines.push(`- **${section.title}:** ${section.items.join('; ')}`);
      }
    }
    if (event.audience?.length) {
      lines.push('', `**${event.audienceTitle ?? 'Для кого эта встреча?'}:** ${event.audience.join(' ')}`);
    }
    if (event.keyQuestion) {
      lines.push('', `> Главный вопрос вечера: ${event.keyQuestion}`);
    }
  }

  return lines.join('\n');
}

export function buildLlmsFullTxt(
  allEvents: readonly ClubEvent[],
  now: Date = new Date(),
  allArticles: readonly ClubArticle[] = [],
): string {
  const chronological = sortEventsChronologically(allEvents);
  const schedule = partitionSchedule(chronological, now);
  const venues = buildClubVenues(chronological, now);

  const sections: string[] = [
    `# ${siteName} (GANT Discussion Club) — Полный контекст для ИИ-агентов`,
    '',
    `> GANT Discussion Club — русскоязычный дискуссионный и культурный клуб в Таллинне (Эстония), основанный ${clubFounder.name}. Камерные вечерние встречи о культуре, отношениях, релокации, технологиях, ИИ и личном опыте на уютных площадках Таллинна. Билеты обычно стоят 10–25 EUR через Fienta или по записи в Telegram @GantClub.`,
    '',
    '## Ключевые факты',
    `- Город: Таллинн, Эстония`,
    `- Основатель: ${clubFounder.name} — ${clubFounder.role}`,
    `- ${clubTechDirector.responsibility}: ${clubTechDirector.name} (${clubTechDirector.telegramUrl})`,
    `- Основной язык встреч: русский (обзорные страницы: [RU](${absoluteUrl(sitePages.home)}), [EN](${absoluteUrl(sitePages.en)}), [ET](${absoluteUrl(sitePages.et)}), [UK](${absoluteUrl(sitePages.uk)}))`,
    `- Контакты: Telegram ${telegramUrl} | Email: ${contactEmail} | Тел.: ${contactPhone}`,
    `- Индексы и API: [llms.txt](${absoluteUrl('/llms.txt')}) | [RSS](${absoluteUrl('/rss.xml')}) | [Sitemap](${absoluteUrl('/sitemap.xml')}) | MCP: ${absoluteUrl('/api/mcp')}`,
    '',
    '## Форматы встреч',
    ...clubFormats.map((f) => `- **${f.title}** (${f.topics}): ${f.summary}`),
    '',
    '## Площадки в Таллинне',
    ...venues.map((v) => `- **${v.title}** — ${v.streetAddress}${v.district ? ` (${v.district})` : ''}, Tallinn (${v.googleMapsUrl})`),
    '',
    `## Ближайшие встречи (${schedule.upcoming.length})`,
  ];

  if (schedule.upcoming.length > 0) {
    for (const event of schedule.upcoming) {
      sections.push('', formatEventMarkdown(event, now, true));
    }
  } else {
    sections.push('', 'Новые даты готовятся и скоро появятся в афише.');
  }

  sections.push('', `## Прошедшие встречи (${schedule.past.length})`);
  if (schedule.past.length > 0) {
    for (const event of schedule.past) {
      sections.push('', formatEventMarkdown(event, now, false));
    }
  } else {
    sections.push('', 'Архив пока пуст.');
  }

  const publishedArticles = getPublishedArticles(allArticles);
  if (publishedArticles.length > 0) {
    sections.push('', `## Новости и статьи (${publishedArticles.length})`);
    for (const article of publishedArticles) {
      sections.push(
        '',
        `### ${article.title}`,
        `- URL: ${absoluteUrl(articlePath(article.slug))}`,
        `- Тип: ${articleKindLabels[article.kind]} | Дата: ${article.publishedAt}`,
        '',
        article.summary,
      );
    }
  }

  sections.push('', '## Частые вопросы (FAQ)');
  for (const item of clubFaq) {
    sections.push('', `### ${item.question}`, item.answer);
  }

  return `${sections.join('\n')}\n`;
}

export function buildRssXml(
  allEvents: readonly ClubEvent[],
  now: Date = new Date(),
  allArticles: readonly ClubArticle[] = [],
): string {
  const eventFeedItems = allEvents.map((event) => {
    const link = absoluteUrl(eventPath(event.slug));
    const ts = Date.parse(event.startDate);
    const speakerInfo = event.speakers?.length
      ? ` · Спикер: ${event.speakers.map((s) => s.name).join(', ')}`
      : '';
    const summary = `${formatEventDate(event)}, ${formatEventTime(event)} · ${getVenueLabel(event)}${speakerInfo}. ${event.description}`;
    return {
      ts,
      xml: `    <item>
      <title>${escapeXml(event.title)}</title>
      <link>${escapeXml(link)}</link>
      <guid isPermaLink="true">${escapeXml(link)}</guid>
      <pubDate>${new Date(ts).toUTCString()}</pubDate>
      <category>${escapeXml(event.category)}</category>
      <description>${escapeXml(summary)}</description>
    </item>`,
    };
  });

  const articleFeedItems = getPublishedArticles(allArticles).map((article) => {
    const link = absoluteUrl(articlePath(article.slug));
    const ts = Date.parse(article.publishedAt);
    return {
      ts,
      xml: `    <item>
      <title>${escapeXml(article.title)}</title>
      <link>${escapeXml(link)}</link>
      <guid isPermaLink="true">${escapeXml(link)}</guid>
      <pubDate>${new Date(ts).toUTCString()}</pubDate>
      <category>${escapeXml(articleKindLabels[article.kind])}</category>
      <description>${escapeXml(article.summary)}</description>
    </item>`,
    };
  });

  const itemsXml = [...eventFeedItems, ...articleFeedItems]
    .sort((a, b) => b.ts - a.ts)
    .map((entry) => entry.xml)
    .join('\n');

  return `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">
  <channel>
    <title>${escapeXml(`${siteName} — дискуссионный клуб в Таллинне`)}</title>
    <link>${escapeXml(absoluteUrl(sitePages.home))}</link>
    <atom:link href="${escapeXml(absoluteUrl('/rss.xml'))}" rel="self" type="application/rss+xml" />
    <description>${escapeXml('Афиша встреч, открытых дискуссий и культурных событий GANT Club в Таллинне.')}</description>
    <language>ru</language>
    <lastBuildDate>${now.toUTCString()}</lastBuildDate>
${itemsXml}
  </channel>
</rss>
`;
}
