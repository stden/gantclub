import {
  STATUS_LABELS,
  DISPLAY_DATE_PARTS,
  CALENDAR_DAY,
  slugify,
  getTallinnParts,
  toTallinnIso,
  resolveEndDateIso,
  computeDisplayStatus,
  findVenueKey,
} from './admin-helpers.js';

/** @param {any} [env] */
export function createAdminApp(env = globalThis) {
const { document, window, fetch, FileReader } = env;
/** @param {string} id */
const $ = (id) => document.getElementById(id);

const els = {
  loadingView: $('loading-view'),
  loginView: $('login-view'),
  appView: $('app-view'),
  loginForm: $('login-form'),
  loginUsername: $('login-username'),
  loginPassword: $('login-password'),
  loginError: $('login-error'),
  loginSubmit: $('login-submit'),
  publishPill: $('publish-pill'),
  btnNewEvent: $('btn-new-event'),
  btnImportOpen: $('btn-import-open'),
  btnFientaSync: $('btn-fienta-sync'),
  btnBackupsOpen: $('btn-backups-open'),
  btnLogout: $('btn-logout'),
  eventSearch: $('event-search'),
  eventList: $('event-list'),
  editorModeLabel: $('editor-mode-label'),
  editorHeading: $('editor-heading'),
  liveEventLink: $('live-event-link'),
  cardPreview: $('card-preview'),
  eventForm: $('event-form'),
  fTitle: $('f-title'),
  fSlug: $('f-slug'),
  slugChangeWarning: $('slug-change-warning'),
  fId: $('f-id'),
  slugPreview: $('slug-preview'),
  btnGenSlug: $('btn-gen-slug'),
  fCategory: $('f-category'),
  fStatus: $('f-status'),
  fDescription: $('f-description'),
  fDate: $('f-date'),
  fStartTime: $('f-start-time'),
  fEndDate: $('f-end-date'),
  fEndTime: $('f-end-time'),
  prevDateRow: $('prev-date-row'),
  fPrevDate: $('f-prev-date'),
  fPrevTime: $('f-prev-time'),
  fVenuePreset: $('f-venue-preset'),
  venueCustomFields: $('venue-custom-fields'),
  fVenueName: $('f-venue-name'),
  fVenueStreet: $('f-venue-street'),
  fVenueDistrict: $('f-venue-district'),
  fVenuePostal: $('f-venue-postal'),
  fVenueLat: $('f-venue-lat'),
  fVenueLon: $('f-venue-lon'),
  fOfferPrice: $('f-offer-price'),
  fOfferAvail: $('f-offer-avail'),
  fTicketNote: $('f-ticket-note'),
  fOfferUrl: $('f-offer-url'),
  fRegUrl: $('f-reg-url'),
  fFormat: $('f-format'),
  fRegNote: $('f-reg-note'),
  fSourceUrl: $('f-source-url'),
  speakersList: $('speakers-list'),
  btnAddSpeaker: $('btn-add-speaker'),
  imageDropzone: $('image-dropzone'),
  fImageFile: $('f-image-file'),
  btnChooseImage: $('btn-choose-image'),
  imagePreviewBox: $('image-preview-box'),
  fImagePreview: $('f-image-preview'),
  fImageDims: $('f-image-dims'),
  btnRemoveImage: $('btn-remove-image'),
  fImageUrl: $('f-image-url'),
  fImageAlt: $('f-image-alt'),
  fImageTheme: $('f-image-theme'),
  btnGenerateImage: $('btn-generate-image'),
  fParagraphs: $('f-paragraphs'),
  fTopicsTitle: $('f-topics-title'),
  fTopics: $('f-topics'),
  topicSectionsList: $('topic-sections-list'),
  btnAddTopicSection: $('btn-add-topic-section'),
  fAudienceTitle: $('f-audience-title'),
  fAudience: $('f-audience'),
  fKeyQuestion: $('f-key-question'),
  fClosingNote: $('f-closing-note'),
  btnSave: $('btn-save'),
  btnDuplicate: $('btn-duplicate'),
  btnArchive: $('btn-archive'),
  btnDelete: $('btn-delete'),
  importModal: $('import-modal'),
  btnImportClose: $('btn-import-close'),
  importTextarea: $('import-textarea'),
  btnImportParse: $('btn-import-parse'),
  backupsModal: $('backups-modal'),
  btnBackupsClose: $('btn-backups-close'),
  backupsList: $('backups-list'),
  toastRegion: $('toast-region'),
};

/** @type {any} */
const state = {
  events: [],
  venues: [],
  backups: [],
  filter: 'all',
  search: '',
  selectedId: null,
  originalSlug: '',
  version: null,
  isNew: false,
  imageDims: null,
  publishTimer: null,
};

/** @param {string} tag @param {string} [className] @param {any} [text] */
function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = String(text);
  return node;
}

/** @param {any} message @param {string} [kind] */
function showToast(message, kind = 'info') {
  const toast = el('div', 'toast', message);
  toast.dataset.kind = kind;
  els.toastRegion.appendChild(toast);
  window.setTimeout(() => {
    toast.remove();
  }, 4500);
}

/** @param {string} url @param {any} [options] */
async function apiFetch(url, options = {}) {
  const headers = { ...(options.headers || {}) };
  if (options.method && options.method !== 'GET') {
    headers['x-requested-with'] = 'gant-admin';
    if (options.body && !headers['content-type']) {
      headers['content-type'] = 'application/json';
    }
  }
  const resp = await fetch(url, { credentials: 'same-origin', ...options, headers });
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    throw new Error(data.error || `Ошибка HTTP ${resp.status}`);
  }
  return data;
}

function populateVenuePresets() {
  els.fVenuePreset.replaceChildren();
  els.fVenuePreset.appendChild(el('option', '', 'Без адреса (уточняется у организатора)')).value = 'none';
  state.venues.forEach((/** @type {any} */ v, /** @type {number} */ idx) => {
    const label = v.name ? `${v.name} — ${v.streetAddress}` : v.streetAddress;
    const opt = el('option', '', label);
    opt.value = `preset:${idx}`;
    els.fVenuePreset.appendChild(opt);
  });
  const customOpt = el('option', '', 'Своя площадка (указать вручную)');
  customOpt.value = 'custom';
  els.fVenuePreset.appendChild(customOpt);
}

/** @param {any} url @param {any} width @param {any} height */
function setImagePreview(url, width, height) {
  if (!url) {
    els.imagePreviewBox.hidden = true;
    els.fImagePreview.removeAttribute('src');
    els.fImageDims.textContent = '';
    state.imageDims = null;
    return;
  }
  const fileName = url.startsWith('/images/events/') ? url.slice('/images/events/'.length) : '';
  els.fImagePreview.src = fileName ? `/api/admin/preview-image/${fileName}` : url;
  els.imagePreviewBox.hidden = false;
  if (width && height) {
    state.imageDims = { width, height };
    els.fImageDims.textContent = `${width} × ${height} px`;
  } else {
    els.fImageDims.textContent = '';
  }
}

