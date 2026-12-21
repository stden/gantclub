use super::*;
use gantclub_backend::auth::{sign_session, SESSION_COOKIE};

async fn as_editor(app: &Router, req: Builder, body: Value, status: u16) -> Value {
    let session = sign_session("editor", "admin-test-secret", None);
    let req = req
        .header(header::COOKIE, format!("{SESSION_COOKIE}={session}"))
        .header("x-requested-with", "gant-admin");
    let (headers, result) = send(app, req, body, status).await;
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    if status >= 400 {
        assert!(result["error"].is_string(), "{result}");
    }
    result
}

fn matching(req: Builder, snapshot: &Value) -> Builder {
    req.header(header::IF_MATCH, snapshot["version"].as_str().unwrap())
}

#[tokio::test]
async fn failed_login_limit_is_per_client_and_never_issues_a_session() {
    let (app, _root) = app().await;
    for attempt in 1..=11 {
        let req =
            Request::post("/api/admin/login").header("x-forwarded-for", "192.0.2.1, 192.0.2.2");
        let status = if attempt <= 10 { 401 } else { 429 };
        let (headers, _) = send(&app, req, json!({"username": "unknown"}), status).await;
        assert!(!headers.contains_key(header::SET_COOKIE));
    }
    let other = Request::post("/api/admin/login")
        .header("x-real-ip", "192.0.2.3")
        .header("x-forwarded-for", "192.0.2.1");
    send(&app, other, json!({"username": "unknown"}), 401).await;
    send(&app, Request::get("/api/admin/me"), Value::Null, 401).await;
    let me = as_editor(&app, Request::get("/api/admin/me"), Value::Null, 200).await;
    assert_eq!(me["username"], "editor");
    let logout = Request::post("/api/admin/logout").header("x-forwarded-proto", "https");
    let (headers, _) = send(&app, logout, Value::Null, 200).await;
    let cookie = headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.starts_with(&format!("{SESSION_COOKIE}=;")));
    assert!(cookie.contains("Max-Age=0") && cookie.contains("Secure"));
}

#[tokio::test]
async fn both_catalogs_reject_untrusted_origins_malformed_records_and_invalid_ids() {
    let (app, _root) = app().await;
    for collection in ["/api/admin/articles", "/api/admin/events"] {
        let cross_origin = Request::post(collection).header(header::ORIGIN, "https://example.org");
        as_editor(&app, cross_origin, json!({}), 403).await;
        as_editor(&app, Request::post(collection), json!({}), 400).await;
        let incomplete = Request::put(format!("{collection}/missing"));
        as_editor(&app, incomplete, json!({}), 400).await;
        let invalid = format!("{collection}/bad--id");
        as_editor(&app, Request::put(&invalid), json!({}), 400).await;
        as_editor(&app, Request::delete(&invalid), Value::Null, 400).await;
    }
}

#[tokio::test]
async fn event_edits_reject_stale_versions_and_backups_restore_the_pre_edit_catalog() {
    const EVENTS: &str = "/api/admin/events";
    const EVENT: &str = "/api/admin/events/talk";
    let (app, _root) = app().await;
    let api = |req, body, status| as_editor(&app, req, body, status);
    let mut event = json!({
        "id": "talk", "slug": "city-talk", "category": "Дискуссия",
        "startDate": "2027-01-15T19:00:00+02:00", "title": {"ru": "Город"},
        "description": {"ru": "Как меняется Таллинн"}
    });
    let created = api(Request::post(EVENTS), event.clone(), 201).await;
    assert_eq!(created["event"]["status"], "scheduled");
    api(Request::post(EVENTS), event.clone(), 400).await;

    event.as_object_mut().unwrap().remove("id");
    event["title"]["ru"] = json!("  Город завтра  ");
    let replace = || matching(Request::put(EVENT), &created);
    let updated = api(replace(), json!({"event": event}), 200).await;
    assert_eq!(updated["event"]["id"], "talk");
    assert_eq!(updated["event"]["title"]["ru"], "Город завтра");
    assert_ne!(updated["version"], created["version"]);
    api(replace(), created["event"].clone(), 409).await;

    let listed = api(Request::get(EVENTS), Value::Null, 200).await;
    assert_eq!(listed["events"], updated["events"]);
    assert_eq!(listed["backups"].as_array().unwrap().len(), 2);
    let filename = listed["backups"][0]["filename"].as_str().unwrap();
    let delete = matching(Request::delete(EVENT), &listed);
    let deleted = api(delete, Value::Null, 200).await;
    assert_eq!(deleted["deletedId"], "talk");
    assert_eq!(deleted["events"], json!([]));
    api(Request::delete(EVENT), Value::Null, 404).await;
    api(Request::put(EVENT), event, 404).await;

    for (name, status) in [
        ("invalid.json", 400),
        ("events-2000-01-01T00-00-00-000Z.json", 404),
    ] {
        let restore = Request::post(format!("/api/admin/restore/{name}"));
        api(restore, Value::Null, status).await;
    }
    let restore = Request::post(format!("/api/admin/restore/{filename}"));
    let restored = api(restore, Value::Null, 200).await;
    assert_eq!(restored["events"], created["events"]);
    assert_eq!(restored["version"], created["version"]);
    let current = api(Request::get(EVENTS), Value::Null, 200).await;
    assert_eq!(current["events"], created["events"]);
}

#[tokio::test]
async fn publishing_a_draft_triggers_a_rebuild_and_rejects_stale_deletes() {
    const ARTICLES: &str = "/api/admin/articles";
    const ARTICLE: &str = "/api/admin/articles/report";
    let (app, _root) = app().await;
    let api = |req, body, status| as_editor(&app, req, body, status);
    let mut article = json!({
        "id": "report", "slug": "club-report", "kind": "news", "status": "draft",
        "publishedAt": "2026-10-15T16:00:00Z", "title": {"ru": "Итоги"},
        "summary": {"ru": "Встреча в Таллинне"}, "body": {"ru": "Что обсуждали"}
    });
    let draft = api(Request::post(ARTICLES), json!({"article": article}), 201).await;
    assert_eq!(draft["publishState"]["status"], "idle");
    assert_eq!(draft["article"]["status"], "draft");
    api(Request::post(ARTICLES), article.clone(), 400).await;
    let listed = api(Request::get(ARTICLES), Value::Null, 200).await;
    assert_eq!(listed["articles"], draft["articles"]);
    assert_eq!(listed["version"], draft["version"]);

    article.as_object_mut().unwrap().remove("id");
    article["status"] = json!("published");
    let update = matching(Request::put(ARTICLE), &listed);
    let published = api(update, article.clone(), 200).await;
    assert_eq!(published["article"]["id"], "report");
    assert_eq!(published["article"]["status"], "published");
    assert_ne!(published["version"], draft["version"]);
    assert!(published["publishState"]["startedAt"].is_string());
    let stale = matching(Request::delete(ARTICLE), &draft);
    api(stale, Value::Null, 409).await;
    let current = api(Request::get(ARTICLES), Value::Null, 200).await;
    assert_eq!(current["articles"], published["articles"]);

    let delete = matching(Request::delete(ARTICLE), &published);
    let deleted = api(delete, Value::Null, 200).await;
    assert_eq!(deleted["deletedId"], "report");
    assert_eq!(deleted["articles"], json!([]));
    api(Request::delete(ARTICLE), Value::Null, 404).await;
    api(Request::put(ARTICLE), article, 404).await;
    let listed = api(Request::get(ARTICLES), Value::Null, 200).await;
    assert_eq!(listed["articles"], json!([]));
}
