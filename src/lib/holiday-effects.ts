import type { Locale } from './events.ts';

export type HolidayPhase = 'christmas' | 'new-year' | 'off';
export type ActiveHolidayPhase = Exclude<HolidayPhase, 'off'>;
export type HolidayPreference = 'on' | 'off' | null;
export type SnowflakeKind = 'far' | 'crystal' | 'bokeh';
export type BulbGlowId = 'gold' | 'amber' | 'ivory' | 'ruby' | 'mint';
export type OrnamentGradientId = 'bauble-gold' | 'bauble-ruby' | 'bauble-emerald';

export type NewYearCountdown =
  | { kind: 'days'; days: number; targetYear: number }
  | { kind: 'hours'; hours: number; minutes: number; targetYear: number }
  | { kind: 'celebrating'; targetYear: number }
  | null;

export interface HolidayCopy {
  badge: string;
  celebrateLabel: string;
  disableLabel: string;
  enableLabel: string;
}

export interface PineNeedle {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  color: string;
  width: number;
}

export interface GarlandBulb {
  cx: number;
  cy: number;
  socketY: number;
  color: string;
  glowId: BulbGlowId;
  delaySec: number;
  durationSec: number;
}

export interface HangingOrnament {
  x: number;
  topY: number;
  dropY: number;
  radius: number;
  kind: 'bauble' | 'star';
  gradientId: OrnamentGradientId;
  swayDelaySec: number;
  swayDurationSec: number;
}

export interface SkyStar {
  leftPercent: number;
  topPx: number;
  sizePx: number;
  delaySec: number;
  durationSec: number;
}

export interface SnowflakeParticle {
  kind: SnowflakeKind;
  warm: boolean;
  x: number;
  y: number;
  radius: number;
  opacity: number;
  speedY: number;
  amplitude: number;
  frequency: number;
  phase: number;
  rotation: number;
  rotationSpeed: number;
}

export interface TrailGlint {
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  color: string;
  life: number;
  maxLife: number;
}

export interface SparkParticle {
  x: number;
  y: number;
  prevX: number;
  prevY: number;
  vx: number;
  vy: number;
  radius: number;
  color: string;
  life: number;
  maxLife: number;
  gravity: number;
  twinklePhase: number;
}

export const HOLIDAY_STORAGE_KEY = 'gantclub:holiday-effects';

const BULB_PALETTE: ReadonlyArray<{ color: string; glowId: BulbGlowId }> = [
  { color: '#ffe28a', glowId: 'gold' },
  { color: '#f4b054', glowId: 'amber' },
  { color: '#fff7df', glowId: 'ivory' },
  { color: '#e56b78', glowId: 'ruby' },
  { color: '#78dfb3', glowId: 'mint' },
];

const ORNAMENT_GRADIENTS: readonly OrnamentGradientId[] = ['bauble-gold', 'bauble-ruby', 'bauble-emerald'];
const PINE_COLORS = ['#0d3326', '#174d3a', '#256b52', 'rgba(225, 240, 255, 0.36)'] as const;
const SPARK_COLORS = ['#ffe28a', '#f7ec9e', '#fff7df', '#f4b054', '#f2a7b8'];

