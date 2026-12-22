import type { Locale } from './events.ts';

export type SiteTextEntryValues = { ru?: string; en?: string; et?: string };
export type SiteTextsMap = Record<string, SiteTextEntryValues>;

/** Built-in trilingual defaults mirrored in `backend/src/site_texts.rs`. */
export const DEFAULT_SITE_TEXTS = {
  'club.mission': {
    ru: 'GANT Discussion Club — камерный дискуссионный и культурный клуб в Таллинне для глубоких и уважительных разговоров людей разных поколений, профессий и взглядов.',
    en: 'GANT Discussion Club is an intimate Russian-speaking discussion and cultural club in Tallinn for thoughtful, respectful conversations across generations and professions.',
    et: 'GANT Discussion Club on kammerlik venekeelne arutelu- ja kultuuriklubi Tallinnas sisukateks ning lugupidavateks vestlusteks eri põlvkondade ja erialade vahel.',
  },
  'hero.eyebrow': {
    ru: 'Дискуссионный клуб в Таллинне',
    en: 'Discussion club in Tallinn',
    et: 'Aruteluklubi Tallinnas',
  },
  'hero.titleLine1': {
    ru: 'GANT — место,',
    en: 'GANT — a place',
    et: 'GANT — koht,',
  },
  'hero.titleAccent': {
    ru: 'где встречаются идеи и люди!',
    en: 'where ideas and people meet!',
    et: 'kus kohtuvad ideed ja inimesed!',
  },
  'hero.subtitle': {
    ru: 'Вечерние встречи о культуре, отношениях и жизни.',
    en: 'Evening conversations about culture, relationships, and life.',
    et: 'Õhtused kohtumised kultuurist, suhetest ja elust.',
  },
  'hero.choose': {
    ru: 'Выбрать встречу',
    en: 'Choose an event',
    et: 'Vali kohtumine',
  },
  'hero.join': {
    ru: 'Вступить в клуб',
    en: 'Join the club',
    et: 'Liitu klubiga',
  },
  'hero.nextLabel': {
    ru: 'Ближайшая встреча',
    en: 'Next event',
    et: 'Järgmine kohtumine',
  },
  'hero.buyPrefix': {
    ru: 'Купить билет за',
    en: 'Buy ticket for',
    et: 'Osta pilet:',
  },
  'hero.freeReg': {
    ru: 'Бесплатная регистрация',
    en: 'Free registration',
    et: 'Tasuta registreerimine',
  },
  'hero.register': {
    ru: 'Записаться',
    en: 'Register',
    et: 'Registreeru',
  },
  'hero.details': {
    ru: 'Подробнее',
    en: 'Learn more',
    et: 'Vaata lähemalt',
  },
  'hero.allEvents': {
    ru: 'Вся афиша',
    en: 'Full schedule',
    et: 'Kogu kava',
  },
  'hero.cityFallback': {
    ru: 'Таллинн',
    en: 'Tallinn',
    et: 'Tallinn',
  },
  'home.metaTitle': {
    ru: 'GANT Club — дискуссионный клуб и лекции в Таллинне',
    en: 'GANT Club Tallinn — Russian-Speaking Events & Talks',
    et: 'GANT Club Tallinnas — aruteluõhtud ja kultuuriüritused',
  },
  'home.metaDescription': {
    ru: 'GANT Discussion Club — дискуссионный клуб в Таллинне на русском языке. Лекции, дебаты, нетворкинг, афиша мероприятий, карта площадок и билеты.',
    en: 'GANT Discussion Club is an intimate Russian-speaking discussion and cultural club in Tallinn, Estonia. Upcoming events, venues, Fienta tickets, and FAQ.',
    et: 'GANT Discussion Club on Stanislav Kruzi asutatud venekeelne arutelu- ja kultuuriklubi Tallinnas. Kava, toimumiskohad, Fienta piletid ja KKK.',
  },
  'home.eventsHeading': {
    ru: 'Ближайшие встречи',
    en: 'Upcoming Events',
    et: 'Tulevased kohtumised',
  },
  'home.venuesMapLink': {
    ru: 'Карта площадок',
    en: 'Venue map',
    et: 'Kohtade kaart',
  },
  'home.telegramKicker': {
    ru: 'Следить за новыми датами',
    en: 'Stay updated',
    et: 'Jälgi uusi kuupäevi',
  },
  'home.telegramText': {
    ru: 'Не подошла ближайшая дата? Публикуем свежие темы, открытые регистрации и напоминания о встречах в Telegram.',
    en: 'Cannot make the next date? We post new topics, open registrations, and reminders on Telegram.',
    et: 'Järgmine kuupäev ei sobi? Avaldame uued teemad, registreerimised ja meeldetuletused Telegramis.',
  },
  'home.telegramCta': {
    ru: 'Подписаться на @GantClub',
    en: 'Follow @GantClub',
    et: 'Jälgi @GantClub',
  },
  'home.archiveHeading': {
    ru: 'Прошедшие встречи',
    en: 'Past Events',
    et: 'Toimunud kohtumised',
  },
  'home.archiveLink': {
    ru: 'Весь архив',
    en: 'Full archive',
    et: 'Kogu arhiiv',
  },
  'home.venuesKicker': {
    ru: 'География клуба в Таллинне',
    en: 'Club geography in Tallinn',
    et: 'Klubi geograafia Tallinnas',
  },
  'home.venuesHeading': {
    ru: 'Где проходят встречи',
    en: 'Where we meet',
    et: 'Kus kohtume',
  },
  'home.venuesLink': {
    ru: 'Контакты и маршруты',
    en: 'Contacts & directions',
    et: 'Kontaktid ja juhised',
  },
  'home.aboutKicker': {
    ru: 'О клубе',
    en: 'About the club',
    et: 'Klubist',
  },
  'home.aboutHeading': {
    ru: 'Есть о чём поговорить.',
    en: 'Always something worth talking about.',
    et: 'Alati on, millest rääkida.',
  },
  'home.aboutParagraph1': {
    ru: 'GANT Club собирает людей разных поколений и взглядов. На встречах мы говорим о культуре, отношениях, технологиях и личном опыте, приглашаем спикеров и пробуем новые форматы.',
    en: 'GANT Club brings together people of different generations and perspectives for conversations about culture, relationships, technology, and personal experience.',
    et: 'GANT Club toob kokku eri põlvkondade ja vaadetega inimesed, et rääkida kultuurist, suhetest, tehnoloogiast ja isiklikest kogemustest.',
  },
  'home.aboutParagraph2': {
    ru: 'Можно прийти одному, послушать разговор или поделиться своей историей.',
    en: 'You can come alone, listen to the conversation, or share your own story.',
    et: 'Võid tulla üksi, lihtsalt kuulata või jagada oma lugu.',
  },
  'home.aboutLink': {
    ru: 'Как устроены встречи',
    en: 'How evenings work',
    et: 'Kuidas kohtumised toimuvad',
  },
  'overview.breadcrumbHome': {
    ru: 'Главная',
    en: 'Home',
    et: 'Avaleht',
  },
  'overview.heading': {
    ru: 'GANT Discussion Club в Таллинне',
    en: 'GANT Discussion Club in Tallinn',
    et: 'GANT Discussion Club Tallinnas',
  },
  'overview.lead': {
    ru: 'GANT Club — вечерний дискуссионный и культурный клуб в Таллинне, основанный Станиславом Крузом.',
    en: 'GANT Club is a Russian-speaking evening discussion and cultural club in Tallinn, Estonia, founded by Stanislav Kruz. Intimate conversations about culture, relationships, relocation, financial safety, and AI in modern careers.',
    et: 'GANT Club on Stanislav Kruzi asutatud venekeelne arutelu- ja kultuuriklubi Tallinnas. Kammerlikud õhtused kohtumised kultuurist, suhetest, kolimisest, finantsturvalisusest ning tehisintellektist tööturul.',
  },
  'overview.scheduleCta': {
    ru: 'Вся афиша',
    en: 'Full Schedule',
    et: 'Kogu kava',
  },
  'overview.factsHeading': {
    ru: 'Коротко о клубе',
    en: 'Quick Facts',
    et: 'Lühidalt klubist',
  },
  'overview.philosophyHeading': {
    ru: 'Философия клуба и принципы диалога',
    en: 'Club Philosophy & Dialogue Principles',
    et: 'Klubi filosoofia ja vestluse põhimõtted',
  },
  'overview.upcomingHeading': {
    ru: 'Ближайшие встречи',
    en: 'Upcoming Events',
    et: 'Tulevased kohtumised',
  },
  'overview.venuesHeading': {
    ru: 'Площадки в Таллинне',
    en: 'Tallinn Venues',
    et: 'Toimumiskohad Tallinnas',
  },
  'overview.faqHeading': {
    ru: 'Частые вопросы',
    en: 'Frequently Asked Questions',
    et: 'Korduma kippuvad küsimused',
  },
  'footer.eyebrow': {
    ru: 'Контакты',
    en: 'Contacts',
    et: 'Kontaktid',
  },
  'footer.heading': {
    ru: 'Увидимся\nна встрече.',
    en: 'See you\nat the next evening.',
    et: 'Kohtume\njärgmisel õhtul.',
  },
  'footer.telegramCta': {
    ru: 'GANT Club в Telegram',
    en: 'GANT Club on Telegram',
    et: 'GANT Club Telegramis',
  },
  'footer.sitemapLink': {
    ru: 'Карта сайта',
    en: 'Sitemap',
    et: 'Sisukaart',
  },
  'footer.partnerLabel': {
    ru: 'Партнёр: TBC EST',
    en: 'Partner: TBC EST',
    et: 'Partner: TBC EST',
  },
  'footer.techCredit': {
    ru: 'Разработка и техническая поддержка — Денис Степулёнок, Технический директор',
    en: 'Development & Technical Support — Denis Stepulenok, Chief Technology Officer',
    et: 'Arendus ja tehniline tugi — Denis Stepulenok, Tehnikadirektor',
  },
  'footer.location': {
    ru: 'Таллинн, Эстония',
    en: 'Tallinn, Estonia',
    et: 'Tallinn, Eesti',
  },
  'footer.skipLink': {
    ru: 'К содержанию',
    en: 'Skip to content',
    et: 'Sisu juurde',
  },
} as const;

export type SiteTextKey = keyof typeof DEFAULT_SITE_TEXTS;

export function resolveSiteText(
  overrides: SiteTextsMap | undefined,
  key: SiteTextKey,
  locale: Locale = 'ru',
): string {
  const custom = overrides?.[key]?.[locale]?.trim();
  if (custom) return custom;
  const fallback = DEFAULT_SITE_TEXTS[key];
  return fallback[locale];
}
