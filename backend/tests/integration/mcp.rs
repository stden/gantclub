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
