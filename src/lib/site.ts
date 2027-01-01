import { articlePath, type ClubArticle } from './articles.ts';
import { contactEmail, contactPhone, eventPath, getEventStatus, telegramUrl, type ClubEvent, type Locale } from './events.ts';

export const siteOrigin = 'https://gantclub.ee';
export const siteName = 'GANT Club';
export const fientaOrganizerUrl = 'https://fienta.com/o/25435';
export const sitePages = {
  home: '/',
  events: '/events/',
  archive: '/events/archive/',
  news: '/news/',
  learn: '/learn/',
  models: '/models/',
  about: '/about/',
  contacts: '/contacts/',
  en: '/en/',
  et: '/et/',
  uk: '/uk/',
  enEvents: '/en/events/',
  etEvents: '/et/events/',
  ukEvents: '/uk/events/',
  sitemap: '/sitemap/',
} as const;

export const clubFounder = {
  name: 'Станислав Круз',
  role: 'CEO и главный организатор',
} as const;

export const clubTechDirector = {
  name: 'Денис Степулёнок',
  role: 'Разработка',
  responsibility: 'Разработка',
  telegramHandle: '@StDenX',
  telegramUrl: 'https://t.me/StDenX',
} as const;

export const homeAlternates = [
  { hreflang: 'ru', path: sitePages.home },
  { hreflang: 'en', path: sitePages.en },
  { hreflang: 'et', path: sitePages.et },
  { hreflang: 'uk', path: sitePages.uk },
  { hreflang: 'x-default', path: sitePages.home },
] as const;

export const eventsAlternates = [
  { hreflang: 'ru', path: sitePages.events },
  { hreflang: 'en', path: sitePages.enEvents },
  { hreflang: 'et', path: sitePages.etEvents },
  { hreflang: 'uk', path: sitePages.ukEvents },
  { hreflang: 'x-default', path: sitePages.events },
] as const;

export const primaryNavigation = [
  { href: sitePages.events, label: 'Афиша' },
  { href: sitePages.archive, label: 'Архив' },
  { href: sitePages.news, label: 'Новости' },
  { href: sitePages.learn, label: 'Обучение' },
  { href: sitePages.about, label: 'О клубе' },
  { href: sitePages.contacts, label: 'Контакты' },
] as const;

export const languageSwitcher = [
  { code: 'et', label: 'ET', name: 'Eesti', href: sitePages.et },
  { code: 'ru', label: 'RU', name: 'Русский', href: sitePages.home },
  { code: 'en', label: 'EN', name: 'English', href: sitePages.en },
  { code: 'uk', label: 'UK', name: 'Українська', href: sitePages.uk },
] as const;

export const accountLabelByLocale: Record<Locale, string> = {
  et: 'Konto',
  ru: 'Кабинет',
  en: 'Account',
  uk: 'Кабінет',
};

const navigationLabelsByLocale: Record<Locale, readonly { href: string; label: string }[]> = {
  et: [
    { href: sitePages.etEvents, label: 'Kava' },
    { href: sitePages.archive, label: 'Arhiiv' },
    { href: sitePages.news, label: 'Uudised' },
    { href: sitePages.learn, label: 'Õpe' },
    { href: sitePages.about, label: 'Klubist' },
    { href: sitePages.contacts, label: 'Kontakt' },
  ],
  ru: primaryNavigation,
  en: [
    { href: sitePages.enEvents, label: 'Events' },
    { href: sitePages.archive, label: 'Archive' },
    { href: sitePages.news, label: 'News' },
    { href: sitePages.learn, label: 'Learn' },
    { href: sitePages.about, label: 'About' },
    { href: sitePages.contacts, label: 'Contacts' },
  ],
  uk: [
    { href: sitePages.ukEvents, label: 'Афіша' },
    { href: sitePages.archive, label: 'Архів' },
    { href: sitePages.news, label: 'Новини' },
    { href: sitePages.learn, label: 'Навчання' },
    { href: sitePages.about, label: 'Про клуб' },
    { href: sitePages.contacts, label: 'Контакти' },
  ],
};

