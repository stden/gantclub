<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import {
    accountLabelByLocale,
    getNavigationForLocale,
    languageSwitcher,
    resolveLocaleFromPath,
    sitePages,
  } from '../site';
  import Wordmark from './Wordmark.svelte';

  let menu: HTMLDetailsElement;
  let languages = $state<HTMLDetailsElement>();
  let activeLocale = $derived(resolveLocaleFromPath(page.url.pathname));
  let isHome = $derived(languageSwitcher.some(({ href }) => href === page.url.pathname));
  let navigation = $derived(getNavigationForLocale(activeLocale));
  let accountLabel = $derived(accountLabelByLocale[activeLocale]);

  function closeMenu() {
    menu.open = false;
    if (languages) languages.open = false;
  }

  function closeOnEscape(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    const active = languages?.open ? languages : menu;
    if (!active.open) return;
    closeMenu();
    active.querySelector('summary')?.focus();
  }

  function closeOutsideMenu(event: PointerEvent | FocusEvent) {
    const target = event.target;
    if (!(target instanceof Node)) return;
    if (menu.open && !menu.contains(target)) menu.open = false;
    if (languages?.open && !languages.contains(target)) languages.open = false;
  }

  onMount(() => {
    const desktop = window.matchMedia('(min-width: 900px)');
    desktop.addEventListener('change', closeMenu);
    return () => desktop.removeEventListener('change', closeMenu);
  });
</script>

<svelte:window onkeydown={closeOnEscape} onpointerdown={closeOutsideMenu} onfocusin={closeOutsideMenu} />

