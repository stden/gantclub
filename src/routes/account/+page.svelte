<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowRight, Check, ChevronLeft, Copy, LogOut, LockKeyhole, Send } from '@lucide/svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import {
    applyChangeView,
    confirmAccountAddress,
    createEmptyProfile,
    createMemberApi,
    formatAccountError,
    formatTallinnDate,
    hasProfileChanges,
    isAccountSignedIn,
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
    submitAccountForm,
    type AccountControllerState,
    type AccountView,
  } from '../../lib/account-controller';
  import { contactEmail } from '../../lib/events';
  import { clubPlan, memberFields, type MemberSession } from '../../lib/membership';
  import './account.css';

  const api = createMemberApi(fetch);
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
  let changed = $derived(hasProfileChanges(signedIn, profile, account?.profile));
  let title = $derived(resolveAccountTitle(signedIn, view));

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
        <p>Карта действует до {formatDate(sub.periodEnd)}.</p>
        {#if !sub.canRenew}<p>Продлить можно за 7 дней до окончания срока.</p>{/if}
      {:else if sub?.status === 'expired'}
        <p>Срок действия карты истёк {formatDate(sub.periodEnd)}.</p>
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
          <p>Свяжем {names[account.pending.provider]} с вашим кабинетом. Укажите адрес, которым пользуетесь в клубе.</p>
        {:else}
          <h2>Вход и регистрация</h2>
          <div class="member-providers">
            {#each providers as provider (provider)}
              <button type="button" class="button button-outline" disabled={busy || !account?.providers.includes(provider)}
                onclick={() => go('auth/' + provider)}>
                Войти через {names[provider]} <ArrowRight size={16} />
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
