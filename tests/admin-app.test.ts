import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createAdminApp, maybeAutoInit } from '../server/public/admin.js';
import { CALENDAR_DAY } from '../server/public/admin-helpers.js';

class MockClassList {
  #set = new Set<string>();
  add(cls: string) {
    this.#set.add(cls);
  }
  remove(cls: string) {
    this.#set.delete(cls);
  }
  contains(cls: string) {
    return this.#set.has(cls);
  }
}

class MockElement {
  tagName: string;
  id = '';
  className = '';
  textContent = '';
  value = '';
  checked = false;
  hidden = false;
  disabled = false;
  readOnly = false;
  type = '';
  name = '';
  rows = 0;
  placeholder = '';
  src = '';
  href = '';
  open = false;
  files: unknown[] | null = null;
  dataset: Record<string, string> = {};
  attributes: Record<string, string> = {};
  children: MockElement[] = [];
  parent: MockElement | null = null;
  classList = new MockClassList();
  #listeners = new Map<string, ((ev: unknown) => unknown)[]>();
  onClickHook: (() => void) | null = null;

  constructor(tagName = 'div') {
    this.tagName = tagName.toLowerCase();
  }

  addEventListener(type: string, fn: (ev: unknown) => unknown) {
    const list = this.#listeners.get(type) ?? [];
    list.push(fn);
    this.#listeners.set(type, list);
  }

  async dispatch(type: string, ev: Record<string, unknown> = {}) {
    const list = this.#listeners.get(type) ?? [];
    for (const fn of list) {
      await fn({ preventDefault() {}, ...ev });
    }
  }

  click() {
    this.onClickHook?.();
  }

  appendChild(child: MockElement) {
    child.parent = this;
    this.children.push(child);
    return child;
  }

  append(...nodes: MockElement[]) {
    for (const n of nodes) this.appendChild(n);
  }

  replaceChildren(...nodes: MockElement[]) {
    this.children = [];
    for (const n of nodes) this.appendChild(n);
  }

  remove() {
    if (this.parent) {
      this.parent.children = this.parent.children.filter((c) => c !== this);
      this.parent = null;
    }
  }

  removeAttribute(name: string) {
    delete this.attributes[name];
    if (name === 'src') this.src = '';
  }

  setAttribute(name: string, val: string) {
    this.attributes[name] = val;
  }

  showModal() {
    this.open = true;
  }

  close() {
    this.open = false;
  }

  #walk(out: MockElement[] = []): MockElement[] {
    for (const c of this.children) {
      out.push(c);
      c.#walk(out);
    }
    return out;
  }

  querySelectorAll(selector: string): MockElement[] {
    const all = this.#walk();
    if (selector.startsWith('.')) {
      const cls = selector.slice(1);
      return all.filter((e) => e.className.split(/\s+/).includes(cls));
    }
    const dataFieldMatch = selector.match(/^\[data-field="([^"]+)"\]$/);
    if (dataFieldMatch) {
      return all.filter((e) => e.dataset.field === dataFieldMatch[1]);
    }
    return [];
  }

  querySelector(selector: string): MockElement | null {
    return this.querySelectorAll(selector)[0] ?? null;
  }
}

function buildMockEnv(options: { omitOptionalEls?: boolean } = {}) {
  const byId = new Map<string, MockElement>();
  const ids = [
    'loading-view', 'login-view', 'app-view', 'login-form', 'login-username', 'login-password',
    'login-error', 'login-submit', 'publish-pill', 'btn-new-event', 'btn-import-open',
    'btn-backups-open', 'btn-logout', 'event-search', 'event-list', 'editor-mode-label',
    'editor-heading', 'live-event-link', 'card-preview', 'event-form', 'f-title', 'f-slug',
    'f-id', 'slug-preview', 'btn-gen-slug', 'f-category', 'f-status',
    'f-description', 'f-date', 'f-start-time', 'f-end-time', 'prev-date-row',
    'f-prev-date', 'f-prev-time', 'f-venue-preset', 'venue-custom-fields', 'f-venue-name',
    'f-venue-street', 'f-venue-district', 'f-venue-postal', 'f-venue-lat', 'f-venue-lon',
    'f-offer-price', 'f-offer-avail', 'f-ticket-note', 'f-offer-url', 'f-reg-url', 'f-format',
    'f-reg-note', 'f-source-url', 'speakers-list', 'btn-add-speaker', 'image-dropzone',
    'f-image-file', 'btn-choose-image', 'image-preview-box', 'f-image-preview', 'f-image-dims',
    'btn-remove-image', 'f-image-url', 'f-image-alt', 'f-image-theme', 'btn-generate-image',
    'f-paragraphs', 'f-topics-title', 'f-topics',
    'topic-sections-list', 'btn-add-topic-section', 'f-audience-title', 'f-audience',
    'f-key-question', 'f-closing-note', 'btn-save', 'btn-duplicate', 'btn-archive', 'btn-delete',
    'import-modal', 'btn-import-close', 'import-textarea', 'btn-import-parse',
    'backups-modal', 'btn-backups-close', 'backups-list', 'toast-region',
  ];
  if (!options.omitOptionalEls) {
    ids.push(
      'slug-change-warning', 'f-end-date', 'members-modal', 'members-list', 'members-summary',
      'members-pages', 'members-page', 'btn-members-open', 'btn-members-close',
      'btn-members-refresh', 'btn-members-prev', 'btn-members-next',
      'llm-modal', 'llm-list', 'llm-summary', 'btn-llm-open', 'btn-llm-close',
      'btn-llm-refresh',
      'metrics-modal', 'metrics-days', 'metrics-summary', 'metrics-kpis', 'metrics-pages',
      'btn-metrics-open', 'btn-metrics-close', 'btn-metrics-refresh',
      'articles-modal', 'articles-list', 'articles-summary', 'articles-filter', 'article-form',
      'btn-articles-open', 'btn-articles-close', 'btn-articles-new', 'btn-article-delete',
      'btn-fienta-sync',
      'art-id', 'art-title', 'art-slug', 'art-kind', 'art-status', 'art-published',
      'art-author', 'art-tags', 'art-summary', 'art-body', 'art-image-url', 'art-image-alt',
      'art-image-theme', 'btn-art-generate-image', 'art-source-url',
    );
  }
  for (const id of ids) {
    const el = new MockElement('div');
    el.id = id;
    byId.set(id, el);
  }

  const filterPills = ['all', 'upcoming', 'past', 'other'].map((f) => {
    const p = new MockElement('button');
    p.className = f === 'all' ? 'filter-pill is-active' : 'filter-pill';
    p.dataset.filter = f;
    return p;
  });

  const langBoxes = ['ru', 'en', 'et'].map((val) => {
    const cb = new MockElement('input');
    cb.type = 'checkbox';
    cb.name = 'lang';
    cb.value = val;
    return cb;
  });

  const document = {
    getElementById(id: string) {
      return byId.get(id) ?? null;
    },
    createElement(tag: string) {
      return new MockElement(tag);
    },
    querySelectorAll(sel: string) {
      if (sel === '.filter-pill') return filterPills;
      if (sel === 'input[name="lang"]') return langBoxes;
      if (sel === 'input[name="lang"]:checked') return langBoxes.filter((cb) => cb.checked);
      return [];
    },
  };

  let nextTimerId = 1;
  const timeouts: (() => void)[] = [];
  const intervals = new Map<number, () => Promise<void>>();
  let confirmResult = true;

  const window = {
    confirm: () => confirmResult,
    setTimeout(fn: () => void) {
      timeouts.push(fn);
      return nextTimerId++;
    },
    setInterval(fn: () => Promise<void>) {
      const id = nextTimerId++;
      intervals.set(id, fn);
      return id;
    },
    clearInterval(id: number) {
      intervals.delete(id);
    },
  };

  class MockFileReader {
    result: string | null = 'data:image/png;base64,AAAA';
    onload: (() => void) | null = null;
    readAsDataURL() {
      void this.onload?.();
    }
  }

  type RouteHandler = (url: string, init: RequestInit) => Promise<{ ok: boolean; status: number; json: () => Promise<unknown> }>;
  let fetchHandler: RouteHandler = async () => ({
    ok: true,
    status: 200,
    json: async () => ({}),
  });

  const env = {
    document,
    window,
    FileReader: MockFileReader,
    fetch: (url: string, init: RequestInit = {}) => fetchHandler(url, init),
  };

  return {
    env,
    byId,
    filterPills,
    langBoxes,
    timeouts,
    intervals,
    setConfirm: (val: boolean) => {
      confirmResult = val;
    },
    setFetch: (fn: RouteHandler) => {
      fetchHandler = fn;
    },
  };
}

