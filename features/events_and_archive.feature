Feature: Events Schedule, Archive Filtering, Event Detail, Event Card, and Hero
  As a visitor exploring club discussions
  I want to filter upcoming and archived events, inspect event programs, and use hero/ticket cards
  So that all event views behave consistently across states and languages

  Scenario: Upcoming events page filters categories and handles empty state
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount EventsPage with two categories of upcoming events
    And I select category "Технологии" then reset to all categories
    Then only matching category cards render during filter and both return on reset
    When I mount EventsPage with zero events
    Then UpcomingEmpty renders with Telegram link

  Scenario: Archive page filters topic pills and resets to all topics
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount ArchivePage with two topics of past events
    And I click the first topic pill and then click all topics
    Then the archive filters by selected topic and restores all groups on reset
    When I mount ArchivePage with zero events
    Then UpcomingEmpty renders on archive page

  Scenario: EventCard covers featured, standard, compact, speakers, languages, ticketNote, and Telegram fallback
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount EventCard matrix covering all card variants and metadata combinations
    Then every card renders expected ticket, Telegram, meta, speaker, language, and status markup

  Scenario: EventDetailPage covers gallery, full program, postponed, IMO Lounge, missing address, and related events
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount EventDetailPage with rich IMO Lounge postponed event and related events
    Then the gallery, topic sections, key question, closing note, IMO Lounge guide, and related list render
    When I mount EventDetailPage with streetless venue, free registrationNote, Telegram link, and zero related events
    Then address clarification hint and Telegram registration button render cleanly
    When I mount EventDetailPage with past archived event and zero optional fields
    Then the archived breadcrumb and past Telegram callout render cleanly

  Scenario: ClubHero covers omitted locale, 4 locales, paid/free/telegram/no-offer, and missing featured image or venue
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount ClubHero across omitted locale, "ru", "en", "et", "uk", and no-featured states
    Then each ClubHero renders the right CTA button and fallback values

  Scenario: Topic hub page covers upcoming topic events, club fallback upcoming, archive list, FAQ, and empty states
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount TopicPage across populated, club-upcoming fallback, and empty states
    Then TopicPage renders topic heading, event cards, FAQ items, and cross-topic links

  Scenario: EventDetailPage clamps long event SEO titles to 60 chars and meta descriptions to 155 chars
    Given the clock is set to "2027-01-10T10:00:00+02:00"
    When I mount EventDetailPage with an oversized title and description
    Then document title is at most 60 chars and meta description is at most 155 chars
