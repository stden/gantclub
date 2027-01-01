import assert from 'node:assert/strict';
import { test } from 'node:test';
import { loadSiteCatalog } from '../server/db.ts';
import {
  buildGoogleMapsUrl,
  eventPath,
  filterEventDetailNeighbors,
  formatEventDate,
  formatEventTime,
  formatLocalizedDate,
  formatTicketPrice,
  getClubVenues,
  getEventDateParts,
  getEventStatus,
  getSchedule,
  getSameTopicEvents,
  getTicketOffer,
  getVenueKey,
  getVenueLabel,
  groupEventsByTopic,
  localizeText,
  normalizeEventRecords,
  partitionSchedule,
  resolveEventTitleTag,
  tallinnCalendarDay,
  toEventSummary,
  toTallinnIsoDateTime,
  validateEvents,
  type ClubEvent,
} from '../src/lib/events.ts';
import {
  buildCalendarSubscriptionLinks,
  buildClubCalendarIcs,
  buildEventIcs,
  buildEventIcsDataUri,
  buildGoogleCalendarUrl,
  CLUB_CALENDAR_FEED_URL,
  getEventCalendarUrl,
} from '../src/lib/calendar.ts';
import { languageNames, statusLabels } from '../src/lib/event-labels.ts';
import { getSiteClock, setSiteClock } from '../src/lib/site-clock.ts';
import { resolveTestDatabaseUrl } from './pg-test-helper.ts';

const { events } = await loadSiteCatalog({ connectionString: resolveTestDatabaseUrl() });
const relocation = events.find((event) => event.slug === 'relocation-new-life')!;
const perfume = events.find((event) => event.slug === 'perfume-beyond-rules')!;
const beforeMeeting = new Date('2026-12-16T16:59:59Z');
const atStart = new Date('2026-12-16T17:00:00Z');
const atEnd = new Date('2026-12-16T19:00:00Z');
const summerEvent: ClubEvent = {
  slug: 'summer-meeting',
  title: 'Летняя встреча',
  description: 'Обсуждение в Таллинне.',
  startDate: '2026-07-14T23:30:00+03:00',
  endDate: '2026-07-15T00:15:00+03:00',
  status: 'scheduled',
  category: 'Дискуссия',
};

test('booking ends at the Tallinn start and the same record moves to the archive at the end', () => {
  assert.equal(getEventStatus(perfume, beforeMeeting), 'registration-open');
  assert.equal(getTicketOffer(perfume, beforeMeeting)?.url, 'https://fienta.com/et/duhi-vne-pravil');
  assert.equal(getTicketOffer(perfume, atStart), undefined);
  assert.equal(getEventStatus(perfume, atStart), 'in-progress');
  assert.equal(getSchedule(atStart, events).upcoming[0], perfume);
  assert.equal(getEventStatus(perfume, atEnd), 'completed');
  assert.equal(getSchedule(atEnd, events).upcoming.includes(perfume), false);
  assert.equal(getSchedule(atEnd, events).past[0], perfume);
  assert.equal(eventPath(perfume.slug), '/events/perfume-beyond-rules/');
});

test('upcoming dates are chronological, archived dates are newest first, and all records remain accessible', () => {
  const { upcoming, past } = getSchedule(new Date('2026-12-09T12:00:00Z'), events);
  const dateValues = (list: ClubEvent[]) => list.map((event) => Date.parse(event.startDate));

  assert.equal(upcoming.length, 6);
  assert.equal(past.length, 4);
  assert.deepEqual(dateValues(upcoming), dateValues(upcoming).sort((a, b) => a - b));
  assert.deepEqual(dateValues(past), dateValues(past).sort((a, b) => b - a));
  assert.equal(new Set([...upcoming, ...past]).size, events.length);
});