test('admin.js UI covers auth, CRUD, filters, preview, upload, modals, polling, and edge branches', async () => {
  // maybeAutoInit when document is absent (no-op) vs present
  maybeAutoInit({});
  const auto = buildMockEnv();
  auto.setFetch(async () => ({ ok: false, status: 401, json: async () => ({}) }));
  maybeAutoInit(auto.env);
  await new Promise((r) => setTimeout(r, 10));
  assert.equal(auto.byId.get('login-view')!.hidden, false);

  const mock = buildMockEnv();
  const sampleVenues = [
    { name: 'Art Gallery', streetAddress: 'Roseni 10', district: 'Rotermanni', postalCode: '10111', lat: 59.439, lon: 24.756 },
    { streetAddress: 'Tondi 27' },
    { name: 'OnlyPresetName' },
  ];
  const sampleEvents = [
    {
      id: 'ev-past',
      slug: 'past-meeting',
      startDate: '2020-01-10T19:00:00+02:00',
      endDate: '2020-01-10T21:00:00+02:00',
      previousStartDate: '2020-01-05T19:00:00+02:00',
      status: 'completed',
      category: 'Финансы',
      title: { ru: 'Прошлая встреча' },
      description: { ru: 'Архив' },
      paragraphs: ['P1'],
      topicsTitle: 'Вопросы',
      topics: ['Q1'],
      topicSections: [{ title: 'Sec', items: ['Item'] }],
      audienceTitle: 'Аудитория',
      audience: ['Все'],
      keyQuestion: 'Ключевой?',
      closingNote: 'Финал',
      format: 'Лекция',
      registrationUrl: 'https://t.me/GantClub',
      registrationNote: 'ТГ',
      ticketNote: 'На месте 25',
      sourceUrl: 'https://gantclub.ee/',
      venue: { ...sampleVenues[0] },
      speakers: [{ name: 'Иван', role: 'Спикер' }],
      languages: ['ru'],
      offers: [],
      image: { url: '/images/events/demo.webp', alt: 'Demo', width: 800, height: 600 },
    },
    {
      id: 'ev-up',
      slug: 'upcoming-meeting',
      startDate: '2099-05-01T21:00:00+03:00',
      endDate: '2099-05-02T01:30:00+03:00',
      status: 'scheduled',
      category: 'Дискуссия',
      title: { ru: 'Предстоящая встреча' },
      description: { ru: 'Скоро' },
      venue: { name: 'Custom Hall', streetAddress: 'Pikk 1', district: 'Old Town', postalCode: '10123', lat: 59.437, lon: 24.745 },
      speakers: [],
      offers: [{ price: 19, currency: 'EUR', url: 'https://fienta.com/x', availability: 'available' }],
      image: { url: 'https://cdn.example/cover.webp', alt: 'Ext' },
    },
    {
      id: 'ev-cancel',
      slug: 'cancelled-meeting',
      startDate: '2099-06-01T19:00:00+03:00',
      status: 'cancelled',
      category: 'Культура',
      title: {},
      description: {},
      registrationUrl: 'https://t.me/GantClub',
    },
  ];

  let failPoll = false;
  let pillResponses: Record<string, unknown>[] = [];
  let backupsList: { filename: string; createdAt: string; sizeBytes: number }[] = [];
  let returnEmptyRestore = false;

  mock.setFetch(async (url, init) => {
    if (url === '/api/admin/me') {
      return { ok: true, status: 200, json: async () => ({ username: 'admin' }) };
    }
    if (url === '/api/admin/events' && (!init.method || init.method === 'GET')) {
      return {
        ok: true,
        status: 200,
        json: async () => ({
          events: sampleEvents,
          venues: sampleVenues,
          backups: backupsList,
          version: 'v1',
          publishState: { status: 'idle' },
        }),
      };
    }
    if (url === '/api/admin/login') {
      const parsed = JSON.parse(String(init.body));
      if (parsed.password === 'bad') {
        return { ok: false, status: 401, json: async () => { throw new Error('non-json'); } };
      }
      return { ok: true, status: 200, json: async () => ({ ok: true }) };
    }
    if (url === '/api/admin/logout') {
      return { ok: true, status: 200, json: async () => ({ ok: true }) };
    }
    if (url === '/api/admin/events' && init.method === 'POST') {
      const payload = JSON.parse(String(init.body)).event;
      return {
        ok: true,
        status: 201,
        json: async () => ({
          event: payload,
          events: [...sampleEvents, payload],
          version: 'v2',
          publishState: { status: 'building' },
        }),
      };
    }
    if (url.startsWith('/api/admin/events/') && init.method === 'PUT') {
      const payload = JSON.parse(String(init.body)).event;
      if (payload.title.ru === 'FAIL_PUT') {
        return { ok: false, status: 409, json: async () => ({ error: 'Conflict' }) };
      }
      return {
        ok: true,
        status: 200,
        json: async () => ({
          event: payload,
          events: sampleEvents,
          publishState: { status: 'building' },
        }),
      };
    }
    if (url.startsWith('/api/admin/events/') && init.method === 'DELETE') {
      if (url.endsWith('err')) {
        return { ok: false, status: 500, json: async () => ({ error: 'Del err' }) };
      }
      if (url.endsWith('last')) {
        return {
          ok: true,
          status: 200,
          json: async () => ({ events: [], publishState: { status: 'idle' } }),
        };
      }
      return {
        ok: true,
        status: 200,
        json: async () => ({ events: [sampleEvents[0]], version: 'v3', publishState: { status: 'building' } }),
      };
    }
    if (url === '/api/admin/upload-image') {
      if (String(init.body).includes('fail.png')) {
        return { ok: false, status: 400, json: async () => ({ error: 'Bad img' }) };
      }
      return {
        ok: true,
        status: 201,
        json: async () => ({ url: '/images/events/up.webp', width: 100, height: 80 }),
      };
    }
    if (url === '/api/admin/parse-announcement') {
      if (String(init.body).includes('EMPTY')) {
        return { ok: false, status: 400, json: async () => ({ error: 'Parse err' }) };
      }
      return {
        ok: true,
        status: 200,
        json: async () => ({
          draft: { id: 'draft-1', slug: 'draft-1', startDate: '2099-07-01T19:00:00+03:00', status: 'scheduled', title: { ru: 'Импорт' } },
        }),
      };
    }
    if (url === '/api/admin/publish-status') {
      if (failPoll) throw new Error('net down');
      return {
        ok: true,
        status: 200,
        json: async () => ({ publishState: pillResponses.shift() ?? { status: 'building' } }),
      };
    }
    if (url.startsWith('/api/admin/restore/')) {
      if (url.endsWith('fail.json')) {
        return { ok: false, status: 400, json: async () => ({ error: 'Restore err' }) };
      }
      return {
        ok: true,
        status: 200,
        json: async () => ({
          events: returnEmptyRestore ? [] : sampleEvents,
          version: returnEmptyRestore ? undefined : 'v4',
          publishState: { status: 'building' },
        }),
      };
    }
    return { ok: true, status: 200, json: async () => ({}) };
  });

  const app = createAdminApp(mock.env);
  await app.init();
  assert.equal(mock.byId.get('app-view')!.hidden, false);

  // Logout & Login error + Login success
  await mock.byId.get('btn-logout')!.dispatch('click');
  assert.equal(mock.byId.get('login-view')!.hidden, false);
  mock.byId.get('login-username')!.value = 'admin';
  mock.byId.get('login-password')!.value = 'bad';
  await mock.byId.get('login-form')!.dispatch('submit');
  assert.equal(mock.byId.get('login-error')!.hidden, false);
  mock.byId.get('login-password')!.value = 'good';
  await mock.byId.get('login-form')!.dispatch('submit');

  // Empty & null publish pill states
  app.updatePublishPill(null);
  app.updatePublishPill({ status: 'idle' });
  app.updatePublishPill({ status: 'building' });
  app.updatePublishPill({ status: 'success', durationMs: 1200 });
  app.updatePublishPill({ status: 'success' });
  app.updatePublishPill({ status: 'error' });

  // Sidebar filters + search + empty state + sidebar item click
  for (const pill of mock.filterPills) {
    await pill.dispatch('click');
  }
  await mock.filterPills[0].dispatch('click'); // all
  mock.byId.get('event-search')!.value = 'нет-такого';
  await mock.byId.get('event-search')!.dispatch('input');
  assert.equal(mock.byId.get('event-list')!.children[0].className, 'sidebar-empty');
  mock.byId.get('event-search')!.value = '';
  await mock.byId.get('event-search')!.dispatch('input');
  await mock.byId.get('event-list')!.children[0].dispatch('click');

  // Fill form with empty/minimal object to cover all || fallbacks + custom venue empty fields + unknown status
  app.fillForm({}, false);
  app.fillForm({ venue: { name: 'CustomOnlyName' }, image: { url: '/images/events/noalt.webp' } }, false);
  app.fillForm({ venue: { streetAddress: 'CustomOnlyStreet' } }, false);
  mock.byId.get('f-venue-preset')!.value = 'preset:1';
  await mock.byId.get('f-venue-preset')!.dispatch('change');
  mock.byId.get('f-venue-preset')!.value = 'preset:2';
  await mock.byId.get('f-venue-preset')!.dispatch('change');
  mock.byId.get('f-venue-preset')!.value = 'preset:99';
  await mock.byId.get('f-venue-preset')!.dispatch('change');
  mock.byId.get('f-status')!.value = 'custom-unknown';
  mock.byId.get('f-category')!.value = '';
  mock.byId.get('f-venue-preset')!.value = 'none';
  await mock.byId.get('f-venue-preset')!.dispatch('change');
  app.fillForm(
    {
      id: 'c-1',
      slug: 'c-1',
      startDate: 'bad',
      venue: { lat: 59.4, lon: 24.7 },
    },
    false,
  );
  mock.byId.get('f-status')!.value = 'custom-unknown';
  mock.byId.get('f-category')!.value = '';
  app.updatePreview();
  mock.byId.get('f-date')!.value = '9999-99-99';
  mock.byId.get('f-start-time')!.value = '19:00';
  app.updatePreview(); // exercises preview catch fallback
  await mock.byId.get('btn-new-event')!.dispatch('click');
  Object.defineProperty(CALENDAR_DAY, 'format', {
    value: () => '9999-99-99',
    configurable: true,
  });
  try {
    const fallbackDraft = app.createBlankDraft();
    assert.ok(fallbackDraft.startDate.includes('T19:00:00+02:00'));
  } finally {
    delete (CALENDAR_DAY as { format?: unknown }).format;
  }
  mock.byId.get('f-status')!.value = 'rescheduled';
  await mock.byId.get('f-status')!.dispatch('change');
  assert.equal(mock.byId.get('prev-date-row')!.hidden, false);
  mock.byId.get('f-status')!.value = 'scheduled';
  mock.byId.get('f-prev-date')!.value = '';
  await mock.byId.get('f-status')!.dispatch('change');
  assert.equal(mock.byId.get('prev-date-row')!.hidden, true);

  // gen-slug in new mode (with/without fDate and trailing dash trim) & input event
  mock.byId.get('f-title')!.value = 'Тест! 2027 ';
  mock.byId.get('f-date')!.value = '2027-01-01';
  await mock.byId.get('btn-gen-slug')!.dispatch('click');
  mock.byId.get('f-date')!.value = '';
  await mock.byId.get('btn-gen-slug')!.dispatch('click');
  await mock.byId.get('f-slug')!.dispatch('input');

  // Validation error branches in collectFormPayload & duplicate catch
  mock.byId.get('f-title')!.value = '';
  await mock.byId.get('btn-duplicate')!.dispatch('click');
  mock.byId.get('f-title')!.value = 'Title';
  mock.byId.get('f-slug')!.value = '';
  assert.throws(() => app.collectFormPayload(), /slug/);
  mock.byId.get('f-slug')!.value = 'ok-slug';
  mock.byId.get('f-id')!.value = '';
  assert.throws(() => app.collectFormPayload(), /ID/);
  mock.byId.get('f-id')!.value = 'ok-id';
  mock.byId.get('f-date')!.value = '';
  assert.throws(() => app.collectFormPayload(), /дату/);
  mock.byId.get('f-date')!.value = '2027-05-01';
  mock.byId.get('f-start-time')!.value = '19:00';
  mock.byId.get('f-image-url')!.value = '/images/events/x.webp';
  mock.byId.get('f-image-alt')!.value = '';
  assert.throws(() => app.collectFormPayload(), /alt/);

  // Complete payload branches (no offer url, price empty vs set, speakers with/without role/empty, topicSections valid/empty, empty custom venue, previousStartDate, image without dims)
  mock.byId.get('f-image-alt')!.value = 'Alt';
  app.state.imageDims = null;
  mock.byId.get('f-venue-preset')!.value = 'custom';
  mock.byId.get('f-venue-name')!.value = '';
  mock.byId.get('f-venue-street')!.value = '';
  mock.byId.get('f-venue-district')!.value = '';
  mock.byId.get('f-venue-postal')!.value = '';
  mock.byId.get('f-venue-lat')!.value = '';
  mock.byId.get('f-venue-lon')!.value = '';
  mock.byId.get('f-prev-date')!.value = '2027-04-01';
  mock.byId.get('f-prev-time')!.value = '18:00';
  await mock.byId.get('btn-add-speaker')!.dispatch('click');
  app.addSpeakerRow({ name: 'OnlyName', role: '' });
  app.addSpeakerRow({ name: 'WithRole', role: 'Lead' });
  app.addTopicSectionRow({ title: 'T', items: ['A'] });
  app.addTopicSectionRow({ title: 'NoItems' });
  app.addTopicSectionRow();
  mock.byId.get('f-offer-url')!.value = 'https://fienta.com/x';
  mock.byId.get('f-offer-price')!.value = '25';
  assert.equal(app.collectFormPayload().offers?.[0]?.price, 25);
  mock.byId.get('f-offer-price')!.value = '';
  mock.byId.get('f-ticket-note')!.value = 'Note';
  app.updatePreview();
  const fullPayload = app.collectFormPayload();
  assert.equal(fullPayload.venue, undefined);
  assert.equal(fullPayload.offers?.[0]?.price, 0);

  mock.byId.get('f-offer-url')!.value = '';
  mock.byId.get('f-status')!.value = 'scheduled';
  mock.byId.get('f-date')!.value = '2099-05-01';
  mock.byId.get('f-start-time')!.value = '19:00';
  mock.byId.get('f-reg-url')!.value = 'https://t.me/GantClub';
  app.updatePreview(); // exercises upcoming Telegram preview pill

  // Remove speaker & topic section buttons
  await mock.byId.get('btn-add-topic-section')!.dispatch('click');
  const firstSpeakerRm = mock.byId.get('speakers-list')!.children[0].children[2];
  await firstSpeakerRm.dispatch('click');
  const firstTopicRm = mock.byId.get('topic-sections-list')!.children[0].children[0].children[1];
  await firstTopicRm.dispatch('click');

  // Event form submit (POST -> triggers polling), plus PUT, error, archive, duplicate
  await mock.byId.get('event-form')!.dispatch('submit');
  mock.byId.get('f-offer-url')!.value = '';
  mock.byId.get('f-reg-url')!.value = '';
  await mock.byId.get('btn-archive')!.dispatch('click');
  app.state.version = null;
  await mock.byId.get('event-form')!.dispatch('submit'); // PUT without If-Match & without result.version
  mock.byId.get('f-title')!.value = 'FAIL_PUT';
  await mock.byId.get('event-form')!.dispatch('submit');
  mock.byId.get('f-title')!.value = 'Duplicated Title';
  await mock.byId.get('btn-duplicate')!.dispatch('click');

  // Polling branches (building -> success, error with/without message, fetch throw)
  pillResponses = [
    { status: 'building' },
    { status: 'success', durationMs: 500 },
  ];
  const pollTimerId = Array.from(mock.intervals.keys())[0];
  await mock.intervals.get(pollTimerId)?.();
  await mock.intervals.get(pollTimerId)?.();

  app.startPublishPolling();
  pillResponses = [{ status: 'error' }, { status: 'error', error: 'Boom' }];
  const pollTimerId2 = Array.from(mock.intervals.keys())[0];
  await mock.intervals.get(pollTimerId2)?.();
  app.startPublishPolling();
  const pollTimerId3 = Array.from(mock.intervals.keys())[0];
  await mock.intervals.get(pollTimerId3)?.();
  app.startPublishPolling();
  failPoll = true;
  const pollTimerId4 = Array.from(mock.intervals.keys())[0];
  await mock.intervals.get(pollTimerId4)?.();
  failPoll = false;

  // Image choose / upload / drop / remove / url input
  let chooseClicked = false;
  mock.byId.get('f-image-file')!.onClickHook = () => {
    chooseClicked = true;
  };
  await mock.byId.get('btn-choose-image')!.dispatch('click');
  assert.equal(chooseClicked, true);

  await app.handleImageUpload(null);
  mock.byId.get('f-image-file')!.files = [];
  await mock.byId.get('f-image-file')!.dispatch('change');
  mock.byId.get('f-image-file')!.files = [{ name: 'ok.png' }];
  mock.byId.get('f-image-alt')!.value = '';
  await mock.byId.get('f-image-file')!.dispatch('change');
  await new Promise((r) => setTimeout(r, 10));
  mock.byId.get('f-title')!.value = '';
  mock.byId.get('f-image-alt')!.value = '';
  await app.handleImageUpload({ name: 'fallback-alt.png' });
  await mock.byId.get('image-dropzone')!.dispatch('dragover');
  await mock.byId.get('image-dropzone')!.dispatch('dragleave');
  await mock.byId.get('image-dropzone')!.dispatch('drop', { dataTransfer: { files: [] } });
  await mock.byId.get('image-dropzone')!.dispatch('drop', { dataTransfer: { files: [{ name: 'fail.png' }] } });
  await mock.byId.get('btn-remove-image')!.dispatch('click');
  mock.byId.get('f-image-url')!.value = '/images/events/demo.webp';
  await mock.byId.get('f-image-url')!.dispatch('input');
  app.state.imageDims = { width: 10, height: 20 };
  await mock.byId.get('f-image-url')!.dispatch('input');

  // Import modal open / parse (ok & err) / close
  await mock.byId.get('btn-import-open')!.dispatch('click');
  mock.byId.get('import-textarea')!.value = 'Sample';
  await mock.byId.get('btn-import-parse')!.dispatch('click');
  mock.byId.get('import-textarea')!.value = 'EMPTY';
  await mock.byId.get('btn-import-parse')!.dispatch('click');
  await mock.byId.get('btn-import-close')!.dispatch('click');

  // Delete branches: null selectedId, confirm false, confirm true (normal, err, last event), without version
  app.state.selectedId = null;
  await mock.byId.get('btn-delete')!.dispatch('click');
  app.state.selectedId = 'ev-up';
  mock.setConfirm(false);
  await mock.byId.get('btn-delete')!.dispatch('click');
  mock.setConfirm(true);
  app.state.selectedId = 'err';
  await mock.byId.get('btn-delete')!.dispatch('click');
  app.state.selectedId = 'ev-up';
  app.state.version = 'v1';
  mock.byId.get('f-title')!.value = '';
  await mock.byId.get('btn-delete')!.dispatch('click');
  app.state.selectedId = 'last';
  app.state.version = null;
  await mock.byId.get('btn-delete')!.dispatch('click');

  // Backups modal: empty, list, confirm false, confirm true (error, empty restore, normal restore), close
  backupsList = [];
  await mock.byId.get('btn-backups-open')!.dispatch('click');
  await new Promise((r) => setTimeout(r, 10));
  backupsList = [
    { filename: 'fail.json', createdAt: '2026-01-01T00:00:00Z', sizeBytes: 1024 },
    { filename: 'ok.json', createdAt: '2026-01-02T00:00:00Z', sizeBytes: 2048 },
  ];
  await app.renderBackupsModal();
  const firstRestoreBtn = mock.byId.get('backups-list')!.children[0].children[1];
  mock.setConfirm(false);
  await firstRestoreBtn.dispatch('click');
  mock.setConfirm(true);
  await firstRestoreBtn.dispatch('click'); // fail.json throws

  const secondRestoreBtn = mock.byId.get('backups-list')!.children[1].children[1];
  returnEmptyRestore = true;
  await secondRestoreBtn.dispatch('click');
  returnEmptyRestore = false;
  await secondRestoreBtn.dispatch('click');
  await mock.byId.get('btn-backups-close')!.dispatch('click');

  // Flush toast auto-remove timeouts
  for (const fn of mock.timeouts) fn();

  // Workspace with past-only events, then empty events + missing optional DOM elements
  const pastOnly = buildMockEnv({ omitOptionalEls: true });
  pastOnly.setFetch(async (url) => {
    if (url === '/api/admin/me') return { ok: true, status: 200, json: async () => ({}) };
    if (url === '/api/admin/events') {
      return {
        ok: true,
        status: 200,
        json: async () => ({
          events: [sampleEvents[0]],
          venues: sampleVenues,
          backups: [],
        }),
      };
    }
    return { ok: true, status: 200, json: async () => ({}) };
  });
  const pastApp = createAdminApp(pastOnly.env);
  await pastApp.init();
  pastApp.updateSlugWarning();
  assert.ok(pastApp.collectFormPayload());

  const emptyEnv = buildMockEnv();
  emptyEnv.setFetch(async (url) => {
    if (url === '/api/admin/me') return { ok: true, status: 200, json: async () => ({}) };
    if (url === '/api/admin/events') return { ok: true, status: 200, json: async () => ({}) };
    return { ok: true, status: 200, json: async () => ({}) };
  });
  const emptyApp = createAdminApp(emptyEnv.env);
  await emptyApp.init();
  await emptyApp.renderBackupsModal();
  assert.equal(emptyApp.state.isNew, true);
});