/** @param {any} [speaker] */
function addSpeakerRow(speaker = { name: '', role: '' }) {
  const row = el('div', 'repeatable-row speaker-row');
  const fName = el('div', 'field');
  fName.appendChild(el('label', '', 'Имя спикера'));
  const inName = el('input');
  inName.type = 'text';
  inName.dataset.field = 'speakerName';
  inName.placeholder = 'Станислав Круз';
  inName.value = speaker.name || '';
  inName.addEventListener('input', updatePreview);
  fName.appendChild(inName);

  const fRole = el('div', 'field');
  fRole.appendChild(el('label', '', 'Роль / регалии'));
  const inRole = el('input');
  inRole.type = 'text';
  inRole.dataset.field = 'speakerRole';
  inRole.placeholder = 'Основатель дискуссионного клуба GANT';
  inRole.value = speaker.role || '';
  inRole.addEventListener('input', updatePreview);
  fRole.appendChild(inRole);

  const rmBtn = el('button', 'btn btn-danger-outline btn-sm', 'Удалить');
  rmBtn.type = 'button';
  rmBtn.addEventListener('click', () => {
    row.remove();
    updatePreview();
  });

  row.append(fName, fRole, rmBtn);
  els.speakersList.appendChild(row);
}

/** @param {any} [section] */
function addTopicSectionRow(section = { title: '', items: [] }) {
  const row = el('div', 'repeatable-row');
  const head = el('div', 'topic-section-head');
  const fTitle = el('div', 'field');
  fTitle.appendChild(el('label', '', 'Заголовок блока'));
  const inTitle = el('input');
  inTitle.type = 'text';
  inTitle.dataset.field = 'sectionTitle';
  inTitle.placeholder = '1. Искусственный интеллект сегодня';
  inTitle.value = section.title || '';
  fTitle.appendChild(inTitle);

  const rmBtn = el('button', 'btn btn-danger-outline btn-sm', 'Удалить блок');
  rmBtn.type = 'button';
  rmBtn.addEventListener('click', () => row.remove());
  head.append(fTitle, rmBtn);

  const fItems = el('div', 'field');
  fItems.appendChild(el('label', '', 'Пункты блока (по одному на строку)'));
  const taItems = el('textarea');
  taItems.rows = 3;
  taItems.dataset.field = 'sectionItems';
  taItems.placeholder = 'Первый пункт\nВторой пункт';
  taItems.value = (section.items || []).join('\n');
  fItems.appendChild(taItems);

  row.append(head, fItems);
  els.topicSectionsList.appendChild(row);
}

/** @param {any} key */
function applyVenuePresetUI(key) {
  const isCustom = key === 'custom';
  els.venueCustomFields.hidden = key === 'none';
  if (key.startsWith('preset:')) {
    const v = state.venues[Number(key.slice(7))];
    if (v) {
      els.fVenueName.value = v.name || '';
      els.fVenueStreet.value = v.streetAddress || '';
      els.fVenueDistrict.value = v.district || '';
      els.fVenuePostal.value = v.postalCode || '';
      els.fVenueLat.value = v.lat !== undefined ? String(v.lat) : '';
      els.fVenueLon.value = v.lon !== undefined ? String(v.lon) : '';
    }
  } else if (key === 'none') {
    els.fVenueName.value = '';
    els.fVenueStreet.value = '';
    els.fVenueDistrict.value = '';
    els.fVenuePostal.value = '';
    els.fVenueLat.value = '';
    els.fVenueLon.value = '';
  }
  [els.fVenueName, els.fVenueStreet, els.fVenueDistrict, els.fVenuePostal, els.fVenueLat, els.fVenueLon].forEach((input) => {
    input.readOnly = !isCustom && key !== 'none';
  });
}

function updateSlugWarning() {
  if (!els.slugChangeWarning) return;
  const currentSlug = els.fSlug.value.trim();
  els.slugChangeWarning.hidden =
    state.isNew || !state.originalSlug || currentSlug === state.originalSlug;
}

/** @param {any} ev @param {boolean} [isNew] */
function fillForm(ev, isNew = false) {
  state.isNew = isNew;
  state.selectedId = isNew ? null : ev.id;
  state.originalSlug = isNew ? '' : (ev.slug || '');

  els.editorModeLabel.textContent = isNew ? 'Создание новой встречи' : 'Редактирование встречи';
  els.editorHeading.textContent = (ev.title && ev.title.ru) || 'Новая встреча';
  if (!isNew && ev.slug) {
    els.liveEventLink.href = `/events/${ev.slug}/`;
    els.liveEventLink.hidden = false;
  } else {
    els.liveEventLink.hidden = true;
  }

  els.fTitle.value = (ev.title && ev.title.ru) || '';
  els.fSlug.value = ev.slug || '';
  els.slugPreview.textContent = ev.slug || '…';
  els.fId.value = ev.id || '';
  els.fCategory.value = ev.category || 'Дискуссия';
  els.fStatus.value = ev.status || 'scheduled';
  els.fDescription.value = (ev.description && ev.description.ru) || '';

  const langs = new Set(ev.languages || ['ru']);
  document.querySelectorAll('input[name="lang"]').forEach((/** @type {any} */ cb) => {
    cb.checked = langs.has(cb.value);
  });

  const start = getTallinnParts(ev.startDate);
  const end = getTallinnParts(ev.endDate);
  els.fDate.value = start.date;
  els.fStartTime.value = start.time;
  els.fEndDate.value = end.date && end.date !== start.date ? end.date : '';
  els.fEndTime.value = end.time;
  updateSlugWarning();

  const prev = getTallinnParts(ev.previousStartDate);
  els.fPrevDate.value = prev.date;
  els.fPrevTime.value = prev.time;
  els.prevDateRow.hidden = els.fStatus.value !== 'rescheduled' && !ev.previousStartDate;

  const vKey = findVenueKey(ev.venue, state.venues);
  els.fVenuePreset.value = vKey;
  applyVenuePresetUI(vKey);
  if (vKey === 'custom' && ev.venue) {
    els.fVenueName.value = ev.venue.name || '';
    els.fVenueStreet.value = ev.venue.streetAddress;
    els.fVenueDistrict.value = ev.venue.district || '';
    els.fVenuePostal.value = ev.venue.postalCode || '';
    els.fVenueLat.value = ev.venue.lat !== undefined ? String(ev.venue.lat) : '';
    els.fVenueLon.value = ev.venue.lon !== undefined ? String(ev.venue.lon) : '';
  }

  const offer = (ev.offers && ev.offers[0]) || null;
  els.fOfferPrice.value = offer && offer.price !== undefined ? String(offer.price) : '';
  els.fOfferAvail.value = (offer && offer.availability) || 'available';
  els.fOfferUrl.value = (offer && offer.url) || '';
  els.fTicketNote.value = ev.ticketNote || '';
  els.fRegUrl.value = ev.registrationUrl || '';
  els.fRegNote.value = ev.registrationNote || '';
  els.fFormat.value = ev.format || '';
  els.fSourceUrl.value = ev.sourceUrl || '';

  els.speakersList.replaceChildren();
  (ev.speakers || []).forEach((/** @type {any} */ s) => addSpeakerRow(s));

  if (ev.image && ev.image.url) {
    els.fImageUrl.value = ev.image.url;
    els.fImageAlt.value = ev.image.alt || '';
    setImagePreview(ev.image.url, ev.image.width, ev.image.height);
  } else {
    els.fImageUrl.value = '';
    els.fImageAlt.value = '';
    setImagePreview('', null, null);
  }

  els.fParagraphs.value = (ev.paragraphs || []).join('\n\n');
  els.fTopicsTitle.value = ev.topicsTitle || '';
  els.fTopics.value = (ev.topics || []).join('\n');

  els.topicSectionsList.replaceChildren();
  (ev.topicSections || []).forEach((/** @type {any} */ sec) => addTopicSectionRow(sec));

  els.fAudienceTitle.value = ev.audienceTitle || '';
  els.fAudience.value = (ev.audience || []).join('\n\n');
  els.fKeyQuestion.value = ev.keyQuestion || '';
  els.fClosingNote.value = ev.closingNote || '';

  els.btnDelete.hidden = isNew;
  els.btnDuplicate.hidden = isNew;
  els.btnArchive.hidden = isNew || ev.status === 'completed';

  renderSidebar();
  updatePreview();
}

