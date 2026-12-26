import assert from 'node:assert/strict';
import { test } from 'node:test';
import { loadSiteCatalog } from '../server/db.ts';
import { resolveTestDatabaseUrl } from './pg-test-helper.ts';
import {
  CALENDAR_DAY,
  DISPLAY_DATE_PARTS,
  STATUS_LABELS,
  computeDisplayStatus,
  findVenueKey,
  getTallinnParts,
  resolveEndDateIso,
  shiftIsoDate,
  slugify,
  toTallinnIso,
} from '../server/public/admin-helpers.js';

test('admin-helpers slugify and Tallinn date/time conversions cover DST and edge inputs', () => {
  assert.equal(slugify('Рынок любви! 2027'), 'rynok-lyubvi-2027');
  assert.equal(slugify('AI & ChatGPT'), 'ai-chatgpt');
  assert.equal(slugify(''), 'event');
  assert.equal(slugify('!!!'), 'event');
  const trimmed = slugify('Очень длинное название мероприятия в таллиннском клубе которое должно быть обрезано аккуратно');
  assert.ok(trimmed.length <= 64 && !trimmed.endsWith('-'));

  assert.deepEqual(getTallinnParts(undefined), { date: '', time: '' });
  assert.deepEqual(getTallinnParts('not-a-date'), { date: '', time: '' });
  assert.deepEqual(getTallinnParts('2026-12-18T19:00:00+02:00'), { date: '2026-12-18', time: '19:00' });
  assert.deepEqual(getTallinnParts('2026-07-15T18:30:00+03:00'), { date: '2026-07-15', time: '18:30' });

  assert.equal(toTallinnIso('', '19:00'), '');
  assert.equal(toTallinnIso('2026-12-18', ''), '');
  assert.equal(toTallinnIso('2026-12-18', '19:00'), '2026-12-18T19:00:00+02:00');
  assert.equal(toTallinnIso('2026-07-15', '18:30:45'), '2026-07-15T18:30:45+03:00');
  assert.throws(() => toTallinnIso('9999-99-99', '19:00'), /Некорректная дата/);
  assert.throws(() => toTallinnIso('2026-03-29', '03:30'), /Некорректная дата/);

  assert.equal(CALENDAR_DAY.format(Date.parse('2026-12-18T21:00:00+02:00')), '2026-12-18');
  assert.ok(DISPLAY_DATE_PARTS.format(Date.parse('2026-12-18T19:00:00+02:00')).includes('2026'));
});

test('admin-helpers computeDisplayStatus and findVenueKey handle all event states and venues', async () => {
  const { venues: presetVenues } = await loadSiteCatalog({ connectionString: resolveTestDatabaseUrl() });
  const fixedNow = new Date('2026-12-18T17:30:00Z'); // 19:30 Tallinn winter

  assert.equal(computeDisplayStatus({ status: 'cancelled' }, fixedNow), 'cancelled');
  assert.equal(computeDisplayStatus({ status: 'postponed' }, fixedNow), 'postponed');
  assert.equal(computeDisplayStatus({ status: 'completed' }, fixedNow), 'completed');
  assert.equal(
    computeDisplayStatus({ status: 'scheduled', startDate: '2026-12-18T18:00:00+02:00', endDate: '2026-12-18T19:30:00+02:00' }, fixedNow),
    'completed',
  );
  assert.equal(
    computeDisplayStatus({ status: 'scheduled', startDate: '2026-12-17T18:00:00+02:00' }, fixedNow),
    'completed',
  );
  assert.equal(
    computeDisplayStatus({ status: 'scheduled', startDate: '2026-12-18T19:00:00+02:00', endDate: '2026-12-18T21:00:00+02:00' }, fixedNow),
    'in-progress',
  );
  assert.equal(
    computeDisplayStatus({ status: 'scheduled', startDate: '2026-12-25T19:00:00+02:00', offers: [{ availability: 'available' }] }, fixedNow),
    'registration-open',
  );
  assert.equal(
    computeDisplayStatus({ status: 'scheduled', startDate: '2026-12-25T19:00:00+02:00', offers: [{ availability: 'sold-out' }] }, fixedNow),
    'sold-out',
  );
  assert.equal(
    computeDisplayStatus({ status: 'scheduled', startDate: '2026-12-25T19:00:00+02:00' }, fixedNow),
    'upcoming',
  );
  assert.equal(computeDisplayStatus({ status: 'scheduled' }, fixedNow), 'upcoming');
  assert.equal(STATUS_LABELS.upcoming, 'Скоро');

  assert.equal(findVenueKey(undefined, presetVenues), 'none');
  assert.equal(findVenueKey({}, presetVenues), 'none');
  assert.equal(findVenueKey(presetVenues[0], presetVenues), 'preset:0');
  assert.equal(findVenueKey({ streetAddress: 'Tondi 27' }, presetVenues), 'preset:1');
  assert.equal(findVenueKey({ name: 'Custom', streetAddress: 'Pikk 1' }, presetVenues), 'custom');
});

test('admin-helpers shiftIsoDate and resolveEndDateIso support overnight events and validation', () => {
  assert.equal(shiftIsoDate('2026-12-31'), '2027-01-01');
  assert.equal(shiftIsoDate('2026-06-15', 2), '2026-06-17');

  assert.equal(resolveEndDateIso('2026-12-18', '19:00', ''), undefined);
  assert.equal(resolveEndDateIso('2026-12-18', '19:00', '20:30'), '2026-12-18T20:30:00+02:00');
  assert.equal(resolveEndDateIso('2026-12-18', '21:00', '01:30'), '2026-12-19T01:30:00+02:00');
  assert.equal(
    resolveEndDateIso('2026-12-18', '19:00', '02:00', '2026-12-20'),
    '2026-12-20T02:00:00+02:00',
  );
  assert.throws(
    () => resolveEndDateIso('2026-12-18', '19:00', '19:00'),
    /Время окончания должно быть позже/,
  );
});