test('member directory shows profiles, subscription status, pagination and refresh failures', async () => {
  const mock = buildMockEnv();
  await createAdminApp(mock.env).init();
  const get = (id: string) => mock.byId.get(id)!;
  const list = get('members-list');
  const member = {
    name: 'Анна', email: 'anna@example.org', telegram: '@anna', phone: '+372 000 000', occupation: '<b>Дизайн</b>',
    social: '', verified: true, updatedAt: 1797200000, status: 'active', periodEnd: 1893456000,
  };
  const signup = { ...member, name: '', verified: false, status: null, periodEnd: null };
  const pages = [[member, signup], [{ ...member, status: 'new_status', periodEnd: null }, { ...member, status: 'expired' }]];
  const urls: string[] = [];
  mock.setFetch(async (url) => {
    urls.push(url);
    const page = Number(url.split('page=')[1]);
    return { ok: true, status: 200, json: async () => ({ page, pages: 2, total: 3, members: pages[page - 1] }) };
  });
  async function click(action: string) {
    await get('btn-members-' + action).dispatch('click');
    await new Promise<void>((resolve) => setImmediate(resolve));
  }
  await click('open');
  assert.equal(get('members-modal').open, true);
  assert.equal(get('members-summary').textContent, 'Всего анкет · 3');
  assert.equal(get('members-page').textContent, '1 из 2');
  assert.equal(get('btn-members-prev').disabled, true);
  assert.equal(get('btn-members-next').disabled, false);
  assert.equal(list.children.length, 2);
  assert.equal(list.querySelector('.member-verified')?.textContent, 'Почта подтверждена');
  assert.match(list.querySelector('.member-pending')!.textContent, /не подтверждена/);
  assert.equal(list.children[1].children[0].children[0].textContent, 'Без имени');
  const values = (row: MockElement) => row.querySelector('.member-fields')!.children.map(field => field.children[1].textContent);
  assert.deepEqual(values(list.children[0]).slice(0, 5), [member.email, member.phone, member.telegram, member.occupation, '—']);
  assert.match(values(list.children[0])[5], /Активна до .*2030/);
  assert.equal(values(list.children[1])[5], 'Нет подписки');

  await click('next');
  assert.equal(get('btn-members-prev').disabled, false);
  assert.equal(get('btn-members-next').disabled, true);
  assert.equal(values(list.children[0])[5], 'new_status');
  assert.match(values(list.children[1])[5], /^Истекла (?!до ).*2030/);
  await click('refresh');
  await click('prev');
  assert.deepEqual(urls, [1, 2, 2, 1].map(page => `/api/admin/members?page=${page}`));
  for (const billingError of [false, true]) {
    mock.setFetch(async () => ({ ok: true, status: 200, json: async () => ({
      page: 1, pages: 1, total: 1, members: [{ ...member }], billingSync: false, billingError,
    }) }));
    await click('refresh');
    assert.equal(values(list.children[0])[5], billingError ? 'Ошибка проверки Fienta' : 'Проверить в Fienta');
  }

  mock.setFetch(async () => ({ ok: false, status: 401, json: async () => ({}) }));
  await click('refresh');
  assert.match(get('members-summary').textContent, /Не удалось загрузить анкеты.*401/);
  assert.equal(get('btn-members-refresh').disabled, false);
  assert.equal(list.children.length, 0);
  mock.setFetch(async () => ({ ok: true, status: 200, json: async () => ({ page: 1, pages: 1, total: 0, members: [] }) }));
  await click('refresh');
  assert.equal(get('members-summary').textContent, 'Анкет пока нет');
  assert.equal(get('members-pages').hidden, true);
  assert.equal(list.hidden, true);
});