{#snippet arrowRight()}
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M5 12h14" /><path d="m12 5 7 7-7 7" />
  </svg>
{/snippet}

{#snippet languageLinks()}
  <nav class="lang-switcher" aria-label="Language switcher">
    {#each languageSwitcher as item (item.code)}
      <a
        href={item.href}
        hreflang={item.code}
        lang={item.code}
        class={{ 'is-active': activeLocale === item.code }}
        aria-current={activeLocale === item.code ? 'true' : undefined}
        title={item.name}
        onclick={closeMenu}
      >
        {item.label}
      </a>
    {/each}
  </nav>
{/snippet}

<header class={['site-header', { 'salon-header': isHome }]} id="top">
  <div class="shell header-inner">
    <a class="brand" href={sitePages.home} aria-label="GANT Discussion Club — главная">
      {#if isHome}
        <svg class="salon-mark" viewBox="0 0 72 48" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true">
          <path d="M45 20c0 9-9.4 16-21.5 16-2.9 0-5.7-.4-8.2-1.2L6.5 40l2.2-8.3C4.5 28.8 2 24.7 2 20 2 11 11.4 4 23.5 4S45 11 45 20Z"/>
          <path d="M33 27c0 7.8 8.3 14 18.5 14 2.5 0 4.8-.4 7-1l8 5-2-8C68 34.4 70 30.9 70 27c0-7.8-8.3-14-18.5-14S33 19.2 33 27Z"/>
        </svg>
        <span class="salon-name" lang="en">GANT<small>Discussion Club</small></span>
      {:else}
        <Wordmark />
      {/if}
    </a>
    <nav class="desktop-nav" aria-label="Основная навигация">
      {#each navigation as item (item.href)}
        <a href={item.href} aria-current={page.url.pathname === item.href ? 'page' : undefined}>
          {item.label}
        </a>
      {/each}
    </nav>
    <div class="header-right">
      {#if isHome}
        <details class="language-menu" bind:this={languages}>
          <summary aria-label={`Language (${activeLocale.toUpperCase()})`}>
            {activeLocale.toUpperCase()}
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
              <path d="m3 8 9 9 9-9"/>
            </svg>
          </summary>
          {@render languageLinks()}
        </details>
      {:else}
        {@render languageLinks()}
      {/if}
      <a class="button button-outline header-action" href="/account/" aria-label={activeLocale === 'ru' ? 'Личный кабинет и анкета' : accountLabel}
        aria-current={page.url.pathname === '/account/' ? 'page' : undefined}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          {#if isHome}
            <path d="M2.5 21c0-9.5 19-9.5 19 0" /><circle cx="12" cy="7" r="4.5" />
          {:else}
            <path d="M17.925 20.056a6 6 0 0 0-11.851.001" /><circle cx="12" cy="11" r="4" /><circle cx="12" cy="12" r="10" />
          {/if}
        </svg> <span>{accountLabel}</span>
      </a>
    </div>
    <details class="mobile-menu" bind:this={menu}>
      <summary class="menu-toggle">
        <span class="sr-only">Меню</span>
        <span class="menu-open-icon">
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M4 5h16" /><path d="M4 12h16" /><path d="M4 19h16" />
          </svg>
        </span>
        <span class="menu-close-icon">
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M18 6 6 18" /><path d="m6 6 12 12" />
          </svg>
        </span>
      </summary>
      <nav class="mobile-nav" aria-label="Основная навигация">
        <div class="mobile-lang-switcher" role="group" aria-label="Language switcher">
          {#each languageSwitcher as item (item.code)}
            <a
              href={item.href}
              hreflang={item.code}
              lang={item.code}
              class={{ 'is-active': activeLocale === item.code }}
              aria-current={activeLocale === item.code ? 'true' : undefined}
              onclick={closeMenu}
            >
              {item.label}
            </a>
          {/each}
        </div>
        <a href="/account/" onclick={closeMenu}>{accountLabel} {@render arrowRight()}</a>
        {#each navigation as item (item.href)}
          <a href={item.href} aria-current={page.url.pathname === item.href ? 'page' : undefined} onclick={closeMenu}>
            {item.label} {@render arrowRight()}
          </a>
        {/each}
      </nav>
    </details>
  </div>
</header>

<style>
  .salon-header {
    position: absolute;
    inset: 0 0 auto;
    z-index: 10;
    color: #fffcf4;
    background: transparent;
    border: 0;
  }

  .salon-header .header-inner {
    inline-size: min(92%, 1660px);
    min-block-size: clamp(68px, 5.1vw, 92px);
    border-block-end: 1px solid rgb(255 255 255 / 62%);
  }

  .salon-header .brand { gap: .38em; font-size: clamp(28px, 2.8vw, 50px); }
  .salon-mark { inline-size: 1.6em; color: #ffda70; }
  .salon-name { font: 500 1em/1 var(--salon-serif, Georgia, serif); }
  .salon-name small {
    display: block;
    font: 600 .26em/1.35 'Golos Text', sans-serif;
    text-transform: uppercase;
    letter-spacing: .22em;
    white-space: nowrap;
  }

  .salon-header .desktop-nav { gap: clamp(16px, 3.35vw, 64px); }
  .salon-header .desktop-nav a,
  .salon-header .header-action,
  .language-menu summary { font-size: clamp(14px, 1.28vw, 22px); font-weight: 400; }
  .salon-header .header-right { gap: clamp(14px, 2vw, 36px); }
  .salon-header .header-action,
  .salon-header .menu-toggle {
    color: #fff;
    border: 1px solid currentColor;
    border-radius: 999px;
    background: transparent;
    min-block-size: 44px;
  }
  .salon-header .header-action { padding-block: 6px; }
  .salon-header .header-action svg { width: 1.24em; height: 1.24em; }
  .salon-header .header-action:hover,
  .salon-header .menu-toggle:hover,
  .language-menu summary:hover { color: #ffda70; }

  .language-menu { position: relative; }
  .language-menu summary {
    display: flex;
    align-items: center;
    gap: 8px;
    min-block-size: 44px;
    list-style: none;
    cursor: pointer;
  }
  .language-menu summary::-webkit-details-marker { display: none; }
  .language-menu[open] svg { transform: rotate(180deg); }
  .language-menu .lang-switcher {
    position: absolute;
    inset-block-start: 100%;
    inset-inline-end: 0;
    background: #071724;
    box-shadow: 0 8px 24px rgb(0 0 0 / 25%);
  }
  .language-menu :global(a) { min-inline-size: 44px; min-block-size: 44px; }

  @media (max-width: 899px) {
    .salon-header .header-inner { inline-size: calc(100% - 40px); min-block-size: 64px; }
    .language-menu { display: none; }
    .salon-header .mobile-nav { background: #071724; }
    .salon-header .header-action svg { width: 20px; height: 20px; }
  }
</style>