test('unavailable, cancelled and postponed events do not show purchase links', () => {
  const offer = perfume.offers![0];
  const soldOut: ClubEvent = { ...perfume, offers: [{ ...offer, availability: 'sold-out' }] };
  const awaiting: ClubEvent = { ...perfume, offers: [{ ...offer, availability: undefined }] };
  const cancelled: ClubEvent = { ...perfume, status: 'cancelled' };
  const postponed: ClubEvent = { ...perfume, status: 'postponed' };
  const rescheduled: ClubEvent = { ...perfume, status: 'rescheduled' };

  assert.equal(getEventStatus(soldOut, beforeMeeting), 'sold-out');
  assert.equal(getEventStatus(awaiting, beforeMeeting), 'upcoming');
  assert.equal(getEventStatus(cancelled, atEnd), 'cancelled');
  assert.equal(getEventStatus(postponed, atEnd), 'postponed');
  assert.equal(getEventStatus(rescheduled, beforeMeeting), 'registration-open');
  for (const event of [soldOut, awaiting, cancelled, postponed]) {
    assert.equal(getTicketOffer(event, beforeMeeting), undefined);
  }
});

test('Tallinn dates and times preserve summer offsets and overnight dates', () => {
  assert.equal(formatEventDate(relocation), '10 декабря 2026 г.');
  assert.equal(formatLocalizedDate(relocation.startDate, 'ru'), '10 декабря 2026 г.');
  assert.equal(formatLocalizedDate(relocation.startDate, 'ru', false), '10 декабря');
  assert.equal(formatLocalizedDate(relocation.startDate, 'en'), '10 December 2026');
  assert.equal(formatLocalizedDate(relocation.startDate, 'en', false), '10 December');
  assert.equal(formatLocalizedDate(relocation.startDate, 'et'), '10. detsember 2026');
  assert.equal(formatLocalizedDate(relocation.startDate, 'et', false), '10. detsember');
  assert.equal(formatLocalizedDate(relocation.startDate, 'uk'), '10 грудня 2026 р.');
  assert.equal(formatLocalizedDate(relocation.startDate, 'uk', false), '10 грудня');
  assert.ok(getEventCalendarUrl(relocation, beforeMeeting, 'ru', 'upcoming'));
  assert.equal(getEventCalendarUrl(relocation, beforeMeeting, 'ru', 'completed'), undefined);
  assert.equal(formatEventTime(relocation), '18:30–20:00');
  assert.equal(formatEventDate(summerEvent), '14 июля 2026 г.');
  assert.equal(formatEventTime(summerEvent), '23:30 — 15 июля, 00:15');
  assert.equal(formatTicketPrice(relocation.offers![0]), '10\u00a0€');
  assert.equal(getVenueLabel(relocation), 'Таллинн');

  const noEnd = { ...summerEvent, endDate: undefined };
  assert.equal(getEventStatus(noEnd, new Date('2026-07-14T20:59:59Z')), 'in-progress');
  assert.equal(getEventStatus(noEnd, new Date('2026-07-14T21:00:00Z')), 'completed');
});

test('domain validation rejects duplicate slugs, invalid offsets and reversed durations', () => {
  assert.doesNotThrow(() => validateEvents([...events, summerEvent]));
  assert.throws(() => validateEvents([summerEvent, summerEvent]), /slug/);
  assert.throws(() => validateEvents([{ ...summerEvent, startDate: '2026-07-14T23:30:00+02:00' }]), /startDate/);
  assert.throws(() => validateEvents([{ ...summerEvent, startDate: '2026-02-30T23:30:00+02:00' }]), /startDate/);
  assert.throws(() => validateEvents([{ ...summerEvent, endDate: '2026-07-14T22:30:00+03:00' }]), /endDate/);
});

test('event copy resolves the requested language or falls back to available text', () => {
  assert.equal(localizeText({ ru: 'Разговор', en: 'Talk' }, 'en'), 'Talk');
  assert.equal(localizeText({ ru: ' Разговор ', et: ' ' }, 'et'), 'Разговор');
  assert.equal(localizeText({ et: 'Vestlus' }, 'ru'), 'Vestlus');
  assert.equal(localizeText({ uk: 'Розмова' }, 'ru'), 'Розмова');
  assert.equal(localizeText({}, 'en'), '');
  assert.equal(relocation.title, 'Релокация. Новая страна, новая жизнь?');
});

