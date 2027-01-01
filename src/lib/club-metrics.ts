import type { ClubArticle } from './articles.ts';
import { getClubVenues, getSchedule, telegramUrl, type ClubEvent, type Locale } from './events.ts';
import { sitePages } from './site.ts';

export const TELEGRAM_COMMUNITY_MEMBERS = 3000;

export interface ClubMetricsSummary {
  totalEvents: number;
  pastEvents: number;
  upcomingEvents: number;
  venuesCount: number;
  topicsCount: number;
  publishedArticlesCount: number;
  telegramMembersLabel: string;
}

export interface ClubMetricItem {
  id: 'events' | 'venues' | 'topics' | 'articles' | 'community';
  value: string;
  label: string;
  detail: string;
  href: string;
  external?: boolean;
}

export interface ClubMetricsCopy {
  kicker: string;
  heading: string;
  note: string;
}

export function countPublishedArticles(articles: readonly Pick<ClubArticle, 'status'>[]): number {
  let count = 0;
  for (const article of articles) {
    if (article.status === 'published') {
      count += 1;
    }
  }
  return count;
}

export function computeClubMetrics(
  events: readonly ClubEvent[],
  publishedArticlesCount: number,
  now: Date,
): ClubMetricsSummary {
  const schedule = getSchedule(now, events);
  const venues = getClubVenues(events, now);
  const topics = new Set<string>();
  for (const ev of events) {
    const trimmed = ev.category.trim();
    if (trimmed) {
      topics.add(trimmed);
    }
  }

  return {
    totalEvents: events.length,
    pastEvents: schedule.past.length,
    upcomingEvents: schedule.upcoming.length,
    venuesCount: venues.length,
    topicsCount: topics.size,
    publishedArticlesCount,
    telegramMembersLabel: `${TELEGRAM_COMMUNITY_MEMBERS}+`,
  };
}

const METRICS_COPY: Record<Locale, ClubMetricsCopy> = {
  ru: {
    kicker: 'Клуб в цифрах',
    heading: 'Измеряемые метрики GANT Club',
    note: 'Показатели автоматически рассчитываются по базе событий, площадок и публикаций клуба.',
  },
  en: {
    kicker: 'Club in numbers',
    heading: 'GANT Club measurable metrics',
    note: 'Calculated directly from the club catalog of events, Tallinn venues, and publications.',
  },
  et: {
    kicker: 'Klubi numbrites',
    heading: 'GANT Clubi mõõdetavad näitajad',
    note: 'Arvutatud otse klubi sündmuste, Tallinna toimumiskohtade ja artiklite andmebaasist.',
  },
  uk: {
    kicker: 'Клуб у цифрах',
    heading: 'Вимірювані метрики GANT Club',
    note: 'Показники автоматично розраховуються з бази подій, локацій та публікацій клубу.',
  },
};

export function getClubMetricsCopy(locale: Locale = 'ru'): ClubMetricsCopy {
  return METRICS_COPY[locale];
}

