import assert from 'node:assert/strict';
import test from 'node:test';
import {
  applyChangeView,
  confirmAccountAddress,
  createEmptyProfile,
  createMemberApi,
  formatAccountError,
  formatTallinnDate,
  hasProfileChanges,
  hasUnsavedCheckoutChanges,
  isAccountAdmin,
  isAccountSignedIn,
  loadMemberDirectory,
  logoutAccount,
  navigateAccountRoute,
  parseAuthSearchState,
  refreshAccountPayment,
  resolveAccountTitle,
  resolveRetryCodeView,
  resolveSessionState,
  sanitizeAccountTab,
  submitAccountForm,
  updateMemberRole,
  type AccountControllerState,
} from '../src/lib/account-controller.ts';
import type { MemberProfile, MemberSession } from '../src/lib/membership.ts';

function makeProfile(overrides: Partial<MemberProfile> = {}): MemberProfile {
  return {
    name: 'Ирина Волкова',
    phone: '+372 555 1111',
    telegram: '@irina',
    email: 'irina@example.com',
    occupation: 'Дизайнер',
    social: 'https://instagram.com/irina',
    ...overrides,
  };
}

function makeSession(overrides: Partial<MemberSession> = {}): MemberSession {
  return {
    providers: ['google', 'facebook'],
    emailEnabled: true,
    billingEnabled: true,
    billingError: false,
    billingSync: true,
    profile: null,
    provisional: false,
    pending: null,
    codeSentTo: '',
    subscription: null,
    ...overrides,
  };
}

test('account-controller pure helpers cover titles, diffs, auth query, session states, and error formatting', () => {
  const empty = createEmptyProfile();
  assert.deepEqual(empty, { name: '', phone: '', telegram: '', email: '', occupation: '', social: '' });

  const profile = makeProfile();
  const signedInSession = makeSession({ profile });
  assert.equal(isAccountSignedIn(undefined, 'form'), false);
  assert.equal(isAccountSignedIn(makeSession({ profile: null }), 'form'), false);
  assert.equal(isAccountSignedIn(signedInSession, 'login'), false);
  assert.equal(isAccountSignedIn(signedInSession, 'form'), true);

  assert.equal(hasProfileChanges(false, profile, profile), false);
  assert.equal(hasProfileChanges(true, profile, null), false);
  assert.equal(hasProfileChanges(true, profile, undefined), false);
  assert.equal(hasProfileChanges(true, profile, { ...profile }), false);
  assert.equal(hasProfileChanges(true, makeProfile({ name: 'Новое имя' }), profile), true);

  assert.equal(hasUnsavedCheckoutChanges(true, false, 'auth/google', empty), true);
  assert.equal(hasUnsavedCheckoutChanges(false, true, 'checkout', profile), false);
  assert.equal(hasUnsavedCheckoutChanges(false, false, 'auth/google', profile), false);
  assert.equal(hasUnsavedCheckoutChanges(false, false, 'checkout', empty), false);
  assert.equal(hasUnsavedCheckoutChanges(false, false, 'checkout', makeProfile({ name: 'Анна', phone: '', telegram: '', email: '', occupation: '', social: '' })), true);

  assert.equal(resolveAccountTitle(true, 'form'), 'Личный кабинет');
  assert.equal(resolveAccountTitle(false, 'sent'), 'Заявка отправлена');
  assert.equal(resolveAccountTitle(false, 'form'), 'Заявка на участие в GANT Club');
  assert.equal(resolveAccountTitle(false, 'login'), 'Вход в GANT Club');
  assert.equal(resolveAccountTitle(false, 'code'), 'Вход в GANT Club');

  assert.match(formatTallinnDate(1797724800), /2026/);
  assert.equal(formatAccountError(new Error('Ошибка сервера')), 'Ошибка сервера');
  assert.equal(formatAccountError(new TypeError('Failed to fetch')), 'Не удалось подключиться. Попробуйте ещё раз.');
  assert.equal(formatAccountError('raw-error'), 'Не удалось подключиться. Попробуйте ещё раз.');

  assert.deepEqual(parseAuthSearchState(''), { initialView: 'form', error: '', message: '' });
  assert.deepEqual(parseAuthSearchState('?login=1'), { initialView: 'login', error: '', message: '' });
  assert.deepEqual(parseAuthSearchState('?auth=failed'), {
    initialView: 'login',
    error: 'Вход не удался. Попробуйте ещё раз или войдите по email.',
    message: '',
  });
  assert.deepEqual(parseAuthSearchState('?auth=cancel'), {
    initialView: 'login',
    error: '',
    message: 'Вход отменён.',
  });

  assert.deepEqual(resolveSessionState(makeSession({ profile }), empty), {
    profile,
    email: '',
    view: 'form',
  });
  assert.deepEqual(resolveSessionState(makeSession({ codeSentTo: 'c@example.com' }), empty), {
    profile: empty,
    email: 'c@example.com',
    view: 'code',
  });
  assert.deepEqual(resolveSessionState(makeSession({ profile, codeSentTo: 'c@example.com' }), empty), {
    profile,
    email: 'c@example.com',
    view: 'code',
  });
  assert.deepEqual(
    resolveSessionState(makeSession({ pending: { provider: 'google', name: 'G', email: 'g@example.com' } }), empty),
    { profile: empty, email: 'g@example.com', view: 'login' },
  );
  assert.equal(resolveSessionState(makeSession(), empty), null);

  assert.equal(resolveRetryCodeView(empty, undefined), 'login');
  assert.equal(resolveRetryCodeView(empty, makeSession({ provisional: true })), 'form');
  assert.equal(resolveRetryCodeView(makeProfile(), makeSession()), 'form');
  assert.equal(
    resolveRetryCodeView(makeProfile(), makeSession({ provisional: true, pending: { provider: 'google', name: 'G', email: 'g@example.com' } })),
    'login',
  );
});