test('events keep independent stable IDs and duplicate IDs are rejected', () => {
  assert.deepEqual(events.map((event) => event.id), [
    'gant-2026-11-23-travel-stories',
    'gant-2026-11-25-ai-career',
    'gant-2026-12-03-financial-fraud',
    'gant-2026-12-10-relocation',
    'gant-2026-12-16-perfumes',
    'gant-2026-12-17-kings-and-toys',
    'gant-2026-12-18-ai-job-market',
    'gant-2026-12-21-departed-trains',
    'gant-2026-12-23-christmas-party',
    'gant-2027-01-17-love-market',
  ]);
  const duplicate = { ...relocation, slug: 'another-meeting' };
  assert.throws(() => validateEvents([relocation, duplicate]), /duplicate event id/);
});

test('Christmas Party stays on the schedule past midnight and closes at 02:00 Tallinn time', () => {
  const party = events.find(event => event.slug === 'christmas-party')!;
  const before = new Date('2026-12-23T16:59:59Z');
  assert.equal(formatEventDate(party, true), 'среда, 23 декабря 2026 г.');
  assert.equal(formatEventTime(party), '19:00 — 24 декабря, 02:00');
  assert.equal(getVenueLabel(party), 'IMO Lounge, Lootsi 8, Таллинн');
  assert.equal(getTicketOffer(party, before)?.price, 15);
  assert.equal(getTicketOffer(party, new Date('2026-12-23T17:00:00Z')), undefined);
  assert.equal(getEventStatus(party, new Date('2026-12-23T23:59:59Z')), 'in-progress');
  assert.equal(getSchedule(new Date('2026-12-24T00:00:00Z'), events).past[0], party);
  assert.match(buildEventIcs(party), /DTSTART:20261223T170000Z\r\nDTEND:20261224T000000Z/);
});