function collectFormPayload() {
  const titleRu = els.fTitle.value.trim();
  const slug = els.fSlug.value.trim();
  const id = els.fId.value.trim();
  const dateStr = els.fDate.value.trim();
  const startStr = els.fStartTime.value.trim();
  const endDateStr = els.fEndDate ? els.fEndDate.value.trim() : '';
  const endStr = els.fEndTime.value.trim();

  if (!titleRu) throw new Error('Укажите название встречи.');
  if (!slug) throw new Error('Укажите URL-адрес (slug).');
  if (!id) throw new Error('Укажите системный ID.');
  if (!dateStr || !startStr) throw new Error('Укажите дату и время начала.');

  const startDate = toTallinnIso(dateStr, startStr);
  const endDate = resolveEndDateIso(dateStr, startStr, endStr, endDateStr);
  const prevDateStr = els.fPrevDate.value.trim();
  const prevTimeStr = els.fPrevTime.value.trim();
  const previousStartDate = prevDateStr && prevTimeStr ? toTallinnIso(prevDateStr, prevTimeStr) : undefined;

  /** @type {any[]} */
  const languages = [];
  document.querySelectorAll('input[name="lang"]:checked').forEach((/** @type {any} */ cb) => languages.push(cb.value));

  /** @type {any} */
  let venue;
  if (els.fVenuePreset.value !== 'none') {
    venue = {};
    if (els.fVenueName.value.trim()) venue.name = els.fVenueName.value.trim();
    if (els.fVenueStreet.value.trim()) venue.streetAddress = els.fVenueStreet.value.trim();
    if (els.fVenueDistrict.value.trim()) venue.district = els.fVenueDistrict.value.trim();
    if (els.fVenuePostal.value.trim()) venue.postalCode = els.fVenuePostal.value.trim();
    if (els.fVenueLat.value.trim()) venue.lat = Number(els.fVenueLat.value);
    if (els.fVenueLon.value.trim()) venue.lon = Number(els.fVenueLon.value);
    if (Object.keys(venue).length === 0) venue = undefined;
  }

  /** @type {any[]} */
  const speakers = [];
  els.speakersList.querySelectorAll('.speaker-row').forEach((/** @type {any} */ row) => {
    const name = row.querySelector('[data-field="speakerName"]').value.trim();
    const role = row.querySelector('[data-field="speakerRole"]').value.trim();
    if (name) speakers.push(role ? { name, role } : { name });
  });

  const offerUrl = els.fOfferUrl.value.trim();
  const offerPriceRaw = els.fOfferPrice.value.trim();
  const offers = offerUrl
    ? [{
        price: offerPriceRaw !== '' ? Number(offerPriceRaw) : 0,
        currency: 'EUR',
        url: offerUrl,
        availability: els.fOfferAvail.value,
      }]
    : undefined;

  const paragraphs = els.fParagraphs.value
    .split(/\n\s*\n/)
    .map((/** @type {string} */ p) => p.trim())
    .filter(Boolean);

  const topics = els.fTopics.value
    .split('\n')
    .map((/** @type {string} */ t) => t.trim())
    .filter(Boolean);

  /** @type {any[]} */
  const topicSections = [];
  els.topicSectionsList.querySelectorAll('.repeatable-row').forEach((/** @type {any} */ row) => {
    const title = row.querySelector('[data-field="sectionTitle"]').value.trim();
    const items = row.querySelector('[data-field="sectionItems"]').value
      .split('\n')
      .map((/** @type {string} */ i) => i.trim())
      .filter(Boolean);
    if (title && items.length > 0) topicSections.push({ title, items });
  });

  const audience = els.fAudience.value
    .split(/\n\s*\n/)
    .map((/** @type {string} */ a) => a.trim())
    .filter(Boolean);

  const imgUrl = els.fImageUrl.value.trim();
  const imgAlt = els.fImageAlt.value.trim();
  if (imgUrl && !imgAlt) {
    throw new Error('Укажите описание (alt) для обложки мероприятия.');
  }
  const image = imgUrl
    ? {
        url: imgUrl,
        alt: imgAlt,
        width: (state.imageDims && state.imageDims.width) || 1200,
        height: (state.imageDims && state.imageDims.height) || 800,
      }
    : undefined;

  return {
    id,
    slug,
    startDate,
    endDate,
    previousStartDate,
    status: els.fStatus.value,
    category: els.fCategory.value.trim(),
    title: { ru: titleRu },
    description: { ru: els.fDescription.value.trim() },
    paragraphs,
    topicsTitle: els.fTopicsTitle.value.trim() || undefined,
    topics,
    topicSections,
    audienceTitle: els.fAudienceTitle.value.trim() || undefined,
    audience,
    keyQuestion: els.fKeyQuestion.value.trim() || undefined,
    closingNote: els.fClosingNote.value.trim() || undefined,
    format: els.fFormat.value.trim() || undefined,
    registrationUrl: els.fRegUrl.value.trim() || undefined,
    registrationNote: els.fRegNote.value.trim() || undefined,
    venue,
    speakers,
    languages,
    offers,
    ticketNote: els.fTicketNote.value.trim() || undefined,
    sourceUrl: els.fSourceUrl.value.trim() || undefined,
    image,
  };
}

function updatePreview() {
  els.slugPreview.textContent = els.fSlug.value.trim() || '…';
  els.editorHeading.textContent = els.fTitle.value.trim() || (state.isNew ? 'Новая встреча' : 'Без названия');

  let previewStart = '';
  try {
    if (els.fDate.value && els.fStartTime.value) {
      previewStart = toTallinnIso(els.fDate.value, els.fStartTime.value);
    }
  } catch {
    previewStart = '';
  }

  let dayText = '—';
  let monthText = 'Дата не задана';
  if (previewStart) {
    const parts = Object.fromEntries(DISPLAY_DATE_PARTS.formatToParts(Date.parse(previewStart)).map((p) => [p.type, p.value]));
    dayText = parts.day;
    monthText = `${parts.month} ${parts.year}`;
  }

  const timeText = els.fStartTime.value
    ? els.fEndTime.value
      ? `${els.fStartTime.value}–${els.fEndTime.value}`
      : els.fStartTime.value
    : 'Время не задано';

  const displayStatus = computeDisplayStatus({
    status: els.fStatus.value,
    startDate: previewStart,
    endDate: els.fDate.value && els.fEndTime.value ? `${els.fDate.value}T${els.fEndTime.value}:00+02:00` : undefined,
    offers: els.fOfferUrl.value.trim()
      ? [{ availability: els.fOfferAvail.value }]
      : [],
  });

  const dateCol = el('div', 'preview-date');
  dateCol.append(el('span', 'preview-day', dayText), el('span', 'preview-month', monthText));

  const bodyCol = el('div', 'preview-body');
  const kicker = el('p', 'preview-kicker');
  const badge = el('span', 'status-badge', STATUS_LABELS[displayStatus]);
  badge.dataset.status = displayStatus;
  kicker.append(el('span', '', els.fCategory.value.trim() || 'Категория'), badge);

  const venueParts = [els.fVenueName.value.trim(), els.fVenueStreet.value.trim(), 'Таллинн'].filter(Boolean);
  /** @type {any[]} */
  const speakerNames = [];
  els.speakersList.querySelectorAll('[data-field="speakerName"]').forEach((/** @type {any} */ inp) => {
    if (inp.value.trim()) speakerNames.push(inp.value.trim());
  });

  const metaLine = [timeText, venueParts.join(', '), speakerNames.join(', ')].filter(Boolean).join(' · ');
  bodyCol.append(
    kicker,
    el('h3', 'preview-title', els.fTitle.value.trim() || 'Название встречи'),
    el('p', 'preview-desc', els.fDescription.value.trim() || 'Краткое описание встречи появится здесь.'),
    el('p', 'preview-meta', metaLine),
  );

  const actionCol = el('div', 'preview-action');
  if (els.fOfferUrl.value.trim() && displayStatus === 'registration-open') {
    actionCol.appendChild(el('span', 'preview-pill', 'Билеты на Fienta ↗'));
    const price = els.fOfferPrice.value.trim() || '0';
    actionCol.appendChild(el('span', 'preview-price', `${els.fTicketNote.value.trim() ? 'от ' : ''}${price} €`));
  } else if (els.fRegUrl.value.trim() && displayStatus === 'upcoming') {
    actionCol.appendChild(el('span', 'preview-pill', 'Запись в Telegram ↗'));
  }

  els.cardPreview.replaceChildren(dateCol, bodyCol, actionCol);
}