test('createMemberApi covers GET, POST, JSON errors, malformed payloads, and default global fetch', async (t) => {
  const calls: Array<{ url: string; init?: RequestInit }> = [];
  const api = createMemberApi(async (input, init) => {
    calls.push({ url: String(input), init });
    if (String(input).endsWith('/session')) {
      return new Response(JSON.stringify({ ok: true }), { status: 200 });
    }
    if (String(input).endsWith('/bad-json')) {
      return new Response('not-json', { status: 200 });
    }
    if (String(input).endsWith('/api-err')) {
      return new Response(JSON.stringify({ error: 'Своя ошибка' }), { status: 400 });
    }
    if (String(input).endsWith('/empty-err')) {
      return new Response(JSON.stringify({}), { status: 500 });
    }
    return new Response(JSON.stringify({ saved: true }), { status: 200 });
  });

  assert.deepEqual(await api('session'), { ok: true });
  assert.equal(calls[0].init?.method, 'GET');

  assert.deepEqual(await api('profile', { name: 'A' }), { saved: true });
  assert.equal(calls[1].init?.method, 'POST');
  assert.equal(calls[1].init?.body, JSON.stringify({ name: 'A' }));

  await assert.rejects(() => api('bad-json'), /Сервис временно недоступен/);
  await assert.rejects(() => api('api-err'), /Своя ошибка/);
  await assert.rejects(() => api('empty-err'), /Сервис временно недоступен/);

  const origFetch = globalThis.fetch;
  t.after(() => {
    globalThis.fetch = origFetch;
  });
  globalThis.fetch = (async () => new Response(JSON.stringify({ ping: 1 }), { status: 200 })) as typeof fetch;
  const defaultApi = createMemberApi();
  assert.deepEqual(await defaultApi('session'), { ping: 1 });
});

