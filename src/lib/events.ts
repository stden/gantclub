export type EventStatus = 'scheduled' | 'cancelled' | 'postponed' | 'rescheduled' | 'completed';
export type EventDisplayStatus = 'upcoming' | 'registration-open' | 'sold-out' | 'cancelled' | 'postponed' | 'in-progress' | 'completed';
export type Locale = 'ru' | 'en' | 'et' | 'uk';
export type LocalizedText = Partial<Record<Locale, string>>;

export interface TicketOffer {
  price: number;
  currency: 'EUR';
  url: string;
  availability?: 'available' | 'sold-out';
}

export interface EventVenue {
  name?: string;
  streetAddress?: string;
  postalCode?: string;
  district?: string;
  lat?: number;
  lon?: number;
}

export interface ClubEvent {
  id?: string;
  slug: string;
  title: string;
  description: string;
  paragraphs?: readonly string[];
  topicsTitle?: string;
  topics?: readonly string[];
  topicSections?: readonly { title: string; items: readonly string[] }[];
  audienceTitle?: string;
  audience?: readonly string[];
  keyQuestion?: string;
  closingNote?: string;
  format?: string;
  registrationUrl?: string;
  registrationNote?: string;
  startDate: string;
  endDate?: string;
  status: EventStatus;
  previousStartDate?: string;
  venue?: EventVenue;
  speakers?: { name: string; role?: string }[];
  languages?: Locale[];
  category: string;
  image?: { url: string; alt: string; width: number; height: number };
  gallery?: { url: string; alt: string; width: number; height: number }[];
  offers?: TicketOffer[];
  ticketNote?: string;
  sourceUrl?: string;
}

export interface ClubVenueSummary {
  key: string;
  title: string;
  streetAddress: string;
  postalCode?: string;
  district?: string;
  lat: number;
  lon: number;
  googleMapsUrl: string;
  osmUrl: string;
  upcomingEvents: ClubEvent[];
  pastEvents: ClubEvent[];
}

export type IdentifiedEvent = ClubEvent & { id: string };
export type EventRecord = Omit<IdentifiedEvent, 'title' | 'description'> & {
  title: LocalizedText;
  description: LocalizedText;
};

export const eventTimezone = 'Europe/Tallinn';
export const contactEmail = 'discussiongant@gmail.com';
export const contactPhone = '+372 5352 0479';
export const telegramUrl = 'https://t.me/GantClub';

export function localizeText(text: LocalizedText, locale: Locale = 'ru'): string {
  return [text[locale], text.ru, text.en, text.et, text.uk].find((variant) => variant?.trim())?.trim() ?? '';
}

const priceFormatter = new Intl.NumberFormat('ru-RU', { style: 'currency', currency: 'EUR', minimumFractionDigits: 0 });
const TALLINN_ISO_RE = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})\+0([23]):00$/;
const RECORD_KEY_RE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
const RU_MONTHS_GENITIVE = [
  'января', 'февраля', 'марта', 'апреля', 'мая', 'июня',
  'июля', 'августа', 'сентября', 'октября', 'ноября', 'декабря',
] as const;
const RU_WEEKDAYS = [
  'воскресенье', 'понедельник', 'вторник', 'среда', 'четверг', 'пятница', 'суббота',
] as const;

function tallinnOffsetHours(utcMs: number, year: number): number {
  const dstStart = Date.UTC(year, 2, 31 - new Date(Date.UTC(year, 2, 31)).getUTCDay(), 1, 0, 0);
  const dstEnd = Date.UTC(year, 9, 31 - new Date(Date.UTC(year, 9, 31)).getUTCDay(), 1, 0, 0);
  return utcMs >= dstStart && utcMs < dstEnd ? 3 : 2;
}

export function tallinnCalendarDay(date: Date): string {
  const utcMs = date.getTime();
  const local = new Date(utcMs + tallinnOffsetHours(utcMs, date.getUTCFullYear()) * 3_600_000);
  return `${local.getUTCFullYear()}-${String(local.getUTCMonth() + 1).padStart(2, '0')}-${String(local.getUTCDate()).padStart(2, '0')}`;
}

