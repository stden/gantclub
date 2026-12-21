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
}