function renderSidebar() {
  const query = state.search.trim().toLowerCase();
  const sorted = [...state.events].sort((/** @type {any} */ a, /** @type {any} */ b) => Date.parse(a.startDate) - Date.parse(b.startDate));
  const filtered = sorted.filter((/** @type {any} */ ev) => {
    const ds = computeDisplayStatus(ev);
    if (state.filter === 'upcoming' && (ds === 'completed' || ds === 'cancelled')) return false;
    if (state.filter === 'past' && ds !== 'completed') return false;
    if (state.filter === 'other' && ds !== 'cancelled' && ds !== 'postponed') return false;
    if (!query) return true;
    const hay = [
      ev.title?.ru,
      ev.slug,
      ev.category,
      ev.venue?.streetAddress,
      ev.venue?.name,
      ...(ev.speakers || []).map((/** @type {any} */ s) => s.name),
    ]
      .filter(Boolean)
      .join(' ')
      .toLowerCase();
    return hay.includes(query);
  });

  if (state.filter === 'past') filtered.reverse();

  els.eventList.replaceChildren();
  if (filtered.length === 0) {
    els.eventList.appendChild(el('div', 'sidebar-empty', 'Подходящих встреч не найдено.'));
    return;
  }

  filtered.forEach((ev) => {
    const btn = el('button', 'event-nav-item');
    btn.type = 'button';
    if (!state.isNew && ev.id === state.selectedId) btn.classList.add('is-selected');
    btn.setAttribute('role', 'listitem');

    const ds = computeDisplayStatus(ev);
    const { date, time } = getTallinnParts(ev.startDate);
    const meta = el('div', 'event-nav-item__meta');
    meta.appendChild(el('span', '', `${date} · ${time}`));
    const badge = el('span', 'status-badge', STATUS_LABELS[ds]);
    badge.dataset.status = ds;
    meta.appendChild(badge);

    const place = [ev.venue?.name, ev.venue?.streetAddress].filter(Boolean).join(', ') || 'Таллинн';
    const price = ev.offers?.[0] ? ` · ${ev.offers[0].price} €` : ev.registrationUrl ? ' · Telegram' : '';

    btn.append(
      meta,
      el('div', 'event-nav-item__title', ev.title?.ru || ev.slug),
      el('div', 'event-nav-item__sub', `${place}${price}`),
    );
    btn.addEventListener('click', () => fillForm(ev, false));
    els.eventList.appendChild(btn);
  });
}

/** @param {any} ps */
function updatePublishPill(ps) {
  if (!ps) return;
  els.publishPill.dataset.state = ps.status;
  if (ps.status === 'building') {
    els.publishPill.textContent = 'Пересборка сайта…';
  } else if (ps.status === 'success') {
    const sec = ps.durationMs ? ` (${(ps.durationMs / 1000).toFixed(1)} с)` : '';
    els.publishPill.textContent = `Опубликовано${sec}`;
  } else if (ps.status === 'error') {
    els.publishPill.textContent = 'Ошибка сборки';
  } else {
    els.publishPill.textContent = 'Готово к правкам';
  }
}

function startPublishPolling() {
  if (state.publishTimer) window.clearInterval(state.publishTimer);
  const poll = async () => {
    try {
      const { publishState } = await apiFetch('/api/admin/publish-status');
      updatePublishPill(publishState);
      if (publishState.status === 'success') {
        window.clearInterval(state.publishTimer);
        state.publishTimer = null;
        showToast('Сайт пересобран и опубликован на gantclub.ee', 'success');
      } else if (publishState.status === 'error') {
        window.clearInterval(state.publishTimer);
        state.publishTimer = null;
        showToast(`Ошибка пересборки: ${publishState.error || 'проверьте логи'}`, 'error');
      }
    } catch {
      window.clearInterval(state.publishTimer);
      state.publishTimer = null;
    }
  };
  state.publishTimer = window.setInterval(poll, 700);
}

/** @param {{ title: string; subtitle: string; theme: string; filename: string }} opts */
async function requestGeneratedCover({ title, subtitle, theme, filename }) {
  return apiFetch('/api/admin/generate-image', {
    method: 'POST',
    body: JSON.stringify({ title, subtitle, theme, filename }),
  });
}

/** @param {any} file */
async function handleImageUpload(file) {
  if (!file) return;
  const reader = new FileReader();
  reader.onload = async () => {
    try {
      showToast('Загружаем и сжимаем фото в WebP…');
      const uploaded = await apiFetch('/api/admin/upload-image', {
        method: 'POST',
        body: JSON.stringify({ dataUrl: reader.result, filename: file.name }),
      });
      els.fImageUrl.value = uploaded.url;
      setImagePreview(uploaded.url, uploaded.width, uploaded.height);
      if (!els.fImageAlt.value.trim()) {
        els.fImageAlt.value = els.fTitle.value.trim() || 'Иллюстрация встречи GANT Discussion Club';
      }
      showToast('Обложка загружена и оптимизирована в WebP', 'success');
    } catch (err) {
      showToast(/** @type {any} */ (err).message, 'error');
    }
  };
  reader.readAsDataURL(file);
}

function createBlankDraft() {
  const d = new Date(Date.now() + 7 * 86400 * 1000);
  const dateStr = CALENDAR_DAY.format(d);
  let startDate = `${dateStr}T19:00:00+02:00`;
  try {
    startDate = toTallinnIso(dateStr, '19:00');
  } catch {
    // Fallback handled
  }
  return {
    id: `gant-${dateStr}-new-meeting`,
    slug: 'new-meeting',
    startDate,
    status: 'scheduled',
    category: 'Дискуссия',
    title: { ru: '' },
    description: { ru: '' },
    languages: ['ru'],
    venue: state.venues[0] || undefined,
  };
}

/** @param {any} [overrideStatus] */
async function saveCurrentEvent(overrideStatus) {
  try {
    els.btnSave.disabled = true;
    const payload = collectFormPayload();
    if (overrideStatus) payload.status = overrideStatus;

    const mutationHeaders = state.version ? { 'if-match': state.version } : {};
    let result;
    if (state.isNew) {
      result = await apiFetch('/api/admin/events', {
        method: 'POST',
        headers: mutationHeaders,
        body: JSON.stringify({ event: payload }),
      });
    } else {
      result = await apiFetch(`/api/admin/events/${encodeURIComponent(state.selectedId)}`, {
        method: 'PUT',
        headers: mutationHeaders,
        body: JSON.stringify({ event: payload }),
      });
    }

    state.events = result.events;
    if (result.version) state.version = result.version;
    fillForm(result.event, false);
    updatePublishPill(result.publishState);
    startPublishPolling();
    showToast('Сохранено. Запущена публикация на сайт…');
  } catch (err) {
    showToast(/** @type {any} */ (err).message, 'error');
  } finally {
    els.btnSave.disabled = false;
  }
}

