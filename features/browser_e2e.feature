Feature: End-to-End Real Browser BDD Journeys
  As a visitor to gantclub.ee in Chromium
  I want seasonal visuals, event filters, multilingual pages, and membership flows to work reliably
  So that mobile and desktop visitors experience zero regressions

  Scenario: Seasonal holiday effects toggle and celebrate fireworks in desktop Chromium
    Given a desktop browser viewport of 1280 by 900
    And the browser clock is fixed to "2026-12-24T18:00:00Z"
    When I visit "/"
    Then the holiday layer is visible in phase "christmas" with active canvas
    When I click the holiday toggle button to disable effects
    Then localStorage "gantclub:holiday-effects" is "off" and canvas is removed
    When I click the holiday toggle button to enable effects
    Then localStorage "gantclub:holiday-effects" is "on" and canvas is visible
    And the page has no horizontal overflow or page errors

  Scenario: Seasonal holiday effects toggle in mobile Chromium
    Given a mobile browser viewport of 375 by 850
    And the browser clock is fixed to "2026-12-24T18:00:00Z"
    When I visit "/"
    Then the holiday layer is visible in phase "christmas" with active canvas
    When I click the holiday toggle button to disable effects
    Then localStorage "gantclub:holiday-effects" is "off" and canvas is removed
    When I click the holiday toggle button to enable effects
    Then localStorage "gantclub:holiday-effects" is "on" and canvas is visible
    And the page has no horizontal overflow or page errors

  Scenario: Upcoming schedule and archive topic filtering in real browser
    Given a desktop browser viewport of 1280 by 900
    And the browser clock is fixed to "2026-12-22T12:00:00Z"
    When I visit "/events/"
    Then upcoming events load and any category filter narrows and resets cleanly
    When I visit "/events/archive/"
    Then clicking a topic pill narrows archive groups and resetting restores all topics
    And the page has no horizontal overflow or page errors

  Scenario: Multilingual language switcher navigates across RU, EN, ET, and UK
    Given a desktop browser viewport of 1280 by 900
    And the browser clock is fixed to "2026-12-22T12:00:00Z"
    When I visit "/"
    And I switch languages via the header switcher across "en", "et", "uk", and "ru"
    Then each localized landing page sets the matching hero language cleanly
    And the page has no horizontal overflow or page errors

  Scenario: Member application submission, personal access code, and profile cabinet open in Chromium
    Given a mobile browser viewport of 375 by 850 with mocked member API
    When I visit "/account/"
    And I submit the public membership form for "anna@example.org"
    Then the secret access code card displays "BDD-CODE-2026"
    When I submit the open-account form on the confirmation view
    Then the member cabinet opens with profile heading "Личный кабинет"
    And the page has no horizontal overflow or page errors