export function buildClubMetricItems(
  summary: ClubMetricsSummary,
  locale: Locale = 'ru',
): ClubMetricItem[] {
  const hasUpcoming = summary.upcomingEvents > 0;

  if (locale === 'en') {
    return [
      {
        id: 'events',
        value: String(summary.totalEvents),
        label: 'Club events',
        detail: hasUpcoming
          ? `${summary.pastEvents} archived · ${summary.upcomingEvents} upcoming`
          : `${summary.pastEvents} in archive`,
        href: sitePages.enEvents,
      },
      {
        id: 'venues',
        value: String(summary.venuesCount),
        label: 'Tallinn venues',
        detail: 'Mapped galleries, studios & lounges',
        href: `${sitePages.contacts}#venues`,
      },
      {
        id: 'topics',
        value: String(summary.topicsCount),
        label: 'Discussion tracks',
        detail: 'Culture, psychology, tech & more',
        href: sitePages.archive,
      },
      {
        id: 'articles',
        value: String(summary.publishedArticlesCount),
        label: 'Articles & guides',
        detail: 'Published club notes and news',
        href: sitePages.news,
      },
      {
        id: 'community',
        value: summary.telegramMembersLabel,
        label: 'Telegram members',
        detail: 'Active community in @GantClub',
        href: telegramUrl,
        external: true,
      },
    ];
  }

  if (locale === 'et') {
    return [
      {
        id: 'events',
        value: String(summary.totalEvents),
        label: 'Klubi üritused',
        detail: hasUpcoming
          ? `${summary.pastEvents} arhiivis · ${summary.upcomingEvents} tulemas`
          : `${summary.pastEvents} arhiivis`,
        href: sitePages.etEvents,
      },
      {
        id: 'venues',
        value: String(summary.venuesCount),
        label: 'Tallinna paigad',
        detail: 'Kaardistatud galeriid ja stuudiod',
        href: `${sitePages.contacts}#venues`,
      },
      {
        id: 'topics',
        value: String(summary.topicsCount),
        label: 'Teemasuunad',
        detail: 'Kultuur, psühholoogia, teadus jm',
        href: sitePages.archive,
      },
      {
        id: 'articles',
        value: String(summary.publishedArticlesCount),
        label: 'Artiklid ja uudised',
        detail: 'Avaldatud lood ja juhendid',
        href: sitePages.news,
      },
      {
        id: 'community',
        value: summary.telegramMembersLabel,
        label: 'Telegrami liikmed',
        detail: 'Avatud kogukond @GantClub',
        href: telegramUrl,
        external: true,
      },
    ];
  }

  if (locale === 'uk') {
    return [
      {
        id: 'events',
        value: String(summary.totalEvents),
        label: 'Подій клубу',
        detail: hasUpcoming
          ? `${summary.pastEvents} в архіві · ${summary.upcomingEvents} в афіші`
          : `${summary.pastEvents} в архіві`,
        href: sitePages.ukEvents,
      },
      {
        id: 'venues',
        value: String(summary.venuesCount),
        label: 'Локацій у Таллінні',
        detail: 'Галереї, студії та лаунжі на мапі',
        href: `${sitePages.contacts}#venues`,
      },
      {
        id: 'topics',
        value: String(summary.topicsCount),
        label: 'Напрямів дискусій',
        detail: 'Культура, психологія, технології',
        href: sitePages.archive,
      },
      {
        id: 'articles',
        value: String(summary.publishedArticlesCount),
        label: 'Статей і новин',
        detail: 'Опубліковані матеріали клубу',
        href: sitePages.news,
      },
      {
        id: 'community',
        value: summary.telegramMembersLabel,
        label: 'Учасників Telegram',
        detail: 'Жива спільнота у @GantClub',
        href: telegramUrl,
        external: true,
      },
    ];
  }

  return [
    {
      id: 'events',
      value: String(summary.totalEvents),
      label: 'Встреч клуба',
      detail: hasUpcoming
        ? `${summary.pastEvents} в архиве · ${summary.upcomingEvents} в афише`
        : `${summary.pastEvents} в архиве`,
      href: sitePages.archive,
    },
    {
      id: 'venues',
      value: String(summary.venuesCount),
      label: 'Площадок Таллинна',
      detail: 'Галереи, студии и лаунжи на карте',
      href: `${sitePages.contacts}#venues`,
    },
    {
      id: 'topics',
      value: String(summary.topicsCount),
      label: 'Направлений дискуссий',
      detail: 'Культура, психология, ИИ и бизнес',
      href: sitePages.archive,
    },
    {
      id: 'articles',
      value: String(summary.publishedArticlesCount),
      label: 'Статей и заметок',
      detail: 'Опубликованные материалы и новости',
      href: sitePages.news,
    },
    {
      id: 'community',
      value: summary.telegramMembersLabel,
      label: 'Участников в Telegram',
      detail: 'Открытое сообщество @GantClub',
      href: telegramUrl,
      external: true,
    },
  ];
}