test('account-controller async workflows cover changeView, submit branches, navigation, address confirm, payment refresh, and logout', async () => {
  const calls: Array<{ route: string; data?: object }> = [];
  let apiMode: 'normal' | 'dup-apply' | 'billing-err' | 'billing-active' | 'billing-pending' | 'email-mismatch' = 'normal';
  const api = (async <T>(route: string, data?: object): Promise<T> => {
    calls.push({ route, data });
    if (route === 'profile') return { profile: { ...makeProfile(), ...(data as Partial<MemberProfile>) } } as T;
    if (route === 'apply') return { accessCode: apiMode === 'dup-apply' ? null : 'CODE-123' } as T;
    if (route === 'checkout' || route === 'auth/google') return { url: `https://example.com/${route}` } as T;
    if (route === 'refresh') {
      if (apiMode === 'email-mismatch') return makeSession({ profile: makeProfile({ email: 'other@example.com' }) }) as T;
      if (apiMode === 'billing-err') return makeSession({ profile: makeProfile(), billingError: true }) as T;
      if (apiMode === 'billing-active') return makeSession({ profile: makeProfile(), subscription: { status: 'active', periodEnd: 1799999999, canRenew: false } }) as T;
      return makeSession({ profile: makeProfile(), subscription: null }) as T;
    }
    return {} as T;
  }) as ReturnType<typeof createMemberApi>;

  // applyChangeView branches: pending/codeSentTo reset + provisional copy + plain switch without account
  const resetPatch = await applyChangeView(
    {
      account: makeSession({
        provisional: true,
        profile: makeProfile({ email: 'prov@example.com' }),
        pending: { provider: 'google', name: 'G', email: 'prov@example.com' },
      }),
      profile: createEmptyProfile(),
    },
    'form',
    api,
  );
  assert.equal(resetPatch.email, 'prov@example.com');
  assert.equal(resetPatch.account?.pending, null);
  assert.equal(resetPatch.useAccessCode, false);

  const codeResetPatch = await applyChangeView(
    {
      account: makeSession({ codeSentTo: 'c@example.com', emailEnabled: false }),
      profile: makeProfile({ email: 'u@example.com' }),
    },
    'login',
    api,
  );
  assert.equal(codeResetPatch.account?.codeSentTo, '');
  assert.equal(codeResetPatch.useAccessCode, true);

  const noAccountPatch = await applyChangeView({ account: undefined, profile: createEmptyProfile() }, 'login', api);
  assert.equal(noAccountPatch.view, 'login');
  assert.equal(noAccountPatch.useAccessCode, true);

  // submitAccountForm: all 5 paths
  const makeState = (over: Partial<AccountControllerState>): AccountControllerState => ({
    profile: makeProfile(),
    account: makeSession(),
    view: 'form',
    email: 'irina@example.com',
    code: '123456',
    accessCode: 'CODE-1',
    useAccessCode: false,
    message: '',
    ...over,
  });
  let patches: Partial<AccountControllerState> = {};
  const recordPatch = (p: Partial<AccountControllerState>) => {
    patches = { ...patches, ...p };
  };
  let reloads = 0;
  const reload = async () => { reloads += 1; };

  // 1) signedIn save profile
  await submitAccountForm(makeState({ account: makeSession({ profile: makeProfile() }) }), api, reload, recordPatch);
  assert.equal(patches.message, 'Анкета сохранена.');

  // 2) code verify
  await submitAccountForm(makeState({ view: 'code' }), api, reload, recordPatch);
  assert.equal(patches.code, '');
  assert.equal(reloads, 1);
  assert.equal(patches.message, 'Почта подтверждена.');

  // 3a) email disabled apply success
  await submitAccountForm(makeState({ account: makeSession({ emailEnabled: false }), view: 'form' }), api, reload, recordPatch);
  assert.equal(patches.view, 'sent');
  assert.equal(patches.accessCode, 'CODE-123');

  // 3b) email disabled duplicate apply throws & switches view
  apiMode = 'dup-apply';
  await assert.rejects(
    () => submitAccountForm(makeState({ account: makeSession({ emailEnabled: false }), view: 'form' }), api, reload, recordPatch),
    /уже есть заявка/,
  );
  assert.equal(patches.view, 'login');
  assert.equal(patches.useAccessCode, true);
  apiMode = 'normal';

  // 4) application/login (sent OR useAccessCode)
  await submitAccountForm(makeState({ view: 'sent' }), api, reload, recordPatch);
  assert.equal(patches.accessCode, '');
  assert.equal(reloads, 2);

  await submitAccountForm(makeState({ view: 'login', useAccessCode: true }), api, reload, recordPatch);
  assert.equal(reloads, 3);

  // 5) email/start from form AND from login
  await submitAccountForm(makeState({ view: 'form' }), api, reload, recordPatch);
  assert.equal(patches.email, 'irina@example.com');
  assert.equal(patches.account?.codeSentTo, 'irina@example.com');
  assert.equal(patches.view, 'code');

  await submitAccountForm(
    makeState({ view: 'login', email: 'login@example.com', account: makeSession({ emailEnabled: true, pending: { provider: 'facebook', name: 'F', email: 'login@example.com' } }) }),
    api,
    reload,
    recordPatch,
  );
  assert.equal(patches.view, 'code');

  // navigateAccountRoute: confirm cancel, confirm proceed, sent + checkout login, auth redirect
  const assigned: string[] = [];
  await navigateAccountRoute(
    { account: makeSession({ profile: makeProfile() }), profile: makeProfile({ name: 'Changed' }), view: 'form', email: '', accessCode: '' },
    'checkout',
    { api, confirm: () => false, assignUrl: u => assigned.push(u) },
  );
  assert.equal(assigned.length, 0);

  await navigateAccountRoute(
    { account: undefined, profile: createEmptyProfile(), view: 'sent', email: 'u@example.com', accessCode: 'C1' },
    'checkout',
    { api, confirm: () => true, assignUrl: u => assigned.push(u) },
  );
  assert.deepEqual(assigned, ['https://example.com/checkout']);
  assert.ok(calls.some(c => c.route === 'application/login'));

  await navigateAccountRoute(
    { account: makeSession(), profile: createEmptyProfile(), view: 'login', email: '', accessCode: '' },
    'auth/google',
    { api, confirm: () => true, assignUrl: u => assigned.push(u) },
  );
  assert.equal(assigned.at(-1), 'https://example.com/auth/google');

  // confirmAccountAddress: dirty throws, clean sends email/start
  await assert.rejects(
    () => confirmAccountAddress({ account: makeSession({ profile: makeProfile() }), profile: makeProfile({ name: 'New' }), view: 'form' }, api),
    /Сначала сохраните/,
  );
  const confirmed = await confirmAccountAddress({ account: makeSession({ profile: makeProfile() }), profile: makeProfile(), view: 'form' }, api);
  assert.equal(confirmed.view, 'code');
  assert.equal(confirmed.account.codeSentTo, 'irina@example.com');

  // refreshAccountPayment: mismatch, billingError, active, pending
  apiMode = 'email-mismatch';
  await assert.rejects(() => refreshAccountPayment('irina@example.com', api), /Войдите в кабинет/);

  apiMode = 'billing-err';
  assert.equal((await refreshAccountPayment('irina@example.com', api)).message, '');

  apiMode = 'billing-active';
  assert.equal((await refreshAccountPayment('irina@example.com', api)).message, 'Карта активна.');

  apiMode = 'billing-pending';
  assert.match((await refreshAccountPayment('irina@example.com', api)).message, /Пока нет подтверждённой оплаты/);

  // logoutAccount: changed + cancel, changed + accept, unchanged
  const replaced: string[] = [];
  await logoutAccount(true, { api, confirm: () => false, replaceUrl: u => replaced.push(u) });
  assert.equal(replaced.length, 0);
  await logoutAccount(true, { api, confirm: () => true, replaceUrl: u => replaced.push(u) });
  assert.deepEqual(replaced, ['/account/']);
  await logoutAccount(false, { api, confirm: () => false, replaceUrl: u => replaced.push(u) });
  assert.deepEqual(replaced, ['/account/', '/account/']);
});