const HOLIDAY_COPY: Record<Locale, Record<ActiveHolidayPhase, HolidayCopy>> = {
  ru: {
    christmas: {
      badge: 'С Рождеством!',
      celebrateLabel: 'Зажечь праздничный салют',
      disableLabel: 'Выключить праздничные эффекты',
      enableLabel: 'Включить праздничные эффекты',
    },
    'new-year': {
      badge: 'С Новым годом!',
      celebrateLabel: 'Запустить новогодний салют',
      disableLabel: 'Выключить праздничные эффекты',
      enableLabel: 'Включить праздничные эффекты',
    },
  },
  en: {
    christmas: {
      badge: 'Merry Christmas!',
      celebrateLabel: 'Launch festive fireworks',
      disableLabel: 'Disable holiday effects',
      enableLabel: 'Enable holiday effects',
    },
    'new-year': {
      badge: 'Happy New Year!',
      celebrateLabel: 'Launch New Year fireworks',
      disableLabel: 'Disable holiday effects',
      enableLabel: 'Enable holiday effects',
    },
  },
  et: {
    christmas: {
      badge: 'Häid jõule!',
      celebrateLabel: 'Süüta pühadetähed',
      disableLabel: 'Lülita pühadeefektid välja',
      enableLabel: 'Lülita pühadeefektid sisse',
    },
    'new-year': {
      badge: 'Head uut aastat!',
      celebrateLabel: 'Lase uusaastailutulestik',
      disableLabel: 'Lülita pühadeefektid välja',
      enableLabel: 'Lülita pühadeefektid sisse',
    },
  },
  uk: {
    christmas: {
      badge: 'З Різдвом!',
      celebrateLabel: 'Запалити святковий салют',
      disableLabel: 'Вимкнути святкові ефекти',
      enableLabel: 'Увімкнути святкові ефекти',
    },
    'new-year': {
      badge: 'З Новим роком!',
      celebrateLabel: 'Запустити новорічний салют',
      disableLabel: 'Вимкнути святкові ефекти',
      enableLabel: 'Увімкнути святкові ефекти',
    },
  },
};

const UNIT_LABELS: Record<Locale, { day: string; hour: string; min: string; until: string; untilCap: string; celeb: string }> = {
  ru: { day: 'дн.', hour: 'ч', min: 'м', until: 'до', untilCap: 'До', celeb: 'С Новым' },
  en: { day: 'd', hour: 'h', min: 'm', until: 'to', untilCap: '', celeb: 'Happy New Year' },
  et: { day: 'p', hour: 't', min: 'm', until: 'kuni', untilCap: '', celeb: 'Head uut' },
  uk: { day: 'дн.', hour: 'г', min: 'хв', until: 'до', untilCap: 'До', celeb: 'З Новим' },
};

const tallinnCalendarFormatter = new Intl.DateTimeFormat('en-US', {
  timeZone: 'Europe/Tallinn',
  year: 'numeric',
  month: 'numeric',
  day: 'numeric',
});

function getTallinnCalendarDate(now: Date): { year: number; month: number; day: number } {
  let year = 0;
  let month = 0;
  let day = 0;
  for (const part of tallinnCalendarFormatter.formatToParts(now)) {
    if (part.type === 'year') year = Number(part.value);
    else if (part.type === 'month') month = Number(part.value);
    else if (part.type === 'day') day = Number(part.value);
  }
  return { year, month, day };
}

export function getTallinnMonthDay(now: Date): { month: number; day: number } {
  const { month, day } = getTallinnCalendarDate(now);
  return { month, day };
}

export function getHolidayPhase(now: Date): HolidayPhase {
  const { month, day } = getTallinnMonthDay(now);
  if (month === 12) {
    return day <= 26 ? 'christmas' : 'new-year';
  }
  if (month === 1 && day <= 15) {
    return 'new-year';
  }
  return 'off';
}

export function isHolidaySeason(now: Date): boolean {
  return getHolidayPhase(now) !== 'off';
}

export function isNewYearPeak(now: Date): boolean {
  const { month, day } = getTallinnMonthDay(now);
  return (month === 12 && day === 31) || (month === 1 && day <= 2);
}

export function getNewYearCountdown(now: Date): NewYearCountdown {
  const { year, month, day } = getTallinnCalendarDate(now);
  if (month === 12) {
    const targetYear = year + 1;
    // Estonia is strictly EET (UTC+2) throughout December and January.
    const remainingMs = Math.max(0, Date.UTC(targetYear, 0, 1, -2, 0, 0) - now.getTime());
    if (remainingMs >= 86_400_000) {
      return { kind: 'days', days: Math.floor(remainingMs / 86_400_000), targetYear };
    }
    const totalMinutes = Math.floor(remainingMs / 60_000);
    return {
      kind: 'hours',
      hours: Math.floor(totalMinutes / 60),
      minutes: totalMinutes % 60,
      targetYear,
    };
  }
  if (month === 1 && day <= 15) {
    return { kind: 'celebrating', targetYear: year };
  }
  return null;
}