async function loadWorkspace() {
  const data = await apiFetch('/api/admin/events');
  state.events = data.events || [];
  state.venues = data.venues || [];
  state.backups = data.backups || [];
  state.version = data.version || null;
  populateVenuePresets();
  updatePublishPill(data.publishState);
  if (els.btnFientaSync) {
    els.btnFientaSync.hidden = !data.fientaSync?.enabled;
  }

    const upcomingFirst = [...state.events]
    .sort((/** @type {any} */ a, /** @type {any} */ b) => Date.parse(a.startDate) - Date.parse(b.startDate))
    .find((/** @type {any} */ e) => computeDisplayStatus(e) !== 'completed');
  const initial = upcomingFirst || state.events[0] || createBlankDraft();
  fillForm(initial, state.events.length === 0);

  els.loadingView.hidden = true;
  els.loginView.hidden = true;
  els.appView.hidden = false;
}

async function renderBackupsModal() {
  const data = await apiFetch('/api/admin/events');
  state.backups = data.backups || [];
  els.backupsList.replaceChildren();
  if (state.backups.length === 0) {
    els.backupsList.appendChild(el('p', 'hint-text', 'Снимков пока нет. Первый появится после сохранения.'));
  } else {
    state.backups.forEach((/** @type {any} */ b) => {
      const row = el('div', 'backup-row');
      const info = el('div', 'backup-row__info');
      info.append(
        el('strong', '', b.filename),
        el('span', 'hint-text', `${new Date(b.createdAt).toLocaleString('ru-RU')} · ${(b.sizeBytes / 1024).toFixed(1)} КБ`),
      );
      const restoreBtn = el('button', 'btn btn-outline btn-sm', 'Восстановить');
      restoreBtn.type = 'button';
      restoreBtn.addEventListener('click', async () => {
        if (!window.confirm(`Откатить события к снимку ${b.filename}?`)) return;
        try {
          const res = await apiFetch(`/api/admin/restore/${encodeURIComponent(b.filename)}`, { method: 'POST' });
          state.events = res.events;
          if (res.version) state.version = res.version;
          if (res.events[0]) fillForm(res.events[0], false);
          updatePublishPill(res.publishState);
          startPublishPolling();
          els.backupsModal.close();
          showToast('Резервная копия восстановлена. Пересобираем сайт…');
        } catch (err) {
          showToast(/** @type {any} */ (err).message, 'error');
        }
      });
      row.append(info, restoreBtn);
      els.backupsList.appendChild(row);
    });
  }
  els.backupsModal.showModal();
}

function wireMemberDirectory() {
  const modal = $('members-modal');
  if (!modal) return;
  const list = $('members-list');
  const summary = $('members-summary');
  const refresh = $('btn-members-refresh');
  const prev = $('btn-members-prev');
  const next = $('btn-members-next');
  const dates = new Intl.DateTimeFormat('ru-RU', { timeZone: 'Europe/Tallinn', dateStyle: 'medium' });
  const statuses = new Map([['active', 'Активна'], ['expired', 'Истекла']]);
  let page = 1;
  let request = 0;

  /** @param {any} member */
  function memberRow(member) {
    const row = el('li', 'member-row');
    const heading = el('div', 'member-heading');
    heading.append(
      el('strong', '', member.name || 'Без имени'),
      member.verified
        ? el('span', 'member-verified', 'Почта подтверждена')
        : el('span', 'member-pending', 'Заявка · почта не подтверждена'),
      el('span', 'hint-text', `Обновлено ${dates.format(member.updatedAt * 1000)}`),
    );
    const fields = el('dl', 'member-fields');
    const subscription = member.status ? statuses.get(member.status) || member.status : 'Нет подписки';
    const until = member.periodEnd
      ? `${member.status === 'active' ? ' до ' : ' '}${dates.format(member.periodEnd * 1000)}`
      : '';
    for (const [label, value] of [
      ['Электронная почта', member.email], ['Телефон', member.phone], ['Telegram', member.telegram],
      ['Род занятий', member.occupation], ['Соцсети', member.social], ['Подписка', subscription + until],
    ]) {
      const field = el('div');
      field.append(el('dt', '', label), el('dd', '', value || '—'));
      fields.appendChild(field);
    }
    row.append(heading, fields);
    return row;
  }

  /** @param {number} target */
  async function load(target) {
    const current = ++request;
    refresh.disabled = prev.disabled = next.disabled = true;
    summary.textContent = 'Загружаем анкеты…';
    try {
      const data = await apiFetch(`/api/admin/members?page=${target}`);
      if (current !== request || !modal.open) return;
      if (data.billingError || data.billingSync === false) {
        const label = data.billingError ? 'Ошибка проверки Fienta' : 'Проверить в Fienta';
        for (const member of data.members) { member.status = label; member.periodEnd = null; }
      }
      list.replaceChildren(...data.members.map(memberRow));
      list.hidden = !data.members.length;
      list.scrollTop = 0;
      page = data.page;
      summary.textContent = data.total ? `Всего анкет · ${data.total}` : 'Анкет пока нет';
      $('members-pages').hidden = data.pages < 2;
      $('members-page').textContent = `${page} из ${data.pages}`;
      prev.disabled = page <= 1;
      next.disabled = page >= data.pages;
    } catch (error) {
      if (current !== request || !modal.open) return;
      clearList();
      summary.textContent = `Не удалось загрузить анкеты. ${/** @type {any} */ (error).message}`;
    } finally {
      if (current === request) refresh.disabled = false;
    }
  }

  function clearList() {
    list.replaceChildren();
    list.hidden = $('members-pages').hidden = true;
  }

  $('btn-members-open').addEventListener('click', () => {
    page = 1;
    modal.showModal();
    void load(page);
  });
  $('btn-members-close').addEventListener('click', () => modal.close());
  modal.addEventListener('close', () => {
    request++;
    clearList();
    summary.textContent = '';
  });
  refresh.addEventListener('click', () => void load(page));
  prev.addEventListener('click', () => void load(page - 1));
  next.addEventListener('click', () => void load(page + 1));
}

/** @param {number} bytes */
function formatLlmBytes(bytes) {
  const value = Number(bytes || 0);
  if (value >= 1024 ** 3) return `${(value / 1024 ** 3).toFixed(1)} ГБ`;
  return `${Math.round(value / 1024 ** 2)} МБ`;
}

/** @param {number | null | undefined} tokens */
function formatLlmContext(tokens) {
  if (!tokens) return '—';
  return tokens >= 1_000_000
    ? `${Math.round(tokens / 1_000_000)}M`
    : `${Math.round(tokens / 1000)}K`;
}

