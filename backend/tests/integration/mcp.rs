use super::*;

async fn call(app: &Router, admin: bool, name: &str, args: Value) -> Result<Value, Value> {
    let mut req = Request::post("/api/mcp");
    if admin {
        req = req.header(header::AUTHORIZATION, "Bearer test-mcp-token");
    }
    let body = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": name, "arguments": args}
    });
    let (_, reply) = send(app, req, body, 200).await;
    let result = &reply["result"];
    if result["isError"] == true {
        return Err(result.clone());
    }
    assert!(result["structuredContent"].is_object(), "{name}: {reply}");
    Ok(result["structuredContent"].clone())
}

async fn resource(app: &Router, uri: &str) -> Value {
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "resources/read", "params": {"uri": uri}
    });
    let (_, reply) = send(app, Request::post("/api/mcp"), request, 200).await;
    let content = &reply["result"]["contents"][0];
    assert_eq!(content["uri"], uri);
    assert_eq!(content["mimeType"], "application/json");
    serde_json::from_str(content["text"].as_str().unwrap()).unwrap()
}

#[tokio::test]
async fn public_resources_match_the_corresponding_read_tools() {
    let (app, _dir) = app().await;
    let info = call(&app, false, "get_club_info", json!({})).await.unwrap();
    assert_eq!(info["feeds"]["mcp"], "https://gantclub.ee/api/mcp");
    assert_eq!(resource(&app, "gantclub://site/info").await, info);
    let venues = call(&app, false, "list_venues", json!({})).await.unwrap();
    assert_eq!(
        resource(&app, "gantclub://venues").await["venues"],
        venues["venues"]
    );
    let (_, discovery) = send(
        &app,
        Request::get("/.well-known/mcp.json"),
        json!(null),
        200,
    )
    .await;
    assert!(discovery["name"].is_string());
}

#[tokio::test]
async fn event_writes_update_public_filters_and_reject_stale_versions() {
    let (app, _dir) = app().await;
    let public = |name, args| call(&app, false, name, args);
    let admin = |name, args| call(&app, true, name, args);
    let event = json!({"event": {
        "id": "talk-1", "slug": "moon", "startDate": "2099-01-01T18:00:00+02:00",
        "title": {"ru": "Луна"}, "description": {"ru": "Затмение"},
        "category": "Наука", "venue": {"name": "Hall", "streetAddress": "Tondi 27"},
        "offers": [{"price": 15, "currency": "EUR", "availability": "available",
                    "url": "https://fienta.com/moon"}]
    }});
    assert!(public("create_event", event.clone()).await.is_err());
    let created = admin("create_event", event).await.unwrap();
    assert_eq!(created["event"]["id"], "talk-1");

    let filters = json!({"category":"наука", "venue":"TONDI", "query":"ЗАТМЕНИЕ"});
    let list = public("list_events", filters).await.unwrap();
    assert_eq!(list["scope"], "upcoming");
    assert_eq!(
        resource(&app, "gantclub://events/schedule").await["events"],
        list["events"]
    );
    assert_eq!(list["events"][0]["status"], "registration-open");
    assert_eq!(list["events"][0]["venueKey"], "tondi-27");
    let ticket = list["events"][0]["ticketOffer"]["url"].as_str().unwrap();
    assert!(ticket.contains("utm_campaign=moon"));
    for filter in [
        json!({"scope":"past"}),
        json!({"venue":"Museum"}),
        json!({"category":"Спорт"}),
        json!({"query":"Марс"}),
    ] {
        let empty = public("list_events", filter.clone()).await.unwrap();
        assert_eq!(empty["count"], 0, "{filter}");
    }
    let search = public("search_site", json!({"query":" НАУКА "}))
        .await
        .unwrap();
    assert_eq!(search["events"][0]["slug"], "moon");

    let change = json!({
        "slug":"moon", "expectedVersion":created["version"],
        "event":{"startDate":"2001-01-01T18:00:00+02:00"}
    });
    let updated = admin("update_event", change.clone()).await.unwrap();
    assert_ne!(created["version"], updated["version"]);
    assert!(admin("update_event", change).await.is_err());
    assert!(admin(
        "update_event",
        json!({"slug": "moon", "event": {"title": 12345}})
    )
    .await
    .is_err());
    let mut delete = json!({"id":"talk-1", "expectedVersion":created["version"]});
    assert!(admin("delete_event", delete.clone()).await.is_err());

    let details = public("get_event", json!({"id":"talk-1"})).await.unwrap();
    assert_eq!(details["title"], "Луна");
    assert_eq!(details["status"], "completed");
    assert!(details["ticketOffer"].is_null());
    for (scope, count) in [("upcoming", 0), ("past", 1), ("all", 1)] {
        let list = public("list_events", json!({"scope":scope})).await.unwrap();
        assert_eq!(list["count"], count, "{scope}");
    }

    delete["expectedVersion"] = updated["version"].clone();
    assert!(public("delete_event", delete.clone()).await.is_err());
    let deleted = admin("delete_event", delete).await.unwrap();
    assert_eq!(deleted["deletedId"], "talk-1");
    assert!(public("get_event", json!({"slug":"moon"})).await.is_err());
}

