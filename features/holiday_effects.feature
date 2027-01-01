Feature: Seasonal Christmas and New Year Effects
  As a visitor to GANT Discussion Club in Tallinn
  I want atmospheric winter salon visuals that I can control
  So that festive effects delight me while respecting motion preferences

  Background:
    Given the viewport is 1280 by 900 pixels with scale 1

  Scenario: Christmas garland, 3D baubles, and 2027 countdown render in season with default locale
    Given the clock is set to "2026-12-24T20:00:00+02:00"
    When I mount HolidayEffects with omitted locale
    Then the holiday layer has phase "christmas"
    And the document root has class "holiday-active"
    And the holiday control pill shows "С Рождеством! · 7 дн. до 2027"
    And the garland SVG renders pine needles, 3D baubles, and radial glow halos

  Scenario: Off-season hides all holiday elements and clears active document class
    Given the clock is set to "2026-07-01T12:00:00+03:00"
    When I mount HolidayEffects for locale "ru"
    Then the holiday layer is not rendered
    And the document root does not have class "holiday-active"

  Scenario Outline: Multilingual countdown badge renders across all locales and phases
    Given the clock is set to "<timestamp>"
    When I mount HolidayEffects for locale "<locale>"
    Then the holiday layer has phase "<phase>"
    And the holiday control pill shows "<badge>"

    Examples:
      | timestamp                 | locale | phase    | badge                         |
      | 2026-12-24T20:00:00+02:00 | en     | christmas | Merry Christmas! · 7 d to 2027 |
      | 2026-12-24T20:00:00+02:00 | et     | christmas | Häid jõule! · 7 p kuni 2027    |
      | 2026-12-24T20:00:00+02:00 | uk     | christmas | З Різдвом! · 7 дн. до 2027     |
      | 2027-01-01T12:00:00+02:00 | en     | new-year  | Happy New Year 2027!           |
      | 2027-01-01T12:00:00+02:00 | uk     | new-year  | З Новим 2027 роком!            |

  Scenario: Canvas renders snow layers, pointer glints, resize, visibility, and fireworks
    Given the clock is set to "2026-12-24T20:00:00+02:00"
    And the device window size is 0 by 0 with scale 0
    When I mount HolidayEffects for locale "ru"
    And I launch festive fireworks and trigger canvas animation frames
    Then the canvas context receives snow, crystal, bokeh, trail, shockwave, and spark calls
    When I move the pointer across the viewport at zero width and normal width
    And I resize the viewport cleanly by small and large deltas
    And I toggle tab visibility between hidden and visible
    Then the animation frames pause while hidden and resume when visible
    When I unmount HolidayEffects
    Then the document root does not have class "holiday-active"

  Scenario: Null canvas 2D context degrades gracefully without throwing
    Given the clock is set to "2026-12-24T20:00:00+02:00"
    And the canvas 2D context is unavailable
    When I mount HolidayEffects for locale "ru"
    Then the holiday layer has phase "christmas"
    And zero animation frames are scheduled

  Scenario: Toggling holiday effects persists preference and reduced-motion override
    Given the clock is set to "2026-12-31T21:00:00+02:00"
    And the browser prefers reduced motion initially "true"
    When I mount HolidayEffects for locale "ru"
    And I run scheduled timers for New Year peak
    Then the holiday toggle aria-pressed is "true"
    When I change reduced motion preference to "false"
    And I trigger pointer sparkles and celebrate after enabling manual override
    And I click the holiday toggle button to turn effects off
    Then localStorage stores holiday preference "off"
    And the canvas is removed from the DOM
    When I click the holiday toggle button to turn effects on
    And I run scheduled timers for New Year peak
    And I advance animation frames
    Then localStorage stores holiday preference "on"
    And the holiday canvas is visible in the DOM

  Scenario: Celebrating while reduced-motion paused forces festive fireworks on
    Given the clock is set to "2026-12-24T20:00:00+02:00"
    And the browser prefers reduced motion initially "true"
    When I mount HolidayEffects for locale "en"
    And I click the celebrate fireworks button
    And I run scheduled timers for New Year peak
    And I advance animation frames
    Then localStorage stores holiday preference "on"
    And the canvas context receives snow, crystal, bokeh, trail, shockwave, and spark calls

  Scenario: New Year peak automatically launches welcome fireworks when motion is allowed
    Given the clock is set to "2027-01-01T01:00:00+02:00"
    And the browser prefers reduced motion initially "false"
    When I mount HolidayEffects for locale "et"
    And I run scheduled timers for New Year peak
    And I advance animation frames
    Then the holiday control pill shows "Head uut 2027. aastat!"
    And the canvas context receives snow, crystal, bokeh, trail, shockwave, and spark calls

  Scenario: Holiday helpers handle off-season countdown, hours badge, storage errors, and snow wrapping
    When I exercise holiday countdown, storage failures, and snowflake boundary wrapping
    Then every holiday domain edge case degrades safely without throwing
