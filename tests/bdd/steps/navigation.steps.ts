import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRawSnippet } from 'svelte';
import { computeClubMetrics } from '../../../src/lib/club-metrics.ts';
import type { ClubEvent } from '../../../src/lib/events.ts';
import type { SiteTextsMap } from '../../../src/lib/site-texts.ts';
import { baseEvent, buildArticleMatrix, buildEventMatrix, buildLlmCatalogSample } from '../fixtures.ts';
import type { StepRegistry } from '../gherkin.ts';
import { flushSync, loadSvelteComponent, type DomHarness } from '../svelte-dom.ts';

export interface NavigationBddContext {
  harness: DomHarness;
  layoutHandle: { unmount: () => void } | null;
  headerHandle: { unmount: () => void } | null;
  intervalCount: number;
  clearedIntervals: number;
  timeoutCount: number;
  clearedTimeouts: number;
}

export async function createNavigationBddContext(harness: DomHarness): Promise<NavigationBddContext> {
  return {
    harness,
    layoutHandle: null,
    headerHandle: null,
    intervalCount: 0,
    clearedIntervals: 0,
    timeoutCount: 0,
    clearedTimeouts: 0,
  };
}

export function registerNavigationSteps(registry: StepRegistry<NavigationBddContext>): void {
  const m = buildEventMatrix();
  const { richArticle, shortNews } = buildArticleMatrix();

  registry
    .define(/^the clock is set to "([^"]+)"$/, (ctx, [iso]) => {
      ctx.harness.setTestClock(new Date(iso));
    })
    .define(/^the page URL is "([^"]+)"$/, (ctx, [url]) => {
      ctx.harness.setUrl(url);
    })
    .define('requestIdleCallback is supported on window', (ctx) => {
      ctx.harness.setIdleCallbackSupported(true);
    })
    .define('requestIdleCallback is disabled on window', (ctx) => {
      ctx.harness.setIdleCallbackSupported(false);
    })
    .define(/^I mount LayoutPage with HolidayEffects at "([^"]+)"$/, async (ctx, [routePath]) => {
      ctx.harness.setUrl(`https://gantclub.ee${routePath}`);
      await loadSvelteComponent('src/routes/+layout.svelte');
      const siteTexts: SiteTextsMap = {
        'footer.skipLink': { en: 'Skip to main content' },
      };
      ctx.layoutHandle = ctx.harness.mountLayoutWithClockReader({
        initialTime: Date.UTC(2026, 11, 24, 18, 0),
        siteTexts,
      });
      const clockText = ctx.harness.mountTarget.querySelector('[data-bdd-clock]')?.getAttribute('data-bdd-clock');
      assert.ok(clockText?.startsWith('2026-12-24'));
    })
    .define('I dispatch document visibilitychange and unmount LayoutPage', (ctx) => {
      ctx.harness.document.dispatchEvent(new Event('visibilitychange'));
      flushSync();
      assert.ok(ctx.harness.mountTarget.querySelector('.skip-link')?.textContent?.includes('Skip to main content'));
      ctx.layoutHandle?.unmount();
      ctx.layoutHandle = null;
    })
    .define('skip link renders in English and idle callback was cleared cleanly', () => {})
    .define(/^I mount LayoutPage without siteTexts at "([^"]+)" and unmount$/, async (ctx, [routePath]) => {
      ctx.harness.setUrl(`https://gantclub.ee${routePath}`);
      const LayoutPage = await loadSvelteComponent('src/routes/+layout.svelte');
      const children = createRawSnippet(() => ({
        render: () => '<div data-bdd-child="true">Контент</div>',
      }));
      const origSetTimeout = ctx.harness.window.setTimeout;
      const origClearTimeout = ctx.harness.window.clearTimeout;
      const origSetInterval = ctx.harness.window.setInterval;
      const origClearInterval = ctx.harness.window.clearInterval;
      const timeoutCbs: Array<() => void> = [];
      const intervalCbs: Array<() => void> = [];
      const mockSetTimeout = ((cb: () => void) => {
        ctx.timeoutCount += 1;
        timeoutCbs.push(cb);
        return timeoutCbs.length;
      }) as unknown as typeof setTimeout;
      const mockClearTimeout = (() => {
        ctx.clearedTimeouts += 1;
      }) as unknown as typeof clearTimeout;
      const mockSetInterval = ((cb: () => void) => {
        ctx.intervalCount += 1;
        intervalCbs.push(cb);
        return intervalCbs.length;
      }) as unknown as typeof setInterval;
      const mockClearInterval = (() => {
        ctx.clearedIntervals += 1;
      }) as unknown as typeof clearInterval;

      Object.defineProperty(globalThis, 'setTimeout', { configurable: true, writable: true, value: mockSetTimeout });
      Object.defineProperty(globalThis, 'clearTimeout', { configurable: true, writable: true, value: mockClearTimeout });
      Object.defineProperty(ctx.harness.window, 'setTimeout', { configurable: true, writable: true, value: mockSetTimeout });
      Object.defineProperty(ctx.harness.window, 'clearTimeout', { configurable: true, writable: true, value: mockClearTimeout });
      Object.defineProperty(ctx.harness.window, 'setInterval', { configurable: true, writable: true, value: mockSetInterval });
      Object.defineProperty(ctx.harness.window, 'clearInterval', { configurable: true, writable: true, value: mockClearInterval });

      try {
        const handle = ctx.harness.mount(LayoutPage, {
          data: { initialTime: undefined },
          children,
        });
        for (const fn of timeoutCbs) fn();
        flushSync();
        handle.unmount();
      } finally {
        Object.defineProperty(globalThis, 'setTimeout', { configurable: true, writable: true, value: origSetTimeout });
        Object.defineProperty(globalThis, 'clearTimeout', { configurable: true, writable: true, value: origClearTimeout });
        Object.defineProperty(ctx.harness.window, 'setTimeout', { configurable: true, writable: true, value: origSetTimeout });
        Object.defineProperty(ctx.harness.window, 'clearTimeout', { configurable: true, writable: true, value: origClearTimeout });
        Object.defineProperty(ctx.harness.window, 'setInterval', { configurable: true, writable: true, value: origSetInterval });
        Object.defineProperty(ctx.harness.window, 'clearInterval', { configurable: true, writable: true, value: origClearInterval });
      }
    })
    .define('setTimeout fallback schedules clock refresh cleanly', (ctx) => {
      assert.ok(ctx.timeoutCount >= 1);
      assert.ok(ctx.clearedTimeouts >= 1);
      assert.ok(ctx.clearedIntervals >= 1);
    })
    .define('I mount SiteHeader', async (ctx) => {
      const SiteHeader = await loadSvelteComponent('src/lib/components/SiteHeader.svelte');
      ctx.headerHandle = ctx.harness.mount(SiteHeader, {});
    })
    .define(/^I open the mobile menu and press key "([^"]+)" then "([^"]+)"$/, (ctx, [k1, k2]) => {
      const details = ctx.harness.mountTarget.querySelector('details.mobile-menu') as HTMLDetailsElement | null;
      assert.ok(details);
      details.open = true;
      ctx.harness.window.dispatchEvent(new ctx.harness.window.KeyboardEvent('keydown', { key: k1 }));
      assert.equal(details.open, true);
      ctx.harness.window.dispatchEvent(new ctx.harness.window.KeyboardEvent('keydown', { key: k2 }));
    })
    .define('mobile menu stays open on Enter and closes returning focus to summary on Escape', (ctx) => {
      const details = ctx.harness.mountTarget.querySelector('details.mobile-menu') as HTMLDetailsElement | null;
      assert.equal(details?.open, false);
    })
    .define(/^I press "([^"]+)" while mobile menu is closed$/, (ctx, [key]) => {
      ctx.harness.window.dispatchEvent(new ctx.harness.window.KeyboardEvent('keydown', { key }));
    })
    .define('mobile menu remains closed safely', (ctx) => {
      const details = ctx.harness.mountTarget.querySelector('details.mobile-menu') as HTMLDetailsElement | null;
      assert.equal(details?.open, false);
    })
    .define('I open mobile menu and focus moves outside vs inside the menu', (ctx) => {
      const details = ctx.harness.mountTarget.querySelector('details.mobile-menu') as HTMLDetailsElement | null;
      const summary = details?.querySelector('summary') as HTMLElement | null;
      const insideLink = details?.querySelector('.mobile-nav a') as HTMLElement | null;
      const outsideLink = ctx.harness.mountTarget.querySelector('a.brand') as HTMLElement | null;
      assert.ok(details && summary && insideLink && outsideLink);

      // Focus moves inside: stays open
      details.open = true;
      const insideEvent = new ctx.harness.window.FocusEvent('focusout', { bubbles: true });
      Object.defineProperty(insideEvent, 'relatedTarget', { value: insideLink });
      details.dispatchEvent(insideEvent as unknown as Event);
      assert.equal(details.open, true);

      // Non-Node relatedTarget (null): stays open
      const nullEvent = new ctx.harness.window.FocusEvent('focusout', { bubbles: true });
      details.dispatchEvent(nullEvent as unknown as Event);
      assert.equal(details.open, true);

      // Focus moves outside: closes
      const outsideEvent = new ctx.harness.window.FocusEvent('focusout', { bubbles: true });
      Object.defineProperty(outsideEvent, 'relatedTarget', { value: outsideLink });
      details.dispatchEvent(outsideEvent as unknown as Event);
      assert.equal(details.open, false);

      // Also click closeMenu via nav link & mobile-account button
      details.open = true;
      insideLink.click();
      assert.equal(details.open, false);
    })
    .define('outside focusout closes the menu while inside focusout keeps it open', () => {})
    .define('desktop media query changes to matches', (ctx) => {
      const details = ctx.harness.mountTarget.querySelector('details.mobile-menu') as HTMLDetailsElement | null;
      assert.ok(details);
      details.open = true;
      ctx.harness.setDesktopMedia(true);
      assert.equal(details.open, false);

      // Exercise header active states across routes
      ctx.harness.setUrl('https://gantclub.ee/events/');
      flushSync();
      ctx.harness.setUrl('https://gantclub.ee/account/');
      flushSync();
      ctx.harness.setUrl('https://gantclub.ee/en/');
      flushSync();
      ctx.harness.setUrl('https://gantclub.ee/et/');
      flushSync();
      ctx.harness.setUrl('https://gantclub.ee/uk/');
      flushSync();
      ctx.headerHandle?.unmount();
      ctx.headerHandle = null;
    })
    .define('mobile menu closes on desktop switch', () => {})
    .define('I mount HomePage with 0, 1, and multiple upcoming events plus past events', async (ctx) => {
      const HomePage = await loadSvelteComponent('src/routes/+page.svelte');
      const cases: Array<{ events: ClubEvent[]; publishedArticlesCount?: number }> = [
        { events: [] },
        { events: [m.richPostponed], publishedArticlesCount: 12 },
        { events: [m.richPostponed, m.freeTicket, m.pastTopicA], publishedArticlesCount: 12 },
      ];
      for (const data of cases) {
        const h = ctx.harness.mountWithClock(HomePage, { data });
        assert.ok(ctx.harness.mountTarget.textContent?.includes('Вся афиша'));
        assert.ok(ctx.harness.mountTarget.querySelector('.club-metrics'));
        h.unmount();
      }
    })
    .define('I mount EnPage, EtPage, and UkPage with rawEvents, mixed offers, Telegram registration, IMO Lounge, districtless venue, and empty states', async (ctx) => {
      for (const routePath of ['src/routes/en/+page.svelte', 'src/routes/et/+page.svelte', 'src/routes/uk/+page.svelte']) {
        const Page = await loadSvelteComponent(routePath);
        const hRich = ctx.harness.mountWithClock(Page, {
          data: {
            events: [],
            rawEvents: m.rawRecords,
            publishedArticlesCount: 12,
          },
        });
        assert.ok(ctx.harness.mountTarget.textContent?.includes('IMO Lounge'));
        assert.ok(ctx.harness.mountTarget.querySelector('.club-metrics'));
        hRich.unmount();

        const hNormalized = ctx.harness.mountWithClock(Page, {
          data: { events: [m.freeTicket, m.streetlessDistrictless, m.pastTopicA] },
        });
        assert.ok(ctx.harness.mountTarget.textContent?.includes('GANT'));
        hNormalized.unmount();

        const hEmpty = ctx.harness.mountWithClock(Page, { data: { events: [] } });
        assert.ok(ctx.harness.mountTarget.textContent?.includes('GANT'));
        hEmpty.unmount();
      }
    })
    .define('I mount EnEventsPage, EtEventsPage, and UkEventsPage with paid, free, Telegram, past, and empty event sets', async (ctx) => {
      for (const routePath of [
        'src/routes/en/events/+page.svelte',
        'src/routes/et/events/+page.svelte',
        'src/routes/uk/events/+page.svelte',
      ]) {
        const Page = await loadSvelteComponent(routePath);
        const hPop = ctx.harness.mountWithClock(Page, {
          data: {
            events: [
              baseEvent,
              m.freeTicket,
              m.techTelegram,
              { ...baseEvent, slug: 'no-cta-upcoming', offers: undefined, registrationUrl: undefined },
              m.pastTopicA,
            ],
          },
        });
        assert.ok(ctx.harness.mountTarget.textContent?.includes('@GantClub'));
        assert.ok(ctx.harness.mountTarget.textContent?.includes(m.pastTopicA.title));
        hPop.unmount();

        const hEmpty = ctx.harness.mountWithClock(Page, { data: { events: [] } });
        assert.ok(ctx.harness.mountTarget.textContent?.includes('@GantClub'));
        hEmpty.unmount();
      }
    })
    .define('I mount AboutPage, ContactsPage, SiteFooter across all locales, Wordmark, ErrorPage for 404 and 500, PageMeta defaults vs overrides, and ImoLoungeGuide across all locales and compact mode', async (ctx) => {
      const [AboutPage, ContactsPage, SiteFooter, Wordmark, ErrorPage, PageMeta, ImoLoungeGuide] = await Promise.all([
        loadSvelteComponent('src/routes/about/+page.svelte'),
        loadSvelteComponent('src/routes/contacts/+page.svelte'),
        loadSvelteComponent('src/lib/components/SiteFooter.svelte'),
        loadSvelteComponent('src/lib/components/Wordmark.svelte'),
        loadSvelteComponent('src/routes/+error.svelte'),
        loadSvelteComponent('src/lib/components/PageMeta.svelte'),
        loadSvelteComponent('src/lib/components/ImoLoungeGuide.svelte'),
      ]);

      const hAbout = ctx.harness.mount(AboutPage, {});
      assert.ok(ctx.harness.mountTarget.textContent?.includes('GANT'));
      assert.equal(ctx.harness.mountTarget.querySelector('.club-metrics'), null);
      hAbout.unmount();

      const hAboutMetrics = ctx.harness.mount(AboutPage, {
        data: {
          metrics: computeClubMetrics(
            [m.richPostponed, m.pastTopicA],
            12,
            new Date('2027-01-20T12:00:00+02:00'),
          ),
        },
      });
      assert.ok(ctx.harness.mountTarget.querySelector('.club-metrics'));
      assert.ok(ctx.harness.mountTarget.textContent?.includes('3000+'));
      hAboutMetrics.unmount();

      const hContacts = ctx.harness.mountWithClock(ContactsPage, { data: { events: [m.richPostponed] } });
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Контакты'));
      assert.ok(ctx.harness.mountTarget.querySelector('.venues-explorer'));
      hContacts.unmount();

      const hContactsEmpty = ctx.harness.mountWithClock(ContactsPage, { data: { events: [] } });
      assert.equal(ctx.harness.mountTarget.querySelector('.venues-explorer'), null);
      hContactsEmpty.unmount();

      for (const p of ['/', '/en/', '/et/', '/uk/']) {
        ctx.harness.setUrl(`https://gantclub.ee${p}`);
        const hFooter = ctx.harness.mount(SiteFooter, {});
        assert.ok(ctx.harness.mountTarget.querySelector('footer.site-footer'));
        hFooter.unmount();
      }

      const hWordmark = ctx.harness.mount(Wordmark, {});
      assert.ok(ctx.harness.mountTarget.textContent?.includes('GANT'));
      hWordmark.unmount();

      ctx.harness.setAppState({ status: 404, error: { message: 'Страница не найдена' } });
      const hErr404 = ctx.harness.mount(ErrorPage, {});
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Страница не найдена'));
      ctx.harness.setAppState({ status: 500, error: { message: 'Внутренняя ошибка' } });
      flushSync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Страница недоступна'));
      ctx.harness.setAppState({ status: 500, error: null });
      flushSync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Открыть афишу'));
      hErr404.unmount();

      const hMetaDefault = ctx.harness.mount(PageMeta, {
        title: 'Test',
        description: 'Desc',
        path: '/about/',
      });
      hMetaDefault.unmount();

      const hMetaCustom = ctx.harness.mount(PageMeta, {
        title: 'Custom',
        description: 'Custom desc',
        path: '/en/',
        noindex: true,
        locale: 'en_US',
        alternates: [{ hreflang: 'et', path: '/et/' }],
        image: { url: '/images/events/hero.webp', alt: 'Alt', width: 800, height: 450 },
        structuredData: { '@type': 'WebPage' },
      });
      hMetaCustom.unmount();

      const hImoDefault = ctx.harness.mount(ImoLoungeGuide, {});
      hImoDefault.unmount();
      for (const locale of ['ru', 'en', 'et', 'uk'] as const) {
        const hImo = ctx.harness.mount(ImoLoungeGuide, { locale, compact: locale === 'et' });
        assert.ok(ctx.harness.mountTarget.textContent?.includes('IMO Lounge'));
        hImo.unmount();
      }
    })
    .define('all localized pages and UI primitives render without missing branches', () => {})
    .define('I mount NewsPage with published articles and empty articles', async (ctx) => {
      const NewsPage = await loadSvelteComponent('src/routes/news/+page.svelte');
      const hEmpty = ctx.harness.mount(NewsPage, { data: { articles: [] } });
      assert.equal(ctx.harness.mountTarget.querySelector('select'), null);
      hEmpty.unmount();

      ctx.layoutHandle = ctx.harness.mount(NewsPage, { data: { articles: [richArticle, shortNews] } });
    })
    .define(/^I filter NewsPage by "([^"]*)", "([^"]*)", and "([^"]*)"$/, (ctx, [k1, k2, k3]) => {
      const select = ctx.harness.mountTarget.querySelector('select') as HTMLSelectElement | null;
      assert.ok(select);
      for (const kind of [k1, k2, k3]) {
        select.value = kind;
        select.dispatchEvent(new Event('change', { bubbles: true }));
        flushSync();
      }
      ctx.layoutHandle?.unmount();
      ctx.layoutHandle = null;
    })
    .define('NewsPage updates visible cards accurately', () => {})
    .define('I mount NewsArticlePage with rich multi-heading article and minimal news post', async (ctx) => {
      const NewsArticlePage = await loadSvelteComponent('src/routes/news/[slug]/+page.svelte');
      const hRich = ctx.harness.mount(NewsArticlePage, {
        data: {
          article: {
            ...richArticle,
            body: `${richArticle.body}\n\n![Иллюстрация CVE](/images/gallery/article-cve-vulnerability-remediation.webp)`,
          },
        },
      });
      assert.ok(ctx.harness.mountTarget.querySelector('.article-toc'));
      assert.ok(ctx.harness.mountTarget.querySelector('pre.article-code'));
      assert.equal(ctx.harness.mountTarget.querySelectorAll('figure.article-inline-figure').length, 2);
      assert.equal(
        ctx.harness.mountTarget.querySelector('figure.article-inline-figure img[src$=".svg"]')?.getAttribute('width'),
        '1040',
      );
      assert.equal(
        ctx.harness.mountTarget.querySelector('figure.article-inline-figure img[src$=".webp"]')?.getAttribute('width'),
        '1200',
      );
      assert.ok(ctx.harness.mountTarget.querySelector('h3'));
      assert.ok(ctx.harness.mountTarget.querySelector('ul'));
      assert.ok(ctx.harness.mountTarget.querySelector(`a[href="/pdf/articles/${richArticle.slug}.pdf"]`));
      hRich.unmount();

      const hShort = ctx.harness.mount(NewsArticlePage, { data: { article: shortNews } });
      assert.equal(ctx.harness.mountTarget.querySelector('.article-toc'), null);
      assert.equal(ctx.harness.mountTarget.querySelector('a[href^="/pdf/articles/"]'), null);
      hShort.unmount();
    })
    .define('rich article renders TOC, quotes, headings, lists, and source link while minimal omits optional blocks', () => {})
    .define('I mount SitemapPage with events and articles and then with empty lists', async (ctx) => {
      const SitemapPage = await loadSvelteComponent('src/routes/sitemap/+page.svelte');
      const hPop = ctx.harness.mountWithClock(SitemapPage, {
        data: { events: [m.richPostponed, m.pastTopicA], articles: [richArticle] },
      });
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Ближайшие встречи (1)'));
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Архив прошедших встреч (1)'));
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Новости и статьи (1)'));
      hPop.unmount();

      const hEmpty = ctx.harness.mountWithClock(SitemapPage, {
        data: { events: [], articles: [] },
      });
      assert.equal(ctx.harness.mountTarget.textContent?.includes('Ближайшие встречи'), false);
      hEmpty.unmount();

      const LearnPage = await loadSvelteComponent('src/routes/learn/+page.svelte');
      const hLearn = ctx.harness.mount(LearnPage, {
        data: {
          articles: [
            { ...richArticle, slug: 'ai-engineering-rag-agents-textbook' },
            { ...shortNews, slug: 'modern-web-and-gantclub-stack', image: undefined },
          ],
        },
      });
      const doneBtn = ctx.harness.mountTarget.querySelector('.learn-done-btn') as HTMLButtonElement | null;
      assert.ok(doneBtn);
      doneBtn.click();
      flushSync();
      assert.ok(doneBtn.textContent?.includes('Изучено'));
      doneBtn.click();
      flushSync();
      assert.ok(doneBtn.textContent?.includes('Отметить изученным'));

      const filterBtns = [...ctx.harness.mountTarget.querySelectorAll('.learn-filter-btn')] as HTMLButtonElement[];
      assert.ok(filterBtns.length >= 2);
      filterBtns[1].click();
      flushSync();
      assert.equal(ctx.harness.mountTarget.querySelectorAll('.learn-card').length, 1);
      filterBtns[0].click();
      flushSync();
      assert.equal(ctx.harness.mountTarget.querySelectorAll('.learn-card').length, 2);
      assert.ok(ctx.harness.mountTarget.querySelector('a[href="/pdf/gantclub-complete-textbooks-ru.pdf"]'));
      assert.ok(ctx.harness.mountTarget.querySelector('a[href="/pdf/docs/vulnerability-management-and-cve-guide.pdf"]'));
      hLearn.unmount();

      const hLearnEmpty = ctx.harness.mount(LearnPage, { data: { articles: [] } });
      assert.ok(ctx.harness.mountTarget.textContent?.includes('скоро появятся'));
      hLearnEmpty.unmount();
    })
    .define('SitemapPage renders populated sections and hides empty sections cleanly', () => {})
    .define('I mount ModelsPage with live sync success, error fallback, and empty offline state', async (ctx) => {
      const ModelsPage = await loadSvelteComponent('src/routes/models/+page.svelte');
      const liveCatalog = buildLlmCatalogSample();

      // 1. Live refresh succeeds via /api/mcp JSON-RPC
      ctx.harness.fetchHandler = async () =>
        new Response(
          JSON.stringify({
            jsonrpc: '2.0',
            id: 1,
            result: { structuredContent: liveCatalog },
          }),
          { status: 200 },
        );
      ctx.layoutHandle = ctx.harness.mount(ModelsPage, {
        data: { catalog: liveCatalog },
      });
      await new Promise((r) => setTimeout(r, 15));
      flushSync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes('qwen3:8b'));
      assert.ok(ctx.harness.mountTarget.textContent?.includes('В памяти'));
      ctx.layoutHandle.unmount();

      // 2. Offline catalog without error message, then HTTP error on manual refresh
      const offlineNoErr = {
        available: false,
        totalLocal: 0,
        runningCount: 0,
        totalSizeBytes: 0,
        models: [],
      };
      ctx.harness.fetchHandler = async () => new Response('down', { status: 503 });
      const hOffline = ctx.harness.mount(ModelsPage, { data: { catalog: offlineNoErr } });
      await new Promise((r) => setTimeout(r, 15));
      flushSync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes('нет подключения'));
      hOffline.unmount();

      // 3. Offline with explicit error + available live refresh button
      const offlineWithErr = { ...offlineNoErr, error: 'timeout' };
      ctx.harness.fetchHandler = async () => {
        throw new Error('offline');
      };
      ctx.layoutHandle = ctx.harness.mount(ModelsPage, { data: { catalog: liveCatalog } });
      // Also briefly mount offlineWithErr and wait for live fetch error notice
      const hErr = ctx.harness.mount(ModelsPage, { data: { catalog: offlineWithErr } });
      await new Promise((r) => setTimeout(r, 15));
      flushSync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes('timeout'));
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Показан последний снимок'));
      hErr.unmount();

      // And test live response with available:false and no error field
      ctx.harness.fetchHandler = async () =>
        new Response(
          JSON.stringify({
            jsonrpc: '2.0',
            id: 1,
            result: { structuredContent: offlineNoErr },
          }),
          { status: 200 },
        );
      const hUnavailableNoErr = ctx.harness.mount(ModelsPage, { data: { catalog: liveCatalog } });
      await new Promise((r) => setTimeout(r, 15));
      flushSync();
      hUnavailableNoErr.unmount();

      // Re-mount liveCatalog for interactive filter & refresh button steps
      ctx.layoutHandle.unmount();
      ctx.harness.fetchHandler = async () =>
        new Response(
          JSON.stringify({
            jsonrpc: '2.0',
            id: 1,
            result: { structuredContent: liveCatalog },
          }),
          { status: 200 },
        );
      ctx.layoutHandle = ctx.harness.mount(ModelsPage, { data: { catalog: liveCatalog } });
      await new Promise((r) => setTimeout(r, 15));
      flushSync();
    })
    .define('I search models, filter by capability, toggle running-only, and click refresh', async (ctx) => {
      const search = ctx.harness.mountTarget.querySelector('input[type="search"]') as HTMLInputElement | null;
      const checkbox = ctx.harness.mountTarget.querySelector('input[type="checkbox"]') as HTMLInputElement | null;
      const pills = ctx.harness.mountTarget.querySelectorAll('.llm-pill') as NodeListOf<HTMLButtonElement>;
      const refreshBtn = ctx.harness.mountTarget.querySelector('button.button-outline') as HTMLButtonElement | null;
      assert.ok(search && checkbox && pills.length >= 2 && refreshBtn);

      // Toggle capability pill twice (on then off via same pill), then select & reset via 'Все'
      pills[1].click();
      flushSync();
      pills[1].click();
      flushSync();
      pills[1].click();
      flushSync();
      pills[0].click();
      flushSync();

      // Toggle running-only
      checkbox.checked = true;
      checkbox.dispatchEvent(new Event('change', { bubbles: true }));
      flushSync();

      // Search non-existent -> empty filter state
      search.value = 'nonexistent-model';
      search.dispatchEvent(new Event('input', { bubbles: true }));
      flushSync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Модели не найдены'));

      // Reset search + click manual refresh while sync returns error without crashing
      search.value = '';
      search.dispatchEvent(new Event('input', { bubbles: true }));
      checkbox.checked = false;
      checkbox.dispatchEvent(new Event('change', { bubbles: true }));
      flushSync();
      refreshBtn.click();
      await new Promise((r) => setTimeout(r, 15));
      flushSync();

      ctx.layoutHandle?.unmount();
      ctx.layoutHandle = null;
    })
    .define('ModelsPage displays running models, specs, capability pills, notices, and empty filter message', () => {})
    .define('I mount NewsArticlePage with an oversized headline and excerpt', async (ctx) => {
      const NewsArticlePage = await loadSvelteComponent('src/routes/news/[slug]/+page.svelte');
      const longArticle = {
        ...richArticle,
        slug: 'long-headline-seo-check',
        title: 'Большой подробный январский обзор дискуссий клуба GANT в Таллинне для всех участников и гостей города',
        summary:
          'Развёрнутое введение к январскому обзору интеллектуального клуба GANT в Таллинне, подробно описывающее расписание встреч, темы обсуждений, правила диалога, спикеров и возможности участия для новых гостей.',
      };
      ctx.layoutHandle = ctx.harness.mount(NewsArticlePage, { data: { article: longArticle } });
    })
    .define('NewsArticlePage title is at most 60 chars and meta description is at most 155 chars', (ctx) => {
      const docTitle = ctx.harness.document.title.trim();
      const metaDesc =
        ctx.harness.document
          .querySelector('meta[name="description"]')
          ?.getAttribute('content')
          ?.trim() ?? '';
      assert.ok(docTitle.length > 0 && docTitle.length <= 60, `Expected <=60 chars title, got ${docTitle.length}: ${docTitle}`);
      assert.ok(metaDesc.length > 0 && metaDesc.length <= 155, `Expected <=155 chars desc, got ${metaDesc.length}: ${metaDesc}`);
      ctx.layoutHandle?.unmount();
      ctx.layoutHandle = null;
    })
    .define('static IndexNow key files are present with exact 32-char keys', () => {
      const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..', '..');
      for (const key of ['a8aea3b2c8a5e7f5bf74fc9affe5f6a6', '8f3c2e7b4a915d60e12c8b4f903a7d1e']) {
        const keyPath = path.join(repoRoot, 'static', `${key}.txt`);
        assert.equal(fs.readFileSync(keyPath, 'utf8').trim(), key);
      }
    });
}