function wireLlmModelsModal() {
  const modal = $('llm-modal');
  if (!modal) return;
  const list = $('llm-list');
  const summary = $('llm-summary');
  const refresh = $('btn-llm-refresh');
  let request = 0;

  /** @param {any} model */
  function modelRow(model) {
    const row = el('li', 'member-row');
    const heading = el('div', 'member-heading');
    heading.append(
      el('strong', '', model.name),
      model.running
        ? el('span', 'member-verified', 'В памяти')
        : el('span', 'llm-status-idle', 'Установлена'),
      el('span', 'hint-text', formatLlmBytes(model.sizeBytes)),
    );
    const fields = el('dl', 'member-fields');
    for (const [label, value] of [
      ['Семейство', model.family || '—'],
      ['Параметры', model.parameterSize || '—'],
      ['Квантование', model.quantization || '—'],
      ['Контекст', formatLlmContext(model.contextLength)],
      ['Исполнитель', model.runner || '—'],
    ]) {
      const field = el('div');
      field.append(el('dt', '', label), el('dd', '', value));
      fields.appendChild(field);
    }
    row.append(heading, fields);
    const caps = model.capabilities || [];
    if (caps.length) {
      const capRow = el('div', 'llm-caps');
      for (const cap of caps) capRow.appendChild(el('span', 'llm-cap', cap));
      row.appendChild(capRow);
    }
    return row;
  }

  function clearList() {
    list.replaceChildren();
    list.hidden = true;
  }

  async function load() {
    const current = ++request;
    refresh.disabled = true;
    summary.textContent = 'Загружаем список моделей Ollama…';
    try {
      const data = await apiFetch('/api/admin/llm-models');
      if (current !== request || !modal.open) return;
      const models = data.models || [];
      list.replaceChildren(...models.map(modelRow));
      list.hidden = !models.length;
      list.scrollTop = 0;
      if (!data.available) {
        summary.textContent = data.error || 'Ollama недоступна на сервере.';
      } else if (!models.length) {
        summary.textContent = 'Локальные модели не найдены';
      } else {
        summary.textContent = `Установлено · ${data.totalLocal} · В памяти · ${data.runningCount} · ${formatLlmBytes(data.totalSizeBytes)}`;
      }
    } catch (error) {
      if (current !== request || !modal.open) return;
      clearList();
      summary.textContent = `Не удалось загрузить модели. ${/** @type {any} */ (error).message}`;
    } finally {
      if (current === request) refresh.disabled = false;
    }
  }

  $('btn-llm-open').addEventListener('click', () => {
    modal.showModal();
    void load();
  });
  $('btn-llm-close').addEventListener('click', () => modal.close());
  modal.addEventListener('close', () => {
    request++;
    clearList();
    summary.textContent = '';
  });
  refresh.addEventListener('click', () => void load());
}

function wireArticlesManager() {
  const modal = $('articles-modal');
  if (!modal) return;
  const list = $('articles-list');
  const summary = $('articles-summary');
  const filterSel = $('articles-filter');
  const form = $('article-form');
  const btnOpen = $('btn-articles-open');
  const btnClose = $('btn-articles-close');
  const btnNew = $('btn-articles-new');
  const btnDelete = $('btn-article-delete');
  const fId = $('art-id');
  const fTitle = $('art-title');
  const fSlug = $('art-slug');
  const fKind = $('art-kind');
  const fStatus = $('art-status');
  const fPublished = $('art-published');
  const fAuthor = $('art-author');
  const fTags = $('art-tags');
  const fSummary = $('art-summary');
  const fBody = $('art-body');
  const fImageUrl = $('art-image-url');
  const fImageAlt = $('art-image-alt');
  const fImageTheme = $('art-image-theme');
  const btnArtGenImage = $('btn-art-generate-image');
  const fSourceUrl = $('art-source-url');

  /** @type {any[]} */
  let articles = [];
  let version = '';
  /** @type {string | null} */
  let selectedId = null;
  /** @type {{ width: number; height: number } | null} */
  let artImageDims = null;

  /** @param {any | null} item */
  function fillArticle(item) {
    selectedId = item?.id ?? null;
    fId.value = item?.id ?? '';
    fTitle.value = item?.title?.ru ?? '';
    fSlug.value = item?.slug ?? '';
    fKind.value = item?.kind ?? 'news';
    fStatus.value = item?.status ?? 'published';
    fPublished.value = item?.publishedAt ?? new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');
    fAuthor.value = item?.author ?? 'GANT Club';
    fTags.value = Array.isArray(item?.tags) ? item.tags.join(', ') : '';
    fSummary.value = item?.summary?.ru ?? '';
    fBody.value = item?.body?.ru ?? '';
    fImageUrl.value = item?.image?.url ?? '';
    fImageAlt.value = item?.image?.alt ?? '';
    artImageDims = item?.image
      ? { width: item.image.width || 1200, height: item.image.height || 675 }
      : null;
    fSourceUrl.value = item?.sourceUrl ?? '';
    btnDelete.hidden = !selectedId;
    renderList();
  }

  function renderList() {
    const filter = filterSel.value || 'all';
    const filtered = articles.filter((item) => {
      if (filter === 'draft') return item.status === 'draft';
      if (filter === 'news' || filter === 'article') return item.kind === filter;
      return true;
    });
    summary.textContent = filtered.length ? `Записей: ${filtered.length}` : 'Записей пока нет';
    list.replaceChildren(
      ...filtered.map((item) => {
        const li = el('li');
        const btn = el('button', `article-nav-item${item.id === selectedId ? ' is-active' : ''}`);
        btn.type = 'button';
        const kindLabel = item.kind === 'news' ? 'Новость' : 'Статья';
        const statusLabel = item.status === 'draft' ? 'черновик' : 'опубликовано';
        btn.append(
          el('strong', '', item.title?.ru || item.slug),
          el('span', '', `${kindLabel} · ${statusLabel}`),
        );
        btn.addEventListener('click', () => fillArticle(item));
        li.appendChild(btn);
        return li;
      }),
    );
  }

  async function loadArticles() {
    summary.textContent = 'Загружаем публикации…';
    try {
      const data = await apiFetch('/api/admin/articles');
      articles = Array.isArray(data.articles) ? data.articles : [];
      version = data.version || '';
      fillArticle(selectedId ? (articles.find((a) => a.id === selectedId) || null) : (articles[0] || null));
    } catch (err) {
      articles = [];
      list.replaceChildren();
      summary.textContent = `Не удалось загрузить публикации. ${/** @type {any} */ (err).message}`;
    }
  }

  fTitle.addEventListener('input', () => {
    if (!selectedId && !fSlug.value.trim()) {
      fSlug.value = slugify(fTitle.value);
    }
  });

  filterSel.addEventListener('change', () => renderList());

  btnOpen.addEventListener('click', () => {
    modal.showModal();
    void loadArticles();
  });
  btnClose.addEventListener('click', () => modal.close());
  btnNew.addEventListener('click', () => fillArticle(null));

  btnArtGenImage.addEventListener('click', async () => {
    const title = fTitle.value.trim();
    if (!title) {
      showToast('Сначала введите заголовок публикации.', 'error');
      return;
    }
    btnArtGenImage.disabled = true;
    try {
      showToast('Генерируем обложку для публикации…');
      const generated = await requestGeneratedCover({
        title,
        subtitle: fSummary.value.trim(),
        theme: fImageTheme.value,
        filename: fSlug.value.trim(),
      });
      fImageUrl.value = generated.url;
      artImageDims = { width: generated.width, height: generated.height };
      if (!fImageAlt.value.trim()) {
        fImageAlt.value = generated.alt;
      }
      showToast('Обложка публикации сгенерирована в WebP', 'success');
    } catch (err) {
      showToast(/** @type {any} */ (err).message, 'error');
    } finally {
      btnArtGenImage.disabled = false;
    }
  });

  form.addEventListener('submit', async (/** @type {any} */ e) => {
    e.preventDefault();
    const title = fTitle.value.trim();
    const slug = slugify(fSlug.value.trim() || title);
    if (!title || !fSummary.value.trim() || !fBody.value.trim()) {
      showToast('Заполните заголовок, краткое описание и текст публикации.', 'error');
      return;
    }
    const id = selectedId || `gant-${fKind.value}-${slug}`;
    const tags = fTags.value.split(',').map((/** @type {string} */ t) => t.trim()).filter(Boolean);
    const current = selectedId ? articles.find((a) => a.id === selectedId) : null;
    const imageUrl = fImageUrl.value.trim();
    /** @type {Record<string, any>} */
    const payload = {
      id,
      slug,
      kind: fKind.value,
      status: fStatus.value,
      publishedAt: fPublished.value.trim() || new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
      author: fAuthor.value.trim() || undefined,
      tags: tags.length ? tags : undefined,
      title: { ...current?.title, ru: title },
      summary: { ...current?.summary, ru: fSummary.value.trim() },
      body: { ...current?.body, ru: fBody.value.trim() },
      image: imageUrl
        ? {
            url: imageUrl,
            alt: fImageAlt.value.trim() || title,
            width: artImageDims?.width || 1200,
            height: artImageDims?.height || 675,
          }
        : undefined,
      sourceUrl: fSourceUrl.value.trim() || undefined,
    };
    try {
      const targetUrl = selectedId
        ? `/api/admin/articles/${encodeURIComponent(selectedId)}`
        : '/api/admin/articles';
      const data = await apiFetch(targetUrl, {
        method: selectedId ? 'PUT' : 'POST',
        headers: version ? { 'if-match': version } : {},
        body: JSON.stringify({ article: payload }),
      });
      articles = data.articles;
      version = data.version || version;
      selectedId = data.article?.id ?? id;
      updatePublishPill(data.publishState);
      startPublishPolling();
      fillArticle(data.article ?? payload);
      showToast('Публикация сохранена. Запущена пересборка сайта…', 'success');
    } catch (err) {
      showToast(/** @type {any} */ (err).message, 'error');
    }
  });

  btnDelete.addEventListener('click', async () => {
    if (!selectedId) return;
    if (!window.confirm(`Удалить публикацию «${fTitle.value.trim() || selectedId}»?`)) return;
    try {
      const data = await apiFetch(`/api/admin/articles/${encodeURIComponent(selectedId)}`, {
        method: 'DELETE',
        headers: version ? { 'if-match': version } : {},
      });
      articles = data.articles;
      version = data.version || version;
      updatePublishPill(data.publishState);
      startPublishPolling();
      fillArticle(articles[0] || null);
      showToast('Публикация удалена. Запущена пересборка сайта…');
    } catch (err) {
      showToast(/** @type {any} */ (err).message, 'error');
    }
  });
}