test('closing the member directory discards pending responses and errors', async () => {
  const mock = buildMockEnv();
  await createAdminApp(mock.env).init();
  const modal = mock.byId.get('members-modal')!;
  const summary = mock.byId.get('members-summary')!;
  for (const ok of [true, false]) {
    const pending = Promise.withResolvers<void>();
    mock.setFetch(async () => {
      await pending.promise;
      return { ok, status: ok ? 200 : 401, json: async () => ({ page: 1, pages: 1, total: 1, members: [{ updatedAt: 1 }] }) };
    });
    await mock.byId.get('btn-members-open')!.dispatch('click');
    assert.equal(summary.textContent, 'Загружаем анкеты…');
    assert.equal(mock.byId.get('btn-members-refresh')!.disabled, true);
    await mock.byId.get('btn-members-close')!.dispatch('click');
    assert.equal(modal.open, false);
    await modal.dispatch('close');
    pending.resolve();
    await new Promise<void>((resolve) => setImmediate(resolve));
    assert.equal(summary.textContent, '');
    assert.equal(mock.byId.get('members-list')!.children.length, 0);
  }
});

test('articles manager supports load, filter, create, edit, delete, validation, and error handling', async () => {
  const mock = buildMockEnv();
  await createAdminApp(mock.env).init();
  const get = (id: string) => mock.byId.get(id)!;
  const art1 = {
    id: 'gant-news-one',
    slug: 'news-one',
    kind: 'news',
    status: 'published',
    publishedAt: '2026-12-16T10:00:00+02:00',
    author: 'GANT Club',
    tags: ['клуб'],
    title: { ru: 'Новость 1' },
    summary: { ru: 'Описание 1' },
    body: { ru: 'Текст 1' },
    sourceUrl: 'https://t.me/GantClub',
  };
  const art2 = {
    id: 'gant-article-two',
    slug: 'article-two',
    kind: 'article',
    status: 'draft',
    publishedAt: '2026-12-10T10:00:00+02:00',
    title: {},
    summary: { ru: 'Описание 2' },
    body: { ru: 'Текст 2' },
    image: { url: '/images/gallery/demo.webp', alt: '', width: 0, height: 0 },
  };
  const tick = () => new Promise<void>((resolve) => setImmediate(resolve));

  // Event cover generator: empty title, success (auto alt + keep existing alt), and error
  get('f-title').value = '';
  await get('btn-generate-image').dispatch('click');
  get('f-title').value = 'Вечер дизайна';
  get('f-image-alt').value = '';
  mock.setFetch(async (url) => {
    if (url === '/api/admin/generate-image') {
      return {
        ok: true,
        status: 201,
        json: async () => ({
          url: '/images/events/gen-1.webp',
          width: 1200,
          height: 675,
          alt: 'Иллюстрация GANT Club: Вечер дизайна',
        }),
      };
    }
    return { ok: true, status: 200, json: async () => ({}) };
  });
  await get('btn-generate-image').dispatch('click');
  await tick();
  assert.equal(get('f-image-url').value, '/images/events/gen-1.webp');
  assert.equal(get('f-image-alt').value, 'Иллюстрация GANT Club: Вечер дизайна');
  get('f-image-alt').value = 'Custom Event Alt';
  await get('btn-generate-image').dispatch('click');
  await tick();
  assert.equal(get('f-image-alt').value, 'Custom Event Alt');
  mock.setFetch(async () => ({ ok: false, status: 500, json: async () => ({ error: 'Gen failed' }) }));
  await get('btn-generate-image').dispatch('click');
  await tick();

  mock.setFetch(async (url, init) => {
    if (url === '/api/admin/articles' && !init?.method) {
      return { ok: true, status: 200, json: async () => ({ articles: [art1, art2], version: 'v1' }) };
    }
    if (url === '/api/admin/articles' && init?.method === 'POST') {
      const parsed = JSON.parse(String(init.body));
      return { ok: true, status: 201, json: async () => ({ article: parsed.article, articles: [parsed.article, art1, art2], version: 'v2', publishState: { status: 'building' } }) };
    }
    if (url.startsWith('/api/admin/articles/') && init?.method === 'PUT') {
      const parsed = JSON.parse(String(init.body));
      return { ok: true, status: 200, json: async () => ({ article: parsed.article, articles: [parsed.article, art2], publishState: { status: 'idle' } }) };
    }
    if (url.startsWith('/api/admin/articles/') && init?.method === 'DELETE') {
      return { ok: true, status: 200, json: async () => ({ articles: [], publishState: { status: 'idle' } }) };
    }
    return { ok: true, status: 200, json: async () => ({}) };
  });

  await get('btn-articles-open').dispatch('click');
  await tick();
  assert.equal(get('articles-modal').open, true);
  assert.equal(get('articles-summary').textContent, 'Записей: 2');
  assert.equal(get('articles-list').children.length, 2);

  // Switch filter branches
  get('articles-filter').value = 'draft';
  await get('articles-filter').dispatch('change');
  assert.equal(get('articles-list').children.length, 1);
  get('articles-filter').value = 'news';
  await get('articles-filter').dispatch('change');
  assert.equal(get('articles-list').children.length, 1);
  get('articles-filter').value = '';
  await get('articles-filter').dispatch('change');
  assert.equal(get('articles-list').children.length, 2);

  // Click second article item
  await get('articles-list').children[1].children[0].dispatch('click');
  assert.equal(get('art-id').value, 'gant-article-two');

  // New draft + auto-slug on title input + validation failure
  await get('btn-articles-new').dispatch('click');
  assert.equal(get('btn-article-delete').hidden, true);
  get('art-slug').value = '';
  get('art-title').value = 'Новая запись';
  await get('art-title').dispatch('input');
  assert.ok(get('art-slug').value.length > 0);
  // Ignore auto-slug if already filled
  get('art-slug').value = 'custom-slug';
  await get('art-title').dispatch('input');
  assert.equal(get('art-slug').value, 'custom-slug');
  get('art-summary').value = '';
  get('art-body').value = '';
  await get('article-form').dispatch('submit', { preventDefault() {} });

  // New draft with manual art-image-url (covers artImageDims == null fallback to 1200x675) + empty alt fallback -> PUT
  await get('btn-articles-new').dispatch('click');
  get('art-title').value = 'Ручная обложка';
  get('art-slug').value = 'manual-cover';
  get('art-summary').value = 'Кратко ручное';
  get('art-body').value = 'Текст ручной';
  get('art-image-url').value = '/images/events/manual.webp';
  get('art-image-alt').value = '';
  await get('article-form').dispatch('submit', { preventDefault() {} });
  await tick();

  // Generate article cover: empty title, error, success (sets alt + preserves existing alt)
  await get('btn-articles-new').dispatch('click');
  get('art-title').value = '';
  await get('btn-art-generate-image').dispatch('click');
  get('art-title').value = 'Новая запись';
  get('art-image-alt').value = '';
  mock.setFetch(async () => ({ ok: false, status: 500, json: async () => ({ error: 'Art gen failed' }) }));
  await get('btn-art-generate-image').dispatch('click');
  await tick();
  assert.equal(get('art-image-url').value, '');

  mock.setFetch(async (url, init) => {
    if (url === '/api/admin/generate-image') {
      return {
        ok: true,
        status: 201,
        json: async () => ({
          url: '/images/events/art-gen.webp',
          width: 1200,
          height: 675,
          alt: 'Иллюстрация GANT Club: Новая запись',
        }),
      };
    }
    if (url === '/api/admin/articles' && init?.method === 'POST') {
      const parsed = JSON.parse(String(init.body));
      return { ok: true, status: 201, json: async () => ({ article: parsed.article, articles: [parsed.article, art1, art2], version: 'v2', publishState: { status: 'building' } }) };
    }
    if (url.startsWith('/api/admin/articles/') && init?.method === 'PUT') {
      const parsed = JSON.parse(String(init.body));
      return { ok: true, status: 200, json: async () => ({ article: parsed.article, articles: [parsed.article, art2], publishState: { status: 'idle' } }) };
    }
    if (url.startsWith('/api/admin/articles/') && init?.method === 'DELETE') {
      return { ok: true, status: 200, json: async () => ({ articles: [], publishState: { status: 'idle' } }) };
    }
    return { ok: true, status: 200, json: async () => ({}) };
  });
  await get('btn-art-generate-image').dispatch('click');
  await tick();
  assert.equal(get('art-image-url').value, '/images/events/art-gen.webp');
  assert.equal(get('art-image-alt').value, 'Иллюстрация GANT Club: Новая запись');
  get('art-image-alt').value = 'Explicit Article Alt';
  await get('btn-art-generate-image').dispatch('click');
  await tick();
  assert.equal(get('art-image-alt').value, 'Explicit Article Alt');

  // Submit while artImageDims is populated (exercises non-fallback artImageDims.width/height)
  get('art-summary').value = 'Кратко до генерации';
  get('art-body').value = 'Полный текст до генерации';
  await get('article-form').dispatch('submit', { preventDefault() {} });
  await tick();
  await get('btn-articles-new').dispatch('click');
  get('art-title').value = 'Новая запись';

  // Create article (POST) with empty optional fields & publishedAt fallback + manual image URL w/o alt
  get('art-summary').value = 'Кратко';
  get('art-body').value = 'Полный текст';
  get('art-author').value = '';
  get('art-tags').value = '';
  get('art-image-url').value = '';
  get('art-source-url').value = '';
  get('art-published').value = '';
  get('art-kind').value = 'news';
  get('art-status').value = 'published';
  get('art-slug').value = '';
  await get('article-form').dispatch('submit', { preventDefault() {} });
  await tick();

  // Edit article (PUT) with tags, author, sourceUrl, imageUrl & empty alt fallback
  get('art-author').value = 'Club';
  get('art-tags').value = 'a, b';
  get('art-image-url').value = '/images/events/manual.webp';
  get('art-image-alt').value = '';
  get('art-source-url').value = 'https://t.me/GantClub';
  await get('article-form').dispatch('submit', { preventDefault() {} });
  await tick();

  // Delete cancel branch, then delete confirm branch
  mock.setConfirm(false);
  await get('btn-article-delete').dispatch('click');
  assert.equal(get('art-id').value, 'gant-news-novaya-zapis');
  mock.setConfirm(true);
  await get('btn-article-delete').dispatch('click');
  await tick();
  assert.equal(get('articles-summary').textContent, 'Записей пока нет');

  // Delete when nothing selected (early return)
  await get('btn-article-delete').dispatch('click');

  // Error branches for save, delete, and load
  mock.setFetch(async () => ({ ok: false, status: 500, json: async () => ({ error: 'boom' }) }));
  await get('btn-articles-open').dispatch('click');
  await tick();
  assert.match(get('articles-summary').textContent, /Не удалось загрузить/);
  get('art-title').value = 'Err';
  get('art-summary').value = 'Err summary';
  get('art-body').value = 'Err body';
  await get('article-form').dispatch('submit', { preventDefault() {} });
  await tick();
  // Select existing to test delete error and reload with non-array articles & missing selected
  mock.setFetch(async () => ({ ok: true, status: 200, json: async () => ({ articles: [art1] }) }));
  await get('btn-articles-open').dispatch('click');
  await tick();
  await get('btn-articles-open').dispatch('click');
  await tick();
  mock.setFetch(async () => ({ ok: false, status: 409, json: async () => ({ error: 'conflict' }) }));
  await get('btn-article-delete').dispatch('click');
  await tick();
  mock.setFetch(async () => ({ ok: true, status: 200, json: async () => ({ articles: [art2] }) }));
  await get('btn-articles-open').dispatch('click');
  await tick();
  mock.setFetch(async () => ({ ok: true, status: 200, json: async () => ({}) }));
  await get('btn-articles-open').dispatch('click');
  await tick();
  // Put response with missing article/version fallbacks
  get('art-title').value = 'T';
  get('art-summary').value = 'S';
  get('art-body').value = 'B';
  mock.setFetch(async () => ({ ok: true, status: 200, json: async () => ({ articles: [art1] }) }));
  await get('article-form').dispatch('submit', { preventDefault() {} });
  await tick();
  // Delete response with empty title fallback & no version
  mock.setFetch(async () => ({ ok: true, status: 200, json: async () => ({ articles: [art1] }) }));
  get('art-title').value = '';
  await get('btn-article-delete').dispatch('click');
  await tick();
  // Close modal
  await get('btn-articles-close').dispatch('click');
  assert.equal(get('articles-modal').open, false);

  // Save with no version header (empty version) & PUT returning no article
  const mockNoVer = buildMockEnv();
  await createAdminApp(mockNoVer.env).init();
  const g = (id: string) => mockNoVer.byId.get(id)!;
  mockNoVer.setFetch(async (url, init) => {
    if (url === '/api/admin/articles' && !init?.method) return { ok: true, status: 200, json: async () => ({ articles: [art1] }) };
    return { ok: true, status: 200, json: async () => ({ articles: [art1] }) };
  });
  await g('btn-articles-open').dispatch('click');
  await tick();
  await g('article-form').dispatch('submit', { preventDefault() {} });
  await tick();
  await g('btn-article-delete').dispatch('click');
  await tick();
});

