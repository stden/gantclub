Feature: GANT Club Rust Backend API, MCP Server, Membership, Fienta Sync, and Ollama Inventory
  As an organizer, club member, or AI client
  I want the Axum + PostgreSQL backend to enforce auth, optimistic locking, MCP contracts, and external integrations
  So that content updates, membership workflows, and automated syncs stay safe and predictable

  Scenario: Admin login, session cookie, CSRF origin guard, rate limit, and logout
    Given a clean GANT Club backend configured with password auth
    When an editor submits the wrong password twice then logs in with valid credentials
    Then the session cookie authenticates GET /api/admin/me as "editor"
    When an untrusted Origin header posts to /api/admin/events
    Then the mutation is rejected with HTTP 403
    When the editor logs out over HTTPS proxy headers
    Then the session cookie is cleared with Max-Age=0 and Secure

  Scenario: Admin event CRUD, optimistic If-Match conflict, article publish rebuild, and backup restore
    Given an authenticated editor session on the backend
    When the editor creates and updates an event with a matching If-Match header
    Then reusing the stale event version is rejected with HTTP 409
    When the editor deletes the event and restores the pre-edit backup snapshot
    Then the event catalog returns to its pre-edit snapshot
    When the editor creates a draft article and publishes it
    Then publish state starts a stubbed static rebuild cleanly

  Scenario: MCP JSON-RPC public read tools, announcement parser, and Bearer-protected site_texts and event writes
    Given a clean GANT Club backend with MCP Bearer token configured
    When a public client calls MCP "get_club_info" and reads discovery metadata
    Then public club metadata matches the API discovery URL
    When a public client parses a club announcement via MCP "parse_announcement"
    Then the parsed draft extracts event title, tracking-free ticket link, and Telegram fallback
    When an anonymous client calls MCP "create_event" without Bearer auth
    Then the MCP server rejects the write request with isError true
    When an authorized MCP client updates, fetches, and resets site text "hero.subtitle" and creates an event
    Then MCP "list_events" finds the created event and reset restores default copy

  Scenario: Member application, personal access-code login, profile save, and admin directory
    Given a clean GANT Club backend with empty member directory
    When an applicant submits a membership application for "anna@example.org"
    Then an access code is issued and duplicate application returns null
    When the applicant signs in via personal access code and updates occupation to "CTO"
    Then GET /api/member/session shows provisional status and occupation "CTO"
    When an authenticated editor lists /api/admin/members
    Then the directory includes "anna@example.org"

  Scenario: Fienta organizer sync imports multilingual events and handles upstream errors via wiremock
    Given a local mock Fienta server returning RU, ET, and EN event feeds
    When an authenticated editor triggers POST /api/admin/fienta-sync twice
    Then the first sync imports the event across locales and the second reports unchanged
    When Fienta returns HTTP 503
    Then POST /api/admin/fienta-sync responds with HTTP 502

  Scenario: Local Ollama LLM catalog merges installed and running models via loopback wiremock
    Given a local loopback mock Ollama daemon returning tags and running processes
    When an authenticated editor queries GET /api/admin/llm-models
    Then the catalog reports 2 local models with 1 running and qwen3 prioritized

  Scenario: Full MCP JSON-RPC tool catalog covers events, venues, search, articles, site texts, and Ollama
    Given a clean GANT Club backend with MCP Bearer token configured
    When a client queries MCP initialize and tools/list
    Then MCP exposes all 22 registered tools
    When a client exercises public read tools across events, venues, search, articles, site texts, and Ollama
    Then every public MCP read tool returns structured content and handles missing items cleanly
    When an authorized MCP client updates and deletes an event and manages an article lifecycle
    Then unauthenticated article writes and unknown tools are rejected with isError true

  Scenario: Admin UI assets, image upload and preview, announcement parser HTTP, article deletion, and validation errors
    Given an authenticated editor session on the backend
    When a visitor checks admin health and static admin UI assets
    Then the backend serves the admin shell and redirects /admin to /admin/
    When the editor uploads a valid image, fetches its preview, and tests invalid image and event payloads
    Then valid previews return HTTP 200 and invalid payloads return HTTP 400 or 404
    When the editor parses a rich announcement, manages articles, and checks publish and sync status
    Then all admin management endpoints respond with expected JSON contracts

  Scenario: Member email OTP verification, checkout fallback, profile save, refresh, admin role management, reset, and logout
    Given a clean GANT Club backend with custom OTP email sender and admin email "admin@example.org"
    When "member@example.org" starts OTP login, fails with a wrong code, then verifies the captured OTP code
    Then checkout reports billing unavailable with HTTP 503 and profile save plus refresh succeed
    When "admin@example.org" signs in via OTP, reads the directory, and promotes "member@example.org" to admin
    Then non-admin directory access returns HTTP 403 and reset plus logout clear cookies cleanly

  Scenario: Member OAuth provider start, CSRF origin check, and callback error redirects
    Given a clean GANT Club backend with Google, Facebook, and Telegram OAuth configured
    When a guest checks available OAuth providers and starts Google OAuth
    Then Google returns an authorization URL with state cookie while unknown providers return 404 and bad Origin returns 403
    When OAuth callbacks arrive with access_denied or missing state
    Then the backend redirects cancelled auth to /account/?auth=cancel and invalid state to /account/?auth=failed

  Scenario: Membership availability rules and Fienta billing client behavior
    When membership availability and subscription window boundary rules are evaluated
    Then ticket stock limits, overflow guards, and 7-day renewal flags match formal specifications
    When Fienta payment URLs and client configuration are exercised across public and invalid inputs
    Then payment URLs include expected step parameters and unconfigured billing returns safe defaults

  Scenario: Rich Fienta organizer sync normalizes HTML paragraphs, strips legal entities, and handles free and sold-out events
    Given a local mock Fienta server returning rich HTML, legal entities, free tickets, and sold-out variants
    When an authenticated editor triggers POST /api/admin/fienta-sync once
    Then imported events strip legal entity names and preserve normalized paragraphs and localized titles
