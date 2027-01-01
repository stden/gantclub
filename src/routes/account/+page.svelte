<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowRight, CalendarPlus, Check, ChevronLeft, Copy, LogOut, LockKeyhole, Send } from '@lucide/svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import { buildCalendarSubscriptionLinks } from '../../lib/calendar';
  import {
    applyChangeView,
    confirmAccountAddress,
    createEmptyProfile,
    createMemberApi,
    formatAccountError,
    formatTallinnDate,
    hasProfileChanges,
    isAccountAdmin,
    isAccountSignedIn,
    loadMemberDirectory,
    logoutAccount,
    MEMBER_FIELD_KEYS as fields,
    navigateAccountRoute,
    parseAuthSearchState,
    PROVIDER_KEYS as providers,
    PROVIDER_NAMES as names,
    refreshAccountPayment,
    resolveAccountTitle,
    resolveRetryCodeView,
    resolveSessionState,
    sanitizeAccountTab,
    submitAccountForm,
    updateMemberRole,
    type AccountControllerState,
    type AccountTab,
    type AccountView,
  } from '../../lib/account-controller';
  import { contactEmail } from '../../lib/events';
  import {
    clubPlan,
    memberFields,
    type MemberDirectoryPage,
    type MemberRole,
    type MemberSession,
  } from '../../lib/membership';
  import './account.css';

  const api = createMemberApi(fetch);
  const calendarLinks = buildCalendarSubscriptionLinks();
  let profile = $state(createEmptyProfile());
  let account = $state<MemberSession>();
  let view = $state<AccountView>('form');
  let email = $state('');
  let code = $state('');
  let accessCode = $state('');
  let useAccessCode = $state(false);
  let busy = $state(false);
  let error = $state('');
  let message = $state('');
  let sub = $derived(account?.subscription);
  let signedIn = $derived(isAccountSignedIn(account, view));
  let isAdmin = $derived(isAccountAdmin(account));
  let changed = $derived(hasProfileChanges(signedIn, profile, account?.profile));
  let title = $derived(resolveAccountTitle(signedIn, view));
  let activeTab = $state<AccountTab>('profile');
  let directory = $state<MemberDirectoryPage | null>(null);
  let directoryLoading = $state(false);

  async function run(work: () => Promise<void>) {
    if (busy) return;
    busy = true;
    error = message = '';
    try { await work(); }
    catch (e) { error = formatAccountError(e); }
    finally { busy = false; }
  }

  async function load() {
    account = await api<MemberSession>('session');
    const resolved = resolveSessionState(account, profile);
    if (resolved) {
      profile = resolved.profile;
      email = resolved.email;
      view = resolved.view;
    }
    const admin = isAccountAdmin(account);
    activeTab = sanitizeAccountTab(activeTab, admin);
    if (!admin) {
      directory = null;
    }
  }

  function copyCalendarFeedUrl() {
    void run(async () => {
      await navigator.clipboard.writeText(calendarLinks.httpsUrl);
      message = 'Ссылка на календарь скопирована.';
    });
  }

  async function openDirectory(page = 1, refresh = false) {
    activeTab = 'directory';
    directoryLoading = true;
    error = message = '';
    try {
      directory = await loadMemberDirectory(page, refresh, api);
    } catch (e) {
      error = formatAccountError(e);
    } finally {
      directoryLoading = false;
    }
  }

  function changeMemberRole(targetEmail: string, nextRole: MemberRole) {
    void run(async () => {
      const updated = await updateMemberRole(targetEmail, nextRole, api);
      if (directory) {
        directory = {
          ...directory,
          members: directory.members.map(m =>
            m.email === updated.email ? { ...m, role: updated.role } : m,
          ),
        };
      }
      message = updated.role === 'admin'
        ? `Пользователю ${updated.email} назначена роль администратора.`
        : `У пользователя ${updated.email} снята роль администратора.`;
    });
  }

  function safeSocialHref(value: string): string | null {
    try {
      const u = new URL(value);
      return u.protocol === 'https:' || u.protocol === 'http:' ? u.href : null;
    } catch {
      return null;
    }
  }

  onMount(() => {
    const authState = parseAuthSearchState(location.search);
    view = authState.initialView;
    void run(async () => {
      await load();
      if (authState.error) error = authState.error;
      if (authState.message) message = authState.message;
    });
    // Refresh a cached page after returning from an external checkout or sign-in.
    const restore = (event: PageTransitionEvent) => { if (event.persisted) location.reload(); };
    window.addEventListener('pageshow', restore);
    return () => window.removeEventListener('pageshow', restore);
  });

  function applyPatch(patch: Partial<AccountControllerState>) {
    if (patch.account !== undefined) account = patch.account;
    if (patch.profile !== undefined) profile = patch.profile;
    if (patch.view !== undefined) view = patch.view;
    if (patch.email !== undefined) email = patch.email;
    if (patch.code !== undefined) code = patch.code;
    if (patch.accessCode !== undefined) accessCode = patch.accessCode;
    if (patch.useAccessCode !== undefined) useAccessCode = patch.useAccessCode;
    if (patch.message !== undefined) message = patch.message;
  }

  function changeView(next: 'login' | 'form') {
    void run(async () => {
      applyPatch(await applyChangeView({ account, profile }, next, api));
    });
  }

  function requestAnotherCode() {
    // Preserve the social identity until the user explicitly leaves the linking flow.
    code = error = message = '';
    view = resolveRetryCodeView(profile, account);
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void run(() => submitAccountForm(
      { profile, account, view, email, code, accessCode, useAccessCode, message },
      api,
      load,
      applyPatch,
    ));
  }

  function go(route: string) {
    void run(() => navigateAccountRoute(
      { account, profile, view, email, accessCode },
      route,
      {
        api,
        confirm: msg => confirm(msg),
        assignUrl: url => window.location.assign(url),
      },
    ));
  }

  function confirmAddress() {
    void run(async () => {
      applyPatch(await confirmAccountAddress({ account, profile, view }, api));
    });
  }

  function refreshPayment() {
    void run(async () => {
      const refreshed = await refreshAccountPayment(profile.email, api);
      account = refreshed.account;
      if (refreshed.message) message = refreshed.message;
    });
  }

  function logout() {
    void run(() => logoutAccount(changed, {
      api,
      confirm: msg => confirm(msg),
      replaceUrl: url => window.location.replace(url),
    }));
  }

  function formatDate(timestamp: number) {
    return formatTallinnDate(timestamp);
  }