test('account-controller admin role and member directory helpers cover all branches', async () => {
  const profile = makeProfile();
  assert.equal(isAccountAdmin(undefined), false);
  assert.equal(isAccountAdmin(makeSession({ profile: null, role: 'admin' })), false);
  assert.equal(isAccountAdmin(makeSession({ profile, provisional: true, role: 'admin' })), false);
  assert.equal(isAccountAdmin(makeSession({ profile, role: 'member' })), false);
  assert.equal(isAccountAdmin(makeSession({ profile, role: 'admin' })), true);
  assert.equal(sanitizeAccountTab('directory', false), 'profile');
  assert.equal(sanitizeAccountTab('calendar', false), 'calendar');
  assert.equal(sanitizeAccountTab('directory', true), 'directory');
  assert.equal(sanitizeAccountTab('profile', true), 'profile');

  const requested: Array<{ route: string; data?: object }> = [];
  const dirApi = async <T>(route: string, data?: object): Promise<T> => {
    requested.push({ route, data });
    if (route.startsWith('directory')) {
      return { page: 1, pages: 1, total: 1, billingSync: true, billingError: false, members: [] } as T;
    }
    return { email: 'user@example.com', role: 'admin' } as T;
  };

  await loadMemberDirectory(1, false, dirApi);
  await loadMemberDirectory(2, true, dirApi);
  const roleResp = await updateMemberRole('user@example.com', 'admin', dirApi);

  assert.deepEqual(requested, [
    { route: 'directory?page=1', data: undefined },
    { route: 'directory?page=2&refresh=1', data: undefined },
    { route: 'role', data: { email: 'user@example.com', role: 'admin' } },
  ]);
  assert.deepEqual(roleResp, { email: 'user@example.com', role: 'admin' });
});