function isTallinnDateTime(value: string) {
  const match = TALLINN_ISO_RE.exec(value);
  if (!match) return false;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const hour = Number(match[4]);
  const minute = Number(match[5]);
  const second = Number(match[6]);
  const offsetHours = Number(match[7]);
  const check = new Date(Date.UTC(year, month - 1, day, hour, minute, second));
  if (
    (check.getUTCFullYear() ^ year)
    | (check.getUTCMonth() ^ (month - 1))
    | (check.getUTCDate() ^ day)
    | (check.getUTCHours() ^ hour)
    | (check.getUTCMinutes() ^ minute)
    | (check.getUTCSeconds() ^ second)
  ) {
    return false;
  }
  const utcMs = check.getTime() - offsetHours * 3_600_000;
  return tallinnOffsetHours(utcMs, year) === offsetHours;
}

function isHttpsUrl(value: string) {
  try {
    return new URL(value).protocol === 'https:';
  } catch {
    return false;
  }
}

export function validateEvents(records: readonly ClubEvent[]) {
  const ids = new Set<string>();
  const slugs = new Set<string>();
  for (const event of records) {
    if (event.id !== undefined) {
      if (!RECORD_KEY_RE.test(event.id) || ids.has(event.id)) throw new Error(`Invalid or duplicate event id: ${event.id}`);
      ids.add(event.id);
    }
    if (!RECORD_KEY_RE.test(event.slug) || slugs.has(event.slug)) {
      throw new Error(`Invalid or duplicate event slug: ${event.slug}`);
    }
    slugs.add(event.slug);

    for (const field of ['title', 'description', 'category'] as const) {
      if (!event[field]?.trim()) throw new Error(`${event.slug}: missing ${field}`);
    }
    if (!isTallinnDateTime(event.startDate)) throw new Error(`${event.slug}: invalid Tallinn startDate`);
    if (event.endDate && (!isTallinnDateTime(event.endDate) || Date.parse(event.endDate) <= Date.parse(event.startDate))) {
      throw new Error(`${event.slug}: invalid Tallinn endDate`);
    }
    if (event.previousStartDate && !isTallinnDateTime(event.previousStartDate)) {
      throw new Error(`${event.slug}: invalid Tallinn previousStartDate`);
    }
    if (event.sourceUrl && !isHttpsUrl(event.sourceUrl)) throw new Error(`${event.slug}: invalid sourceUrl`);
    if (event.registrationUrl && !isHttpsUrl(event.registrationUrl)) throw new Error(`${event.slug}: invalid registrationUrl`);
    for (const offer of event.offers ?? []) {
      if (!Number.isFinite(offer.price) || offer.price < 0 || !isHttpsUrl(offer.url)) {
        throw new Error(`${event.slug}: invalid ticket offer`);
      }
    }
  }
}

export function toTallinnIsoDateTime(dateStr: string, timeStr: string): string {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(dateStr)) {
    throw new Error(`Invalid Tallinn date: ${dateStr}`);
  }
  if (!/^\d{2}:\d{2}(?::\d{2})?$/.test(timeStr)) {
    throw new Error(`Invalid Tallinn time: ${timeStr}`);
  }
  const normalizedTime = timeStr.length === 5 ? `${timeStr}:00` : timeStr;
  for (const offset of ['+02:00', '+03:00']) {
    const candidate = `${dateStr}T${normalizedTime}${offset}`;
    if (isTallinnDateTime(candidate)) return candidate;
  }
  throw new Error(`Invalid or nonexistent Europe/Tallinn local time: ${dateStr} ${timeStr}`);
}

export function normalizeEventRecords(rawRecords: readonly EventRecord[], locale: Locale = 'ru'): IdentifiedEvent[] {
  const normalized: IdentifiedEvent[] = rawRecords.map(({ title, description, ...record }) => ({
    ...record,
    title: localizeText(title, locale),
    description: localizeText(description, locale),
  }));
  validateEvents(normalized);
  return normalized;
}

export function sortEventsChronologically(records: readonly ClubEvent[]): ClubEvent[] {
  return [...records].sort((a, b) => Date.parse(a.startDate) - Date.parse(b.startDate));
}