test('admin Fienta sync button toggles from workspace status and handles changed, unchanged, and error responses', async () => {
  const tick = () => new Promise((resolve) => setImmediate(resolve));
  const mock = buildMockEnv();
  const get = (id: string) => mock.byId.get(id)!;
  const fientaBtn = get('btn-fienta-sync');
  mock.setFetch(async (url, init) => {
    if (url === '/api/admin/me') return { ok: true, status: 200, json: async () => ({ authenticated: true }) };
    if (url === '/api/admin/events') {
      return {
        ok: true,
        status: 200,
        json: async () => ({
          events: [],
          venues: [],
          backups: [],
          version: 'v1',
          publishState: { status: 'idle' },
          fientaSync: { enabled: true },
        }),
      };
    }
    if (url === '/api/admin/fienta-sync' && init?.method === 'POST') {
      return {
        ok: true,
        status: 200,
        json: async () => ({
          report: { changed: true, added: 1, updated: 0 },
          events: [],
          venues: [],
          version: 'v2',
          publishState: { status: 'building' },
        }),
      };
    }
    return { ok: true, status: 200, json: async () => ({ publishState: { status: 'building' } }) };
  });
  await createAdminApp(mock.env).init();
  await tick();
  assert.equal(fientaBtn.hidden, false);
  await fientaBtn.dispatch('click');
  await tick();
  assert.equal(fientaBtn.disabled, false);

  // Changed response with added=0, updated=1 (covers fallback branch)
  mock.setFetch(async () => ({
    ok: true,
    status: 200,
    json: async () => ({
      report: { changed: true, added: 0, updated: 1 },
      events: [],
      venues: [],
      version: 'v3',
      publishState: { status: 'building' },
    }),
  }));
  await fientaBtn.dispatch('click');
  await tick();
  assert.equal(fientaBtn.disabled, false);

  // Unchanged response with empty fallback fields
  mock.setFetch(async () => ({ ok: true, status: 200, json: async () => ({}) }));
  await fientaBtn.dispatch('click');
  await tick();
  assert.equal(fientaBtn.disabled, false);

  // Error response
  mock.setFetch(async () => ({ ok: false, status: 502, json: async () => ({ error: 'Fienta down' }) }));
  await fientaBtn.dispatch('click');
  await tick();
  assert.equal(fientaBtn.disabled, false);

  // Disabled state hides button
  const mockOff = buildMockEnv();
  mockOff.setFetch(async (url) => {
    if (url === '/api/admin/me') return { ok: true, status: 200, json: async () => ({ authenticated: true }) };
    return { ok: true, status: 200, json: async () => ({ events: [], venues: [], backups: [], fientaSync: { enabled: false } }) };
  });
  await createAdminApp(mockOff.env).init();
  await tick();
  assert.equal(mockOff.byId.get('btn-fienta-sync')!.hidden, true);
});

