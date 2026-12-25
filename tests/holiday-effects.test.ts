import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  HOLIDAY_STORAGE_KEY,
  buildGarlandBulbs,
  buildGarlandCordPath,
  buildHangingOrnaments,
  buildPineNeedles,
  buildSkyStars,
  createFireworkBurst,
  createSnowflakes,
  createTrailGlint,
  formatHolidayBadge,
  garlandArchY,
  getHolidayCopy,
  getHolidayPhase,
  getNewYearCountdown,
  getTallinnMonthDay,
  isHolidaySeason,
  isNewYearPeak,
  readHolidayPreference,
  resolveHolidayEnabled,
  resolveParticleCount,
  shouldAnimateHoliday,
  stepFireworkParticles,
  stepSnowflakes,
  stepTrailGlints,
  writeHolidayPreference,
} from '../src/lib/holiday-effects.ts';

test('resolves Tallinn calendar boundaries for Christmas, New Year, and off-season', () => {
  assert.deepEqual(getTallinnMonthDay(new Date('2026-12-26T21:30:00Z')), { month: 12, day: 26 });
  assert.deepEqual(getTallinnMonthDay(new Date('2026-12-26T22:30:00Z')), { month: 12, day: 27 });

  assert.equal(getHolidayPhase(new Date('2026-12-01T12:00:00+02:00')), 'christmas');
  assert.equal(getHolidayPhase(new Date('2026-12-24T22:00:00+02:00')), 'christmas');
  assert.equal(getHolidayPhase(new Date('2026-12-26T21:59:00Z')), 'christmas');
  assert.equal(getHolidayPhase(new Date('2026-12-26T22:00:00Z')), 'new-year');
  assert.equal(getHolidayPhase(new Date('2027-01-01T00:05:00+02:00')), 'new-year');
  assert.equal(getHolidayPhase(new Date('2027-01-15T20:00:00+02:00')), 'new-year');
  assert.equal(getHolidayPhase(new Date('2027-01-16T00:05:00+02:00')), 'off');
  assert.equal(getHolidayPhase(new Date('2026-07-01T12:00:00+03:00')), 'off');

  assert.equal(isHolidaySeason(new Date('2026-12-24T12:00:00+02:00')), true);
  assert.equal(isHolidaySeason(new Date('2026-07-01T12:00:00+03:00')), false);

  assert.equal(isNewYearPeak(new Date('2026-12-24T12:00:00+02:00')), false);
  assert.equal(isNewYearPeak(new Date('2026-12-31T18:00:00+02:00')), true);
  assert.equal(isNewYearPeak(new Date('2027-01-01T12:00:00+02:00')), true);
  assert.equal(isNewYearPeak(new Date('2027-01-02T23:00:00+02:00')), true);
  assert.equal(isNewYearPeak(new Date('2027-01-03T12:00:00+02:00')), false);
  assert.equal(isNewYearPeak(new Date('2026-07-01T12:00:00+03:00')), false);
});

test('computes New Year countdown and formatted badges across all locales and states', () => {
  const dec24 = new Date('2026-12-24T22:35:00+02:00');
  const dec31 = new Date('2026-12-31T20:45:00+02:00');
  const jan05 = new Date('2027-01-05T12:00:00+02:00');
  const jan16 = new Date('2027-01-16T12:00:00+02:00');
  const jul01 = new Date('2026-07-01T12:00:00+03:00');

  assert.deepEqual(getNewYearCountdown(dec24), { kind: 'days', days: 7, targetYear: 2027 });
  assert.deepEqual(getNewYearCountdown(dec31), { kind: 'hours', hours: 3, minutes: 15, targetYear: 2027 });
  assert.deepEqual(getNewYearCountdown(jan05), { kind: 'celebrating', targetYear: 2027 });
  assert.equal(getNewYearCountdown(jan16), null);
  assert.equal(getNewYearCountdown(jul01), null);

  assert.equal(formatHolidayBadge('ru', 'christmas', dec24), 'С Рождеством! · 7 дн. до 2027');
  assert.equal(formatHolidayBadge('ru', 'new-year', dec31), 'До 2027: 03ч 15м');
  assert.equal(formatHolidayBadge('ru', 'new-year', jan05), 'С Новым 2027 годом!');

  assert.equal(formatHolidayBadge('en', 'christmas', dec24), 'Merry Christmas! · 7 d to 2027');
  assert.equal(formatHolidayBadge('en', 'new-year', dec31), '2027: 03h 15m');
  assert.equal(formatHolidayBadge('en', 'new-year', jan05), 'Happy New Year 2027!');

  assert.equal(formatHolidayBadge('et', 'christmas', dec24), 'Häid jõule! · 7 p kuni 2027');
  assert.equal(formatHolidayBadge('et', 'new-year', dec31), '2027: 03t 15m');
  assert.equal(formatHolidayBadge('et', 'new-year', jan05), 'Head uut 2027. aastat!');

  assert.equal(formatHolidayBadge('uk', 'christmas', dec24), 'З Різдвом! · 7 дн. до 2027');
  assert.equal(formatHolidayBadge('uk', 'new-year', dec31), 'До 2027: 03г 15хв');
  assert.equal(formatHolidayBadge('uk', 'new-year', jan05), 'З Новим 2027 роком!');

  assert.equal(formatHolidayBadge('ru', 'christmas', jul01), 'С Рождеством!');
});