function wireFientaSync() {
  if (!els.btnFientaSync) return;
  els.btnFientaSync.addEventListener('click', async () => {
    els.btnFientaSync.disabled = true;
    try {
      const result = await apiFetch('/api/admin/fienta-sync', { method: 'POST' });
      state.events = result.events || [];
      state.venues = result.venues || [];
      state.version = result.version || null;
      populateVenuePresets();
      renderSidebar();
      updatePublishPill(result.publishState);
      const report = result.report || {};
      if (report.changed) {
        startPublishPolling();
        showToast(`Fienta: +${report.added || 0} новых, ${report.updated || 0} обновлено. Запущена публикация…`, 'success');
      } else {
        showToast('Fienta: изменений нет', 'success');
      }
    } catch (err) {
      showToast(/** @type {any} */ (err).message, 'error');
    } finally {
      els.btnFientaSync.disabled = false;
    }
  });
}

function wireMetricsModal() {
  const modal = $('metrics-modal');
  if (!modal) return;
  const daysSelect = /** @type {HTMLSelectElement} */ ($('metrics-days'));
  const summary = $('metrics-summary');
  const kpis = $('metrics-kpis');
  const list = $('metrics-pages');
  const refresh = $('btn-metrics-refresh');
  let request = 0;

  /** @param {string} label @param {number} value */
  function kpiCard(label, value) {
    const card = el('div', 'metrics-kpi');
    card.append(el('strong', '', String(value)), el('span', '', label));
    return card;
  }

  /** @param {any} row */
  function pageRow(row) {
    const item = el('li', 'metrics-row');
    const head = el('div', 'metrics-row__head');
    head.append(
      el('span', 'metrics-row__path', row.path),
      el('strong', '', `${row.pageviews} просм.`),
    );
    const meta = el('div', 'metrics-row__meta');
    meta.append(
      el('span', '', `Fienta: ${row.ticket_clicks}`),
      el('span', '', `Telegram: ${row.telegram_clicks}`),
      el('span', '', `Календарь: ${row.calendar_clicks}`),
      el('span', '', `Карта: ${row.map_clicks}`),
    );
    item.append(head, meta);
    return item;
  }

  function clear() {
    kpis.replaceChildren();
    kpis.hidden = true;
    list.replaceChildren();
    list.hidden = true;
  }

  async function load() {
    const current = ++request;
    const days = Number(daysSelect.value) || 30;
    refresh.disabled = true;
    summary.textContent = 'Загружаем метрики…';
    try {
      const data = await apiFetch(`/api/admin/metrics?days=${encodeURIComponent(String(days))}`);
      if (current !== request || !modal.open) return;
      const totals = data.totals || {};
      const pages = data.pages || [];
      kpis.replaceChildren(
        kpiCard('Просмотры', totals.pageviews || 0),
        kpiCard('Страниц учтено', totals.unique_pages || 0),
        kpiCard('Клики Fienta', totals.ticket_clicks || 0),
        kpiCard('Клики Telegram', totals.telegram_clicks || 0),
        kpiCard('Календарь', totals.calendar_clicks || 0),
        kpiCard('Карта', totals.map_clicks || 0),
      );
      kpis.hidden = false;
      list.replaceChildren(...pages.map(pageRow));
      list.hidden = !pages.length;
      summary.textContent = pages.length
        ? `Период: ${data.days || days} дн. · всего событий: ${totals.total_hits || 0}`
        : `За ${data.days || days} дн. пока нет событий.`;
    } catch (error) {
      if (current !== request || !modal.open) return;
      clear();
      summary.textContent = `Не удалось загрузить метрики. ${/** @type {any} */ (error).message}`;
    } finally {
      if (current === request) refresh.disabled = false;
    }
  }

  $('btn-metrics-open').addEventListener('click', () => {
    modal.showModal();
    void load();
  });
  $('btn-metrics-close').addEventListener('click', () => modal.close());
  modal.addEventListener('close', () => {
    request++;
    clear();
    summary.textContent = '';
  });
  daysSelect.addEventListener('change', () => void load());
  refresh.addEventListener('click', () => void load());
}

