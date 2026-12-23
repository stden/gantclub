import type { Locale } from './events.ts';

export type SiteTextEntryValues = { ru?: string; en?: string; et?: string; uk?: string };
export type SiteTextsMap = Record<string, SiteTextEntryValues>;

/** Built-in multilingual defaults mirrored in `backend/src/site_texts.rs`. */
export const DEFAULT_SITE_TEXTS = {
  'club.mission': {
    ru: 'Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.',
    en: 'GANT Discussion Club in Tallinn is a living forum of ideas where different generations and worldviews meet. Here dialogue is born, knowledge is shared, and the art of self-expression is honed.',
    et: 'Aruteluklubi Gant Tallinnas on elav ideede foorum, kus kohtuvad eri põlvkonnad ja maailmavaated. Siin sünnib dialoog, toimub teadmiste vahetus ja lihvitakse eneseväljenduskunsti.',
    uk: 'Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.',
  },
  'hero.eyebrow': {
    ru: 'Дискуссионный клуб в Таллинне',
    en: 'Discussion club in Tallinn',
    et: 'Aruteluklubi Tallinnas',
    uk: 'Дискусійний клуб у Таллінні',
  },
  'hero.titleLine1': {
    ru: 'GANT — место,',
    en: 'GANT — a place',
    et: 'GANT — koht,',
    uk: 'GANT — місце,',
  },
  'hero.titleAccent': {
    ru: 'где встречаются идеи и люди!',
    en: 'where ideas and people meet!',
    et: 'kus kohtuvad ideed ja inimesed!',
    uk: 'де зустрічаються ідеї та люди!',
  },
  'hero.subtitle': {
    ru: 'Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.',
    en: 'GANT Discussion Club in Tallinn is a living forum of ideas where different generations and worldviews meet. Here dialogue is born, knowledge is shared, and the art of self-expression is honed.',
    et: 'Aruteluklubi Gant Tallinnas on elav ideede foorum, kus kohtuvad eri põlvkonnad ja maailmavaated. Siin sünnib dialoog, toimub teadmiste vahetus ja lihvitakse eneseväljenduskunsti.',
    uk: 'Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.',
  },
  'hero.choose': {
    ru: 'Выбрать встречу',
    en: 'Choose an event',
    et: 'Vali kohtumine',
    uk: 'Обрати зустріч',
  },
  'hero.join': {
    ru: 'Вступить в клуб',
    en: 'Join the club',
    et: 'Liitu klubiga',
    uk: 'Вступити до клубу',
  },
  'hero.nextLabel': {
    ru: 'Ближайшая встреча',
    en: 'Next event',
    et: 'Järgmine kohtumine',
    uk: 'Найближча зустріч',
  },
  'hero.buyPrefix': {
    ru: 'Купить билет за',
    en: 'Buy ticket for',
    et: 'Osta pilet:',
    uk: 'Купити квиток за',
  },
  'hero.freeReg': {
    ru: 'Бесплатная регистрация',
    en: 'Free registration',
    et: 'Tasuta registreerimine',
    uk: 'Безкоштовна реєстрація',
  },
  'hero.register': {
    ru: 'Записаться',
    en: 'Register',
    et: 'Registreeru',
    uk: 'Записатися',
  },
  'hero.details': {
    ru: 'Подробнее',
    en: 'Learn more',
    et: 'Vaata lähemalt',
    uk: 'Детальніше',
  },
  'hero.allEvents': {
    ru: 'Вся афиша',
    en: 'Full schedule',
    et: 'Kogu kava',
    uk: 'Вся афіша',
  },
  'hero.cityFallback': {
    ru: 'Таллинн',
    en: 'Tallinn',
    et: 'Tallinn',
    uk: 'Таллінн',
  },
  'home.metaTitle': {
    ru: 'GANT Club — дискуссионный клуб и лекции в Таллинне',
    en: 'GANT Club Tallinn — Russian-Speaking Events & Talks',
    et: 'GANT Club Tallinnas — aruteluõhtud ja kultuuriüritused',
    uk: 'GANT Club Таллінн — дискусійний клуб та лекції',
  },
  'home.metaDescription': {
    ru: 'Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.',
    en: 'GANT Discussion Club in Tallinn is a living forum of ideas where different generations and worldviews meet. Here dialogue is born, knowledge is shared, and the art of self-expression is honed.',
    et: 'Aruteluklubi Gant Tallinnas on elav ideede foorum, kus kohtuvad eri põlvkonnad ja maailmavaated. Siin sünnib dialoog, toimub teadmiste vahetus ja lihvitakse eneseväljenduskunsti.',
    uk: 'Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.',
  },
  'home.eventsHeading': {
    ru: 'Ближайшие встречи',
    en: 'Upcoming Events',
    et: 'Tulevased kohtumised',
    uk: 'Найближчі зустрічі',
  },
  'home.venuesMapLink': {
    ru: 'Карта площадок',
    en: 'Venue map',
    et: 'Kohtade kaart',
    uk: 'Карта локацій',
  },
  'home.telegramKicker': {
    ru: 'Следить за новыми датами',
    en: 'Stay updated',
    et: 'Jälgi uusi kuupäevi',
    uk: 'Стежити за новими датами',
  },
  'home.telegramText': {
    ru: 'Не подошла ближайшая дата? Публикуем свежие темы, открытые регистрации и напоминания о встречах в Telegram.',
    en: 'Cannot make the next date? We post new topics, open registrations, and reminders on Telegram.',
    et: 'Järgmine kuupäev ei sobi? Avaldame uued teemad, registreerimised ja meeldetuletused Telegramis.',
    uk: 'Не підійшла найближча дата? Публікуємо свіжі теми, відкриті реєстрації та нагадування про зустрічі в Telegram.',
  },
  'home.telegramCta': {
    ru: 'Подписаться на @GantClub',
    en: 'Follow @GantClub',
    et: 'Jälgi @GantClub',
    uk: 'Підписатися на @GantClub',
  },
  'home.archiveHeading': {
    ru: 'Прошедшие встречи',
    en: 'Past Events',
    et: 'Toimunud kohtumised',
    uk: 'Минулі зустрічі',
  },
  'home.archiveLink': {
    ru: 'Весь архив',
    en: 'Full archive',
    et: 'Kogu arhiiv',
    uk: 'Весь архів',
  },
  'home.venuesKicker': {
    ru: 'География клуба в Таллинне',
    en: 'Club geography in Tallinn',
    et: 'Klubi geograafia Tallinnas',
    uk: 'Географія клубу в Таллінні',
  },
  'home.venuesHeading': {
    ru: 'Где проходят встречи',
    en: 'Where we meet',
    et: 'Kus kohtume',
    uk: 'Де проходять зустрічі',
  },
  'home.venuesLink': {
    ru: 'Контакты и маршруты',
    en: 'Contacts & directions',
    et: 'Kontaktid ja juhised',
    uk: 'Контакти та маршрути',
  },
  'home.aboutKicker': {
    ru: 'О клубе',
    en: 'About the club',
    et: 'Klubist',
    uk: 'Про клуб',
  },
  'home.aboutHeading': {
    ru: 'Есть о чём поговорить.',
    en: 'Always something worth talking about.',
    et: 'Alati on, millest rääkida.',
    uk: 'Є про що поговорити.',
  },
  'home.aboutParagraph1': {
    ru: 'Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.',
    en: 'GANT Discussion Club in Tallinn is a living forum of ideas where different generations and worldviews meet. Here dialogue is born, knowledge is shared, and the art of self-expression is honed.',
    et: 'Aruteluklubi Gant Tallinnas on elav ideede foorum, kus kohtuvad eri põlvkonnad ja maailmavaated. Siin sünnib dialoog, toimub teadmiste vahetus ja lihvitakse eneseväljenduskunsti.',
    uk: 'Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.',
  },
  'home.aboutParagraph2': {
    ru: 'Можно прийти одному, послушать разговор или поделиться своей историей.',
    en: 'You can come alone, listen to the conversation, or share your own story.',
    et: 'Võid tulla üksi, lihtsalt kuulata või jagada oma lugu.',
    uk: 'Можна прийти одному, послухати розмову або поділитися своєю історією.',
  },
  'home.aboutLink': {
    ru: 'Как устроены встречи',
    en: 'How evenings work',
    et: 'Kuidas kohtumised toimuvad',
    uk: 'Як проходять зустрічі',
  },
  'overview.breadcrumbHome': {
    ru: 'Главная',
    en: 'Home',
    et: 'Avaleht',
    uk: 'Головна',
  },
  'overview.heading': {
    ru: 'GANT Discussion Club в Таллинне',
    en: 'GANT Discussion Club in Tallinn',
    et: 'GANT Discussion Club Tallinnas',
    uk: 'GANT Discussion Club у Таллінні',
  },
  'overview.lead': {
    ru: 'Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.',
    en: 'GANT Discussion Club in Tallinn is a living forum of ideas where different generations and worldviews meet. Here dialogue is born, knowledge is shared, and the art of self-expression is honed.',
    et: 'Aruteluklubi Gant Tallinnas on elav ideede foorum, kus kohtuvad eri põlvkonnad ja maailmavaated. Siin sünnib dialoog, toimub teadmiste vahetus ja lihvitakse eneseväljenduskunsti.',
    uk: 'Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.',
  },
  'overview.scheduleCta': {
    ru: 'Вся афиша',
    en: 'Full Schedule',
    et: 'Kogu kava',
    uk: 'Вся афіша',
  },
  'overview.factsHeading': {
    ru: 'Коротко о клубе',
    en: 'Quick Facts',
    et: 'Lühidalt klubist',
    uk: 'Коротко про клуб',
  },
  'overview.philosophyHeading': {
    ru: 'Философия клуба и принципы диалога',
    en: 'Club Philosophy & Dialogue Principles',
    et: 'Klubi filosoofia ja vestluse põhimõtted',
    uk: 'Філософія клубу та принципи діалогу',
  },
  'overview.upcomingHeading': {
    ru: 'Ближайшие встречи',
    en: 'Upcoming Events',
    et: 'Tulevased kohtumised',
    uk: 'Найближчі зустрічі',
  },
  'overview.venuesHeading': {
    ru: 'Площадки в Таллинне',
    en: 'Tallinn Venues',
    et: 'Toimumiskohad Tallinnas',
    uk: 'Локації в Таллінні',
  },
  'overview.faqHeading': {
    ru: 'Частые вопросы',
    en: 'Frequently Asked Questions',
    et: 'Korduma kippuvad küsimused',
    uk: 'Часті питання',
  },
  'footer.eyebrow': {
    ru: 'Контакты',
    en: 'Contacts',
    et: 'Kontaktid',
    uk: 'Контакти',
  },
  'footer.heading': {
    ru: 'Увидимся\nна встрече.',
    en: 'See you\nat the next evening.',
    et: 'Kohtume\njärgmisel õhtul.',
    uk: 'Побачимося\nна зустрічі.',
  },
  'footer.telegramCta': {
    ru: 'GANT Club в Telegram',
    en: 'GANT Club on Telegram',
    et: 'GANT Club Telegramis',
    uk: 'GANT Club у Telegram',
  },
  'footer.sitemapLink': {
    ru: 'Карта сайта',
    en: 'Sitemap',
    et: 'Sisukaart',
    uk: 'Карта сайту',
  },
  'footer.partnerLabel': {
    ru: 'Партнёр: TBC EST',
    en: 'Partner: TBC EST',
    et: 'Partner: TBC EST',
    uk: 'Партнер: TBC EST',
  },
  'footer.techCredit': {
    ru: 'Разработка и техническая поддержка — Денис Степулёнок, Технический директор',
    en: 'Development & Technical Support — Denis Stepulenok, Chief Technology Officer',
    et: 'Arendus ja tehniline tugi — Denis Stepulenok, Tehnikadirektor',
    uk: 'Розробка та технічна підтримка — Денис Степульонок, Технічний директор',
  },
  'footer.location': {
    ru: 'Таллинн, Эстония',
    en: 'Tallinn, Estonia',
    et: 'Tallinn, Eesti',
    uk: 'Таллінн, Естонія',
  },
  'footer.skipLink': {
    ru: 'К содержанию',
    en: 'Skip to content',
    et: 'Sisu juurde',
    uk: 'До змісту',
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
