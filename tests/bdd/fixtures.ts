import type { ClubArticle } from '../../src/lib/articles.ts';
import type { ClubEvent, EventRecord } from '../../src/lib/events.ts';
import type { DirectoryMember, MemberDirectoryPage, MemberProfile, MemberSession } from '../../src/lib/membership.ts';
import type { LocalLlmCatalog } from '../../src/lib/ollama.ts';

export const baseProfile: MemberProfile = {
  name: 'Анна Волкова',
  phone: '+372 5550 1122',
  telegram: '@anna_gant',
  email: 'anna@example.org',
  occupation: 'Архитектор',
  social: 'https://instagram.com/anna_gant',
};

export const baseEvent: ClubEvent = {
  id: 'gant-2027-02-12-test-evening',
  slug: 'test-evening',
  title: 'Вечер живых историй',
  description: 'Камерная дискуссия за одним столом в Таллинне.',
  category: 'Открытая дискуссия',
  startDate: '2027-02-12T18:30:00+02:00',
  endDate: '2027-02-12T20:30:00+02:00',
  status: 'scheduled',
  venue: {
    name: 'IMO Lounge',
    streetAddress: 'Lootsi 8',
    district: 'Kesklinn',
    postalCode: '10151',
    lat: 59.4426,
    lon: 24.7654,
  },
  speakers: [{ name: 'Мария Иванова', role: 'Модератор' }],
  languages: ['ru'],
  image: {
    url: '/images/club-table.webp',
    alt: 'Стол клуба',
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

export function buildEventMatrix(): {
  richPostponed: ClubEvent;
  techTelegram: ClubEvent;
  freeTicket: ClubEvent;
  streetlessDistrictless: ClubEvent;
  pastTopicA: ClubEvent;
  pastTopicB: ClubEvent;
  minimalPast: ClubEvent;
  rawRecords: EventRecord[];
} {
  const richPostponed: ClubEvent = {
    ...baseEvent,
    id: 'gant-2027-02-20-rich-debate',
    slug: 'rich-debate',
    title: 'Большая дискуссия в IMO Lounge',
    category: 'Философия',
    status: 'postponed',
    previousStartDate: '2027-02-15T19:00:00+02:00',
    format: 'Офлайн · круглый стол',
    languages: ['ru', 'et'],
    ticketNote: 'Мест немного',
    registrationUrl: 'https://t.me/GantClub',
    registrationNote: 'Через Telegram',
    speakers: [{ name: 'Мария Иванова', role: 'Модератор' }, { name: 'Алексей Смирнов' }],
    paragraphs: ['Первый абзац программы.', 'Второй абзац программы.'],
    topicsTitle: 'Основные темы',
    topics: ['Диалог', 'Практика'],
    topicSections: [{ title: '1. Блок первый', items: ['Вопрос 1', 'Вопрос 2'] }],
    audienceTitle: 'Кому подойдёт встреча',
    audience: ['Всем, кто ценит живое общение.'],
    keyQuestion: 'Как сохранить любопытство?',
    closingNote: 'Открытый финал.',
    gallery: [{ url: '/images/events/gallery-1.webp', alt: 'Фото встречи', width: 1200, height: 800 }],
  };

  const techTelegram: ClubEvent = {
    ...baseEvent,
    id: 'gant-2027-02-25-tech-talk',
    slug: 'tech-talk',
    title: 'Технологии и диалог',
    category: 'Технологии',
    startDate: '2027-02-25T19:00:00+02:00',
    endDate: '2027-02-25T21:00:00+02:00',
    offers: undefined,
    ticketNote: undefined,
    registrationUrl: 'https://t.me/GantClub',
    registrationNote: 'Запись в Telegram',
    speakers: [{ name: 'Алексей Смирнов' }],
    languages: undefined,
    venue: {
      name: 'Loft Hub',
      streetAddress: 'Pärnu mnt 10',
      lat: 59.4335,
      lon: 24.7485,
    },
  };

  const freeTicket: ClubEvent = {
    ...baseEvent,
    id: 'gant-2027-02-28-free-evening',
    slug: 'free-evening',
    title: 'Открытая встреча без оплаты',
    startDate: '2027-02-28T19:00:00+02:00',
    endDate: '2027-02-28T21:00:00+02:00',
    ticketNote: undefined,
    offers: [
      {
        url: 'https://fienta.com/ru/free-evening',
        price: 0,
        currency: 'EUR',
        availability: 'available',
      },
    ],
    venue: {
      name: 'Solaris Hall',
      streetAddress: 'Estonia pst 9',
      lat: 59.4332,
      lon: 24.7518,
    },
  };

  const streetlessDistrictless: ClubEvent = {
    ...baseEvent,
    id: 'gant-2027-03-04-online-talk',
    slug: 'online-talk',
    title: 'Онлайн-встреча без адреса',
    startDate: '2027-03-04T19:00:00+02:00',
    endDate: '2027-03-04T21:00:00+02:00',
    image: undefined,
    offers: undefined,
    ticketNote: undefined,
    registrationUrl: 'https://t.me/GantClub',
    registrationNote: 'Ссылка после записи',
    speakers: undefined,
    languages: ['uk'],
    venue: {
      name: 'Таллинн',
      streetAddress: '',
    },
  };

  const pastTopicA: ClubEvent = {
    ...baseEvent,
    id: 'gant-2026-01-10-past-a',
    slug: 'past-a',
    title: 'Прошедшая встреча А',
    category: 'Культура',
    startDate: '2026-01-10T18:00:00+02:00',
    endDate: '2026-01-10T20:00:00+02:00',
    offers: undefined,
    ticketNote: undefined,
    registrationUrl: 'https://t.me/GantClub',
  };

  const pastTopicB: ClubEvent = {
    ...baseEvent,
    id: 'gant-2026-02-15-past-b',
    slug: 'past-b',
    title: 'Прошедшая встреча Б',
    category: 'Общество',
    startDate: '2026-02-15T18:00:00+02:00',
    endDate: '2026-02-15T20:00:00+02:00',
    offers: undefined,
    ticketNote: undefined,
    venue: {
      name: 'Старый зал',
      streetAddress: 'Narva mnt 5',
      lat: 59.4375,
      lon: 24.7605,
    },
  };

  const minimalPast: ClubEvent = {
    id: 'gant-2026-03-10-min-past',
    slug: 'min-past',
    title: 'Минимальная прошедшая встреча',
    description: 'Короткое описание.',
    category: 'Архив',
    startDate: '2026-03-10T18:00:00+02:00',
    endDate: '2026-03-10T20:00:00+02:00',
    status: 'scheduled',
    venue: {
      name: 'Таллинн',
      streetAddress: '',
    },
  };

  const rawRecords: EventRecord[] = [
    {
      ...richPostponed,
      id: richPostponed.id!,
      title: { ru: richPostponed.title, en: 'Rich Debate in English', et: 'Suur arutelu', uk: 'Велика дискусія' },
      description: { ru: richPostponed.description, en: 'English debate description.' },
      category: 'Philosophy',
      venue: richPostponed.venue,
    },
    {
      ...freeTicket,
      id: freeTicket.id!,
      title: { ru: freeTicket.title, en: 'Free Salon Night', et: 'Tasuta õhtu', uk: 'Безкоштовний вечір' },
      description: { ru: freeTicket.description, en: 'Free salon evening description.' },
      category: 'Open Talk',
    },
    {
      ...techTelegram,
      id: techTelegram.id!,
      title: { ru: techTelegram.title, en: 'Telegram Meetup', et: 'Telegrami kohtumine', uk: 'Зустріч через Telegram' },
      description: { ru: techTelegram.description, en: 'Telegram meetup description.' },
      category: 'Tech',
    },
  ];

  return {
    richPostponed,
    techTelegram,
    freeTicket,
    streetlessDistrictless,
    pastTopicA,
    pastTopicB,
    minimalPast,
    rawRecords,
  };
}

export function buildArticleMatrix(): { richArticle: ClubArticle; shortNews: ClubArticle } {
  const richArticle: ClubArticle = {
    id: 'gant-article-rich',
    slug: 'rich-article',
    kind: 'article',
    status: 'published',
    publishedAt: '2026-12-24T12:00:00+02:00',
    author: 'Редакция',
    tags: ['SEO', 'GANT'],
    title: 'Подробный гид клуба',
    summary: 'Краткое введение.',
    sourceUrl: 'https://t.me/GantClub/42',
    image: { url: '/images/events/hero.webp', alt: 'Обложка', width: 800, height: 450 },
    body: [
      '## Глава 1',
      'Первый абзац статьи.',
      '### Подраздел 1.1',
      '- Пункт списка А',
      '- Пункт списка Б',
      '## Глава 2',
      '```txt',
      'Пример кода или цитаты.',
      '```',
      '![Схема стека](/images/diagrams/tech-stack-ru.svg)',
      '## Глава 3',
      'Финальный абзац.',
    ].join('\n'),
  };

  const shortNews: ClubArticle = {
    id: 'gant-news-short',
    slug: 'short-news',
    kind: 'news',
    status: 'published',
    publishedAt: '2026-12-20T12:00:00+02:00',
    title: 'Короткая новость',
    summary: 'Короткое сообщение.',
    body: 'Единственный абзац новости.',
  };

  return { richArticle, shortNews };
}

export function buildLlmCatalogSample(): LocalLlmCatalog {
  return {
    available: true,
    totalLocal: 2,
    runningCount: 1,
    totalSizeBytes: 5_200_000_000,
    models: [
      {
        name: 'qwen3:8b',
        sizeBytes: 4_800_000_000,
        modifiedAt: '2026-12-24T10:00:00Z',
        family: 'qwen3',
        parameterSize: '8B',
        quantization: 'Q4_K_M',
        contextLength: 32768,
        capabilities: ['completion', 'tools'],
        running: true,
        runner: 'ollama',
      },
      {
        name: 'bge-m3:latest',
        sizeBytes: 400_000_000,
        modifiedAt: '2026-12-24T10:00:00Z',
        capabilities: [],
        running: false,
      },
    ],
  };
}

export function buildMemberFixtures(): {
  guestGoogleBilling: MemberSession;
  guestNoBilling: MemberSession;
  guestEmailOtp: MemberSession;
  pendingNoEmail: MemberSession;
  provisionalActiveLocked: MemberSession;
  verifiedRenewable: MemberSession;
  expiredBillingErr: MemberSession;
  adminSession: MemberSession;
  directoryPage1: MemberDirectoryPage;
  directoryPage2: MemberDirectoryPage;
} {
  const guestGoogleBilling: MemberSession = {
    providers: ['google'],
    emailEnabled: false,
    billingEnabled: true,
    billingError: false,
    billingSync: false,
    profile: null,
    provisional: false,
    pending: null,
    codeSentTo: '',
    subscription: null,
  };

  const guestNoBilling: MemberSession = {
    ...guestGoogleBilling,
    providers: [],
    billingEnabled: false,
  };

  const guestEmailOtp: MemberSession = {
    ...guestGoogleBilling,
    providers: ['google', 'facebook', 'telegram'],
    emailEnabled: true,
  };

  const pendingNoEmail: MemberSession = {
    ...guestGoogleBilling,
    emailEnabled: false,
    pending: { provider: 'google', name: 'Анна', email: 'anna@example.org' },
  };

  const provisionalActiveLocked: MemberSession = {
    providers: ['google'],
    emailEnabled: true,
    billingEnabled: true,
    billingError: false,
    billingSync: false,
    profile: { ...baseProfile },
    role: 'member',
    provisional: true,
    pending: null,
    codeSentTo: '',
    subscription: { status: 'active', periodEnd: 1_850_000_000, canRenew: false },
  };

  const verifiedRenewable: MemberSession = {
    ...provisionalActiveLocked,
    billingSync: true,
    provisional: false,
    subscription: { status: 'active', periodEnd: 1_850_000_000, canRenew: true },
  };

  const expiredBillingErr: MemberSession = {
    ...verifiedRenewable,
    billingError: true,
    subscription: { status: 'expired', periodEnd: 1_750_000_000, canRenew: true },
  };

  const adminSession: MemberSession = {
    ...verifiedRenewable,
    role: 'admin',
    profile: { ...baseProfile, email: 'admin@gantclub.ee', name: 'Админ Денис' },
  };

  const members: DirectoryMember[] = [
    {
      name: 'Админ Денис',
      phone: '+372 5362 4754',
      telegram: '@denis',
      email: 'admin@gantclub.ee',
      occupation: 'CTO',
      social: 'https://linkedin.com/in/denis',
      role: 'admin',
      verified: true,
      updatedAt: 1_790_000_000,
      status: 'active',
      periodEnd: 1_850_000_000,
    },
    {
      name: 'Ольга Петрова',
      phone: '+372 5550 2233',
      telegram: '@olga',
      email: 'olga@example.org',
      occupation: 'Дизайнер',
      social: `${'javascript'}:alert(1)`,
      role: 'member',
      verified: true,
      updatedAt: 1_790_000_000,
      status: 'expired',
      periodEnd: 1_750_000_000,
    },
    {
      name: 'Второй Админ',
      phone: '',
      telegram: '',
      email: 'second@example.org',
      occupation: '',
      social: 'http://example.org/second',
      role: 'admin',
      verified: true,
      updatedAt: 1_790_000_000,
      status: null,
      periodEnd: null,
    },
    {
      name: '',
      phone: '',
      telegram: '',
      email: 'unnamed@example.org',
      occupation: '',
      social: 'not a valid url',
      role: 'member',
      verified: false,
      updatedAt: 1_790_000_000,
      status: null,
      periodEnd: null,
    },
  ];

  const directoryPage1: MemberDirectoryPage = {
    page: 1,
    pages: 2,
    total: 4,
    billingSync: true,
    billingError: true,
    members,
  };

  const directoryPage2: MemberDirectoryPage = {
    page: 2,
    pages: 2,
    total: 4,
    billingSync: true,
    billingError: false,
    members: [],
  };

  return {
    guestGoogleBilling,
    guestNoBilling,
    guestEmailOtp,
    pendingNoEmail,
    provisionalActiveLocked,
    verifiedRenewable,
    expiredBillingErr,
    adminSession,
    directoryPage1,
    directoryPage2,
  };
}