export function formatHolidayBadge(locale: Locale, phase: ActiveHolidayPhase, now: Date): string {
  const copy = HOLIDAY_COPY[locale][phase];
  const countdown = getNewYearCountdown(now);
  if (!countdown) return copy.badge;

  const u = UNIT_LABELS[locale];
  if (countdown.kind === 'celebrating') {
    if (locale === 'ru') return `С Новым ${countdown.targetYear} годом!`;
    if (locale === 'uk') return `З Новим ${countdown.targetYear} роком!`;
    if (locale === 'et') return `Head uut ${countdown.targetYear}. aastat!`;
    return `${u.celeb} ${countdown.targetYear}!`;
  }
  if (countdown.kind === 'hours') {
    const hh = String(countdown.hours).padStart(2, '0');
    const mm = String(countdown.minutes).padStart(2, '0');
    if (u.untilCap) return `${u.untilCap} ${countdown.targetYear}: ${hh}${u.hour} ${mm}${u.min}`;
    return `${countdown.targetYear}: ${hh}${u.hour} ${mm}${u.min}`;
  }
  return `${copy.badge} · ${countdown.days} ${u.day} ${u.until} ${countdown.targetYear}`;
}

export function readHolidayPreference(storage?: Pick<Storage, 'getItem'> | null): HolidayPreference {
  if (!storage) return null;
  try {
    const raw = storage.getItem(HOLIDAY_STORAGE_KEY);
    if (raw === 'on' || raw === 'off') return raw;
    return null;
  } catch {
    return null;
  }
}

export function writeHolidayPreference(
  storage: Pick<Storage, 'setItem'> | null | undefined,
  enabled: boolean,
): boolean {
  if (!storage) return false;
  try {
    storage.setItem(HOLIDAY_STORAGE_KEY, enabled ? 'on' : 'off');
    return true;
  } catch {
    return false;
  }
}

export function resolveHolidayEnabled({
  now,
  storedPreference,
}: {
  now: Date;
  storedPreference: HolidayPreference;
}): boolean {
  return isHolidaySeason(now) && storedPreference !== 'off';
}

export function shouldAnimateHoliday({
  enabled,
  reducedMotion,
  storedPreference,
}: {
  enabled: boolean;
  reducedMotion: boolean;
  storedPreference: HolidayPreference;
}): boolean {
  return enabled && (!reducedMotion || storedPreference === 'on');
}

export function getHolidayCopy(locale: Locale, phase: ActiveHolidayPhase): HolidayCopy {
  return HOLIDAY_COPY[locale][phase];
}

export function garlandArchY(x: number): number {
  const phase = (x % 480) / 480;
  return Number((6 + 12 * (1 - Math.cos(phase * Math.PI * 2))).toFixed(2));
}

export function buildGarlandCordPath(segments = 72): string {
  const parts: string[] = [];
  for (let i = 0; i <= segments; i += 1) {
    const x = Number(((i / segments) * 1440).toFixed(1));
    const y = garlandArchY(x);
    parts.push(`${i === 0 ? 'M' : 'L'}${x},${y}`);
  }
  return parts.join(' ');
}

export function buildPineNeedles(count = 132): PineNeedle[] {
  const needles: PineNeedle[] = [];
  for (let i = 0; i < count; i += 1) {
    const x1 = Number((((i + 0.5) / count) * 1440).toFixed(1));
    const y1 = garlandArchY(x1);
    const side = i % 2 === 0 ? 1 : -1;
    const angle = Math.PI / 2 + side * (0.42 + ((i * 19) % 7) * 0.14);
    const len = 7 + (i % 5) * 2.1;
    needles.push({
      x1,
      y1,
      x2: Number((x1 + Math.cos(angle) * len).toFixed(1)),
      y2: Number((y1 + Math.sin(angle) * len).toFixed(1)),
      color: i % 11 === 0 ? PINE_COLORS[3] : PINE_COLORS[i % 3],
      width: Number((1.1 + (i % 3) * 0.35).toFixed(2)),
    });
  }
  return needles;
}