test('reads, writes, and evaluates user preferences and reduced-motion rules safely', () => {
  assert.equal(readHolidayPreference(), null);
  assert.equal(readHolidayPreference(null), null);
  assert.equal(readHolidayPreference({ getItem: () => 'on' }), 'on');
  assert.equal(readHolidayPreference({ getItem: () => 'off' }), 'off');
  assert.equal(readHolidayPreference({ getItem: () => 'unexpected' }), null);
  assert.equal(readHolidayPreference({ getItem: () => null }), null);
  assert.equal(
    readHolidayPreference({
      getItem: () => {
        throw new Error('storage disabled');
      },
    }),
    null,
  );

  const saved: Array<[string, string]> = [];
  const recorder = {
    setItem(key: string, value: string) {
      saved.push([key, value]);
    },
  };
  assert.equal(writeHolidayPreference(undefined, true), false);
  assert.equal(writeHolidayPreference(null, false), false);
  assert.equal(
    writeHolidayPreference(
      {
        setItem() {
          throw new Error('quota exceeded');
        },
      },
      true,
    ),
    false,
  );
  assert.equal(writeHolidayPreference(recorder, true), true);
  assert.equal(writeHolidayPreference(recorder, false), true);
  assert.deepEqual(saved, [
    [HOLIDAY_STORAGE_KEY, 'on'],
    [HOLIDAY_STORAGE_KEY, 'off'],
  ]);

  const dec24 = new Date('2026-12-24T18:00:00+02:00');
  const jul01 = new Date('2026-07-01T12:00:00+03:00');
  assert.equal(resolveHolidayEnabled({ now: dec24, storedPreference: null }), true);
  assert.equal(resolveHolidayEnabled({ now: dec24, storedPreference: 'on' }), true);
  assert.equal(resolveHolidayEnabled({ now: dec24, storedPreference: 'off' }), false);
  assert.equal(resolveHolidayEnabled({ now: jul01, storedPreference: 'on' }), false);

  assert.equal(shouldAnimateHoliday({ enabled: false, reducedMotion: false, storedPreference: null }), false);
  assert.equal(shouldAnimateHoliday({ enabled: true, reducedMotion: false, storedPreference: null }), true);
  assert.equal(shouldAnimateHoliday({ enabled: true, reducedMotion: true, storedPreference: null }), false);
  assert.equal(shouldAnimateHoliday({ enabled: true, reducedMotion: true, storedPreference: 'on' }), true);
});

test('provides localized festive copy across all four site locales', () => {
  for (const locale of ['ru', 'en', 'et', 'uk'] as const) {
    for (const phase of ['christmas', 'new-year'] as const) {
      const copy = getHolidayCopy(locale, phase);
      assert.ok(copy.badge.length > 0);
      assert.ok(copy.celebrateLabel.length > 0);
      assert.ok(copy.disableLabel.length > 0);
      assert.ok(copy.enableLabel.length > 0);
    }
  }
  assert.equal(getHolidayCopy('ru', 'christmas').badge, 'С Рождеством!');
  assert.equal(getHolidayCopy('et', 'new-year').badge, 'Head uut aastat!');
});

