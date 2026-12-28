/** @type {Record<string, string>} */
const TRANSLIT = {
  а: 'a', б: 'b', в: 'v', г: 'g', д: 'd', е: 'e', ё: 'yo', ж: 'zh',
  з: 'z', и: 'i', й: 'y', к: 'k', л: 'l', м: 'm', н: 'n', о: 'o',
  п: 'p', р: 'r', с: 's', т: 't', у: 'u', ф: 'f', х: 'kh', ц: 'ts',
  ч: 'ch', ш: 'sh', щ: 'shch', ъ: '', ы: 'y', ь: '', э: 'e', ю: 'yu', я: 'ya',
};

/** @type {Record<string, string>} */
export const STATUS_LABELS = {
  'registration-open': 'Запись открыта',
  upcoming: 'Скоро',
  'sold-out': 'Мест нет',
  postponed: 'Перенесено',
  cancelled: 'Отменено',
  'in-progress': 'Идёт встреча',
  completed: 'Прошло',
};

const TALLINN_PARTS = new Intl.DateTimeFormat('en-GB', {
  timeZone: 'Europe/Tallinn',
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hourCycle: 'h23',
  timeZoneName: 'longOffset',
});

export const DISPLAY_DATE_PARTS = new Intl.DateTimeFormat('ru-RU', {
  timeZone: 'Europe/Tallinn',
  day: 'numeric',
  month: 'short',
  year: 'numeric',
});

export const CALENDAR_DAY = new Intl.DateTimeFormat('sv-SE', {
  timeZone: 'Europe/Tallinn',
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
});

/**
 * @param {string} text
 * @returns {string}
 */
export function slugify(text) {
  let out = '';
  for (const ch of String(text || '').trim().toLowerCase()) {
    if (TRANSLIT[ch] !== undefined) out += TRANSLIT[ch];
    else if (/[a-z0-9]/.test(ch)) out += ch;
    else out += '-';
  }
  return out.replace(/-+/g, '-').replace(/^-|-$/g, '').slice(0, 64).replace(/-$/g, '') || 'event';
}

/**
 * @param {string | undefined} isoString
 * @returns {{ date: string; time: string }}
 */
export function getTallinnParts(isoString) {
  if (!isoString) return { date: '', time: '' };
  const ts = Date.parse(isoString);
  if (!Number.isFinite(ts)) return { date: '', time: '' };
  const map = Object.fromEntries(TALLINN_PARTS.formatToParts(ts).map((p) => [p.type, p.value]));
  return {
    date: `${map.year}-${map.month}-${map.day}`,
    time: `${map.hour}:${map.minute}`,
  };
}

/**
 * @param {string} dateStr
 * @param {string} timeStr
 * @returns {string}
 */
export function toTallinnIso(dateStr, timeStr) {
  if (!dateStr || !timeStr) return '';
  const hhmmss = timeStr.length === 5 ? `${timeStr}:00` : timeStr;
  for (const offset of ['+02:00', '+03:00']) {
    const candidate = `${dateStr}T${hhmmss}${offset}`;
    const ts = Date.parse(candidate);
    if (!Number.isFinite(ts)) continue;
    const map = Object.fromEntries(TALLINN_PARTS.formatToParts(ts).map((p) => [p.type, p.value]));
    const formatted = `${map.year}-${map.month}-${map.day}T${map.hour}:${map.minute}:${map.second}${map.timeZoneName.replace('GMT', '')}`;
    if (formatted === candidate) return candidate;
  }
  throw new Error(`Некорректная дата или время для Europe/Tallinn: ${dateStr} ${timeStr}`);
}

/**
 * @param {string} dateStr
 * @param {number} [days]
 * @returns {string}
 */
export function shiftIsoDate(dateStr, days = 1) {
  const [y, m, d] = dateStr.split('-').map(Number);
  const dt = new Date(Date.UTC(y, m - 1, d + days));
  const yy = String(dt.getUTCFullYear()).padStart(4, '0');
  const mm = String(dt.getUTCMonth() + 1).padStart(2, '0');
  const dd = String(dt.getUTCDate()).padStart(2, '0');
  return `${yy}-${mm}-${dd}`;
}

/**
 * @param {string} startDateStr
 * @param {string} startTimeStr
 * @param {string} endTimeStr
 * @param {string} [endDateStr]
 * @returns {string | undefined}
 */
export function resolveEndDateIso(startDateStr, startTimeStr, endTimeStr, endDateStr = '') {
  if (!endTimeStr) return undefined;
  const startIso = toTallinnIso(startDateStr, startTimeStr);
  const targetDate =
    endDateStr || (endTimeStr < startTimeStr ? shiftIsoDate(startDateStr, 1) : startDateStr);
  const endIso = toTallinnIso(targetDate, endTimeStr);
  if (Date.parse(endIso) <= Date.parse(startIso)) {
    throw new Error('Время окончания должно быть позже времени начала.');
  }
  return endIso;
}

/**
 * @param {{ status?: string; startDate?: string; endDate?: string; offers?: readonly { availability?: string }[] }} ev
 * @param {Date} [now]
 * @returns {string}
 */
export function computeDisplayStatus(ev, now = new Date()) {
  if (ev.status === 'cancelled' || ev.status === 'postponed') return ev.status;
  if (ev.status === 'completed') return 'completed';
  if (ev.endDate && now.getTime() >= Date.parse(ev.endDate)) return 'completed';
  if (!ev.endDate && ev.startDate && CALENDAR_DAY.format(now) > CALENDAR_DAY.format(Date.parse(ev.startDate))) {
    return 'completed';
  }
  const startMs = Date.parse(ev.startDate || '');
  if (Number.isFinite(startMs) && now.getTime() >= startMs) return 'in-progress';
  const offers = ev.offers || [];
  if (offers.some((o) => o.availability === 'available')) return 'registration-open';
  if (offers.length > 0 && offers.every((o) => o.availability === 'sold-out')) return 'sold-out';
  return 'upcoming';
}

/**
 * @param {{ streetAddress?: string; name?: string } | undefined} v
 * @param {readonly { streetAddress?: string; name?: string }[]} presetVenues
 * @returns {string}
 */
export function findVenueKey(v, presetVenues) {
  if (!v || !v.streetAddress) return 'none';
  const idx = presetVenues.findIndex((p) => p.streetAddress === v.streetAddress && (p.name || '') === (v.name || ''));
  return idx >= 0 ? `preset:${idx}` : 'custom';
}