export function buildGarlandBulbs(count = 28): GarlandBulb[] {
  const bulbs: GarlandBulb[] = [];
  for (let i = 0; i < count; i += 1) {
    const cx = Number((((i + 0.5) / count) * 1440).toFixed(1));
    const socketY = garlandArchY(cx);
    const cy = Number((socketY + 6.5).toFixed(1));
    const palette = BULB_PALETTE[i % BULB_PALETTE.length];
    bulbs.push({
      cx,
      cy,
      socketY,
      color: palette.color,
      glowId: palette.glowId,
      delaySec: Number(((i * 0.33) % 2.4).toFixed(2)),
      durationSec: Number((2.2 + (i % 4) * 0.45).toFixed(2)),
    });
  }
  return bulbs;
}

export function buildHangingOrnaments(count = 9): HangingOrnament[] {
  const ornaments: HangingOrnament[] = [];
  for (let i = 0; i < count; i += 1) {
    const x = Number((((i + 0.5) / count) * 1440).toFixed(1));
    const topY = garlandArchY(x);
    const distFromCenter = Math.abs(x - 720);
    // Keep the center band (including the 375px mobile viewport slice) compact above hero typography.
    const drop = distFromCenter < 180 ? 11 : 22 + (i % 3) * 7;
    const radius = distFromCenter < 180 ? 5.2 : 7.5 + (i % 3) * 1.4;
    ornaments.push({
      x,
      topY,
      dropY: Number((topY + drop).toFixed(1)),
      radius: Number(radius.toFixed(1)),
      kind: i % 3 === 1 || distFromCenter < 120 ? 'star' : 'bauble',
      gradientId: ORNAMENT_GRADIENTS[i % ORNAMENT_GRADIENTS.length],
      swayDelaySec: Number(((i * 0.47) % 2.8).toFixed(2)),
      swayDurationSec: Number((3.6 + (i % 3) * 0.6).toFixed(2)),
    });
  }
  return ornaments;
}

export function buildSkyStars(count = 14): SkyStar[] {
  const sizes = [8, 11, 14];
  const stars: SkyStar[] = [];
  for (let i = 0; i < count; i += 1) {
    stars.push({
      leftPercent: ((i * 73 + 17) % 94) + 3,
      topPx: ((i * 41 + 19) % 165) + 14,
      sizePx: sizes[i % sizes.length],
      delaySec: Number(((i * 0.43) % 3.2).toFixed(2)),
      durationSec: Number((2.6 + (i % 3) * 0.85).toFixed(2)),
    });
  }
  return stars;
}

export function resolveParticleCount(viewportWidth: number): number {
  if (viewportWidth < 640) return 38;
  if (viewportWidth < 1024) return 58;
  return 78;
}

export function createSnowflakes(
  count: number,
  width: number,
  height: number,
  rng: () => number = Math.random,
): SnowflakeParticle[] {
  const flakes: SnowflakeParticle[] = [];
  for (let i = 0; i < count; i += 1) {
    let kind: SnowflakeKind = 'far';
    let radius = 1.4 + rng() * 1.4;
    let opacity = 0.4 + rng() * 0.35;
    let speedY = 18 + rng() * 20;

    if (i % 9 === 0) {
      kind = 'bokeh';
      radius = 6 + rng() * 7.5;
      opacity = 0.16 + rng() * 0.16;
      speedY = 12 + rng() * 12;
    } else if (i % 4 === 0) {
      kind = 'crystal';
      radius = 6.5 + rng() * 5;
      opacity = 0.42 + rng() * 0.32;
      speedY = 22 + rng() * 18;
    }

    flakes.push({
      kind,
      warm: i % 18 === 0,
      x: rng() * width,
      y: rng() * height,
      radius,
      opacity,
      speedY,
      amplitude: 8 + rng() * 16,
      frequency: 0.45 + rng() * 0.65,
      phase: rng() * Math.PI * 2,
      rotation: rng() * Math.PI * 2,
      rotationSpeed: (rng() - 0.5) * 0.85,
    });
  }
  return flakes;
}