function wireEvents() {
  wireMemberDirectory();
  wireMetricsModal();
  wireLlmModelsModal();
  wireArticlesManager();
  wireFientaSync();
  els.loginForm.addEventListener('submit', async (/** @type {any} */ e) => {
    e.preventDefault();
    els.loginError.hidden = true;
    els.loginSubmit.disabled = true;
    try {
      await apiFetch('/api/admin/login', {
        method: 'POST',
        body: JSON.stringify({
          username: els.loginUsername.value,
          password: els.loginPassword.value,
        }),
      });
      await loadWorkspace();
    } catch (err) {
      els.loginError.textContent = /** @type {any} */ (err).message;
      els.loginError.hidden = false;
    } finally {
      els.loginSubmit.disabled = false;
    }
  });

  els.btnLogout.addEventListener('click', async () => {
    await apiFetch('/api/admin/logout', { method: 'POST' });
    els.appView.hidden = true;
    els.loginView.hidden = false;
    els.loginPassword.value = '';
  });

  document.querySelectorAll('.filter-pill').forEach((/** @type {any} */ pill) => {
    pill.addEventListener('click', () => {
      document.querySelectorAll('.filter-pill').forEach((/** @type {any} */ p) => p.classList.remove('is-active'));
      pill.classList.add('is-active');
      state.filter = pill.dataset.filter;
      renderSidebar();
    });
  });

  els.eventSearch.addEventListener('input', () => {
    state.search = els.eventSearch.value;
    renderSidebar();
  });

  els.btnNewEvent.addEventListener('click', () => {
    fillForm(createBlankDraft(), true);
  });

  els.btnGenSlug.addEventListener('click', () => {
    const slug = slugify(els.fTitle.value);
    els.fSlug.value = slug;
    updateSlugWarning();
    if (state.isNew && els.fDate.value) {
      els.fId.value = `gant-${els.fDate.value}-${slug}`.slice(0, 80).replace(/-$/g, '');
    }
    updatePreview();
  });
  els.fSlug.addEventListener('input', updateSlugWarning);

  els.fStatus.addEventListener('change', () => {
    els.prevDateRow.hidden = els.fStatus.value !== 'rescheduled' && !els.fPrevDate.value;
    updatePreview();
  });

  els.fVenuePreset.addEventListener('change', () => {
    applyVenuePresetUI(els.fVenuePreset.value);
    updatePreview();
  });

  els.btnAddSpeaker.addEventListener('click', () => {
    addSpeakerRow();
    updatePreview();
  });

  els.btnAddTopicSection.addEventListener('click', () => {
    addTopicSectionRow();
  });

  els.btnChooseImage.addEventListener('click', () => els.fImageFile.click());
  els.fImageFile.addEventListener('change', () => {
    if (els.fImageFile.files?.[0]) void handleImageUpload(els.fImageFile.files[0]);
  });
  els.imageDropzone.addEventListener('dragover', (/** @type {any} */ e) => {
    e.preventDefault();
    els.imageDropzone.classList.add('is-dragover');
  });
  els.imageDropzone.addEventListener('dragleave', () => els.imageDropzone.classList.remove('is-dragover'));
  els.imageDropzone.addEventListener('drop', (/** @type {any} */ e) => {
    e.preventDefault();
    els.imageDropzone.classList.remove('is-dragover');
    if (e.dataTransfer?.files?.[0]) void handleImageUpload(e.dataTransfer.files[0]);
  });
  els.btnRemoveImage.addEventListener('click', () => {
    els.fImageUrl.value = '';
    els.fImageAlt.value = '';
    setImagePreview('', null, null);
  });
  els.btnGenerateImage.addEventListener('click', async () => {
    const title = els.fTitle.value.trim();
    if (!title) {
      showToast('Сначала введите название мероприятия.', 'error');
      return;
    }
    els.btnGenerateImage.disabled = true;
    try {
      showToast('Генерируем обложку (1200×675 WebP)…');
      const generated = await requestGeneratedCover({
        title,
        subtitle: els.fCategory.value.trim(),
        theme: els.fImageTheme.value,
        filename: els.fSlug.value.trim(),
      });
      els.fImageUrl.value = generated.url;
      setImagePreview(generated.url, generated.width, generated.height);
      if (!els.fImageAlt.value.trim()) {
        els.fImageAlt.value = generated.alt;
      }
      showToast('Обложка сгенерирована и сохранена в WebP', 'success');
    } catch (err) {
      showToast(/** @type {any} */ (err).message, 'error');
    } finally {
      els.btnGenerateImage.disabled = false;
    }
  });
  els.fImageUrl.addEventListener('input', () => {
    setImagePreview(els.fImageUrl.value.trim(), state.imageDims?.width, state.imageDims?.height);
  });

  [
    els.fTitle, els.fSlug, els.fCategory, els.fDescription, els.fDate,
    els.fStartTime, els.fEndTime, els.fVenueName, els.fVenueStreet,
    els.fOfferPrice, els.fOfferAvail, els.fOfferUrl, els.fTicketNote, els.fRegUrl,
  ].forEach((input) => input.addEventListener('input', updatePreview));

  els.eventForm.addEventListener('submit', (/** @type {any} */ e) => {
    e.preventDefault();
    void saveCurrentEvent();
  });

  els.btnDuplicate.addEventListener('click', () => {
    try {
      const copy = collectFormPayload();
      copy.slug = `${copy.slug}-copy`;
      copy.id = `${copy.id}-copy`;
      copy.status = 'scheduled';
      fillForm(copy, true);
      showToast('Создана копия черновика — скорректируйте дату и нажмите «Сохранить»');
    } catch (err) {
      showToast(/** @type {any} */ (err).message, 'error');
    }
  });

  els.btnArchive.addEventListener('click', () => {
    els.fStatus.value = 'completed';
    void saveCurrentEvent('completed');
  });

  els.btnDelete.addEventListener('click', async () => {
    if (!state.selectedId) return;
    const title = els.fTitle.value.trim() || state.selectedId;
    if (!window.confirm(`Удалить встречу «${title}»? Отменить действие можно через резервную копию.`)) return;
    try {
      const res = await apiFetch(`/api/admin/events/${encodeURIComponent(state.selectedId)}`, {
        method: 'DELETE',
        headers: state.version ? { 'if-match': state.version } : {},
      });
      state.events = res.events;
      if (res.version) state.version = res.version;
      updatePublishPill(res.publishState);
      startPublishPolling();
      fillForm(state.events[0] || createBlankDraft(), state.events.length === 0);
      showToast('Событие удалено. Запущена пересборка сайта…');
    } catch (err) {
      showToast(/** @type {any} */ (err).message, 'error');
    }
  });

  els.btnImportOpen.addEventListener('click', () => {
    els.importTextarea.value = '';
    els.importModal.showModal();
  });
  els.btnImportClose.addEventListener('click', () => els.importModal.close());
  els.btnImportParse.addEventListener('click', async () => {
    try {
      const text = els.importTextarea.value;
      const { draft } = await apiFetch('/api/admin/parse-announcement', {
        method: 'POST',
        body: JSON.stringify({ text }),
      });
      fillForm(draft, true);
      els.importModal.close();
      showToast('Анонс распознан! Проверьте поля и нажмите «Сохранить и опубликовать»', 'success');
    } catch (err) {
      showToast(/** @type {any} */ (err).message, 'error');
    }
  });

  els.btnBackupsOpen.addEventListener('click', () => void renderBackupsModal());
  els.btnBackupsClose.addEventListener('click', () => els.backupsModal.close());
}

  async function init() {
    wireEvents();
    try {
      await apiFetch('/api/admin/me');
      await loadWorkspace();
    } catch {
      els.loadingView.hidden = true;
      els.loginView.hidden = false;
    }
  }

  return {
    init,
    state,
    els,
    collectFormPayload,
    fillForm,
    updatePreview,
    renderSidebar,
    updatePublishPill,
    startPublishPolling,
    handleImageUpload,
    createBlankDraft,
    renderBackupsModal,
    saveCurrentEvent,
    loadWorkspace,
    updateSlugWarning,
    addSpeakerRow,
    addTopicSectionRow,
  };
}

/** @param {any} [env] */
export function maybeAutoInit(env = globalThis) {
  if (typeof env.document !== 'undefined') {
    void createAdminApp(env).init();
  }
}

maybeAutoInit();