export function resolveLocaleFromPath(pathname: string): Locale {
  if (pathname === '/et' || pathname.startsWith('/et/')) return 'et';
  if (pathname === '/en' || pathname.startsWith('/en/')) return 'en';
  if (pathname === '/uk' || pathname.startsWith('/uk/')) return 'uk';
  return 'ru';
}

export function getNavigationForLocale(locale: Locale): readonly { href: string; label: string }[] {
  return navigationLabelsByLocale[locale];
}

export const clubFormats = [
  {
    title: 'Открытые дискуссии',
    summary: 'Разговоры о переезде, жизненных решениях и финансовой безопасности. Можно поделиться своим опытом или послушать других.',
    topics: 'Релокация · Личный опыт · Финансовая безопасность',
  },
  {
    title: 'Культурные встречи',
    summary: 'Вечера с приглашёнными спикерами об уличном искусстве, нишевой парфюмерии и авторских путешествиях.',
    topics: 'Искусство · Парфюмерия · Путешествия',
  },
  {
    title: 'Технологии и профессия',
    summary: 'Обсуждения того, как искусственный интеллект меняет рабочие задачи и какие навыки становятся важнее.',
    topics: 'Искусственный интеллект · Карьера · Навыки',
  },
  {
    title: 'Киновечера и камерные форматы',
    summary: 'Совместные показы фильмов с обсуждением («Шоу Трумана»), камерные мужские встречи в узком кругу (до 9 участников) и экспериментальные форматы вроде вечера «Без слов».',
    topics: 'Киноклуб · Камерные встречи · Новые форматы',
  },
  {
    title: 'Вечеринки, игры и выезды',
    summary: 'Сезонные праздники (Christmas Party, Disco Party, Halloween Night), импровизация, шахматы, Codenames, мафия и летние выезды на море и остров Найссаар.',
    topics: 'Вечеринки · Игры · Море и Найссаар',
  },
] as const;

export interface DiscussionIdeaCluster {
  readonly category: string;
  readonly topics: readonly { readonly title: string; readonly angle: string }[];
}

export const discussionIdeas: readonly DiscussionIdeaCluster[] = [
  {
    category: 'Жизнь, переезд и идентичность в Эстонии',
    topics: [
      {
        title: 'Таллинн глазами новых и давних жителей: где мы совпадаем, а где живём в разных городах',
        angle: 'Обмен реальным опытом адаптации, любимых мест и культурных кодов.',
      },
      {
        title: 'Три года после релокации: когда заканчивается туризм и начинается дом',
        angle: 'О кризисе середины адаптации, ожиданиях и новых корнях.',
      },
      {
        title: 'Язык как инструмент или как принадлежность',
        angle: 'Честный разговор об эстонском, русском и английском в работе, быту и самоощущении.',
      },
    ],
  },
  {
    category: 'Отношения, дружба и круг общения взрослых',
    topics: [
      {
        title: 'Почему после 30 так сложно заводить друзей — и как это всё-таки получается',
        angle: 'Где искать «своих» вне работы и случайных вечеринок.',
      },
      {
        title: 'Деньги и границы в паре: общий бюджет, раздельные счета и негласные ожидания',
        angle: 'Как говорить о финансах в отношениях без напряжения.',
      },
      {
        title: 'Цифровая усталость: почему мы постоянно на связи, но чувствуем себя одиноко',
        angle: 'Как вернуть вкус к неспешным живым встречам.',
      },
    ],
  },
  {
    category: 'Технологии, ИИ и профессия будущего',
    topics: [
      {
        title: 'ИИ-помощник или конкурент: какие человеческие навыки станут дороже всего',
        angle: 'Разбор реальных рабочих кейсов без паники и хайпа.',
      },
      {
        title: 'Смена профессии после 35: смелость, страх и план Б',
        angle: 'Личные истории тех, кто сменил сферу или только думает об этом.',
      },
      {
        title: 'Право на неамбициозную карьеру и тихое выгорание',
        angle: 'Обязательно ли постоянно расти и как находить баланс между делом и жизнью.',
      },
    ],
  },
  {
    category: 'Деньги, безопасность и жизненные выборы',
    topics: [
      {
        title: 'Аренда или ипотека в Эстонии сегодня: математика против психологии',
        angle: 'Личный расчёт, свобода передвижения и ощущение опоры.',
      },
      {
        title: 'Финансовая подушка и тревога о будущем: сколько на самом деле нужно для спокойствия',
        angle: 'Привычки, ошибки и практичные стратегии.',
      },
      {
        title: 'Искусство вовремя закрывать главы: проекты, переезды, привычки',
        angle: 'Как отличить усталость от сигнала, что пора идти дальше.',
      },
    ],
  },
  {
    category: 'Культура, вкус и личные истории',
    topics: [
      {
        title: 'Зачем современному человеку театр, галереи и живое искусство',
        angle: 'Как эстетический опыт меняет взгляд на повседневность.',
      },
      {
        title: 'Путешествия как бегство или способ лучше понять себя',
        angle: 'Маршруты, случайные встречи и перемены после дороги.',
      },
      {
        title: 'Книги, фильмы и запахи, которые переключили что-то внутри',
        angle: 'Тёплый вечер историй и рекомендаций за общим столом.',
      },
    ],
  },
] as const;

