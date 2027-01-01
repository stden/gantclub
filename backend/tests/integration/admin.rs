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
    let blank_fwd = Request::post("/api/admin/login").header("x-forwarded-for", " , 10.0.0.1");
    send(&app, blank_fwd, json!({"username": "unknown"}), 401).await;
    send(&app, Request::get("/api/admin/me"), Value::Null, 401).await;
    let me = as_editor(&app, Request::get("/api/admin/me"), Value::Null, 200).await;
    assert_eq!(me["username"], "editor");
    let logout = Request::post("/api/admin/logout").header("x-forwarded-proto", "https");
    let (headers, _) = send(&app, logout, Value::Null, 200).await;
    let cookie = headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.starts_with(&format!("{SESSION_COOKIE}=;")));
    assert!(cookie.contains("Max-Age=0") && cookie.contains("Secure"));
    let (plain_headers, _) = send(&app, Request::post("/api/admin/logout"), Value::Null, 200).await;
    let plain_cookie = plain_headers[header::SET_COOKIE].to_str().unwrap();
    assert!(plain_cookie.contains("Max-Age=0") && !plain_cookie.contains("Secure"));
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

#[tokio::test]
async fn admin_static_assets_upload_preview_parse_publish_and_members_routes() {
    let (app, _root) = app().await;
    let api = |req, body, status| as_editor(&app, req, body, status);

    // Health check & /admin redirect + missing static files -> 404
    send(&app, Request::get("/api/admin/health"), Value::Null, 200).await;
    let redir = app
        .clone()
        .oneshot(Request::get("/admin").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(redir.status(), 308);
    assert_eq!(redir.headers()[header::LOCATION], "/admin/");
    for asset in [
        "/admin/",
        "/admin/admin.css",
        "/admin/admin.js",
        "/admin/admin-helpers.js",
    ] {
        let resp = app
            .clone()
            .oneshot(Request::get(asset).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), 404, "{asset}");
    }

    // Valid static asset serving (200 with exact headers)
    let pub_dir = _root.path().join("server/public");
    std::fs::create_dir_all(&pub_dir).unwrap();
    for (name, ctype) in [
        ("index.html", "text/html; charset=utf-8"),
        ("admin.css", "text/css; charset=utf-8"),
        ("admin.js", "application/javascript; charset=utf-8"),
        ("admin-helpers.js", "application/javascript; charset=utf-8"),
    ] {
        std::fs::write(pub_dir.join(name), "ok").unwrap();
        let req_path = if name == "index.html" {
            "/admin/".to_string()
        } else {
            format!("/admin/{name}")
        };
        let resp = app
            .clone()
            .oneshot(Request::get(&req_path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), 200, "{req_path}");
        assert_eq!(resp.headers()[header::CONTENT_TYPE], ctype);
    }

    // Unauthorized checks on upload, preview, parse, publish, publish-status, restore, members
    send(
        &app,
        Request::post("/api/admin/upload-image"),
        json!({}),
        401,
    )
    .await;
    send(
        &app,
        Request::get("/api/admin/preview-image/a.webp"),
        Value::Null,
        401,
    )
    .await;
    send(
        &app,
        Request::post("/api/admin/parse-announcement"),
        json!({}),
        401,
    )
    .await;
    send(&app, Request::post("/api/admin/publish"), Value::Null, 401).await;
    send(
        &app,
        Request::get("/api/admin/publish-status"),
        Value::Null,
        401,
    )
    .await;
    send(
        &app,
        Request::post("/api/admin/restore/events-1.json"),
        Value::Null,
        401,
    )
    .await;
    send(&app, Request::get("/api/admin/members"), Value::Null, 401).await;

    // Upload image valid & invalid
    let tiny_png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    let up = api(
        Request::post("/api/admin/upload-image"),
        json!({"dataUrl": format!("data:image/png;base64,{tiny_png_b64}"), "filename": "ok.png"}),
        201,
    )
    .await;
    let preview_url = up["previewUrl"].as_str().unwrap().to_string();
    let session = sign_session("editor", "admin-test-secret", None);
    let img_resp = app
        .clone()
        .oneshot(
            Request::get(&preview_url)
                .header(header::COOKIE, format!("{SESSION_COOKIE}={session}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(img_resp.status(), 200);
    assert_eq!(img_resp.headers()[header::CONTENT_TYPE], "image/webp");
    api(
        Request::get("/api/admin/preview-image/bad..webp"),
        Value::Null,
        400,
    )
    .await;
    api(
        Request::post("/api/admin/upload-image"),
        json!({"dataUrl": "invalid"}),
        400,
    )
    .await;

    // Parse announcement valid & empty
    api(
        Request::post("/api/admin/parse-announcement"),
        json!({"text": "   "}),
        400,
    )
    .await;
    let parsed = api(
        Request::post("/api/admin/parse-announcement"),
        json!({"text": "ТЕСТ\nДата: 5 мая 2027"}),
        200,
    )
    .await;
    assert_eq!(parsed["draft"]["title"]["ru"], "Тест");

    // Publish & publish-status & members
    let pub_resp = api(Request::post("/api/admin/publish"), Value::Null, 202).await;
    assert!(pub_resp["publishState"]["status"].is_string());
    let ps = api(Request::get("/api/admin/publish-status"), Value::Null, 200).await;
    assert!(ps["publishState"]["status"].is_string());
    let members = api(Request::get("/api/admin/members?page=1"), Value::Null, 200).await;
    assert_eq!(members["total"], 0);
    send(&app, Request::get("/api/admin/events"), Value::Null, 401).await;
    // Empty x-real-ip falls through to x-forwarded-for client_ip
    let fwd_login = Request::post("/api/admin/login")
        .header("x-real-ip", "   ")
        .header("x-forwarded-for", "198.51.100.7");
    send(&app, fwd_login, json!({"username": "nope"}), 401).await;
    // Valid login issues session cookie (line 213)
    let ev_with_venue = json!({
        "id": "v-ev", "slug": "v-ev", "category": "Дискуссия",
        "startDate": "2027-02-15T19:00:00+02:00", "title": {"ru": "Зал"},
        "description": {"ru": "Описание"},
        "venue": {"name": "Hall", "streetAddress": "Tondi 27", "postalCode": "11316",
                  "district": "Kristiine", "lat": 59.4, "lon": 24.7}
    });
    let created = api(Request::post("/api/admin/events"), ev_with_venue, 201).await;
    assert_eq!(created["event"]["venue"]["district"], "Kristiine");
    let listed_ev = api(Request::get("/api/admin/events"), Value::Null, 200).await;
    assert_eq!(listed_ev["events"][0]["venue"]["streetAddress"], "Tondi 27");
    send(&app, Request::get("/api/admin/articles"), Value::Null, 401).await;
}

#[tokio::test]
async fn valid_admin_login_issues_session_cookie() {
    let pool = test_pool().await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let cfg = AdminConfig {
        username: "editor".into(),
        password_hash: crate::node_scrypt_hash(
            "valid-pass-123",
            "0123456789abcdef0123456789abcdef",
        ),
        session_secret: "login-secret".into(),
        port: 0,
        mcp_admin_token: None,
        database_url: String::new(),
    };
    let store = ContentStore::new(pool.clone(), root.clone(), root.join("uploads"));
    let app = build_app(
        cfg,
        &MemberEnv::from_map(Default::default()),
        store,
        pool,
        root,
        0,
        None,
    );
    let (headers, body) = send(
        &app,
        Request::post("/api/admin/login"),
        json!({"username": "editor", "password": "valid-pass-123"}),
        200,
    )
    .await;
    assert_eq!(body["username"], "editor");
    assert!(headers[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .starts_with(&format!("{SESSION_COOKIE}=")));
}

#[tokio::test]
async fn admin_fienta_sync_disabled_and_enabled_wiremock_flow() {
    use base64::Engine as _;
    use wiremock::{
        matchers::{method, path, query_param},
        Mock, MockServer, ResponseTemplate,
    };

    async fn app_with_env(
        vars: std::collections::HashMap<String, String>,
    ) -> (Router, tempfile::TempDir) {
        let pool = test_pool().await;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_owned();
        let config = AdminConfig {
            username: "editor".into(),
            password_hash: String::new(),
            session_secret: "admin-test-secret".into(),
            port: 0,
            mcp_admin_token: Some("test-mcp-token".into()),
            database_url: String::new(),
        };
        let store = ContentStore::new(
            pool.clone(),
            root.clone(),
            root.join("static/images/events"),
        )
        .with_build_runner(|_| async { Ok("test build".into()) });
        let env = MemberEnv::from_map(vars);
        (build_app(config, &env, store, pool, root, 0, None), dir)
    }

    // 1. Unauthorized checks return 401; disabled returns enabled=false on GET and 400 on POST.
    let (disabled_app, _d1) = app_with_env(Default::default()).await;
    send(
        &disabled_app,
        Request::get("/api/admin/fienta-sync"),
        Value::Null,
        401,
    )
    .await;
    send(
        &disabled_app,
        Request::post("/api/admin/fienta-sync"),
        Value::Null,
        401,
    )
    .await;
    let st = as_editor(
        &disabled_app,
        Request::get("/api/admin/fienta-sync"),
        Value::Null,
        200,
    )
    .await;
    assert_eq!(st["fientaSync"]["enabled"], false);
    as_editor(
        &disabled_app,
        Request::post("/api/admin/fienta-sync"),
        Value::Null,
        400,
    )
    .await;

    // 2. Enabled against a local wiremock Fienta server.
    let mock = MockServer::start().await;
    let png_1x1 = base64::engine::general_purpose::STANDARD
        .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==")
        .unwrap();
    let cover_url = format!("{}/cover.png", mock.uri());

    let ru_payload = json!({
        "events": [
            {
                "id": 179523,
                "title": "Gant club Vip Cub Card",
                "starts_at_utc": "2026-04-01T03:00:00Z",
                "ends_at_utc": "2027-12-31T21:00:00Z",
                "url": "https://fienta.com/ru/vecher-kluba-gant-179523",
                "series_id": "vecher-kluba-gant"
            },
            {
                "id": 223952,
                "title": "БЕСКОНЕЧНОЕ САМОРАЗВИТИЕ",
                "starts_at_utc": "2027-01-10T10:00:00Z",
                "ends_at_utc": "2027-01-10T11:30:00Z",
                "event_status": "scheduled",
                "sale_status": "onSale",
                "attendance_mode": "offline",
                "venue": "IMO Lounge",
                "address": "Lootsi 6, Tallinn",
                "description": "<p>Подробное описание встречи о развитии и привычках.</p>",
                "url": "https://fienta.com/ru/loputu-eneseareng",
                "buy_tickets_url": "https://fienta.com/ru/loputu-eneseareng",
                "image_url": cover_url,
                "series_id": "loputu-eneseareng",
                "categories": ["conference"],
                "price_from_string": "15 EUR"
            }
        ]
    });
    let et_payload = json!({
        "events": [{
            "id": 223952,
            "title": "LÕPUTU ENESEARENG",
            "description": "<p>Pikem eestikeelne kirjeldus kohtumise kohta.</p>",
            "url": "https://fienta.com/et/loputu-eneseareng"
        }]
    });
    let en_payload = json!({
        "events": [{
            "id": 223952,
            "title": "ENDLESS SELF-DEVELOPMENT",
            "description": "<p>Detailed English description about self-development.</p>",
            "url": "https://fienta.com/en/loputu-eneseareng"
        }]
    });

    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("organizer", "25435"))
        .and(query_param("locale", "ru"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&ru_payload))
        .mount(&mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("organizer", "25435"))
        .and(query_param("locale", "et"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&et_payload))
        .mount(&mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("organizer", "25435"))
        .and(query_param("locale", "en"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&en_payload))
        .mount(&mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/cover.png"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(png_1x1, "image/png"))
        .mount(&mock)
        .await;

    let mut env = std::collections::HashMap::new();
    env.insert("FIENTA_ORGANIZER_ID".into(), "25435".into());
    env.insert("FIENTA_EVENT_ID".into(), "179523".into());
    env.insert("FIENTA_SYNC_INTERVAL_SECS".into(), "0".into());
    env.insert("FIENTA_SYNC_ORIGIN".into(), mock.uri());
    let (app, _d2) = app_with_env(env).await;

    let first = as_editor(
        &app,
        Request::post("/api/admin/fienta-sync"),
        Value::Null,
        200,
    )
    .await;
    assert_eq!(first["report"]["changed"], true);
    assert_eq!(first["report"]["added"], 1);
    assert_eq!(first["report"]["skipped"], 1);
    assert_eq!(first["events"].as_array().unwrap().len(), 1);
    assert_eq!(first["events"][0]["slug"], "loputu-eneseareng");
    assert_eq!(first["events"][0]["title"]["et"], "LÕPUTU ENESEARENG");
    assert_eq!(
        first["events"][0]["title"]["en"],
        "ENDLESS SELF-DEVELOPMENT"
    );
    assert!(first["events"][0]["image"]["url"]
        .as_str()
        .unwrap()
        .starts_with("/images/events/loputu-eneseareng-"));

    // Idempotent second sync reports no changes.
    let second = as_editor(
        &app,
        Request::post("/api/admin/fienta-sync"),
        Value::Null,
        200,
    )
    .await;
    assert_eq!(second["report"]["changed"], false);
    assert_eq!(second["report"]["added"], 0);
    assert_eq!(second["report"]["updated"], 0);

    // Update existing event when ET/EN locales fail (graceful fallback to RU).
    let update_mock = MockServer::start().await;
    let updated_ru = json!({
        "events": [{
            "id": 223952,
            "title": "БЕСКОНЕЧНОЕ САМОРАЗВИТИЕ",
            "starts_at_utc": "2027-01-12T10:00:00Z",
            "ends_at_utc": "2027-01-12T11:30:00Z",
            "event_status": "scheduled",
            "sale_status": "onSale",
            "url": "https://fienta.com/ru/loputu-eneseareng",
            "series_id": "loputu-eneseareng",
            "price_from_string": "20 EUR"
        }]
    });
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("organizer", "25435"))
        .and(query_param("locale", "ru"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&updated_ru))
        .mount(&update_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("organizer", "25435"))
        .and(query_param("locale", "et"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&update_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("organizer", "25435"))
        .and(query_param("locale", "en"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&update_mock)
        .await;
    let mut upd_env = std::collections::HashMap::new();
    upd_env.insert("FIENTA_ORGANIZER_ID".into(), "25435".into());
    upd_env.insert("FIENTA_SYNC_ORIGIN".into(), update_mock.uri());
    let (upd_app, _d_upd) = app_with_env(upd_env).await;
    let upd_res = as_editor(
        &upd_app,
        Request::post("/api/admin/fienta-sync"),
        Value::Null,
        200,
    )
    .await;
    assert_eq!(upd_res["report"]["added"], 1);
    let second_upd = as_editor(
        &upd_app,
        Request::post("/api/admin/fienta-sync"),
        Value::Null,
        200,
    )
    .await;
    assert_eq!(second_upd["report"]["changed"], false);

    // Error propagation -> 502 Bad Gateway.
    let failing = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&failing)
        .await;
    let mut bad_env = std::collections::HashMap::new();
    bad_env.insert("FIENTA_ORGANIZER_ID".into(), "25435".into());
    bad_env.insert("FIENTA_SYNC_ORIGIN".into(), failing.uri());
    let (bad_app, _d3) = app_with_env(bad_env).await;
    as_editor(
        &bad_app,
        Request::post("/api/admin/fienta-sync"),
        Value::Null,
        502,
    )
    .await;
}

#[tokio::test]
async fn admin_handlers_cover_proxy_headers_auth_guards_and_db_errors() {
    use axum::body::Body;
    use tower::ServiceExt;

    let (app, pool, _dir) = app_with_pool().await;
    // Unauthenticated mutation routes return 401
    for req in [
        Request::put("/api/admin/events/ev-1"),
        Request::delete("/api/admin/events/ev-1"),
        Request::put("/api/admin/articles/art-1"),
        Request::delete("/api/admin/articles/art-1"),
    ] {
        let resp = app
            .clone()
            .oneshot(
                req.header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), 401);
    }

    // x-forwarded-for and x-forwarded-proto on login with valid password
    let login_pool = test_pool().await;
    let login_dir = tempfile::tempdir().unwrap();
    let login_root = login_dir.path().to_owned();
    let login_cfg = AdminConfig {
        username: "editor".into(),
        password_hash: crate::node_scrypt_hash(
            "secret-password",
            "0123456789abcdef0123456789abcdef",
        ),
        session_secret: "admin-test-secret".into(),
        port: 0,
        mcp_admin_token: None,
        database_url: String::new(),
    };
    let login_store = ContentStore::new(
        login_pool.clone(),
        login_root.clone(),
        login_root.join("uploads"),
    );
    let login_app = build_app(
        login_cfg,
        &MemberEnv::from_map(Default::default()),
        login_store,
        login_pool,
        login_root,
        0,
        None,
    );
    let resp = login_app
        .oneshot(
            Request::post("/api/admin/login")
                .header("content-type", "application/json")
                .header("x-forwarded-for", "203.0.113.7, 10.0.0.1")
                .header("x-forwarded-proto", "https")
                .body(Body::from(
                    serde_json::to_vec(
                        &json!({"username": "editor", "password": "secret-password"}),
                    )
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    assert!(resp
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .contains("; Secure"));

    // update_event / update_article inject missing id from path
    let _ = as_editor(
        &app,
        Request::put("/api/admin/events/missing-id"),
        json!({"title": {"ru": "T"}, "slug": "missing-id", "startDate": "2027-01-01T18:00:00+02:00", "category": "Дискуссия", "description": {"ru": "D"}}),
        404,
    )
    .await;
    let _ = as_editor(
        &app,
        Request::put("/api/admin/articles/missing-art"),
        json!({"slug": "missing-art", "publishedAt": "2027-01-01T10:00:00Z", "kind": "news", "status": "draft", "title": {"ru": "T"}, "summary": {"ru": "S"}, "body": {"ru": "B"}}),
        404,
    )
    .await;

    // Closed pool returns 500 across read & members handlers
    pool.close().await;
    as_editor(&app, Request::get("/api/admin/members"), Value::Null, 500).await;
    as_editor(&app, Request::get("/api/admin/events"), Value::Null, 500).await;
    as_editor(&app, Request::get("/api/admin/articles"), Value::Null, 500).await;
}

#[tokio::test]
async fn admin_fienta_sync_reports_store_error_if_read_events_fails_after_sync() {
    use gantclub_backend::{
        admin_http::{admin_router, AdminState},
        auth::new_login_limiter,
        fienta_sync::FientaSyncService,
        image_gen::ImageGenClient,
        member::http::MemberService,
        ollama::OllamaClient,
    };
    use std::{collections::HashSet, sync::Arc};
    use wiremock::{
        matchers::{method, path},
        Mock, MockServer, ResponseTemplate,
    };

    let fienta_mock = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "events": [] })))
        .mount(&fienta_mock)
        .await;

    let sync_pool = test_pool().await;
    let bad_pool = test_pool().await;
    bad_pool.close().await;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let upload_dir = root.join("static/images/events");
    let sync_store = ContentStore::new(sync_pool.clone(), root.clone(), upload_dir.clone());
    let bad_store = ContentStore::new(bad_pool.clone(), root.clone(), upload_dir.clone());

    let mut env_vars = std::collections::HashMap::new();
    env_vars.insert("FIENTA_ORGANIZER_ID".into(), "25435".into());
    env_vars.insert("FIENTA_SYNC_ORIGIN".into(), fienta_mock.uri());
    let env = MemberEnv::from_map(env_vars);

    let config = AdminConfig {
        username: "editor".into(),
        password_hash: String::new(),
        session_secret: "admin-test-secret".into(),
        port: 0,
        mcp_admin_token: None,
        database_url: String::new(),
    };
    let state = AdminState {
        config,
        store: bad_store,
        members: MemberService::new(sync_pool, &env, None),
        fienta_sync: FientaSyncService::from_env(&env, sync_store),
        ollama: OllamaClient::from_env(&env),
        image_gen: ImageGenClient::new(None, "http://127.0.0.1:9", "gpt-image-1"),
        public_dir: root.join("server/public"),
        upload_dir,
        allowed_origins: Arc::new(HashSet::new()),
        login_limiter: Arc::new(new_login_limiter(100)),
    };
    let router = admin_router(state);
    as_editor(
        &router,
        Request::post("/api/admin/fienta-sync"),
        Value::Null,
        500,
    )
    .await;
}