function isPast(event: ClubEvent, now: Date) {
  if (event.status === 'postponed') return false;
  if (event.status === 'completed') return true;
  if (event.endDate) return now.getTime() >= Date.parse(event.endDate);
  // Without an advertised end time, keep the event listed through its Tallinn calendar day.
  return tallinnCalendarDay(now) > event.startDate.slice(0, 10);
}

export function partitionSchedule(records: readonly ClubEvent[], now: Date): { upcoming: ClubEvent[]; past: ClubEvent[] } {
  return {
    upcoming: records.filter((event) => !isPast(event, now)),
    past: records.filter((event) => isPast(event, now)).reverse(),
  };
}

export function getSchedule(now: Date, records: readonly ClubEvent[]): { upcoming: ClubEvent[]; past: ClubEvent[] } {
  return partitionSchedule(sortEventsChronologically(records), now);
}

function salesMayBeOpen(event: ClubEvent, now: Date) {
  return (event.status === 'scheduled' || event.status === 'rescheduled') && now.getTime() < Date.parse(event.startDate);
}

export function getTicketOffer(event: ClubEvent, now: Date) {
  if (!salesMayBeOpen(event, now)) return undefined;
  return event.offers?.find((offer) => offer.availability === 'available');
}

export function getEventStatus(event: ClubEvent, now: Date): EventDisplayStatus {
  if (event.status === 'cancelled' || event.status === 'postponed') return event.status;
  if (isPast(event, now)) return 'completed';
  if (now.getTime() >= Date.parse(event.startDate)) return 'in-progress';
  if (getTicketOffer(event, now)) return 'registration-open';
  if (salesMayBeOpen(event, now) && event.offers?.length && event.offers.every((offer) => offer.availability === 'sold-out')) {
    return 'sold-out';
  }
  return 'upcoming';
}

export function eventPath(slug: string) {
  return `/events/${slug}/`;
}

export function formatEventDate(event: ClubEvent, withWeekday = false) {
  const iso = event.startDate;
  const year = Number(iso.slice(0, 4));
  const month = Number(iso.slice(5, 7));
  const day = Number(iso.slice(8, 10));
  const base = `${day} ${RU_MONTHS_GENITIVE[month - 1]} ${year} г.`;
  if (!withWeekday) return base;
  const weekday = RU_WEEKDAYS[new Date(Date.UTC(year, month - 1, day)).getUTCDay()];
  return `${weekday}, ${base}`;
}

export function getEventDateParts(event: ClubEvent) {
  const iso = event.startDate;
  return {
    day: String(Number(iso.slice(8, 10))),
    month: RU_MONTHS_GENITIVE[Number(iso.slice(5, 7)) - 1],
    year: iso.slice(0, 4),
  };
}

export function formatEventTime(event: ClubEvent) {
  const startTime = event.startDate.slice(11, 16);
  if (!event.endDate) return startTime;

  const endTime = event.endDate.slice(11, 16);
  if (event.startDate.slice(0, 10) === event.endDate.slice(0, 10)) return `${startTime}–${endTime}`;
  // The card and detail page already show the starting date next to the time.
  const endDay = Number(event.endDate.slice(8, 10));
  const endMonth = RU_MONTHS_GENITIVE[Number(event.endDate.slice(5, 7)) - 1];
  return `${startTime} — ${endDay} ${endMonth}, ${endTime}`;
}

export function formatTicketPrice(offer: TicketOffer) {
  return priceFormatter.format(offer.price);
}

export function getVenueLabel(event: ClubEvent, locale: Locale = 'ru') {
  const city = { ru: 'Таллинн', en: 'Tallinn', et: 'Tallinn', uk: 'Таллінн' }[locale];
  return [event.venue?.name, event.venue?.streetAddress, city].filter(Boolean).join(', ');
}

export function buildGoogleMapsUrl(venue?: EventVenue, action: 'search' | 'directions' = 'search'): string | undefined {
  if (!venue?.streetAddress?.trim()) return undefined;
  const query = encodeURIComponent([venue.name, venue.streetAddress, 'Tallinn', 'Estonia'].filter(Boolean).join(', '));
  return action === 'directions'
    ? `https://www.google.com/maps/dir/?api=1&destination=${query}`
    : `https://www.google.com/maps/search/?api=1&query=${query}`;
}