test('Jan 17 2027 Love Market event and all Tallinn map venues resolve accurately', () => {
  const loveMarket = events.find((event) => event.slug === 'love-market')!;
  assert.ok(loveMarket);
  assert.equal(formatEventDate(loveMarket), '17 января 2027 г.');
  assert.equal(formatEventTime(loveMarket), '16:00');
  assert.equal(getVenueLabel(loveMarket), 'Art Gallery, Roseni 10, Таллинн');
  assert.equal(loveMarket.topics?.length, 8);
  assert.ok(loveMarket.keyQuestion?.includes('Мы действительно ищем любовь'));

  const venues = getClubVenues(events, new Date('2026-12-09T12:00:00Z'));
  assert.equal(venues.length, 6);
  const addresses = venues.map((v) => v.streetAddress);
  for (const expected of ['Roseni 10', 'Tondi 27', 'Pärnu mnt 146', 'Tööstuse tänav 35', 'Aia 17', 'Lootsi 8']) {
    assert.ok(addresses.includes(expected), `Missing Tallinn venue ${expected}`);
  }
  for (const v of venues) {
    assert.ok(v.lat > 59.35 && v.lat < 59.5);
    assert.ok(v.lon > 24.65 && v.lon < 24.85);
    assert.match(v.googleMapsUrl, /^https:\/\/www\.google\.com\/maps\//);
  }

  const aiJob = events.find((event) => event.slug === 'ai-and-the-job-market')!;
  assert.equal(aiJob.topicSections?.length, 4);
  assert.equal(aiJob.audience?.length, 2);
  assert.ok(aiJob.speakers?.[0]?.role?.includes('Bolt Eesti'));
});

test('validateEvents rejects missing fields, invalid URLs, previousStartDate, and bad offers', () => {
  assert.throws(() => validateEvents([{ ...summerEvent, id: 'INVALID_ID' }]), /event id/);
  assert.throws(() => validateEvents([{ ...summerEvent, title: '   ' }]), /missing title/);
  assert.throws(() => validateEvents([{ ...summerEvent, description: '' }]), /missing description/);
  assert.throws(() => validateEvents([{ ...summerEvent, category: '' }]), /missing category/);
  assert.throws(
    () => validateEvents([{ ...summerEvent, previousStartDate: '2026-07-10T18:00:00+02:00' }]),
    /previousStartDate/,
  );
  assert.throws(() => validateEvents([{ ...summerEvent, sourceUrl: 'http://insecure.example/ev' }]), /sourceUrl/);
  assert.throws(() => validateEvents([{ ...summerEvent, sourceUrl: 'not-a-valid-url' }]), /sourceUrl/);
  assert.throws(() => validateEvents([{ ...summerEvent, sourceUrl: 'https://[invalid' }]), /sourceUrl/);
  assert.throws(
    () => validateEvents([{ ...summerEvent, registrationUrl: 'http://t.me/GantClub' }]),
    /registrationUrl/,
  );
  assert.throws(
    () => validateEvents([{ ...summerEvent, offers: [{ price: -5, currency: 'EUR', url: 'https://fienta.com/x' }] }]),
    /ticket offer/,
  );
  assert.throws(
    () => validateEvents([{ ...summerEvent, startDate: 'not-a-timestamp' }]),
    /startDate/,
  );
  assert.throws(
    () => validateEvents([{ ...summerEvent, offers: [{ price: 10, currency: 'EUR', url: 'http://fienta.com/x' }] }]),
    /ticket offer/,
  );
  const split = partitionSchedule([{ ...relocation, status: 'postponed' }, relocation], atEnd);
  assert.equal(split.upcoming.length, 1);
  assert.equal(split.past.length, 1);
});

test('toTallinnIsoDateTime formats seconds, validates input patterns, and getClubVenues sorts past events', () => {
  assert.equal(toTallinnIsoDateTime('2026-12-18', '19:00:30'), '2026-12-18T19:00:30+02:00');
  assert.throws(() => toTallinnIsoDateTime('2026/12/18', '19:00'), /Invalid Tallinn date/);
  assert.throws(() => toTallinnIsoDateTime('2026-12-18', '9:00'), /Invalid Tallinn time/);
  assert.throws(() => toTallinnIsoDateTime('2026-12-18', '19:00:00:00'), /Invalid Tallinn time/);

  const dateParts = getEventDateParts(relocation);
  assert.equal(dateParts.day, '10');
  assert.equal(dateParts.year, '2026');
  assert.equal(getVenueLabel({ ...relocation, venue: { streetAddress: 'Tondi 27' } }), 'Tondi 27, Таллинн');

  const futureVenues = getClubVenues(events, new Date('2028-01-01T00:00:00Z'));
  assert.equal(futureVenues.length, 6);
  assert.ok(futureVenues.every((v) => v.upcomingEvents.length === 0));
  assert.ok(futureVenues.every((v) => v.pastEvents.length >= 1));

  assert.equal(statusLabels['registration-open'], 'Запись открыта');
  assert.equal(statusLabels.completed, 'Завершено');
  assert.equal(languageNames.ru, 'Русский');
  assert.equal(languageNames.et, 'Эстонский');
  assert.equal(languageNames.en, 'Английский');
  assert.equal(languageNames.uk, 'Украинский');
  assert.equal(typeof getSiteClock, 'function');
  assert.equal(typeof setSiteClock, 'function');
  assert.equal(getVenueKey(undefined), undefined);
  assert.equal(getVenueKey({ streetAddress: 'Roseni 10' }), 'roseni-10');

  const icsWithEnd = buildEventIcs(perfume);
  assert.ok(icsWithEnd.includes('BEGIN:VCALENDAR'));
  assert.ok(icsWithEnd.includes('UID:gant-2026-12-16-perfumes@gantclub.ee'));
  assert.ok(icsWithEnd.includes('DTSTART:20261216T170000Z'));
  assert.ok(icsWithEnd.includes('DTEND:20261216T190000Z'));
  assert.ok(icsWithEnd.includes('LOCATION:Tondi 27\\, Таллинн'));

  const icsWithoutEnd = buildEventIcs({
    ...summerEvent,
    id: undefined,
    endDate: undefined,
    title: 'A; B, C\\D',
  });
  assert.ok(icsWithoutEnd.includes('UID:summer-meeting@gantclub.ee'));
  assert.ok(icsWithoutEnd.includes('SUMMARY:A\\; B\\, C\\\\D'));
  assert.ok(icsWithoutEnd.includes('DTSTART:20260714T203000Z'));
  assert.ok(icsWithoutEnd.includes('DTEND:20260714T223000Z'));

  const dataUri = buildEventIcsDataUri(perfume);
  assert.ok(dataUri.startsWith('data:text/calendar;charset=utf-8,'));
  const gcalUrl = buildGoogleCalendarUrl(perfume);
  assert.ok(gcalUrl.startsWith('https://calendar.google.com/calendar/render?'));
  assert.ok(gcalUrl.includes('dates=20261216T170000Z%2F20261216T190000Z'));

  const clubFeed = buildClubCalendarIcs([
    { ...perfume, status: 'cancelled' },
    { ...summerEvent, id: undefined, status: 'scheduled' },
    { ...relocation, status: 'postponed' },
  ]);
  assert.ok(clubFeed.includes('X-WR-CALNAME:GANT Club Tallinn\r\n'));
  assert.ok(clubFeed.includes('UID:summer-meeting@gantclub.ee\r\n'));
  assert.ok(clubFeed.includes('STATUS:CONFIRMED\r\n'));
  assert.ok(clubFeed.includes('STATUS:CANCELLED\r\n'));
  assert.ok(!clubFeed.includes(`UID:${relocation.id}@gantclub.ee`));

  const defaultLinks = buildCalendarSubscriptionLinks();
  assert.equal(defaultLinks.httpsUrl, CLUB_CALENDAR_FEED_URL);
  assert.equal(defaultLinks.webcalUrl, 'webcal://gantclub.ee/api/member/calendar.ics');
  assert.ok(defaultLinks.googleSubscribeUrl.startsWith('https://calendar.google.com/calendar/r?cid='));
  assert.ok(defaultLinks.outlookWebUrl.startsWith('https://outlook.live.com/calendar/0/addfromweb?url='));
  assert.equal(defaultLinks.downloadUrl, '/calendar.ics');

  const customLinks = buildCalendarSubscriptionLinks('http://localhost:3842/api/member/calendar.ics');
  assert.equal(customLinks.webcalUrl, 'webcal://localhost:3842/api/member/calendar.ics');

  assert.throws(() => toTallinnIsoDateTime('2026-03-29', '03:30'), /Invalid or nonexistent/);
});

test('Tallinn DST transitions, leap years, calendar days, and Russian date labels cover all boundaries', () => {
  for (const valid of [
    '2026-03-29T02:59:59+02:00',
    '2026-03-29T04:00:00+03:00',
    '2026-10-25T02:59:59+03:00',
    '2026-10-25T03:30:00+03:00',
    '2026-10-25T03:30:00+02:00',
    '2026-10-25T04:00:00+02:00',
    '2028-02-29T18:00:00+02:00',
  ]) {
    assert.doesNotThrow(() => validateEvents([{ ...summerEvent, startDate: valid, endDate: undefined }]), valid);
  }

  for (const invalid of [
    '2026-03-29T03:00:00+02:00',
    '2026-03-29T03:59:59+03:00',
    '2026-10-25T04:00:00+03:00',
    '2027-02-29T18:00:00+02:00',
    '2026-07-10T24:00:00+03:00',
    '2026-07-10T18:60:00+03:00',
    '2026-07-10T18:30:60+03:00',
    '2026-13-01T18:30:00+02:00',
  ]) {
    assert.throws(() => validateEvents([{ ...summerEvent, startDate: invalid, endDate: undefined }]), /startDate/, invalid);
  }

  assert.equal(tallinnCalendarDay(new Date('2026-12-31T22:30:00Z')), '2027-01-01');
  assert.equal(tallinnCalendarDay(new Date('2026-07-14T20:59:59Z')), '2026-07-14');
  assert.equal(tallinnCalendarDay(new Date('2026-07-14T21:00:00Z')), '2026-07-15');

  const months = [
    ['01', 'января', '+02:00'],
    ['02', 'февраля', '+02:00'],
    ['03', 'марта', '+02:00'],
    ['04', 'апреля', '+03:00'],
    ['05', 'мая', '+03:00'],
    ['06', 'июня', '+03:00'],
    ['07', 'июля', '+03:00'],
    ['08', 'августа', '+03:00'],
    ['09', 'сентября', '+03:00'],
    ['10', 'октября', '+03:00'],
    ['11', 'ноября', '+02:00'],
    ['12', 'декабря', '+02:00'],
  ] as const;
  for (const [mm, label, offset] of months) {
    const ev: ClubEvent = { ...summerEvent, startDate: `2026-${mm}-05T18:00:00${offset}`, endDate: undefined };
    assert.equal(formatEventDate(ev), `5 ${label} 2026 г.`);
    assert.deepEqual(getEventDateParts(ev), { day: '5', month: label, year: '2026' });
  }

  const weekdays = [
    ['2026-12-06', 'воскресенье'],
    ['2026-12-07', 'понедельник'],
    ['2026-12-08', 'вторник'],
    ['2026-12-09', 'среда'],
    ['2026-12-10', 'четверг'],
    ['2026-12-11', 'пятница'],
    ['2026-12-12', 'суббота'],
  ] as const;
  for (const [day, label] of weekdays) {
    const ev: ClubEvent = { ...summerEvent, startDate: `${day}T18:00:00+02:00`, endDate: undefined };
    assert.ok(formatEventDate(ev, true).startsWith(`${label}, `));
  }
});

test('event metadata opens the exact map and a Tallinn calendar template for overnight events', () => {
  const party = events.find((event) => event.slug === 'christmas-party')!;
  const before = new Date('2026-12-22T12:00:00Z');
  const calendar = new URL(getEventCalendarUrl(party, before)!);
  assert.equal(calendar.origin, 'https://calendar.google.com');
  assert.equal(calendar.searchParams.get('action'), 'TEMPLATE');
  assert.equal(calendar.searchParams.get('text'), party.title);
  assert.equal(calendar.searchParams.get('dates'), '20261223T170000Z/20261224T000000Z');
  assert.equal(calendar.searchParams.get('ctz'), 'Europe/Tallinn');
  assert.equal(calendar.searchParams.get('location'), 'IMO Lounge, Lootsi 8, Таллинн');
  assert.ok(calendar.searchParams.get('details')?.endsWith('https://gantclub.ee/events/christmas-party/'));

  for (const locale of ['en', 'et'] as const) {
    assert.equal(getVenueLabel(party, locale), 'IMO Lounge, Lootsi 8, Tallinn');
    assert.equal(new URL(getEventCalendarUrl(party, before, locale)!).searchParams.get('location'), 'IMO Lounge, Lootsi 8, Tallinn');
  }
  assert.equal(getVenueLabel(party, 'uk'), 'IMO Lounge, Lootsi 8, Таллінн');

  const map = new URL(buildGoogleMapsUrl(party.venue)!);
  assert.equal(map.origin, 'https://www.google.com');
  assert.equal(map.pathname, '/maps/search/');
  assert.equal(map.searchParams.get('api'), '1');
  assert.equal(map.searchParams.get('query'), 'IMO Lounge, Lootsi 8, Tallinn, Estonia');
  const route = new URL(buildGoogleMapsUrl(party.venue, 'directions')!);
  assert.equal(route.pathname, '/maps/dir/');
  assert.equal(route.searchParams.get('destination'), map.searchParams.get('query'));
  assert.equal(route.searchParams.has('origin'), false);
  assert.ok(buildEventIcs(party).includes('LOCATION:IMO Lounge\\, Lootsi 8\\, Таллинн'));
  assert.equal(new URL(buildGoogleMapsUrl({ streetAddress: 'Tondi 27' })!).searchParams.get('query'), 'Tondi 27, Tallinn, Estonia');
  assert.equal(buildGoogleMapsUrl(undefined), undefined);
  assert.equal(buildGoogleMapsUrl({ name: 'Unknown location' }), undefined);
  assert.equal(buildGoogleMapsUrl({ streetAddress: '   ' }), undefined);

  for (const status of ['cancelled', 'postponed', 'completed'] as const) {
    assert.equal(getEventCalendarUrl({ ...party, status }, before), undefined);
  }
  assert.equal(getEventCalendarUrl(party, new Date('2026-12-24T00:00:00Z')), undefined);
  assert.ok(getEventCalendarUrl(party, new Date('2026-12-23T23:59:59Z')));
  assert.equal(new URL(buildGoogleCalendarUrl(summerEvent)).searchParams.get('dates'), '20260714T203000Z/20260714T211500Z');
  assert.equal(new URL(buildGoogleCalendarUrl({ ...summerEvent, endDate: undefined })).searchParams.get('dates'), '20260714T203000Z/20260714T223000Z');

  const rawLocalized = [{
    ...summerEvent,
    id: 'localized-1',
    title: { ru: 'Заголовок', en: 'English Title', et: 'Eesti pealkiri', uk: 'Український заголовок' },
    description: { ru: 'Описание', en: 'English Description', et: 'Eesti kirjeldus', uk: 'Український опис' },
  }];
  assert.equal(normalizeEventRecords(rawLocalized, 'en')[0].title, 'English Title');
  assert.equal(normalizeEventRecords(rawLocalized, 'et')[0].description, 'Eesti kirjeldus');
  assert.equal(normalizeEventRecords(rawLocalized, 'uk')[0].title, 'Український заголовок');
});

test('groupEventsByTopic groups by category, sorts by count then Russian label, and generates stable slugs', () => {
  assert.deepEqual(groupEventsByTopic([]), []);

  const grouped = groupEventsByTopic([
    { ...summerEvent, slug: 'a', category: 'Культура и искусство' },
    { ...summerEvent, slug: 'b', category: 'Бизнес, карьера и финансы' },
    { ...summerEvent, slug: 'c', category: 'Культура и искусство' },
    { ...summerEvent, slug: 'd', category: '   ' },
    { ...summerEvent, slug: 'e', category: '!!!' },
    { ...summerEvent, slug: 'f', category: 'ИИ 2027!' },
  ]);
  assert.deepEqual(
    grouped.map((g) => ({ topic: g.topic, count: g.events.length, slug: g.slug })),
    [
      { topic: 'Культура и искусство', count: 2, slug: 'topic-kultura-i-iskusstvo' },
      { topic: '!!!', count: 1, slug: 'topic-1' },
      { topic: 'Бизнес, карьера и финансы', count: 1, slug: 'topic-biznes-karera-i-finansy' },
      { topic: 'Дискуссия', count: 1, slug: 'topic-diskussiya' },
      { topic: 'ИИ 2027!', count: 1, slug: 'topic-ii-2027' },
    ],
  );
  assert.deepEqual(grouped[0].events.map((e) => e.slug), ['a', 'c']);
});

test('toEventSummary and filterEventDetailNeighbors strip detail-only fields and old archive neighbors', () => {
  const rich: ClubEvent = {
    ...perfume,
    paragraphs: ['P1'],
    topics: ['T1'],
    topicSections: [{ title: 'S1', items: ['Q1'] }],
    audience: ['Everyone'],
    keyQuestion: 'Why?',
    closingNote: 'End',
    gallery: [{ url: '/images/test.webp', alt: 'Alt', width: 800, height: 600 }],
    sourceUrl: 'https://fienta.com/source',
  };
  const summary = toEventSummary(rich);
  assert.equal(summary.title, rich.title);
  assert.equal(summary.paragraphs, undefined);
  assert.equal(summary.topics, undefined);
  assert.equal(summary.topicSections, undefined);
  assert.equal(summary.audience, undefined);
  assert.equal(summary.keyQuestion, undefined);
  assert.equal(summary.closingNote, undefined);
  assert.equal(summary.gallery, undefined);
  assert.equal(summary.sourceUrl, undefined);

  const nowMs = Date.parse('2026-12-20T12:00:00Z');
  const recentPast = { ...summerEvent, slug: 'recent-past', startDate: '2026-12-01T18:00:00+02:00', endDate: undefined };
  const oldArchived = { ...summerEvent, slug: 'old-archived', startDate: '2026-06-01T18:00:00+03:00', endDate: '2026-06-01T20:00:00+03:00' };
  const postponedOld = { ...summerEvent, slug: 'postponed-old', startDate: '2026-05-01T18:00:00+03:00', status: 'postponed' as const };
  const neighbors = filterEventDetailNeighbors([rich, recentPast, oldArchived, postponedOld], oldArchived.slug, nowMs);
  assert.deepEqual(
    neighbors.map((e) => e.slug),
    [rich.slug, 'recent-past', 'old-archived', 'postponed-old'],
  );
  assert.equal(neighbors[0].paragraphs, undefined);
  assert.equal(filterEventDetailNeighbors([rich], rich.slug).length, 1);
});

test('getSameTopicEvents and resolveEventTitleTag select related topic events and disambiguate duplicate titles', () => {
  const now = new Date('2027-01-05T12:00:00Z');
  const current: ClubEvent = {
    ...summerEvent,
    slug: 'current-talk',
    title: 'Повторяющаяся тема',
    category: 'Психология и саморазвитие',
    startDate: '2026-04-21T18:00:00+03:00',
    endDate: '2026-04-21T20:00:00+03:00',
  };
  const sameTopicFuture: ClubEvent = {
    ...current,
    slug: 'future-psych',
    title: 'Будущая встреча',
    startDate: '2027-02-01T18:00:00+02:00',
    endDate: '2027-02-01T20:00:00+02:00',
  };
  const sameTopicPast: ClubEvent = {
    ...current,
    slug: 'past-psych',
    title: 'Прошлая встреча',
    startDate: '2026-03-01T18:00:00+02:00',
    endDate: '2026-03-01T20:00:00+02:00',
  };
  const otherTopic: ClubEvent = {
    ...current,
    slug: 'other-topic',
    title: 'Другая тема',
    category: 'Культура и искусство',
  };

  assert.deepEqual(
    getSameTopicEvents([current, sameTopicPast, sameTopicFuture, otherTopic], current, now).map((e) => e.slug),
    ['future-psych', 'past-psych'],
  );
  assert.deepEqual(
    getSameTopicEvents([current, sameTopicPast, sameTopicFuture, otherTopic], current, now, 1).map((e) => e.slug),
    ['future-psych'],
  );

  assert.equal(resolveEventTitleTag([current], current), undefined);

  const differentDayDup = { ...current, slug: 'diff-day', startDate: '2026-05-01T18:00:00+03:00' };
  assert.equal(resolveEventTitleTag([current, differentDayDup], current), '21.04.2026');

  const sameDayDup = { ...current, slug: 'a-same-day-first' };
  assert.equal(resolveEventTitleTag([current, sameDayDup], sameDayDup), '21.04.2026 #1');
  assert.equal(resolveEventTitleTag([current, sameDayDup], current), '21.04.2026 #2');

  assert.equal(getVenueLabel({ ...current, venue: { name: 'IMO Lounge' } }), 'IMO Lounge, Таллинн');
  assert.equal(getVenueLabel({ ...current, venue: { streetAddress: 'Lootsi 6' } }, 'en'), 'Lootsi 6, Tallinn');
  assert.equal(getVenueLabel({ ...current, venue: undefined }, 'et'), 'Tallinn');
});