export const clubFaq = [
  {
    question: 'Можно ли прийти на встречу одному?',
    answer: 'Да, большинство гостей приходят поодиночке. В начале встречи модератор знакомит участников и задаёт общую тему, поэтому влиться в разговор легко.',
  },
  {
    question: 'Обязательно ли выступать или рассказывать свою историю?',
    answer: 'Нет. В GANT Club можно активно участвовать в дискуссии, задавать вопросы спикеру или просто слушать разговор за столом.',
  },
  {
    question: 'На каком языке проходят встречи?',
    answer: 'Основной язык встреч и обсуждений — русский. Для каждой встречи язык дополнительно указан в её карточке в афише.',
  },
  {
    question: 'Где проходят мероприятия и как узнать точный адрес?',
    answer: 'Встречи проходят в камерных галереях, студиях и кафе Таллинна (Kristiine, Kitseküla, Kalamaja, Rotermanni, Vanalinn). Адрес и ссылка на карту указаны на странице каждой встречи.',
  },
  {
    question: 'Как купить билет или записаться на встречу?',
    answer: 'На большинство событий билеты продаются через платформу Fienta — ссылка есть на странице встречи. На отдельные клубные встречи запись идёт через Telegram @GantClub.',
  },
  {
    question: 'Можно ли предложить тему или выступить спикером?',
    answer: 'Да, напишите организаторам в Telegram @GantClub или на почту discussiongant@gmail.com с темой и кратким описанием формата.',
  },
] as const;

export const enClubFaq = [
  {
    question: 'What is GANT Discussion Club in Tallinn?',
    answer: 'GANT Discussion Club (GANT Club) is an intimate evening discussion and cultural club in Tallinn founded by Stanislav Kruz. Meetings cover culture, relationships, relocation, financial safety, and AI in careers.',
  },
  {
    question: 'What language are the meetings held in?',
    answer: 'Discussions and talks are primarily held in Russian. Each event page specifies the event language and venue.',
  },
  {
    question: 'Can I attend alone or just listen?',
    answer: 'Yes. Most guests come on their own. The host introduces participants at the start, and you are welcome to either join the conversation or simply listen.',
  },
  {
    question: 'Where do events take place and how do I register?',
    answer: 'Events take place in cozy galleries, studios, and cafes across Tallinn (Kristiine, Kitseküla, Kalamaja, Rotermanni, Vanalinn). Tickets are available via Fienta (typically 10–25 EUR) or via Telegram @GantClub.',
  },
] as const;

