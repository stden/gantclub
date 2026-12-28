import { eventPath, eventTimezone, getEventStatus, getVenueLabel, type ClubEvent, type Locale } from './events.ts';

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

function escapeIcsText(value: string): string {
  return value
    .replace(/\\/g, '\\\\')
    .replace(/\r?\n/g, '\\n')
    .replace(/;/g, '\\;')
    .replace(/,/g, '\\,');
}

function resolveCalendarRange(event: ClubEvent): { startUtc: string; endUtc: string } {
  const startMs = Date.parse(event.startDate);
  const endMs = event.endDate ? Date.parse(event.endDate) : startMs + DEFAULT_DURATION_MS;
  return {
    startUtc: formatUtcStamp(startMs),
    endUtc: formatUtcStamp(endMs),
  };
}

export function buildEventIcs(event: ClubEvent): string {
  const { startUtc, endUtc } = resolveCalendarRange(event);
  const url = `${SITE_ORIGIN}${eventPath(event.slug)}`;
  const location = getVenueLabel(event);
  const description = `${event.description}\n\n${url}`;

  const lines = [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//GANT Club//Events//RU',
    'CALSCALE:GREGORIAN',
    'METHOD:PUBLISH',
    'BEGIN:VEVENT',
    `UID:${event.id ?? event.slug}@gantclub.ee`,
    `DTSTAMP:${startUtc}`,
    `DTSTART:${startUtc}`,
    `DTEND:${endUtc}`,
    `SUMMARY:${escapeIcsText(event.title)}`,
    `DESCRIPTION:${escapeIcsText(description)}`,
    `LOCATION:${escapeIcsText(location)}`,
    `URL:${url}`,
    'END:VEVENT',
    'END:VCALENDAR',
    '',
  ];

  return lines.join('\r\n');
}

export function buildEventIcsDataUri(event: ClubEvent): string {
  return `data:text/calendar;charset=utf-8,${encodeURIComponent(buildEventIcs(event))}`;
}

export function buildGoogleCalendarUrl(event: ClubEvent, locale: Locale = 'ru'): string {
  const { startUtc, endUtc } = resolveCalendarRange(event);
  const url = `${SITE_ORIGIN}${eventPath(event.slug)}`;
  const params = new URLSearchParams({
    action: 'TEMPLATE',
    text: event.title,
    dates: `${startUtc}/${endUtc}`,
    details: `${event.description}\n\n${url}`,
    location: getVenueLabel(event, locale),
    ctz: eventTimezone,
  });
  return `https://calendar.google.com/calendar/render?${params.toString()}`;
}

/** Do not offer a calendar entry for dates which are no longer active. */
export function getEventCalendarUrl(event: ClubEvent, now: Date, locale: Locale = 'ru'): string | undefined {
  const status = getEventStatus(event, now);
  if (status === 'completed' || status === 'cancelled' || status === 'postponed') return undefined;
  return buildGoogleCalendarUrl(event, locale);
}