#[tokio::test]
async fn draft_is_hidden_from_public_lookups_and_body_search_until_publication() {
    let (app, _dir) = app().await;
    let public = |name, args| call(&app, false, name, args);
    let admin = |name, args| call(&app, true, name, args);
    let draft = json!({
        "slug":"report", "status":"draft", "title":{"ru":"Итоги", "en":"Report"},
        "summary":"Встреча", "body":"Обсуждали кометы", "sourceUrl":"https://example.org/news"
    });
    let created = admin("create_article", draft).await.unwrap();
    assert_eq!(created["rebuildTriggered"], false);
    let key = json!({"id":created["article"]["id"]});
    let query = json!({"query":"КОМЕТЫ"});
    let missing = public("get_article", json!({"slug":"missing"}))
        .await
        .unwrap_err();
    assert_eq!(
        public("get_article", key.clone()).await.unwrap_err(),
        missing
    );
    let results = public("search_site", query.clone()).await.unwrap();
    assert_eq!(results["articles"], json!([]));
    assert_eq!(
        resource(&app, "gantclub://articles").await["articles"],
        json!([])
    );
    let private = admin("get_article", key.clone()).await.unwrap();
    assert_eq!(private["body"], "Обсуждали кометы");

    let publish = json!({
        "slug":"report", "status":"published", "expectedVersion":private["version"],
        "sourceUrl":null
    });
    let published = admin("update_article", publish).await.unwrap();
    assert_eq!(published["rebuildTriggered"], true);
    let visible = public("get_article", key).await.unwrap();
    assert_eq!(visible["body"], private["body"]);
    assert_eq!(
        resource(&app, "gantclub://articles").await["articles"][0]["body"],
        visible["body"]
    );
    assert!(visible["sourceUrl"].is_null());
    let results = public("search_site", query).await.unwrap();
    assert_eq!(results["articles"][0]["title"], "Итоги");

    // list_articles filters & empty search_site
    let filtered = public("list_articles", json!({"kind": "news", "query": "Итоги"}))
        .await
        .unwrap();
    assert_eq!(filtered["count"], 1);
    let empty_kind = public("list_articles", json!({"kind": "article"}))
        .await
        .unwrap();
    assert_eq!(empty_kind["count"], 0);
    assert!(public("search_site", json!({"query": "   "}))
        .await
        .is_err());

    // parse_announcement tool
    let parsed = public(
        "parse_announcement",
        json!({"text": "ИИ И БУДУЩЕЕ\nДата: 12 мая 2027\nМесто: Telliskivi 60"}),
    )
    .await
    .unwrap();
    assert_eq!(parsed["draft"]["category"], "Технологии");

    // get_event_calendar valid & missing
    let _ = admin(
        "create_event",
        json!({"event": {
            "id": "cal-ev", "slug": "cal-ev", "startDate": "2099-06-01T18:00:00+03:00",
            "title": {"ru": "Календарь"}, "description": {"ru": "Тест"},
            "category": "Дискуссия"
        }}),
    )
    .await
    .unwrap();
    let cal = public("get_event_calendar", json!({"slug": "cal-ev"}))
        .await
        .unwrap();
    assert!(cal["ics"].as_str().unwrap().contains("BEGIN:VCALENDAR"));
    assert!(cal["googleCalendarUrl"]
        .as_str()
        .unwrap()
        .contains("calendar.google.com"));
    assert!(public("get_event_calendar", json!({"slug": "missing"}))
        .await
        .is_err());

    // delete_article auth, stale version, success, missing
    let mut del_args = json!({"slug": "report", "expectedVersion": private["version"]});
    assert!(public("delete_article", del_args.clone()).await.is_err());
    assert!(admin("delete_article", del_args.clone()).await.is_err());
    del_args["expectedVersion"] = published["version"].clone();
    let deleted = admin("delete_article", del_args.clone()).await.unwrap();
    assert!(deleted["deletedId"].is_string());
    assert!(admin("delete_article", del_args).await.is_err());

    // Invalid bearer token rejected for writes
    let bad_auth = Request::post("/api/mcp").header(header::AUTHORIZATION, "Bearer wrong-token");
    let (_, bad_reply) = send(
        &app,
        bad_auth,
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
               "params": {"name": "create_article", "arguments": {}}}),
        200,
    )
    .await;
    assert_eq!(bad_reply["result"]["isError"], true);

    // Additional MCP validation & admin draft filter branches
    assert!(public("get_event", json!({})).await.is_err());
    assert!(public("get_article", json!({})).await.is_err());
    assert!(admin("create_event", json!({})).await.is_err());
    assert!(admin("update_event", json!({"id": "missing"}))
        .await
        .is_err());
    assert!(admin("create_article", json!({})).await.is_err());
    assert!(admin("update_article", json!({"id": "missing"}))
        .await
        .is_err());
    assert!(admin("delete_event", json!({})).await.is_err());
    let draft2 = admin(
        "create_article",
        json!({"slug": "d2", "status": "draft", "title": "D2", "summary": "S2", "body": "B2"}),
    )
    .await
    .unwrap();
    assert_eq!(draft2["article"]["status"], "draft");
    let admin_drafts = admin("list_articles", json!({"status": "draft"}))
        .await
        .unwrap();
    assert_eq!(admin_drafts["count"], 1);
    let admin_all = admin("list_articles", json!({"status": "all"}))
        .await
        .unwrap();
    assert_eq!(admin_all["count"], 1);

    // Extra validation errors
    assert!(admin("delete_article", json!({})).await.is_err());
    assert!(admin("create_article", json!({"slug": "bad"}))
        .await
        .is_err());
    assert!(admin(
        "update_article",
        json!({"slug": "d2", "status": "bogus", "expectedVersion": draft2["version"]}),
    )
    .await
    .is_err());

    // Router without configured mcp_admin_token rejects writes even with a Bearer header
    let pool = test_pool().await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let store = ContentStore::new(pool.clone(), root.clone(), root.join("uploads"));
    let cfg = AdminConfig {
        username: "editor".into(),
        password_hash: String::new(),
        session_secret: "sec".into(),
        port: 0,
        mcp_admin_token: None,
        database_url: String::new(),
    };
    let no_token_app = build_app(
        cfg,
        &MemberEnv::from_map(Default::default()),
        store,
        pool,
        root,
        0,
        None,
    );
    let denied = call(&no_token_app, true, "create_article", json!({})).await;
    assert!(denied.is_err());
}