export function stepSnowflakes(
  flakes: SnowflakeParticle[],
  width: number,
  height: number,
  dtSeconds: number,
  elapsedSeconds: number,
  windX: number,
): void {
  if (width <= 0 || height <= 0 || dtSeconds <= 0) return;
  for (const flake of flakes) {
    const sway = Math.sin(elapsedSeconds * flake.frequency + flake.phase) * flake.amplitude;
    flake.y += flake.speedY * dtSeconds;
    flake.x += (windX + sway) * dtSeconds;
    flake.rotation += flake.rotationSpeed * dtSeconds;

    const margin = flake.radius + 14;
    if (flake.y > height + margin) {
      flake.y = -margin;
    }
    if (flake.x > width + margin) {
      flake.x = -margin;
    } else if (flake.x < -margin) {
      flake.x = width + margin;
    }
  }
}

export function createTrailGlint(
  x: number,
  y: number,
  rng: () => number = Math.random,
): TrailGlint {
  const angle = rng() * Math.PI * 2;
  const speed = 10 + rng() * 24;
  const maxLife = 0.45 + rng() * 0.35;
  return {
    x,
    y,
    vx: Math.cos(angle) * speed,
    vy: Math.sin(angle) * speed + 14,
    size: 2.2 + rng() * 2.8,
    color: SPARK_COLORS[Math.floor(rng() * SPARK_COLORS.length) % SPARK_COLORS.length],
    life: maxLife,
    maxLife,
  };
}

export function stepTrailGlints(glints: TrailGlint[], dtSeconds: number): TrailGlint[] {
  if (dtSeconds <= 0 || glints.length === 0) return glints;
  const alive: TrailGlint[] = [];
  for (const glint of glints) {
    const life = glint.life - dtSeconds;
    if (life <= 0) continue;
    alive.push({
      x: glint.x + glint.vx * dtSeconds,
      y: glint.y + glint.vy * dtSeconds,
      vx: glint.vx * 0.96,
      vy: glint.vy + 18 * dtSeconds,
      size: glint.size,
      color: glint.color,
      life,
      maxLife: glint.maxLife,
    });
  }
  return alive;
}

export function createFireworkBurst(
  x: number,
  y: number,
  count = 42,
  rng: () => number = Math.random,
): SparkParticle[] {
  const sparks: SparkParticle[] = [];
  const innerCutoff = Math.floor(count / 3);
  for (let i = 0; i < count; i += 1) {
    const inner = i < innerCutoff;
    const angle = (i / count) * Math.PI * 2 + (rng() - 0.5) * 0.25;
    const speed = inner ? 130 + rng() * 110 : 55 + rng() * 100;
    const maxLife = inner ? 0.72 + rng() * 0.35 : 0.95 + rng() * 0.5;
    sparks.push({
      x,
      y,
      prevX: x,
      prevY: y,
      vx: Math.cos(angle) * speed,
      vy: Math.sin(angle) * speed - 28,
      radius: inner ? 1.8 + rng() * 1.4 : 1.3 + rng() * 1.5,
      color: SPARK_COLORS[i % SPARK_COLORS.length],
      life: maxLife,
      maxLife,
      gravity: inner ? 95 : 130,
      twinklePhase: rng() * Math.PI * 2,
    });
  }
  return sparks;
}

export function stepFireworkParticles(particles: SparkParticle[], dtSeconds: number): SparkParticle[] {
  if (dtSeconds <= 0 || particles.length === 0) return particles;
  const drag = Math.max(0, 1 - 1.75 * dtSeconds);
  const alive: SparkParticle[] = [];
  for (const p of particles) {
    const life = p.life - dtSeconds;
    if (life <= 0) continue;
    const vx = p.vx * drag;
    const vy = p.vy * drag + p.gravity * dtSeconds;
    alive.push({
      x: p.x + vx * dtSeconds,
      y: p.y + vy * dtSeconds,
      prevX: p.x,
      prevY: p.y,
      vx,
      vy,
      radius: p.radius,
      color: p.color,
      life,
      maxLife: p.maxLife,
      gravity: p.gravity,
      twinklePhase: p.twinklePhase + dtSeconds * 16,
    });
  }
  return alive;
}
