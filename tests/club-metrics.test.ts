import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  buildClubMetricItems,
  computeClubMetrics,
  countPublishedArticles,
  getClubMetricsCopy,
  TELEGRAM_COMMUNITY_MEMBERS,
} from '../src/lib/club-metrics.ts';
import { telegramUrl, type ClubEvent } from '../src/lib/events.ts';
import { sitePages } from '../src/lib/site.ts';

const baseEvent: ClubEvent = {
  id: 'ev-1',
  slug: 'ev-1',
  title: 'Test Event',
  description: 'Description',
  category: 'Культура и искусство',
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
};

test('countPublishedArticles counts only published items', () => {
  assert.equal(countPublishedArticles([]), 0);
  assert.equal(
    countPublishedArticles([
      { status: 'published' },
      { status: 'draft' },
      { status: 'published' },
    ]),
    2,
  );
});

test('computeClubMetrics derives counts from events, venues, categories, and articles', () => {
  const now = new Date('2027-01-20T12:00:00+02:00');
  const events: ClubEvent[] = [
    baseEvent,
    {
      ...baseEvent,
      id: 'ev-2',
      slug: 'ev-2',
      category: '   ',
      startDate: '2026-06-10T18:00:00+03:00',
      endDate: '2026-06-10T20:00:00+03:00',
      venue: {
        name: 'Loft Hub',
        streetAddress: 'Pärnu mnt 10',
        lat: 59.4335,
        lon: 24.7485,
      },
    },
    {
      ...baseEvent,
      id: 'ev-3',
      slug: 'ev-3',
      category: 'Технологии и наука',
      startDate: '2026-05-01T18:00:00+03:00',
      endDate: '2026-05-01T20:00:00+03:00',
    },
  ];

  const summary = computeClubMetrics(events, 12, now);
  assert.deepEqual(summary, {
    totalEvents: 3,
    pastEvents: 2,
    upcomingEvents: 1,
    venuesCount: 2,
    topicsCount: 2,
    publishedArticlesCount: 12,
    telegramMembersLabel: `${TELEGRAM_COMMUNITY_MEMBERS}+`,
  });

  const empty = computeClubMetrics([], 0, now);
  assert.deepEqual(empty, {
    totalEvents: 0,
    pastEvents: 0,
    upcomingEvents: 0,
    venuesCount: 0,
    topicsCount: 0,
    publishedArticlesCount: 0,
    telegramMembersLabel: '3000+',
  });
});

test('getClubMetricsCopy returns localized copy with ru default', () => {
  assert.equal(getClubMetricsCopy().heading, 'Измеряемые метрики GANT Club');
  assert.equal(getClubMetricsCopy('en').kicker, 'Club in numbers');
  assert.equal(getClubMetricsCopy('et').kicker, 'Klubi numbrites');
  assert.equal(getClubMetricsCopy('uk').kicker, 'Клуб у цифрах');
});

test('buildClubMetricItems covers all locales and upcoming/past-only detail variants', () => {
  const withUpcoming = {
    totalEvents: 143,
    pastEvents: 140,
    upcomingEvents: 3,
    venuesCount: 8,
    topicsCount: 9,
    publishedArticlesCount: 12,
    telegramMembersLabel: '3000+',
  };
  const pastOnly = {
    ...withUpcoming,
    totalEvents: 140,
    upcomingEvents: 0,
  };

  const defaultItems = buildClubMetricItems(withUpcoming);
  assert.equal(defaultItems.length, 5);
  assert.equal(defaultItems[0].value, '143');
  assert.equal(defaultItems[0].detail, '140 в архиве · 3 в афише');
  assert.equal(defaultItems[0].href, sitePages.archive);
  assert.equal(defaultItems[4].href, telegramUrl);
  assert.equal(defaultItems[4].external, true);
  assert.equal(buildClubMetricItems(pastOnly, 'ru')[0].detail, '140 в архиве');

  const enUp = buildClubMetricItems(withUpcoming, 'en');
  assert.equal(enUp[0].href, sitePages.enEvents);
  assert.equal(enUp[0].detail, '140 archived · 3 upcoming');
  assert.equal(buildClubMetricItems(pastOnly, 'en')[0].detail, '140 in archive');

  const etUp = buildClubMetricItems(withUpcoming, 'et');
  assert.equal(etUp[0].href, sitePages.etEvents);
  assert.equal(etUp[0].detail, '140 arhiivis · 3 tulemas');
  assert.equal(buildClubMetricItems(pastOnly, 'et')[0].detail, '140 arhiivis');

  const ukUp = buildClubMetricItems(withUpcoming, 'uk');
  assert.equal(ukUp[0].href, sitePages.ukEvents);
  assert.equal(ukUp[0].detail, '140 в архіві · 3 в афіші');
  assert.equal(buildClubMetricItems(pastOnly, 'uk')[0].detail, '140 в архіві');
});