test('local LLM models modal displays catalog, empty/offline states, errors, and close cancellation', async () => {
  const tick = () => new Promise<void>((resolve) => setImmediate(resolve));
  const mock = buildMockEnv();
  await createAdminApp(mock.env).init();
  const get = (id: string) => mock.byId.get(id)!;
  const list = get('llm-list');

  const activeModel = {
    name: 'qwen3:30b-a3b',
    sizeBytes: 18_500_000_000,
    family: 'qwen3moe',
    parameterSize: '30.5B',
    quantization: 'Q4_K_M',
    contextLength: 40_960,
    capabilities: ['completion', 'tools'],
    running: true,
    runner: 'ROCm0',
  };
  const embedModel = {
    name: 'nomic-embed-text:latest',
    sizeBytes: 274_000_000,
    family: '',
    parameterSize: '',
    quantization: '',
    contextLength: 1_048_576,
    capabilities: [],
    running: false,
    runner: '',
  };
  const bareModel = {
    name: 'custom-local',
    sizeBytes: 0,
    contextLength: null,
    running: false,
  };

  mock.setFetch(async (url) => {
    if (url === '/api/admin/llm-models') {
      return {
        ok: true,
        status: 200,
        json: async () => ({
          available: true,
          totalLocal: 3,
          runningCount: 1,
          totalSizeBytes: 18_774_000_000,
          models: [activeModel, embedModel, bareModel],
        }),
      };
    }
    return { ok: true, status: 200, json: async () => ({}) };
  });

  await get('btn-llm-open').dispatch('click');
  await tick();
  assert.equal(get('llm-modal').open, true);
  assert.equal(get('btn-llm-refresh').disabled, false);
  assert.match(get('llm-summary').textContent, /Установлено · 3 · В памяти · 1 · 17\.5 ГБ/);
  assert.equal(list.hidden, false);
  assert.equal(list.children.length, 3);
  assert.equal(list.querySelector('.member-verified')?.textContent, 'В памяти');
  assert.equal(list.querySelector('.llm-status-idle')?.textContent, 'Установлена');
  assert.equal(list.querySelectorAll('.llm-cap').length, 2);

  // Empty local list
  mock.setFetch(async () => ({
    ok: true,
    status: 200,
    json: async () => ({ available: true, totalLocal: 0, runningCount: 0, totalSizeBytes: 0, models: [] }),
  }));
  await get('btn-llm-refresh').dispatch('click');
  await tick();
  assert.equal(get('llm-summary').textContent, 'Локальные модели не найдены');
  assert.equal(list.hidden, true);

  // Unavailable daemon with explicit error and missing models field
  mock.setFetch(async () => ({
    ok: true,
    status: 200,
    json: async () => ({ available: false, error: 'Daemon offline' }),
  }));
  await get('btn-llm-refresh').dispatch('click');
  await tick();
  assert.equal(get('llm-summary').textContent, 'Daemon offline');

  // Unavailable daemon without error message -> fallback message
  mock.setFetch(async () => ({
    ok: true,
    status: 200,
    json: async () => ({ available: false, models: [] }),
  }));
  await get('btn-llm-refresh').dispatch('click');
  await tick();
  assert.equal(get('llm-summary').textContent, 'Ollama недоступна на сервере.');

  // HTTP error
  mock.setFetch(async () => ({ ok: false, status: 500, json: async () => ({ error: 'Boom' }) }));
  await get('btn-llm-refresh').dispatch('click');
  await tick();
  assert.match(get('llm-summary').textContent, /Не удалось загрузить модели\. Boom/);

  // Close without resetting request increments -> exercises !modal.open guard on resolve/reject
  for (const ok of [true, false]) {
    const pending = Promise.withResolvers<void>();
    mock.setFetch(async () => {
      await pending.promise;
      return { ok, status: ok ? 200 : 503, json: async () => ({ available: true, models: [] }) };
    });
    await get('btn-llm-open').dispatch('click');
    await get('btn-llm-close').dispatch('click');
    assert.equal(get('llm-modal').open, false);
    pending.resolve();
    await tick();
    assert.equal(get('btn-llm-refresh').disabled, false);
    await get('llm-modal').dispatch('close');
  }

  // Full close event increments request -> exercises current !== request guard
  for (const ok of [true, false]) {
    const pending = Promise.withResolvers<void>();
    mock.setFetch(async () => {
      await pending.promise;
      return { ok, status: ok ? 200 : 502, json: async () => ({ available: true, models: [] }) };
    });
    await get('btn-llm-open').dispatch('click');
    await get('btn-llm-close').dispatch('click');
    await get('llm-modal').dispatch('close');
    pending.resolve();
    await tick();
    assert.equal(get('llm-summary').textContent, '');
    assert.equal(list.children.length, 0);
  }
});

