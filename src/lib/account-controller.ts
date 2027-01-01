import {
  memberFields,
  type MemberDirectoryPage,
  type MemberProfile,
  type MemberRole,
  type MemberSession,
  type Provider,
} from './membership.ts';

export type AccountView = 'form' | 'login' | 'code' | 'sent';
export type AccountTab = 'profile' | 'calendar' | 'directory';
export type MemberApiFn = <T>(route: string, data?: object) => Promise<T>;

export interface AccountControllerState {
  profile: MemberProfile;
  account: MemberSession | undefined;
  view: AccountView;
  email: string;
  code: string;
  accessCode: string;
  useAccessCode: boolean;
  message: string;
}

export const MEMBER_FIELD_KEYS = Object.keys(memberFields) as (keyof MemberProfile)[];
export const PROVIDER_NAMES: Record<Provider, string> = {
  google: 'Google (Gmail)',
  facebook: 'Facebook',
  telegram: 'Telegram',
};
export const PROVIDER_KEYS = Object.keys(PROVIDER_NAMES) as Provider[];
export const EMPTY_MEMBER_PROFILE: MemberProfile = {
  name: '',
  phone: '',
  telegram: '',
  email: '',
  occupation: '',
  social: '',
};

export function createEmptyProfile(): MemberProfile {
  return { ...EMPTY_MEMBER_PROFILE };
}

export function isAccountSignedIn(account: MemberSession | undefined, view: AccountView): boolean {
  return Boolean(account && account.profile && view === 'form');
}

export function isAccountAdmin(account: MemberSession | undefined): boolean {
  return Boolean(account && account.profile && !account.provisional && account.role === 'admin');
}

export function sanitizeAccountTab(tab: AccountTab, isAdmin: boolean): AccountTab {
  return !isAdmin && tab === 'directory' ? 'profile' : tab;
}

export async function loadMemberDirectory(
  page: number,
  refresh: boolean,
  api: MemberApiFn,
): Promise<MemberDirectoryPage> {
  return api<MemberDirectoryPage>(`directory?page=${page}${refresh ? '&refresh=1' : ''}`);
}

export async function updateMemberRole(
  email: string,
  role: MemberRole,
  api: MemberApiFn,
): Promise<{ email: string; role: MemberRole }> {
  return api<{ email: string; role: MemberRole }>('role', { email, role });
}

export function hasProfileChanges(
  signedIn: boolean,
  profile: MemberProfile,
  accountProfile: MemberProfile | null | undefined,
): boolean {
  return (
    signedIn &&
    accountProfile !== null &&
    accountProfile !== undefined &&
    MEMBER_FIELD_KEYS.some((key) => profile[key] !== accountProfile[key])
  );
}

export function hasUnsavedCheckoutChanges(
  changed: boolean,
  signedIn: boolean,
  route: string,
  profile: MemberProfile,
): boolean {
  return (
    changed ||
    (!signedIn && route === 'checkout' && MEMBER_FIELD_KEYS.some((key) => profile[key].trim().length > 0))
  );
}

export function resolveAccountTitle(signedIn: boolean, view: AccountView): string {
  if (signedIn) return 'Личный кабинет';
  if (view === 'sent') return 'Заявка отправлена';
  if (view === 'form') return 'Заявка на участие в GANT Club';
  return 'Вход в GANT Club';
}

export function formatTallinnDate(timestamp: number): string {
  return new Date(timestamp * 1000).toLocaleDateString('ru-RU', {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    timeZone: 'Europe/Tallinn',
  });
}

export function formatAccountError(error: unknown): string {
  return error instanceof Error && !(error instanceof TypeError)
    ? error.message
    : 'Не удалось подключиться. Попробуйте ещё раз.';
}

export function parseAuthSearchState(search: string): {
  initialView: AccountView;
  error: string;
  message: string;
} {
  const params = new URLSearchParams(search);
  const auth = params.get('auth');
  return {
    initialView: params.has('auth') || params.has('login') ? 'login' : 'form',
    error: auth === 'failed' ? 'Вход не удался. Попробуйте ещё раз или войдите по email.' : '',
    message: auth === 'cancel' ? 'Вход отменён.' : '',
  };
}

export function resolveSessionState(
  account: MemberSession,
  currentProfile: MemberProfile,
): { profile: MemberProfile; email: string; view: AccountView } | null {
  if (account.profile && !account.codeSentTo && !account.pending) {
    return { profile: { ...account.profile }, email: currentProfile.email, view: 'form' };
  }
  if (account.codeSentTo) {
    return {
      profile: account.profile ? { ...account.profile } : currentProfile,
      email: account.codeSentTo,
      view: 'code',
    };
  }
  if (account.pending) {
    return { profile: currentProfile, email: account.pending.email, view: 'login' };
  }
  return null;
}

export function resolveRetryCodeView(
  profile: MemberProfile,
  account: MemberSession | undefined,
): 'form' | 'login' {
  const hasIdentity = Boolean(profile.phone || (account && account.provisional));
  const hasPending = Boolean(account && account.pending);
  return hasIdentity && !hasPending ? 'form' : 'login';
}

