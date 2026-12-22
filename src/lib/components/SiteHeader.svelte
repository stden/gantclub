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
  let summary: HTMLElement;
  let activeLocale = $derived(resolveLocaleFromPath(page.url.pathname));
  let navigation = $derived(getNavigationForLocale(activeLocale));
  let accountLabel = $derived(accountLabelByLocale[activeLocale]);

  function closeMenu() {
    menu.open = false;
  }

  function closeOnEscape(event: KeyboardEvent) {
    if (event.key === 'Escape' && menu.open) {
      closeMenu();
      summary.focus();
    }
  }

  function closeOutsideMenu(event: FocusEvent) {
    if (event.relatedTarget instanceof Node && !menu.contains(event.relatedTarget)) {
      closeMenu();
    }
  }

  onMount(() => {
    const desktop = window.matchMedia('(min-width: 1020px)');
    desktop.addEventListener('change', closeMenu);
    return () => desktop.removeEventListener('change', closeMenu);
  });
</script>

<svelte:window onkeydown={closeOnEscape} />

{#snippet arrowRight()}
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M5 12h14" /><path d="m12 5 7 7-7 7" />
  </svg>
{/snippet}

<header class="site-header" id="top">
  <div class="shell header-inner">
    <a class="brand" href={sitePages.home} aria-label="GANT Discussion Club — главная"><Wordmark /></a>
    <nav class="desktop-nav" aria-label="Основная навигация">
      {#each navigation as item (item.href)}
        <a href={item.href} aria-current={page.url.pathname === item.href ? 'page' : undefined}>
          {item.label}
        </a>
      {/each}
    </nav>
    <div class="header-right">
      <nav class="lang-switcher" aria-label="Language switcher">
        {#each languageSwitcher as item (item.code)}
          <a
            href={item.href}
            hreflang={item.code}
            lang={item.code}
            class={activeLocale === item.code ? 'is-active' : undefined}
            aria-current={activeLocale === item.code ? 'true' : undefined}
            title={item.name}
          >
            {item.label}
          </a>
        {/each}
      </nav>
      <a class="button button-outline header-action" href="/account/" aria-label="Личный кабинет и анкета"
        aria-current={page.url.pathname === '/account/' ? 'page' : undefined}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M17.925 20.056a6 6 0 0 0-11.851.001" /><circle cx="12" cy="11" r="4" /><circle cx="12" cy="12" r="10" />
        </svg> <span>{accountLabel}</span>
      </a>
    </div>
    <details class="mobile-menu" bind:this={menu} onfocusout={closeOutsideMenu}>
      <summary class="menu-toggle" bind:this={summary}>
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
              class={activeLocale === item.code ? 'is-active' : undefined}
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