</script>

<PageMeta title="Анкета и подписка — GANT Club" description="Заявка на участие в GANT Club в Таллинне. Вход в кабинет участника и управление подпиской." path="/account/" />
<svelte:head><meta name="robots" content="noindex, nofollow" /></svelte:head>

<section class="shell membership" aria-labelledby="member-heading">
  <div class="member-panel">
    <div class="member-intro">
      <h1 id="member-heading">{title}</h1>
      {#if signedIn && isAdmin}
        <p class="member-role-badge">Администратор клуба</p>
      {/if}
      {#if signedIn}
        <p>{account?.profile?.email}</p>
      {:else if view === 'form'}
        <p>Расскажите о себе и о том, чем занимаетесь. Анкету получат организаторы дискуссионного клуба в Таллинне.</p>
      {:else if view === 'sent'}
        <p>Спасибо за интерес к клубу! Организаторы получили вашу анкету.</p>
      {:else}
        <p>В кабинете можно изменить анкету и продлить клубную карту через Fienta.</p>
      {/if}
    </div>

    <div class="member-billing" aria-live="polite">
      <p class="member-price"><strong>{clubPlan.amount / 100} €</strong> за год</p>
      {#if sub?.status === 'active'}
        <p>{`Карта действует до ${formatDate(sub.periodEnd)}.`}</p>
        {#if !sub.canRenew}<p>Продлить можно за 7 дней до окончания срока.</p>{/if}
      {:else if sub?.status === 'expired'}
        <p>{`Срок действия карты истёк ${formatDate(sub.periodEnd)}.`}</p>
      {/if}
      <p>Клубная карта на 12 месяцев: посещение всех мероприятий GANT Club, включая вечеринки. Приоритетная посадка на встречах клуба. Без автоматических списаний.</p>
      {#if account?.billingError}
        <p class="billing-note">Не удалось проверить данные Fienta. Попробуйте позже.</p>
      {:else if account?.billingEnabled}
        {#if (!sub || sub.canRenew) && view === 'form'}
          <button type="button" class="button gold" disabled={busy} onclick={() => go('checkout')}>
            {sub ? 'Продлить' : 'Оплатить'} на Fienta <ArrowRight size={18} />
          </button>
          {#if signedIn}
            <small><LockKeyhole size={14} /> Передадим в Fienta ваш email для оплаты.</small>
          {:else}
            <small>При покупке укажите тот же email, что и в анкете.</small>
          {/if}
        {/if}
        {#if signedIn && !account.billingSync}
          <p>Подтверждение покупки придёт на почту от Fienta.</p>
        {/if}
      {:else if account}
        <p class="billing-note">Оплата через Fienta пока недоступна.</p>
      {/if}
      {#if signedIn && account?.provisional && account.emailEnabled}
        <button type="button" class="plain" disabled={busy} onclick={confirmAddress}>Подтвердить email <ArrowRight size={16} /></button>
      {:else if signedIn && account?.billingSync && !account.provisional}
        <button type="button" class="plain" disabled={busy} onclick={refreshPayment}>Проверить оплату</button>
      {/if}
    </div>
  </div>

  <div class="member-body">
    <noscript>Для отправки анкеты включите JavaScript в браузере.</noscript>
    {#if !account && error}
      <button class="button button-outline" disabled={busy} onclick={() => run(load)}>Повторить загрузку</button>
    {:else if view === 'form'}
      {#if !signedIn && account?.providers.includes('google')}
        <div class="member-quick-auth">
          <button type="button" class="button button-outline member-google-btn" disabled={busy} onclick={() => go('auth/google')}>
            Зарегистрироваться через Google (Gmail) <ArrowRight size={17} aria-hidden="true" />
          </button>
          <p class="member-hint">Быстрая регистрация с аккаунтом Gmail — имя и email подставятся автоматически.</p>
          <p class="member-divider" aria-hidden="true"><span>или заполните анкету вручную</span></p>
        </div>
      {/if}
      {#if signedIn}
        <div class="member-tabs" role="tablist" aria-label="Разделы кабинета">
          <button
            type="button"
            role="tab"
            class={activeTab === 'profile' ? 'is-active' : undefined}
            aria-selected={activeTab === 'profile'}
            onclick={() => { activeTab = 'profile'; error = message = ''; }}
          >
            Моя анкета
          </button>
          <button
            type="button"
            role="tab"
            class={activeTab === 'calendar' ? 'is-active' : undefined}
            aria-selected={activeTab === 'calendar'}
            onclick={() => { activeTab = 'calendar'; error = message = ''; }}
          >
            Мой календарь
          </button>
          {#if isAdmin}
            <button
              type="button"
              role="tab"
              class={activeTab === 'directory' ? 'is-active' : undefined}
              aria-selected={activeTab === 'directory'}
              onclick={() => { void openDirectory(directory?.page ?? 1, false); }}
            >
              Участники клуба
            </button>
          {/if}
        </div>
      {/if}
      {#if signedIn && isAdmin && activeTab === 'directory'}
        <div class="member-directory" role="tabpanel" aria-label="Список участников клуба">
          <div class="member-top">
            <h2>Участники клуба</h2>
            <div class="member-dir-actions">
              <button type="button" class="button button-outline" disabled={busy || directoryLoading} onclick={() => { void openDirectory(directory?.page ?? 1, true); }}>
                Обновить
              </button>
              <button type="button" class="plain" disabled={busy} onclick={logout}><LogOut size={16} /> Выйти</button>
            </div>
          </div>
          {#if directoryLoading && !directory}
            <p class="member-hint" role="status">Загружаем список участников…</p>
          {:else if directory}
            <p class="member-hint" role="status">
              Всего участников и заявок: <strong>{directory.total}</strong>
              {#if directory.billingError} · Не удалось обновить статусы оплат Fienta.{/if}
            </p>
            {#if directory.members.length === 0}
              <p class="member-hint">Анкет пока нет.</p>
            {:else}
              <ul class="member-dir-list">
                {#each directory.members as item (item.email + ':' + (item.verified ? 'v' : 'a'))}
                  {@const socialUrl = safeSocialHref(item.social)}
                  <li class="member-dir-card">
                    <div class="member-dir-head">
                      <strong>{item.name || 'Без имени'}</strong>
                      <div class="member-dir-badges">
                        <span class="member-badge" class:is-admin={item.role === 'admin'}>
                          {item.role === 'admin' ? 'Администратор' : 'Участник'}
                        </span>
                        <span class="member-badge" class:is-verified={item.verified}>
                          {item.verified ? 'Подтверждён' : 'Заявка'}
                        </span>
                        {#if item.status === 'active' && item.periodEnd}
                          <span class="member-badge is-active-sub">{`Карта до ${formatDate(item.periodEnd)}`}</span>
                        {:else if item.status === 'expired' && item.periodEnd}
                          <span class="member-badge">{`Истекла ${formatDate(item.periodEnd)}`}</span>
                        {:else}
                          <span class="member-badge">Нет подписки</span>
                        {/if}
                      </div>
                    </div>
                    <dl class="member-dir-meta">
                      <div><dt>Email</dt><dd><a href={'mailto:' + item.email}>{item.email}</a></dd></div>
                      {#if item.phone}<div><dt>Телефон</dt><dd><a href={'tel:' + item.phone.replace(/\s+/g, '')}>{item.phone}</a></dd></div>{/if}
                      {#if item.telegram}<div><dt>Telegram</dt><dd>{item.telegram}</dd></div>{/if}
                      {#if item.occupation}<div><dt>Деятельность</dt><dd>{item.occupation}</dd></div>{/if}
                      {#if socialUrl}<div><dt>Соцсети</dt><dd><a href={socialUrl} target="_blank" rel="noopener noreferrer">{item.social}</a></dd></div>{/if}
                    </dl>
                    {#if item.verified && item.email !== account?.profile?.email}
                      <div class="member-dir-footer">
                        <button
                          type="button"
                          class="button button-outline member-role-btn"
                          disabled={busy || directoryLoading}
                          onclick={() => changeMemberRole(item.email, item.role === 'admin' ? 'member' : 'admin')}
                        >
                          {item.role === 'admin' ? 'Снять админа' : 'Сделать админом'}
                        </button>
                      </div>
                    {/if}
                  </li>
                {/each}
              </ul>
            {/if}
            {#if directory.pages > 1}
              <div class="member-dir-pages">
                <button type="button" class="button button-outline" disabled={directoryLoading || directory.page <= 1} onclick={() => { void openDirectory(directory!.page - 1, false); }}>
                  Назад
                </button>
                <span class="member-hint">{`Стр. ${directory.page} из ${directory.pages}`}</span>
                <button type="button" class="button button-outline" disabled={directoryLoading || directory.page >= directory.pages} onclick={() => { void openDirectory(directory!.page + 1, false); }}>
                  Далее
                </button>
              </div>
            {/if}
          {/if}
        </div>
      {:else if signedIn && activeTab === 'calendar'}
        <div class="member-calendar" role="tabpanel" aria-label="Подключение личного календаря">
          <div class="member-top">
            <h2>Мой календарь</h2>
            <button type="button" class="plain" disabled={busy} onclick={logout}><LogOut size={16} /> Выйти</button>
          </div>
          <p class="member-calendar-lead">
            Подключите живую ленту встреч GANT Club в свой личный календарь — новые дискуссии, лекции, вечеринки и изменения расписания будут обновляться автоматически.
          </p>
          <div class="member-calendar-grid">
            <a class="button gold" href={calendarLinks.googleSubscribeUrl} target="_blank" rel="noopener noreferrer">
              <CalendarPlus size={18} aria-hidden="true" /> Google Календарь
            </a>
            <a class="button button-outline" href={calendarLinks.webcalUrl}>
              Apple Calendar (iPhone / Mac)
            </a>
            <a class="button button-outline" href={calendarLinks.outlookWebUrl} target="_blank" rel="noopener noreferrer">
              Outlook / Microsoft 365
            </a>
            <a class="button button-outline" href={calendarLinks.downloadUrl} download="gantclub.ics">
              Скачать файл .ics
            </a>
          </div>
          <div class="member-calendar-feed">
            <p class="member-calendar-label">Ссылка подписки по URL (iCal / ICS)</p>
            <div class="member-secret">
              <code class="member-calendar-code">{calendarLinks.httpsUrl}</code>
              <button type="button" class="plain" aria-label="Скопировать ссылку календаря" disabled={busy} onclick={copyCalendarFeedUrl}>
                <Copy size={18} />
              </button>
            </div>
            <p class="member-hint">Работает в Google Calendar («Добавить по URL»), Apple Calendar, Outlook, Proton Calendar и Thunderbird.</p>
          </div>
        </div>
      {:else}
      <form class="member-form" onsubmit={submit} method="post">
        {#if signedIn}
          <div class="member-top">
            <h2>Моя анкета</h2>
            <button type="button" class="plain" disabled={busy} onclick={logout}><LogOut size={16} /> Выйти</button>
          </div>
        {/if}
        {#each fields as key (key)}
          {@const field = memberFields[key]}
          <label>
            <span>{field.label}{#if field.required}<b aria-hidden="true"> *</b>{/if}</span>
            <input name={key} type={field.type} autocomplete={field.autocomplete} required={field.required}
              maxlength={field.max} readonly={signedIn && key === 'email'} bind:value={profile[key]} disabled={busy} />
          </label>
        {/each}
        <div class="member-actions">
          <button class="button gold" type="submit" disabled={!account || busy}>
            {busy && account ? 'Отправляем…' : signedIn ? 'Сохранить анкету' : 'Отправить'}
            {#if signedIn}<Check size={18} />{:else}<Send size={17} />{/if}
          </button>
          {#if !signedIn}
            <button class="plain" type="button" disabled={busy} onclick={() => changeView('login')}>Войти в кабинет <ArrowRight size={16} /></button>
          {/if}
        </div>
        {#if !signedIn}
          <p class="member-hint">{account?.emailEnabled ? 'Пришлём код подтверждения на email. ' : ''}Отправка анкеты бесплатна.</p>
        {/if}
      </form>
      {/if}
    {:else if view === 'sent'}
      <form class="member-stack" method="post" onsubmit={submit}>
        <Check class="success-icon" size={40} />
        <h2>Анкета принята</h2>
        <p>Сохраните личный код. Вместе с адресом <strong>{email}</strong> он позволит вернуться к анкете. Код показывается один раз.</p>
        <div class="member-secret">
          <code>{accessCode}</code>
          <button type="button" class="plain" aria-label="Скопировать личный код" onclick={() => run(async () => {
            await navigator.clipboard.writeText(accessCode);
            message = 'Код скопирован.';
          })}><Copy size={18} /></button>
        </div>
        {#if account?.billingEnabled && !account.billingError}
          <p>После сохранения кода можно оплатить карту. Передадим в Fienta ваш email.</p>
          <div class="member-actions">
            <button type="button" class="button gold" disabled={busy} onclick={() => go('checkout')}>Оплатить на Fienta <ArrowRight size={17} /></button>
            <button class="plain" disabled={busy}>Открыть анкету</button>
          </div>
        {:else}
          <button class="button gold" disabled={busy}>Открыть анкету <ArrowRight size={17} /></button>
        {/if}
      </form>
    {:else if view === 'code'}
      <form class="member-stack" method="post" onsubmit={submit}>
        <h2>Проверьте почту</h2>
        <p>Отправили код на <strong>{email}</strong>. Он действует 10 минут.</p>
        <label>Код из письма
          <input name="code" autocomplete="one-time-code" inputmode="numeric" pattern={'[0-9]{6}'} maxlength="6" required bind:value={code} />
        </label>
        <button class="button gold" disabled={busy}>Подтвердить <ArrowRight size={17} /></button>
        <button type="button" class="plain" disabled={busy} onclick={requestAnotherCode}>
          <ChevronLeft size={16} /> Вернуться и запросить новый код
        </button>
      </form>
    {:else}
      <form class="member-stack" method="post" onsubmit={submit}>
        {#if account?.pending}
          <h2>Подтвердите email</h2>
          <p>{`Свяжем ${names[account.pending.provider]} с вашим кабинетом. Укажите адрес, которым пользуетесь в клубе.`}</p>
        {:else}
          <h2>Вход и регистрация</h2>
          <div class="member-providers">
            {#each providers as provider (provider)}
              <button type="button" class="button button-outline" disabled={busy || !account?.providers.includes(provider)}
                onclick={() => go('auth/' + provider)}>
                {`Войти через ${names[provider]} `}<ArrowRight size={16} />
              </button>
            {/each}
          </div>
        {/if}
        {#if account?.pending && !account.emailEnabled}
          <p>Подтверждение почты пока недоступно. Вы можете отправить анкету без входа.</p>
        {:else}
          <label>Email
            <input type="email" name="email" required maxlength="254" autocomplete="username" bind:value={email} />
          </label>
          {#if !account?.emailEnabled || useAccessCode}
            <label>Личный код анкеты
              <input type="password" name="accessCode" required maxlength="64" autocomplete="current-password" bind:value={accessCode} />
            </label>
            {#if account?.billingEnabled && !account.billingError}
          <p>После сохранения кода можно оплатить карту. Передадим в Fienta ваш email.</p>
          <div class="member-actions">
            <button type="button" class="button gold" disabled={busy} onclick={() => go('checkout')}>Оплатить на Fienta <ArrowRight size={17} /></button>
            <button class="plain" disabled={busy}>Открыть анкету</button>
          </div>
        {:else}
          <button class="button gold" disabled={busy}>Открыть анкету <ArrowRight size={17} /></button>
        {/if}
            <p class="member-hint">Код выдаётся при отправке анкеты. Если вы его потеряли, напишите на <a href={'mailto:' + contactEmail}>{contactEmail}</a>.</p>
          {:else}
            <button class="button gold" disabled={busy}>Получить код <ArrowRight size={17} /></button>
          {/if}
          {#if account?.emailEnabled && !account.pending}
            <button type="button" class="plain" disabled={busy} onclick={() => { useAccessCode = !useAccessCode; }}>
              {useAccessCode ? 'Войти по коду из письма' : 'У меня есть личный код анкеты'}
            </button>
          {/if}
        {/if}
        <button type="button" class="plain" disabled={busy} onclick={() => changeView('form')}><ChevronLeft size={16} /> К анкете</button>
      </form>
    {/if}
    {#if error}<p class="member-feedback is-error" role="alert">{error}</p>{/if}
    {#if message}<p class="member-feedback" role="status">{message}</p>{/if}
  </div>
</section>
