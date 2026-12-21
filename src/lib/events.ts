export type EventStatus = 'scheduled' | 'cancelled' | 'postponed' | 'rescheduled' | 'completed';
export type EventDisplayStatus = 'upcoming' | 'registration-open' | 'sold-out' | 'cancelled' | 'postponed' | 'in-progress' | 'completed';
export type Locale = 'ru' | 'en' | 'et';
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
  return [text[locale], text.ru, text.en, text.et].find((variant) => variant?.trim())?.trim() ?? '';
}

const dateOptions = { timeZone: eventTimezone, day: 'numeric', month: 'long' } as const;
const dateFormatter = new Intl.DateTimeFormat('ru-RU', { ...dateOptions, year: 'numeric' });
const weekdayFormatter = new Intl.DateTimeFormat('ru-RU', { ...dateOptions, year: 'numeric', weekday: 'long' });
const shortDateFormatter = new Intl.DateTimeFormat('ru-RU', dateOptions);
const timeFormatter = new Intl.DateTimeFormat('ru-RU', {
  timeZone: eventTimezone, hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
});
const dateTimeParts = new Intl.DateTimeFormat('en-GB', {
  timeZone: eventTimezone,
  year: 'numeric', month: '2-digit', day: '2-digit',
  hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23',
  timeZoneName: 'longOffset',
});
const calendarDay = new Intl.DateTimeFormat('sv-SE', { timeZone: eventTimezone, year: 'numeric', month: '2-digit', day: '2-digit' });
const priceFormatter = new Intl.NumberFormat('ru-RU', { style: 'currency', currency: 'EUR', minimumFractionDigits: 0 });

function isTallinnDateTime(value: string) {
  const timestamp = Date.parse(value);
  if (!Number.isFinite(timestamp)) return false;

  const { year, month, day, hour, minute, second, timeZoneName } = Object.fromEntries(
    dateTimeParts.formatToParts(timestamp).map(({ type, value: part }) => [type, part]),
  );
  return value === `${year}-${month}-${day}T${hour}:${minute}:${second}${timeZoneName.replace('GMT', '')}`;
}

function isHttpsUrl(value: string) {
  try {
    return new URL(value).protocol === 'https:';
  } catch {
    return false;
  }
}

export function validateEvents(records: readonly ClubEvent[]) {
  const recordKey = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
  const ids = new Set<string>();
  const slugs = new Set<string>();
  for (const event of records) {
    if (event.id !== undefined) {
      if (!recordKey.test(event.id) || ids.has(event.id)) throw new Error(`Invalid or duplicate event id: ${event.id}`);
      ids.add(event.id);
    }
    if (!recordKey.test(event.slug) || slugs.has(event.slug)) {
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

export function normalizeEventRecords(rawRecords: readonly EventRecord[]): IdentifiedEvent[] {
  const normalized: IdentifiedEvent[] = rawRecords.map(({ title, description, ...record }) => ({
    ...record,
    title: localizeText(title),
    description: localizeText(description),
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
  return calendarDay.format(now) > calendarDay.format(Date.parse(event.startDate));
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
  return (withWeekday ? weekdayFormatter : dateFormatter).format(Date.parse(event.startDate));
}

export function getEventDateParts(event: ClubEvent) {
  return Object.fromEntries(dateFormatter.formatToParts(Date.parse(event.startDate)).map(({ type, value }) => [type, value]));
}

export function formatEventTime(event: ClubEvent) {
  const start = Date.parse(event.startDate);
  const startTime = timeFormatter.format(start);
  if (!event.endDate) return startTime;

  const end = Date.parse(event.endDate);
  const endTime = timeFormatter.format(end);
  if (calendarDay.format(start) === calendarDay.format(end)) return `${startTime}–${endTime}`;
  // The card and detail page already show the starting date next to the time.
  return `${startTime} — ${shortDateFormatter.format(end)}, ${endTime}`;
}

export function formatTicketPrice(offer: TicketOffer) {
  return priceFormatter.format(offer.price);
}

export function getVenueLabel(event: ClubEvent) {
  return [event.venue?.name, event.venue?.streetAddress, 'Таллинн'].filter(Boolean).join(', ');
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
      const query = encodeURIComponent(`${v.name ? `${v.name}, ` : ''}${v.streetAddress}, Tallinn, Estonia`);
      entry = {
        key,
        title,
        streetAddress: v.streetAddress,
        postalCode: v.postalCode,
        district: v.district,
        lat: v.lat,
        lon: v.lon,
        googleMapsUrl: `https://www.google.com/maps/search/?api=1&query=${query}`,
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

export function getClubVenues(records: readonly ClubEvent[], now: Date): ClubVenueSummary[] {
  return buildClubVenues(sortEventsChronologically(records), now);
}