export function getVenueKey(venue?: EventVenue): string | undefined {
  if (!venue?.streetAddress) return undefined;
  return venue.streetAddress.toLowerCase().replace(/[^a-z0-9а-яё]+/gi, '-');
}

export function buildClubVenues(records: readonly ClubEvent[], now: Date): ClubVenueSummary[] {
  const byKey = new Map<string, ClubVenueSummary>();

  for (const event of records) {
    const v = event.venue;
    const key = getVenueKey(v);
    if (!key || !v?.streetAddress || v.lat === undefined || v.lon === undefined) continue;
    let entry = byKey.get(key);
    if (!entry) {
      const title = v.name ? `${v.name}` : v.streetAddress;
      entry = {
        key,
        title,
        streetAddress: v.streetAddress,
        postalCode: v.postalCode,
        district: v.district,
        lat: v.lat,
        lon: v.lon,
        googleMapsUrl: buildGoogleMapsUrl(v)!,
        osmUrl: `https://www.openstreetmap.org/?mlat=${v.lat}&mlon=${v.lon}#map=16/${v.lat}/${v.lon}`,
        upcomingEvents: [],
        pastEvents: [],
      };
      byKey.set(key, entry);
    }

    if (isPast(event, now)) {
      entry.pastEvents.unshift(event);
    } else {
      entry.upcomingEvents.push(event);
    }
  }

  return [...byKey.values()].sort((a, b) => {
    if (a.upcomingEvents.length !== b.upcomingEvents.length) {
      return b.upcomingEvents.length - a.upcomingEvents.length;
    }
    const aNext = a.upcomingEvents[0] ? Date.parse(a.upcomingEvents[0].startDate) : Infinity;
    const bNext = b.upcomingEvents[0] ? Date.parse(b.upcomingEvents[0].startDate) : Infinity;
    if (aNext !== bNext) return aNext - bNext;
    return b.pastEvents.length - a.pastEvents.length;
  });
}

export interface EventTopicGroup {
  topic: string;
  slug: string;
  events: ClubEvent[];
}

const CYRILLIC_TO_LATIN: Record<string, string> = {
  а: 'a', б: 'b', в: 'v', г: 'g', д: 'd', е: 'e', ё: 'yo', ж: 'zh', з: 'z',
  и: 'i', й: 'y', к: 'k', л: 'l', м: 'm', н: 'n', о: 'o', п: 'p', р: 'r',
  с: 's', т: 't', у: 'u', ф: 'f', х: 'h', ц: 'ts', ч: 'ch', ш: 'sh', щ: 'sch',
  ъ: '', ы: 'y', ь: '', э: 'e', ю: 'yu', я: 'ya',
};

function toTopicSlug(topic: string, fallbackIndex: number): string {
  const transliterated = [...topic.toLowerCase()]
    .map((ch) => CYRILLIC_TO_LATIN[ch] ?? ch)
    .join('')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
  return transliterated ? `topic-${transliterated}` : `topic-${fallbackIndex}`;
}

export function groupEventsByTopic(events: readonly ClubEvent[]): EventTopicGroup[] {
  const byTopic = new Map<string, ClubEvent[]>();
  for (const event of events) {
    const topic = event.category.trim() || 'Дискуссия';
    const bucket = byTopic.get(topic);
    if (bucket) {
      bucket.push(event);
    } else {
      byTopic.set(topic, [event]);
    }
  }
  return [...byTopic.entries()]
    .sort(([topicA, listA], [topicB, listB]) => {
      if (listB.length !== listA.length) return listB.length - listA.length;
      return topicA.localeCompare(topicB, 'ru');
    })
    .map(([topic, groupEvents], index) => ({
      topic,
      slug: toTopicSlug(topic, index),
      events: groupEvents,
    }));
}

export function getClubVenues(records: readonly ClubEvent[], now: Date): ClubVenueSummary[] {
  return buildClubVenues(sortEventsChronologically(records), now);
}