test('metrics modal displays KPIs, per-page rows, empty/error states, period switch, and close cancellation', async () => {
  const tick = () => new Promise<void>((resolve) => setImmediate(resolve));
  const mock = buildMockEnv();
  await createAdminApp(mock.env).init();
  const get = (id: string) => mock.byId.get(id)!;
  const kpis = get('metrics-kpis');
  const list = get('metrics-pages');
  const daysSel = get('metrics-days');
  daysSel.value = '30';

  mock.setFetch(async (url) => {
    if (url.startsWith('/api/admin/metrics?days=')) {
      return {
        ok: true,
        status: 200,
        json: async () => ({
          days: Number(new URL(url, 'https://gantclub.ee').searchParams.get('days')),
          totals: {
            pageviews: 42,
            unique_pages: 2,
            ticket_clicks: 5,
            telegram_clicks: 8,
            calendar_clicks: 2,
            map_clicks: 3,
            total_hits: 60,
          },
          pages: [
            {
              path: '/',
              pageviews: 30,
              ticket_clicks: 4,
              telegram_clicks: 6,
              calendar_clicks: 1,
              map_clicks: 2,
              total_hits: 43,
            },
            {
              path: '/about/',
              pageviews: 12,
              ticket_clicks: 1,
              telegram_clicks: 2,
              calendar_clicks: 1,
              map_clicks: 1,
              total_hits: 17,
            },
          ],
        }),
      };
    }
    return { ok: true, status: 200, json: async () => ({}) };
  });

  await get('btn-metrics-open').dispatch('click');
  await tick();
  assert.equal(get('metrics-modal').open, true);
  assert.equal(kpis.hidden, false);
  assert.equal(kpis.children.length, 6);
  assert.equal(list.hidden, false);
  assert.equal(list.children.length, 2);
  assert.match(get('metrics-summary').textContent, /Период: 30 дн\. · всего событий: 60/);

  // Non-empty pages with missing days and total_hits covers fallback display branches
  mock.setFetch(async () => ({
    ok: true,
    status: 200,
    json: async () => ({
      totals: { pageviews: 1 },
      pages: [
        {
          path: '/',
          pageviews: 1,
          ticket_clicks: 0,
          telegram_clicks: 0,
          calendar_clicks: 0,
          map_clicks: 0,
          total_hits: 1,
        },
      ],
    }),
  }));
  await get('btn-metrics-refresh').dispatch('click');
  await tick();
  assert.match(get('metrics-summary').textContent, /Период: 30 дн\. · всего событий: 0/);

  // Period switch with invalid/empty fallback + missing fields
  daysSel.value = '0';
  mock.setFetch(async () => ({ ok: true, status: 200, json: async () => ({}) }));
  await daysSel.dispatch('change');
  await tick();
  assert.equal(list.hidden, true);
  assert.equal(get('metrics-summary').textContent, 'За 30 дн. пока нет событий.');

  // HTTP error
  mock.setFetch(async () => ({ ok: false, status: 500, json: async () => ({ error: 'DB down' }) }));
  await get('btn-metrics-refresh').dispatch('click');
  await tick();
  assert.equal(kpis.hidden, true);
  assert.match(get('metrics-summary').textContent, /Не удалось загрузить метрики\. DB down/);

  // Close guards (!modal.open and current !== request)
  for (const ok of [true, false]) {
    const pending = Promise.withResolvers<void>();
    mock.setFetch(async () => {
      await pending.promise;
      return { ok, status: ok ? 200 : 503, json: async () => ({ days: 30, totals: {}, pages: [] }) };
    });
    await get('btn-metrics-open').dispatch('click');
    await get('btn-metrics-close').dispatch('click');
    pending.resolve();
    await tick();
    await get('metrics-modal').dispatch('close');
  }
  for (const ok of [true, false]) {
    const pending = Promise.withResolvers<void>();
    mock.setFetch(async () => {
      await pending.promise;
      return { ok, status: ok ? 200 : 502, json: async () => ({ days: 30, totals: {}, pages: [] }) };
    });
    await get('btn-metrics-open').dispatch('click');
    await get('btn-metrics-close').dispatch('click');
    await get('metrics-modal').dispatch('close');
    pending.resolve();
    await tick();
    assert.equal(get('metrics-summary').textContent, '');
    assert.equal(list.children.length, 0);
  }
});