test('builds deterministic garland, pine needles, ornaments, sky stars, snow, glints, and fireworks', () => {
  assert.equal(garlandArchY(0), 6);
  assert.equal(garlandArchY(240), 30);
  assert.ok(buildGarlandCordPath().startsWith('M0,6 '));
  assert.ok(buildGarlandCordPath(12).includes('L1440,6'));

  assert.equal(buildPineNeedles().length, 132);
  const needles = buildPineNeedles(24);
  assert.equal(needles.length, 24);
  assert.ok(needles.some((n) => n.color.startsWith('rgba(')));
  assert.ok(needles.some((n) => n.color.startsWith('#')));

  assert.equal(buildGarlandBulbs().length, 28);
  const bulbs = buildGarlandBulbs(10);
  assert.equal(bulbs.length, 10);
  assert.ok(bulbs.every((b) => b.cx > 0 && b.cx < 1440 && b.cy > b.socketY));

  assert.equal(buildHangingOrnaments().length, 9);
  const ornaments = buildHangingOrnaments(9);
  assert.ok(ornaments.some((o) => o.kind === 'bauble'));
  assert.ok(ornaments.some((o) => o.kind === 'star'));
  assert.ok(ornaments.every((o) => o.dropY > o.topY && o.dropY + o.radius < 96));

  assert.equal(buildSkyStars().length, 14);
  const stars = buildSkyStars(6);
  assert.equal(stars.length, 6);
  assert.ok(stars.every((s) => s.leftPercent >= 3 && s.topPx >= 14 && s.sizePx >= 8));

  assert.equal(resolveParticleCount(375), 38);
  assert.equal(resolveParticleCount(768), 58);
  assert.equal(resolveParticleCount(1280), 78);

  const randomSnow = createSnowflakes(20, 800, 600);
  assert.equal(randomSnow.length, 20);

  const snow = createSnowflakes(19, 800, 600, () => 0.5);
  assert.equal(snow[0].kind, 'bokeh');
  assert.equal(snow[0].warm, true);
  assert.equal(snow[9].warm, false);
  assert.equal(snow[4].kind, 'crystal');
  assert.equal(snow[1].kind, 'far');

  // Guard conditions leave particles unchanged
  const beforeX = snow[0].x;
  stepSnowflakes(snow, 0, 600, 0.016, 1, 5);
  stepSnowflakes(snow, 800, 0, 0.016, 1, 5);
  stepSnowflakes(snow, 800, 600, 0, 1, 5);
  assert.equal(snow[0].x, beforeX);

  // Normal step plus bottom, right, and left edge wrapping
  snow[0].y = 650;
  snow[0].x = 850;
  snow[1].x = -50;
  snow[2].y = 100;
  snow[2].x = 200;
  stepSnowflakes(snow, 800, 600, 0.05, 1.5, 0);
  assert.ok(snow[0].y < 0);
  assert.ok(snow[0].x < 0);
  assert.ok(snow[1].x > 800);
  assert.ok(snow[2].y > 100);

  const randomGlint = createTrailGlint(120, 180);
  assert.ok(randomGlint.size >= 2.2);
  const detGlint = createTrailGlint(120, 180, () => 0.5);
  assert.deepEqual(stepTrailGlints([], 0.05), []);
  assert.equal(stepTrailGlints([detGlint], 0).length, 1);
  const expiredGlint = { ...detGlint, life: 0.02 };
  const survivingGlints = stepTrailGlints([expiredGlint, detGlint], 0.05);
  assert.equal(survivingGlints.length, 1);
  assert.ok(survivingGlints[0].y > 180);

  const randomSparks = createFireworkBurst(400, 200);
  assert.equal(randomSparks.length, 42);
  const sparks = createFireworkBurst(400, 200, 6, () => 0.5);
  assert.equal(sparks.length, 6);
  assert.equal(sparks[0].gravity, 95);
  assert.equal(sparks[5].gravity, 130);
  assert.deepEqual(stepFireworkParticles([], 0.05), []);
  assert.equal(stepFireworkParticles(sparks, 0), sparks);

  sparks[0].life = 0.02;
  sparks[1].life = 0.5;
  const nextSparks = stepFireworkParticles([sparks[0], sparks[1]], 0.05);
  assert.equal(nextSparks.length, 1);
  assert.equal(nextSparks[0].prevX, sparks[1].x);
  assert.ok(nextSparks[0].life > 0.4 && nextSparks[0].life < 0.5);
});