export const etClubFaq = [
  {
    question: 'Mis on GANT Discussion Club Tallinnas?',
    answer: 'GANT Discussion Club (GANT Club) on Stanislav Kruzi asutatud kammerlik arutelu- ja kultuuriklubi Tallinnas. Kohtumistel räägitakse kultuurist, suhetest, kolimisest, finantsturvalisusest ning tehisintellekti mõjust tööturule.',
  },
  {
    question: 'Mis keeles kohtumised toimuvad?',
    answer: 'Arutelud ja vestlusõhtud toimuvad peamiselt vene keeles. Täpne keel ja toimumiskoht on kirjas iga ürituse lehel.',
  },
  {
    question: 'Kas üritusele võib tulla üksi või lihtsalt kuulama?',
    answer: 'Jah, enamik külalisi tuleb üksi. Moderaator tutvustab osalejaid õhtu alguses ning kaasa rääkimine on alati vabatahtlik.',
  },
  {
    question: 'Kus üritused toimuvad ja kuidas registreeruda?',
    answer: 'Üritused toimuvad Tallinna galeriides, stuudiotes ja kohvikutes (Kristiine, Kitseküla, Kalamaja, Rotermanni, Vanalinn). Piletid on saadaval Fienta kaudu (tavaliselt 10–25 €) või Telegramis @GantClub.',
  },
] as const;

export const ukClubFaq = [
  {
    question: 'Що таке GANT Discussion Club у Таллінні?',
    answer: 'Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.',
  },
  {
    question: 'Якою мовою проходять зустрічі?',
    answer: 'Обговорення та дискусійні вечори здебільшого проходять російською мовою. Точна мова та локація вказані на сторінці кожної події.',
  },
  {
    question: 'Чи можна прийти на зустріч самому або просто послухати?',
    answer: 'Так, більшість гостей приходить поодинці. Модератор знайомить учасників на початку вечора, а участь в обговоренні завжди добровільна.',
  },
  {
    question: 'Де відбуваються зустрічі та як зареєструватися?',
    answer: 'Події проходять у затишних галереях, студіях і кафе Таллінна (Kristiine, Kitseküla, Kalamaja, Rotermanni, Vanalinn). Квитки зазвичай коштують 10–25 € через Fienta або за записом у Telegram @GantClub.',
  },
] as const;

export interface SocialImage {
  url: string;
  alt: string;
  width: number;
  height: number;
}

export const socialImage: SocialImage = {
  url: '/images/og-cover.jpg',
  alt: 'GANT Club — дискуссионный клуб в Таллинне. Иллюстрация встречи за столом.',
  width: 1200,
  height: 630,
};

export function absoluteUrl(path: string): string {
  return path.startsWith('/') ? `${siteOrigin}${path}` : new URL(path, siteOrigin).href;
}

const schemaContext = 'https://schema.org';
const homeUrl = absoluteUrl(sitePages.home);
const organizationId = `${homeUrl}#organization`;

export const organizationSchema = {
  '@context': schemaContext,
  '@type': 'Organization',
  '@id': organizationId,
  name: siteName,
  alternateName: 'GANT Discussion Club',
  description:
    'Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.',
  url: homeUrl,
  logo: absoluteUrl('/images/logo-512.png'),
  email: contactEmail,
  telephone: contactPhone.replace(/\s/g, ''),
  foundingLocation: {
    '@type': 'City',
    name: 'Tallinn',
    address: {
      '@type': 'PostalAddress',
      addressLocality: 'Tallinn',
      addressCountry: 'EE',
    },
  },
  founder: {
    '@type': 'Person',
    name: clubFounder.name,
    jobTitle: clubFounder.role,
  },
  member: {
    '@type': 'Person',
    name: clubTechDirector.name,
    jobTitle: clubTechDirector.role,
    sameAs: clubTechDirector.telegramUrl,
  },
  areaServed: { '@type': 'City', name: 'Tallinn' },
  knowsLanguage: ['ru', 'en', 'et', 'uk'],
  knowsAbout: ['Дискуссии', 'Культура', 'Искусственный интеллект', 'Релокация', 'Финансовая безопасность', 'Отношения'],
  sameAs: [telegramUrl, fientaOrganizerUrl],
};

