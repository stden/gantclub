Feature: Site Navigation, I18n Overviews, News, Sitemap, Models, Layout, and Error Pages
  As a visitor using GANT Club in any language
  I want responsive navigation, translated overviews, news filtering, local LLM catalog, and reliable layout behavior
  So that every route works cleanly across locales and interactions

  Scenario: Root layout clock timers with and without requestIdleCallback plus visibility refresh
    Given requestIdleCallback is supported on window
    When I mount LayoutPage with HolidayEffects at "/en/"
    And I dispatch document visibilitychange and unmount LayoutPage
    Then skip link renders in English and idle callback was cleared cleanly
    When requestIdleCallback is disabled on window
    And I mount LayoutPage without siteTexts at "/uk/" and unmount
    Then setTimeout fallback schedules clock refresh cleanly

  Scenario: SiteHeader mobile menu keyboard escape, focusout, and desktop media resize
    Given the page URL is "https://gantclub.ee/"
    When I mount SiteHeader
    And I open the mobile menu and press key "Enter" then "Escape"
    Then mobile menu stays open on Enter and closes returning focus to summary on Escape
    When I press "Escape" while mobile menu is closed
    Then mobile menu remains closed safely
    When I open mobile menu and focus moves outside vs inside the menu
    Then outside focusout closes the menu while inside focusout keeps it open
    When desktop media query changes to matches
    Then mobile menu closes on desktop switch

  Scenario: Localized Home, EN, ET, and UK overviews plus About, Contacts, SiteFooter, Error, PageMeta, Wordmark, and ImoLoungeGuide
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount HomePage with 0, 1, and multiple upcoming events plus past events
    And I mount EnPage, EtPage, and UkPage with rawEvents, mixed offers, Telegram registration, IMO Lounge, districtless venue, and empty states
    And I mount EnEventsPage, EtEventsPage, and UkEventsPage with paid, free, Telegram, past, and empty event sets
    And I mount AboutPage, ContactsPage, SiteFooter across all locales, Wordmark, ErrorPage for 404 and 500, PageMeta defaults vs overrides, and ImoLoungeGuide across all locales and compact mode
    Then all localized pages and UI primitives render without missing branches

  Scenario: News index filtering and News article TOC and markdown block variants
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount NewsPage with published articles and empty articles
    And I filter NewsPage by "article", "news", and ""
    Then NewsPage updates visible cards accurately
    When I mount NewsArticlePage with rich multi-heading article and minimal news post
    Then rich article renders TOC, quotes, headings, lists, and source link while minimal omits optional blocks

  Scenario: Sitemap covers populated and empty sections
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount SitemapPage with events and articles and then with empty lists
    Then SitemapPage renders populated sections and hides empty sections cleanly

  Scenario: Local LLM models page handles live mount sync, filtering, errors, and empty states
    When I mount ModelsPage with live sync success, error fallback, and empty offline state
    And I search models, filter by capability, toggle running-only, and click refresh
    Then ModelsPage displays running models, specs, capability pills, notices, and empty filter message

  Scenario: NewsArticlePage clamps SEO title and description and static IndexNow key files exist
    When I mount NewsArticlePage with an oversized headline and excerpt
    Then NewsArticlePage title is at most 60 chars and meta description is at most 155 chars
    And static IndexNow key files are present with exact 32-char keys
