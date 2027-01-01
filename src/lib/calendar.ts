import { eventPath, eventTimezone, getEventStatus, getVenueLabel, type ClubEvent, type EventDisplayStatus, type Locale } from './events.ts';

const SITE_ORIGIN = 'https://gantclub.ee';
const DEFAULT_DURATION_MS = 2 * 60 * 60 * 1000;

function pad2(value: number): string {
  return String(value).padStart(2, '0');
}

function formatUtcStamp(ms: number): string {
  const date = new Date(ms);
  return (
    `${date.getUTCFullYear()}${pad2(date.getUTCMonth() + 1)}${pad2(date.getUTCDate())}` +
    `T${pad2(date.getUTCHours())}${pad2(date.getUTCMinutes())}${pad2(date.getUTCSeconds())}Z`
  );
}

const ICS_NEEDS_ESCAPE_RE = /[\r\n\\;,]/;
const ICS_ESCAPE_RE = /\r?\n|[\\;,]/g;
const ICS_ESCAPE_MAP: Record<string, string> = {
  '\\': '\\\\',
  ';': '\\;',
  ',': '\\,',
};
const ENCODED_TIMEZONE = encodeURIComponent(eventTimezone);

function escapeIcsText(value: string): string {
  return ICS_NEEDS_ESCAPE_RE.test(value)
    ? value.replace(ICS_ESCAPE_RE, (m) => ICS_ESCAPE_MAP[m] ?? '\\n')
    : value;
}

function resolveCalendarRange(event: ClubEvent): { startUtc: string; endUtc: string } {
  const startMs = Date.parse(event.startDate);
  const endMs = event.endDate ? Date.parse(event.endDate) : startMs + DEFAULT_DURATION_MS;
  return {
    startUtc: formatUtcStamp(startMs),
    endUtc: formatUtcStamp(endMs),
  };
}

export const CLUB_CALENDAR_FEED_PATH = '/api/member/calendar.ics';
export const CLUB_CALENDAR_STATIC_PATH = '/calendar.ics';
export const CLUB_CALENDAR_FEED_URL = `${SITE_ORIGIN}${CLUB_CALENDAR_FEED_PATH}`;

export interface CalendarSubscriptionLinks {
  httpsUrl: string;
  webcalUrl: string;
  googleSubscribeUrl: string;
  outlookWebUrl: string;
  downloadUrl: string;
}

function formatEventVeventLines(event: ClubEvent, includeStatus: boolean): string[] {
  const { startUtc, endUtc } = resolveCalendarRange(event);
  const url = `${SITE_ORIGIN}${eventPath(event.slug)}`;
  const location = getVenueLabel(event);
  const description = `${event.description}\n\n${url}`;

  const lines = [
    'BEGIN:VEVENT',
    `UID:${event.id ?? event.slug}@gantclub.ee`,
    `DTSTAMP:${startUtc}`,
    `DTSTART:${startUtc}`,
    `DTEND:${endUtc}`,
  ];
  if (includeStatus) {
    lines.push(`STATUS:${event.status === 'cancelled' ? 'CANCELLED' : 'CONFIRMED'}`);
  }
  lines.push(
    `SUMMARY:${escapeIcsText(event.title)}`,
    `DESCRIPTION:${escapeIcsText(description)}`,
    `LOCATION:${escapeIcsText(location)}`,
    `URL:${url}`,
    'END:VEVENT',
  );
  return lines;
}

export function buildEventIcs(event: ClubEvent): string {
  const lines = [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//GANT Club//Events//RU',
    'CALSCALE:GREGORIAN',
    'METHOD:PUBLISH',
    ...formatEventVeventLines(event, false),
    'END:VCALENDAR',
    '',
  ];

  return lines.join('\r\n');
}

export function buildClubCalendarIcs(events: readonly ClubEvent[]): string {
  const scheduled = events
    .filter((event) => event.status !== 'postponed')
    .sort((a, b) => Date.parse(a.startDate) - Date.parse(b.startDate));
  const lines = [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//GANT Club Tallinn//Events Calendar//RU',
    'CALSCALE:GREGORIAN',
    'METHOD:PUBLISH',
    'NAME:GANT Club Tallinn',
    'X-WR-CALNAME:GANT Club Tallinn',
    'X-WR-CALDESC:Дискуссионный клуб и встречи в Таллинне — https://gantclub.ee',
    `X-WR-TIMEZONE:${eventTimezone}`,
    'REFRESH-INTERVAL;VALUE=DURATION:PT6H',
    'X-PUBLISHED-TTL:PT6H',
    ...scheduled.flatMap((event) => formatEventVeventLines(event, true)),
    'END:VCALENDAR',
    '',
  ];
  return lines.join('\r\n');
}

export function buildCalendarSubscriptionLinks(
  httpsUrl: string = CLUB_CALENDAR_FEED_URL,
): CalendarSubscriptionLinks {
  const hostAndPath = httpsUrl.replace(/^https?:\/\//i, '');
  const webcalUrl = `webcal://${hostAndPath}`;
  return {
    httpsUrl,
    webcalUrl,
    googleSubscribeUrl: `https://calendar.google.com/calendar/r?cid=${encodeURIComponent(webcalUrl)}`,
    outlookWebUrl: `https://outlook.live.com/calendar/0/addfromweb?url=${encodeURIComponent(httpsUrl)}&name=${encodeURIComponent('GANT Club Tallinn')}`,
    downloadUrl: CLUB_CALENDAR_STATIC_PATH,
  };
}

export function buildEventIcsDataUri(event: ClubEvent): string {
  return `data:text/calendar;charset=utf-8,${encodeURIComponent(buildEventIcs(event))}`;
}

export function buildGoogleCalendarUrl(event: ClubEvent, locale: Locale = 'ru'): string {
  const { startUtc, endUtc } = resolveCalendarRange(event);
  const url = `${SITE_ORIGIN}${eventPath(event.slug)}`;
  return (
    `https://calendar.google.com/calendar/render?action=TEMPLATE` +
    `&text=${encodeURIComponent(event.title)}` +
    `&dates=${startUtc}%2F${endUtc}` +
    `&details=${encodeURIComponent(`${event.description}\n\n${url}`)}` +
    `&location=${encodeURIComponent(getVenueLabel(event, locale))}` +
    `&ctz=${ENCODED_TIMEZONE}`
  );
}

/** Do not offer a calendar entry for dates which are no longer active. */
export function getEventCalendarUrl(
  event: ClubEvent,
  now: Date,
  locale: Locale = 'ru',
  precomputedStatus?: EventDisplayStatus,
): string | undefined {
  const status = precomputedStatus ?? getEventStatus(event, now);
  if (status === 'completed' || status === 'cancelled' || status === 'postponed') return undefined;
  return buildGoogleCalendarUrl(event, locale);
}
