Feature: Tallinn Venues Explorer and Leaflet Map
  As a visitor planning to attend an event
  I want to browse venues, view upcoming and past talks, handle map outages, and use deep links
  So that finding event locations in Tallinn is effortless

  Scenario: Selecting venues, plural/singular badges, IMO Lounge guide, and reset button
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    And the page URL is "https://gantclub.ee/?venue=lootsi-8"
    When I mount VenuesMap with IMO Lounge multi-event, single-event districtless, and archive-only venues
    Then the requested venue "IMO Lounge" is active with IMO Lounge guide
    When the IntersectionObserver fires intersecting then non-intersecting
    Then the interactive Leaflet map initializes and shows "Показать весь Таллинн"
    When a Leaflet tileerror occurs and then tileload recovers
    Then the OpenStreetMap warning appears on outage and clears on recovery
    When I click the second venue and click a Leaflet marker
    Then the active venue detail updates without a district prefix when absent
    When I click the reset map button
    Then fitBounds is invoked on the Leaflet map
    When I unmount VenuesMap
    Then the Leaflet map controller is destroyed

  Scenario: VenuesMap with single empty-observer and empty venues array
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount VenuesMap with zero venues
    Then no reset button or venue detail card is rendered
    And unmounting leaves destroyed count at 0

  Scenario: VenuesMap handles valid and malformed hash deep links and missing IntersectionObserver
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I resolve venue hashes including valid, malformed, and legacy IMO Lounge links
    And I mount VenuesMap without IntersectionObserver or preselected venue
    Then the Leaflet map fits all venue bounds immediately