export function createMemberApi(fetchFn: typeof fetch = fetch): MemberApiFn {
  return async <T>(route: string, data?: object): Promise<T> => {
    const response = await fetchFn('/api/member/' + route, {
      method: data ? 'POST' : 'GET',
      cache: 'no-store',
      ...(data ? { headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(data) } : {}),
    });
    const result = (await response.json().catch(() => null)) as (T & { error?: string }) | null;
    if (!result || !response.ok) {
      throw new Error(
        result && typeof result.error === 'string' && result.error
          ? result.error
          : 'Сервис временно недоступен. Попробуйте позже.',
      );
    }
    return result;
  };
}

export async function applyChangeView(
  state: Pick<AccountControllerState, 'account' | 'profile'>,
  next: 'login' | 'form',
  api: MemberApiFn,
) {
  let account = state.account;
  let profile = state.profile;
  if (account && (account.pending || account.codeSentTo)) {
    await api('reset', {});
    account = { ...account, pending: null, codeSentTo: '' };
  }
  if (account && account.provisional && account.profile) {
    profile = { ...account.profile };
  }
  return {
    account,
    profile,
    view: next as AccountView,
    code: '',
    accessCode: '',
    useAccessCode: !(account && account.emailEnabled),
    email: profile.email,
  };
}

export async function submitAccountForm(
  state: AccountControllerState,
  api: MemberApiFn,
  reloadSession: () => Promise<void>,
  onPatch: (patch: Partial<AccountControllerState>) => void,
): Promise<void> {
  const account = state.account!;
  if (isAccountSignedIn(account, state.view)) {
    const saved = await api<{ profile: MemberProfile }>('profile', state.profile);
    onPatch({
      account: { ...account, profile: saved.profile },
      profile: { ...saved.profile },
      message: 'Анкета сохранена.',
    });
  } else if (state.view === 'code') {
    await api('email/verify', { code: state.code });
    onPatch({ code: '' });
    await reloadSession();
    onPatch({ message: 'Почта подтверждена.' });
  } else if (state.view === 'form' && !account.emailEnabled) {
    const result = await api<{ accessCode: string | null }>('apply', state.profile);
    onPatch({ email: state.profile.email });
    if (!result.accessCode) {
      onPatch({ view: 'login', useAccessCode: true });
      throw new Error('Для этого адреса уже есть заявка. Используйте личный код или свяжитесь с клубом.');
    }
    onPatch({ accessCode: result.accessCode, profile: createEmptyProfile(), view: 'sent' });
  } else if (state.view === 'sent' || ((!account.emailEnabled || state.useAccessCode) && !account.pending)) {
    await api('application/login', { email: state.email, accessCode: state.accessCode });
    onPatch({ accessCode: '' });
    await reloadSession();
  } else {
    const email = state.view === 'form' ? state.profile.email : state.email;
    if (state.view === 'form') onPatch({ email });
    await api('email/start', { email, ...(state.view === 'form' ? { profile: state.profile } : {}) });
    onPatch({ account: { ...account, codeSentTo: email }, view: 'code' });
  }
}

export async function navigateAccountRoute(
  state: Pick<AccountControllerState, 'account' | 'profile' | 'view' | 'email' | 'accessCode'>,
  route: string,
  deps: {
    api: MemberApiFn;
    confirm: (msg: string) => boolean;
    assignUrl: (url: string) => void;
  },
): Promise<void> {
  const signedIn = isAccountSignedIn(state.account, state.view);
  const changed = hasProfileChanges(signedIn, state.profile, state.account?.profile);
  if (
    hasUnsavedCheckoutChanges(changed, signedIn, route, state.profile) &&
    !deps.confirm('В анкете остались несохранённые изменения. Продолжить без сохранения?')
  ) {
    return;
  }
  // Sign in first so the payment link uses the address saved with this application.
  if (state.view === 'sent' && route === 'checkout') {
    await deps.api('application/login', { email: state.email, accessCode: state.accessCode });
  }
  const { url } = await deps.api<{ url: string }>(route, {});
  deps.assignUrl(url);
}

export async function confirmAccountAddress(
  state: Pick<AccountControllerState, 'account' | 'profile' | 'view'>,
  api: MemberApiFn,
): Promise<{ email: string; account: MemberSession; view: AccountView }> {
  const account = state.account!;
  if (hasProfileChanges(isAccountSignedIn(account, state.view), state.profile, account.profile)) {
    throw new Error('Сначала сохраните изменения анкеты.');
  }
  const email = state.profile.email;
  await api('email/start', { email });
  return {
    email,
    account: { ...account, codeSentTo: email },
    view: 'code',
  };
}

export async function refreshAccountPayment(
  profileEmail: string,
  api: MemberApiFn,
): Promise<{ account: MemberSession; message: string }> {
  const latest = await api<MemberSession>('refresh', {});
  if (latest.profile?.email !== profileEmail) throw new Error('Войдите в кабинет ещё раз.');
  let message = '';
  if (!latest.billingError) {
    message =
      latest.subscription?.status === 'active'
        ? 'Карта активна.'
        : 'Пока нет подтверждённой оплаты за текущий период. Если уже оплатили, проверьте email в заказе и повторите проверку позже.';
  }
  return { account: latest, message };
}

export async function logoutAccount(
  changed: boolean,
  deps: {
    api: MemberApiFn;
    confirm: (msg: string) => boolean;
    replaceUrl: (url: string) => void;
  },
): Promise<void> {
  if (changed && !deps.confirm('Выйти без сохранения изменений в анкете?')) return;
  await deps.api('logout', {});
  deps.replaceUrl('/account/');
}