export const websiteSchema = {
  '@context': schemaContext,
  '@type': 'WebSite',
  '@id': `${homeUrl}#website`,
  url: homeUrl,
  name: siteName,
  inLanguage: 'ru',
  publisher: { '@id': organizationId },
};

export function breadcrumbsSchema(items: readonly { name: string; path: string }[]) {
  return {
    '@context': schemaContext,
    '@type': 'BreadcrumbList',
    itemListElement: items.map((item, index) => ({
      '@type': 'ListItem',
      position: index + 1,
      name: item.name,
      item: absoluteUrl(item.path),
    })),
  };
}

export function faqPageSchema(items: readonly { question: string; answer: string }[]) {
  return {
    '@context': schemaContext,
    '@type': 'FAQPage',
    mainEntity: items.map((item) => ({
      '@type': 'Question',
      name: item.question,
      acceptedAnswer: {
        '@type': 'Answer',
        text: item.answer,
      },
    })),
  };
}

export function eventListSchema(items: readonly ClubEvent[]) {
  return {
    '@context': schemaContext,
    '@type': 'ItemList',
    itemListElement: items.map((item, index) => ({
      '@type': 'ListItem',
      position: index + 1,
      url: absoluteUrl(eventPath(item.slug)),
      name: item.title,
    })),
  };
}

export function buildTicketUrl(url: string, slug: string): string {
  if (!url.includes('fienta.com')) return url;
  if (
    url.startsWith('https://fienta.com/') &&
    !url.includes('#') &&
    !url.includes('@') &&
    !url.includes('utm_source=')
  ) {
    const sep = url.includes('?') ? '&' : '?';
    return `${url}${sep}utm_source=gantclub.ee&utm_medium=site&utm_campaign=${encodeURIComponent(slug)}`;
  }
  const parsed = new URL(url);
  if (parsed.hostname === 'fienta.com' && !parsed.searchParams.has('utm_source')) {
    parsed.searchParams.set('utm_source', 'gantclub.ee');
    parsed.searchParams.set('utm_medium', 'site');
    parsed.searchParams.set('utm_campaign', slug);
  }
  return parsed.href;
}

const OFFER_WINDOW_DAYS_MS = 30 * 24 * 60 * 60 * 1000;
const DEFAULT_EVENT_DURATION_MS = 2 * 60 * 60 * 1000;

function formatOfferValidFrom(startDate: string): string {
  return `${new Date(Date.parse(startDate) - OFFER_WINDOW_DAYS_MS).toISOString().slice(0, 19)}Z`;
}

export function resolveEventEndDate(startDate: string, endDate?: string): string {
  if (endDate) return endDate;
  const endMs = Date.parse(startDate) + DEFAULT_EVENT_DURATION_MS;
  const offsetMatch = /([+-])(\d{2}):(\d{2})$/.exec(startDate);
  if (!offsetMatch) {
    return new Date(endMs).toISOString().replace(/\.\d{3}Z$/, 'Z');
  }
  const [, sign, hours, minutes] = offsetMatch;
  const offsetMinutes = (sign === '+' ? 1 : -1) * (Number(hours) * 60 + Number(minutes));
  return `${new Date(endMs + offsetMinutes * 60_000).toISOString().slice(0, 19)}${offsetMatch[0]}`;
}

export function clampSeoText(text: string, maxLength: number): string {
  const clean = text.replace(/\s+/g, ' ').trim();
  if (clean.length <= maxLength) return clean;
  const limit = maxLength - 1;
  const slice = clean.slice(0, limit);
  const lastSpace = slice.lastIndexOf(' ');
  const cut = lastSpace >= Math.floor(maxLength * 0.6) ? slice.slice(0, lastSpace) : slice;
  return `${cut.replace(/[\s.,;:—–-]+$/u, '')}…`;
}