#[tokio::test]
async fn read_tools_report_catalog_errors_instead_of_returning_empty_success() {
    // All injected rows live in test_pool's isolated temporary PostgreSQL schema.
    let pool = test_pool().await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let config = AdminConfig {
        username: "editor".into(),
        password_hash: String::new(),
        session_secret: "test".into(),
        port: 0,
        mcp_admin_token: None,
        database_url: String::new(),
    };
    let store = ContentStore::new(pool.clone(), root.clone(), root.join("uploads"));
    let app = build_app(
        config,
        &MemberEnv::from_map(Default::default()),
        store,
        pool.clone(),
        root,
        0,
        None,
    );

    sqlx::query(
        "INSERT INTO articles (position, id, slug, kind, status, published_at, payload)
         VALUES (0, 'bad-article', 'bad-article', 'news', 'published', '2027-01-01', $1)",
    )
    .bind(json!({"invalid": true}))
    .execute(&pool)
    .await
    .unwrap();
    let assert_read_failure = |method: &str, params: Value| {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let app = app.clone();
        async move {
            let req = Request::post("/api/mcp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(request.to_string()))
                .unwrap();
            let response = app.oneshot(req).await.unwrap();
            let status = response.status();
            let data = response.into_body().collect().await.unwrap().to_bytes();
            let reply: Value = serde_json::from_slice(&data).unwrap();
            assert!(
                reply["error"].is_object() || reply["result"]["isError"] == true,
                "{status}: {request}: {reply}"
            );
            assert!(reply["result"]["structuredContent"].is_null());
        }
    };
    let article_tools = [
        ("list_articles", json!({})),
        ("get_article", json!({"slug": "bad-article"})),
        ("search_site", json!({"query": "article"})),
    ];
    for (name, arguments) in article_tools {
        assert_read_failure("tools/call", json!({"name": name, "arguments": arguments})).await;
    }
    assert_read_failure("resources/read", json!({"uri": "gantclub://articles"})).await;
    // The event catalog must remain readable after an independent article failure.
    assert_eq!(
        call(&app, false, "list_events", json!({})).await.unwrap()["count"],
        0
    );

    sqlx::query(
        "INSERT INTO events (position, id, slug, start_date, status, category, payload)
         VALUES (0, 'bad-event', 'bad-event', '2027-01-01', 'scheduled', 'Talk', $1)",
    )
    .bind(json!({"invalid": true}))
    .execute(&pool)
    .await
    .unwrap();
    for (name, arguments) in [
        ("list_events", json!({})),
        ("get_event", json!({"slug": "bad-event"})),
        ("list_venues", json!({})),
        ("search_site", json!({"query": "event"})),
        ("get_event_calendar", json!({"slug": "bad-event"})),
        ("parse_announcement", json!({"text": "Test announcement"})),
    ] {
        assert_read_failure("tools/call", json!({"name": name, "arguments": arguments})).await;
    }
    for uri in ["gantclub://events/schedule", "gantclub://venues"] {
        assert_read_failure("resources/read", json!({"uri": uri})).await;
    }
    // Static club information remains available even when both catalogs are unreadable.
    let info = call(&app, false, "get_club_info", json!({})).await.unwrap();
    assert_eq!(info["origin"], "https://gantclub.ee");
}

#[tokio::test]
async fn partial_article_update_retains_metadata_and_searches_summary() {
    let (app, _dir) = app().await;
    let original = call(
        &app,
        true,
        "create_article",
        json!({
            "id": "test-item",
            "slug": "test-item",
            "kind": "article",
            "status": "published",
            "publishedAt": "2027-02-01T10:00:00Z",
            "author": "Local test author",
            "tags": ["science"],
            "title": {"ru": "Луна", "en": "Moon"},
            "summary": {"ru": "Орбита", "en": "Orbit"},
            "body": {"ru": "Текст", "en": "Text"},
            "sourceUrl": "https://example.org/article"
        }),
    )
    .await
    .unwrap();
    assert_eq!(original["article"]["kind"], "article");
    assert_eq!(original["article"]["author"], "Local test author");
    assert_eq!(original["article"]["tags"], json!(["science"]));
    assert_eq!(original["article"]["publishedAt"], "2027-02-01T10:00:00Z");
    let updated = call(
        &app,
        true,
        "update_article",
        json!({
            "id": "test-item",
            "expectedVersion": original["version"],
            "title": "Новая луна",
            "summary": "Траектория"
        }),
    )
    .await
    .unwrap();
    assert_eq!(updated["article"]["title"], "Новая луна");
    assert_eq!(updated["article"]["body"], "Текст");
    for key in ["author", "tags", "kind", "publishedAt", "sourceUrl"] {
        assert_eq!(updated["article"][key], original["article"][key], "{key}");
    }
    let result = call(&app, false, "search_site", json!({"query": "ТРАЕКТОРИЯ"}))
        .await
        .unwrap();
    assert_eq!(result["articles"][0]["id"], "test-item");
    let result = call(
        &app,
        false,
        "list_articles",
        json!({"kind": "article", "query": "траектория"}),
    )
    .await
    .unwrap();
    assert_eq!(result["count"], 1);
    let absent = call(&app, false, "list_articles", json!({"query": "unknown"}))
        .await
        .unwrap();
    assert_eq!(absent["count"], 0);
    let failure = call(
        &app,
        true,
        "update_article",
        json!({"slug": "absent", "title": "Not present"}),
    )
    .await;
    assert!(failure.is_err());
}
#[tokio::test]
async fn missing_mutation_targets_are_reported_without_changing_catalogs() {
    let (app, _dir) = app().await;
    let event = json!({"event": {
        "id": "test-item",
        "slug": "test-item",
        "startDate": "2099-01-01T18:00:00+02:00",
        "title": {"ru": "Встреча"},
        "description": {"ru": "Текст"},
        "category": "Дискуссия"
    }});
    call(&app, true, "create_event", event.clone())
        .await
        .unwrap();
    let original = call(&app, false, "get_event", json!({"slug": "test-item"}))
        .await
        .unwrap();
    for (name, args) in [
        ("create_event", event),
        (
            "update_event",
            json!({"id": "missing", "event": {"category": "Технологии"}}),
        ),
        ("delete_event", json!({"slug": "missing"})),
        ("update_article", json!({})),
        ("delete_article", json!({"slug": "missing"})),
    ] {
        assert!(call(&app, true, name, args).await.is_err(), "{name}");
    }
    assert!(
        call(&app, false, "parse_announcement", json!({"text": "  "}))
            .await
            .is_err()
    );
    let unchanged = call(&app, false, "get_event", json!({"slug": "test-item"}))
        .await
        .unwrap();
    assert_eq!(unchanged["raw"], original["raw"]);
    let deleted = call(&app, true, "delete_event", json!({"slug": "test-item"}))
        .await
        .unwrap();
    assert_eq!(deleted["deletedId"], "test-item");
    assert_eq!(
        call(&app, false, "list_events", json!({"scope": "all"}))
            .await
            .unwrap()["count"],
        0
    );
}

#[tokio::test]
async fn site_texts_mcp_crud_filters_and_resource() {
    let (app, pool, _dir) = app_with_pool().await;

    // Public list_site_texts + prefix + locale filter
    let all = call(&app, false, "list_site_texts", json!({}))
        .await
        .unwrap();
    assert!(all["count"].as_u64().unwrap() >= 30);
    let hero_en = call(
        &app,
        false,
        "list_site_texts",
        json!({"prefix": "hero.", "locale": "en"}),
    )
    .await
    .unwrap();
    assert!(hero_en["texts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["key"] == "hero.eyebrow" && t["value"] == "Discussion club in Tallinn"));
    assert!(
        call(&app, false, "list_site_texts", json!({"locale": "de"}))
            .await
            .is_err()
    );

    // Read resource matches list_site_texts
    let res = resource(&app, "gantclub://site/texts").await;
    assert_eq!(res["count"], all["count"]);

    // Get existing and missing / invalid key
    let eyebrow = call(&app, false, "get_site_text", json!({"key": "hero.eyebrow"}))
        .await
        .unwrap();
    assert_eq!(eyebrow["text"]["overridden"], false);
    assert!(
        call(&app, false, "get_site_text", json!({"key": "no.such.key"}))
            .await
            .is_err()
    );
    assert!(
        call(&app, false, "get_site_text", json!({"key": "Bad Key"}))
            .await
            .is_err()
    );

    // Unauthenticated writes rejected
    assert!(call(
        &app,
        false,
        "update_site_text",
        json!({"key": "hero.eyebrow", "en": "Blocked"})
    )
    .await
    .is_err());
    assert!(call(
        &app,
        false,
        "reset_site_text",
        json!({"key": "hero.eyebrow"})
    )
    .await
    .is_err());

    // Validation errors on update_site_text
    assert!(call(
        &app,
        true,
        "update_site_text",
        json!({"key": "hero.eyebrow"})
    )
    .await
    .is_err());
    assert!(call(
        &app,
        true,
        "update_site_text",
        json!({"key": "Bad Key", "en": "X"})
    )
    .await
    .is_err());
    assert!(call(
        &app,
        true,
        "update_site_text",
        json!({"key": "hero.eyebrow", "en": "x".repeat(4001)})
    )
    .await
    .is_err());

    // Authorized update persists partial locale override without clobbering others
    let updated = call(
        &app,
        true,
        "update_site_text",
        json!({"key": "hero.eyebrow", "en": "Tallinn Salon Club"}),
    )
    .await
    .unwrap();
    assert_eq!(updated["text"]["overridden"], true);
    assert_eq!(updated["text"]["en"], "Tallinn Salon Club");
    assert_eq!(updated["text"]["ru"], "Дискуссионный клуб в Таллинне");

    let updated2 = call(
        &app,
        true,
        "update_site_text",
        json!({"key": "hero.eyebrow", "et": "Tallinna salongiklubi", "uk": "Талліннський салонний клуб"}),
    )
    .await
    .unwrap();
    assert_eq!(updated2["text"]["en"], "Tallinn Salon Club");
    assert_eq!(updated2["text"]["et"], "Tallinna salongiklubi");

    // Reset restores built-in default
    let reset = call(
        &app,
        true,
        "reset_site_text",
        json!({"key": "hero.eyebrow"}),
    )
    .await
    .unwrap();
    assert_eq!(reset["reset"], true);
    let after = call(&app, false, "get_site_text", json!({"key": "hero.eyebrow"}))
        .await
        .unwrap();
    assert_eq!(after["text"]["overridden"], false);
    assert_eq!(after["text"]["en"], "Discussion club in Tallinn");
    let reset_again = call(
        &app,
        true,
        "reset_site_text",
        json!({"key": "hero.eyebrow"}),
    )
    .await
    .unwrap();
    assert_eq!(reset_again["reset"], false);
    assert!(
        call(&app, true, "reset_site_text", json!({"key": "Bad Key"}))
            .await
            .is_err()
    );

    // list_site_texts with locale = ru, et, uk
    for loc in ["ru", "et", "uk"] {
        let res = call(&app, false, "list_site_texts", json!({"locale": loc}))
            .await
            .unwrap();
        assert!(res["count"].as_u64().unwrap() > 0);
        assert!(res["texts"][0].get("value").is_some());
    }

    // Read resource gantclub://site/texts and unknown URI
    let res = resource(&app, "gantclub://site/texts").await;
    assert!(res["count"].as_u64().unwrap() > 0);
    let (_, unknown_res) = send(
        &app,
        Request::post("/api/mcp"),
        json!({"jsonrpc": "2.0", "id": 92, "method": "resources/read", "params": {"uri": "gantclub://unknown"}}),
        200,
    )
    .await;
    assert!(unknown_res.get("error").is_some());

    // create_article validation errors & helper fallbacks (object with wrong type, blank updatedAt, image null)
    assert!(call(
        &app,
        true,
        "create_article",
        json!({"title": {"ru": 123}, "summary": "s", "body": "b"})
    )
    .await
    .is_err());
    assert!(call(
        &app,
        true,
        "create_article",
        json!({"title": "Только заголовок", "summary": "s", "body": "b", "kind": "bad-kind"})
    )
    .await
    .is_err());
    let created_art = call(
        &app,
        true,
        "create_article",
        json!({
            "id": "cov-art",
            "slug": "cov-art",
            "kind": "news",
            "status": "draft",
            "title": "Заголовок",
            "summary": "Кратко",
            "body": "Текст",
            "updatedAt": "   ",
            "image": null
        }),
    )
    .await
    .unwrap();
    assert_eq!(created_art["article"]["id"], "cov-art");
    assert!(call(
        &app,
        true,
        "update_article",
        json!({"id": "cov-art", "kind": "invalid-kind"})
    )
    .await
    .is_err());
    assert!(call(
        &app,
        true,
        "update_article",
        json!({"id": "cov-art", "image": {"url": "/images/events/x.webp", "width": 10, "height": 10, "alt": "x"}})
    )
    .await
    .is_ok());
    let del_art = call(&app, true, "delete_article", json!({"id": "cov-art"}))
        .await
        .unwrap();
    assert_eq!(del_art["deletedId"], "cov-art");

    // create_event with invalid JSON shape
    assert!(call(
        &app,
        true,
        "create_event",
        json!({"event": "not-an-object"})
    )
    .await
    .is_err());

    // Closed pool surfaces DB errors in list_site_texts and resources/read
    pool.close().await;
    let (_, unknown_res) = send(
        &app,
        Request::post("/api/mcp"),
        json!({"jsonrpc": "2.0", "id": 92, "method": "resources/read", "params": {"uri": "gantclub://unknown"}}),
        200,
    )
    .await;
    assert!(unknown_res.get("error").is_some());

    assert!(call(&app, false, "list_site_texts", json!({}))
        .await
        .is_err());
    let (_, err_res) = send(
        &app,
        Request::post("/api/mcp"),
        json!({"jsonrpc": "2.0", "id": 93, "method": "resources/read", "params": {"uri": "gantclub://site/texts"}}),
        200,
    )
    .await;
    assert!(err_res.get("error").is_some());
}
