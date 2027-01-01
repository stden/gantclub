Feature: SEO Feeds, Catalog Validation, Calendar, Articles, and Local LLM Domain Logic
  As a club organizer, visitor, or AI assistant
  I want sitemap, RSS, LLM feeds, event validation, articles, and local Ollama normalization to hold strict invariants
  So that public feeds, calendars, and admin catalogs stay accurate and resilient

  Scenario: SEO XML sitemap, RSS feed, and LLM feeds cover events, articles, and online venues
    Given a mixed catalog of upcoming, past, online, and archived events with published and draft articles
    When I generate the sitemap XML, RSS XML, and llms-full.txt feeds
    Then all three feeds include active events, published articles, and exclude draft articles

  Scenario: Event validation, Tallinn DST timestamps, summaries, neighbors, and calendar links
    Given a mixed catalog of upcoming, past, online, and archived events with published and draft articles
    When I exercise event validation rules, Tallinn DST conversion, summaries, and topic neighbors
    Then invalid event records are rejected with clear errors and valid helpers preserve Tallinn offsets
    When I generate ICS calendars, ticket links, online event schema, Fienta payment URLs, and topic lookups
    Then calendar escaping, UTM parameters, VirtualLocation schema, and topic slugs match club contracts

  Scenario: Article validation, normalization, markdown block parsing, and summaries
    When I validate invalid and valid article records and normalize optional metadata
    Then malformed articles throw errors and parsed blocks include unclosed code fences

  Scenario: Local Ollama loopback validation, catalog normalization, and fetch fallbacks
    When I validate loopback Ollama URLs, format sizes and contexts, and normalize mock tags and running processes
    Then cloud and remote models are excluded and running models sort first
    When I fetch local and MCP LLM catalogs under success, HTTP error, and network failure conditions
    Then unavailable backends degrade gracefully to empty catalogs