export function buildMetaDescription(text: string, maxLength = 155): string {
  return clampSeoText(text, maxLength);
}

export function buildArticlePageTitle(article: Pick<ClubArticle, 'title'>): string {
  const cleanTitle = article.title.replace(/\s+/g, ' ').trim();
  const suffix = ` — ${siteName}`;
  return `${clampSeoText(cleanTitle, 60 - suffix.length)}${suffix}`;
}

export function buildEventPageTitle(event: ClubEvent, duplicateTag?: string): string {
  const cleanTitle = event.title.replace(/\s+/g, ' ').trim();
  const suffix = `${duplicateTag ? ` (${duplicateTag})` : ''} | ${siteName}`;
  const primarySpeaker = event.speakers?.[0]?.name.trim();
  const descriptor = primarySpeaker
    ? `${primarySpeaker}, Таллинн`
    : `${event.category.toLowerCase()} в Таллинне`;
  const full = `${cleanTitle} — ${descriptor}${suffix}`;
  if (full.length <= 60) return full;

  const compact = `${cleanTitle}${suffix}`;
  return compact.length <= 60 ? compact : `${clampSeoText(cleanTitle, 60 - suffix.length)}${suffix}`;
}

const eventStatuses = {
  scheduled: 'EventScheduled',
  cancelled: 'EventCancelled',
  postponed: 'EventPostponed',
  rescheduled: 'EventRescheduled',
  completed: 'EventScheduled',
} satisfies Record<ClubEvent['status'], string>;

interface SchemaPlace {
  '@type': 'Place';
  name: string | undefined;
  address: {
    '@type': 'PostalAddress';
    streetAddress?: string;
    addressLocality: string;
    postalCode?: string;
    addressCountry: string;
  };
  geo?: {
    '@type': 'GeoCoordinates';
    latitude: number;
    longitude: number;
  };
}

interface SchemaVirtualLocation {
  '@type': 'VirtualLocation';
  url: string;
}

interface SchemaOffer {
  '@type': 'Offer';
  price: number;
  priceCurrency: string;
  url: string;
  validFrom: string;
  availability: string;
}

export function eventSchema(event: ClubEvent, now: Date) {
  const displayStatus = getEventStatus(event, now);
  const status = displayStatus === 'completed' ? 'EventScheduled' : eventStatuses[event.status];
  const url = absoluteUrl(eventPath(event.slug));
  const venue = event.venue;
  const primaryOffer = event.offers?.[0];
  const fallbackOfferUrl = primaryOffer
    ? buildTicketUrl(primaryOffer.url, event.slug)
    : (event.registrationUrl ?? url);
  const isOnline = !venue?.streetAddress && /онлайн|online|google meet|zoom/i.test(event.format ?? '');
  const location: SchemaPlace | SchemaVirtualLocation = isOnline
    ? {
        '@type': 'VirtualLocation',
        url: fallbackOfferUrl,
      }
    : venue?.streetAddress
      ? {
          '@type': 'Place',
          name: venue.name,
          address: {
            '@type': 'PostalAddress',
            streetAddress: venue.streetAddress,
            addressLocality: 'Tallinn',
            postalCode: venue.postalCode,
            addressCountry: 'EE',
          },
          ...(venue.lat !== undefined && venue.lon !== undefined
            ? {
                geo: {
                  '@type': 'GeoCoordinates',
                  latitude: venue.lat,
                  longitude: venue.lon,
                },
              }
            : {}),
        }
      : {
          '@type': 'Place',
          name: venue?.name ?? 'Таллинн',
          address: {
            '@type': 'PostalAddress',
            addressLocality: 'Tallinn',
            addressCountry: 'EE',
          },
        };
  const validFrom = formatOfferValidFrom(event.startDate);
  let offers: SchemaOffer[] | undefined;
  if (displayStatus === 'registration-open' || displayStatus === 'sold-out') {
    offers = event.offers!.filter((offer) => offer.availability).map((offer) => ({
      '@type': 'Offer',
      price: offer.price,
      priceCurrency: offer.currency,
      url: buildTicketUrl(offer.url, event.slug),
      validFrom,
      availability: offer.availability === 'available' ? `${schemaContext}/InStock` : `${schemaContext}/SoldOut`,
    }));
  } else if (displayStatus === 'upcoming') {
    offers = [
      {
        '@type': 'Offer',
        price: primaryOffer?.price ?? 0,
        priceCurrency: primaryOffer?.currency ?? 'EUR',
        url: fallbackOfferUrl,
        validFrom,
        availability: `${schemaContext}/InStock`,
      },
    ];
  } else if (displayStatus === 'in-progress' || displayStatus === 'completed') {
    offers = [
      {
        '@type': 'Offer',
        price: primaryOffer?.price ?? 0,
        priceCurrency: primaryOffer?.currency ?? 'EUR',
        url: fallbackOfferUrl,
        validFrom,
        availability: `${schemaContext}/SoldOut`,
      },
    ];
  }

  return {
    '@context': schemaContext,
    '@type': 'Event',
    '@id': `${url}#event`,
    url,
    name: event.title,
    description: event.description,
    startDate: event.startDate,
    endDate: resolveEventEndDate(event.startDate, event.endDate),
    eventStatus: `${schemaContext}/${status}`,
    previousStartDate: status === 'EventRescheduled' ? event.previousStartDate : undefined,
    eventAttendanceMode: isOnline
      ? `${schemaContext}/OnlineEventAttendanceMode`
      : `${schemaContext}/OfflineEventAttendanceMode`,
    inLanguage: event.languages?.length ? event.languages : undefined,
    image: [absoluteUrl(event.image ? event.image.url : socialImage.url)],
    location,
    organizer: { '@type': 'Organization', '@id': organizationId, name: siteName, url: homeUrl },
    performer: event.speakers?.length
      ? event.speakers.map((speaker) => ({
          '@type': 'Person',
          name: speaker.name,
          ...(speaker.role ? { jobTitle: speaker.role } : {}),
        }))
      : [{ '@type': 'Organization', '@id': organizationId, name: siteName, url: homeUrl }],
    offers,
  };
}

export function serializeJsonLd(data: object): string {
  // Avoid closing the surrounding script element through a value in the data.
  const raw = JSON.stringify(data);
  return raw.includes('<') ? raw.replace(/</g, '\\u003c') : raw;
}

export function articleListSchema(items: readonly ClubArticle[]) {
  return {
    '@context': schemaContext,
    '@type': 'ItemList',
    itemListElement: items.map((item, index) => ({
      '@type': 'ListItem',
      position: index + 1,
      url: absoluteUrl(articlePath(item.slug)),
      name: item.title,
    })),
  };
}

export function articleSchema(article: ClubArticle) {
  const url = absoluteUrl(articlePath(article.slug));
  return {
    '@context': schemaContext,
    '@type': article.kind === 'news' ? 'NewsArticle' : 'Article',
    '@id': `${url}#article`,
    url,
    headline: article.title,
    description: article.summary,
    datePublished: article.publishedAt,
    dateModified: article.updatedAt ?? article.publishedAt,
    inLanguage: 'ru',
    image: [absoluteUrl(article.image ? article.image.url : socialImage.url)],
    author: {
      '@type': 'Organization',
      '@id': organizationId,
      name: article.author ?? siteName,
      url: homeUrl,
    },
    publisher: {
      '@type': 'Organization',
      '@id': organizationId,
      name: siteName,
      url: homeUrl,
      logo: {
        '@type': 'ImageObject',
        url: absoluteUrl('/images/logo-512.png'),
      },
    },
    mainEntityOfPage: {
      '@type': 'WebPage',
      '@id': url,
    },
  };
}
