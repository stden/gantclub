mod integration;

use std::{collections::HashMap, path::PathBuf};

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::{
    matchers::{method, path},
    Mock, MockServer, ResponseTemplate,
};

use gantclub_backend::{
    announcement::{clean_tracking_url, parse_announcement_text},
    auth::{parse_cookie, sign_session, verify_password, verify_session},
    build_app,
    config::{load_admin_config_from, AdminConfig, MemberEnv},
    db::{connect_pool, init_schema},
    member::{email::normalize_email, fienta::fienta_payment_url, store::profile_from},
    models::{slugify_russian, to_tallinn_iso, validate_articles, validate_events, EventVenue},
    store::ContentStore,
};

fn replace_db_name_with_test(raw: &str) -> String {
    let re = regex::Regex::new(r"/gantclub(\?.*)?$").expect("regex");
    re.replace(raw, "/gantclub_test$1").to_string()
}

fn test_base_pg_url() -> String {
    if let Ok(url) = std::env::var("TEST_DATABASE_URL") {
        if !url.trim().is_empty() {
            return url;
        }
    }
    if let Ok(url) = std::env::var("DATABASE_URL") {
        if !url.trim().is_empty() {
            return replace_db_name_with_test(&url);
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repo root")
        .to_path_buf();
    let cfg = load_admin_config_from(&root, &HashMap::new()).expect("load .env.admin for test db");
    replace_db_name_with_test(&cfg.database_url)
}

async fn setup_isolated_db() -> (sqlx::PgPool, String, String) {
    let base = test_base_pg_url();
    let schema = format!("rt_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let admin = connect_pool(&base).await.expect("connect base pg");
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .expect("create schema");
    admin.close().await;

    let sep = if base.contains('?') { '&' } else { '?' };
    let schema_url = format!("{base}{sep}options=-c%20search_path%3D{schema}%2Cpublic");
    let pool = connect_pool(&schema_url)
        .await
        .expect("connect schema pool");
    init_schema(&pool).await.expect("init schema");
    (pool, base, schema)
}

async fn drop_schema(base: &str, schema: &str) {
    if let Ok(admin) = connect_pool(base).await {
        let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA IF EXISTS {schema} CASCADE"
        )))
        .execute(&admin)
        .await;
        admin.close().await;
    }
}

async fn json_body(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

fn node_scrypt_hash(password: &str, salt: &str) -> String {
    let params = scrypt::Params::new(14, 8, 1).expect("scrypt params");
    let mut out = [0u8; 64];
    scrypt::scrypt(password.as_bytes(), salt.as_bytes(), &params, &mut out).expect("scrypt");
    format!("{salt}:{}", hex::encode(out))
}

#[test]
fn pure_helpers_and_node_scrypt_compatibility() {
    let hash = node_scrypt_hash("strong-password-123", "0123456789abcdef0123456789abcdef");
    assert!(verify_password("strong-password-123", &hash));
    assert!(!verify_password("wrong-password", &hash));
    assert!(!verify_password("x", "bad-format"));
    assert!(!verify_password("x", ":abc"));
    assert!(!verify_password("x", "salt:"));
    assert!(!verify_password("x", "salt:not-hex!"));
    assert!(!verify_password("x", "salt:"));

    let tok = sign_session("admin", "secret", Some(1_000_000));
    assert_eq!(
        verify_session(&tok, "secret", Some(1_000_000)).as_deref(),
        Some("admin")
    );
    assert_eq!(verify_session("no-dot", "secret", Some(1_000_000)), None);
    assert_eq!(verify_session(".sig", "secret", Some(1_000_000)), None);
    assert_eq!(verify_session("payload.", "secret", Some(1_000_000)), None);
    assert_eq!(verify_session(&tok, "wrong", Some(1_000_000)), None);
    assert_eq!(verify_session(&tok, "secret", Some(900_000_000)), None);
    assert_eq!(
        parse_cookie(
            "malformed; a=1; gant_admin_session=abc%2Edef",
            "gant_admin_session"
        )
        .as_deref(),
        Some("abc.def")
    );
    assert_eq!(parse_cookie("a=1; b=2", "missing"), None);

    assert_eq!(slugify_russian("Привет, Таллинн!"), "privet-tallinn");
    assert_eq!(clean_tracking_url("https://l.facebook.com/l.php?u=https%3A%2F%2Ffienta.com%2Fet%2Ftest%3Ffbclid%3D123%26utm_source%3Dfb"), "https://fienta.com/et/test");
    assert_eq!(
        normalize_email("  Guest+Tag@Example.ORG "),
        Some("guest+tag@example.org".to_string())
    );
    assert_eq!(normalize_email("bad address"), None);
    assert_eq!(
        fienta_payment_url("https://fienta.com/ru/card", 592550, "a@b.ee"),
        "https://fienta.com/ru/card?ticket=592550&step=payment&email=a%40b.ee"
    );
    assert_eq!(
        to_tallinn_iso("2026-12-16", "19:00").as_deref(),
        Some("2026-12-16T19:00:00+02:00")
    );
    assert_eq!(
        to_tallinn_iso("2026-07-10", "19:00").as_deref(),
        Some("2026-07-10T19:00:00+03:00")
    );
    assert!(to_tallinn_iso("2026-03-29", "03:30").is_none());

    let parsed = parse_announcement_text(
        "DISCUSSION CLUB GANT представляет\nИИ И КАРЬЕРА\nЖивой разговор о будущем.\nДата: 16 декабря 2026\nВремя: 19:00-21:00\nМесто: Tondi 27, Tallinn\nВходной билет 15 €\nhttps://fienta.com/et/test?fbclid=xyz\nО чём поговорим:\n- Навыки\n- Автоматизация",
        &[EventVenue {
            street_address: Some("Tondi 27".to_string()),
            district: Some("Kristiine".to_string()),
            ..Default::default()
        }],
    );
    assert_eq!(parsed["category"], "Технологии");
    assert_eq!(parsed["startDate"], "2026-12-16T19:00:00+02:00");
    assert_eq!(parsed["offers"][0]["price"], 15.0);

    let prof = profile_from(
        &json!({
            "name": "Анна",
            "phone": "+372 555 1234",
            "telegram": "annatest",
            "email": "Anna@Example.org",
            "occupation": "Дизайнер",
            "social": "https://example.org/anna"
        }),
        None,
    )
    .expect("valid profile");
    assert_eq!(prof.telegram, "@annatest");
    assert_eq!(prof.email, "anna@example.org");
    assert!(validate_events(&[]).is_ok());
    assert!(validate_articles(&[]).is_ok());
}

#[tokio::test]
async fn admin_articles_events_mcp_and_members_end_to_end() {
    let (pool, base, schema) = setup_isolated_db().await;
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().to_path_buf();
    std::fs::create_dir_all(root.join("server/public")).expect("public dir");
    std::fs::write(
        root.join("server/public/index.html"),
        "<!doctype html><html>ok</html>",
    )
    .expect("index");

    let cfg = AdminConfig {
        username: "admin".to_string(),
        password_hash: node_scrypt_hash("admin-pass-1234", "abcdef0123456789abcdef0123456789"),
        session_secret: "test-session-secret-0123456789".to_string(),
        port: 0,
        mcp_admin_token: Some("mcp-secret-xyz".to_string()),
        database_url: base.clone(),
    };
    let ollama_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "models": [
                {
                    "name": "qwen3:30b-a3b",
                    "size": 18556699314u64,
                    "details": { "family": "qwen3moe", "parameter_size": "30.5B", "quantization_level": "Q4_K_M", "context_length": 262144 },
                    "capabilities": ["completion", "tools", "thinking"]
                },
                {
                    "name": "glm-5.2:cloud",
                    "size": 290,
                    "remote_host": "https://ollama.com",
                    "details": {}
                }
            ]
        })))
        .mount(&ollama_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/ps"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "models": [{ "name": "qwen3:30b-a3b", "size_vram": 0, "context_length": 16384 }]
        })))
        .mount(&ollama_server)
        .await;

    let member_env = MemberEnv::from_map(HashMap::from([
        (
            "MEMBER_ORIGIN".to_string(),
            "http://127.0.0.1:5173".to_string(),
        ),
        ("OLLAMA_BASE_URL".to_string(), ollama_server.uri()),
    ]));
    let store = ContentStore::new(
        pool.clone(),
        root.clone(),
        root.join("static/images/events"),
    )
    .with_build_runner(|_| async { Ok("test-build-ok".to_string()) });

    let app = build_app(cfg, &member_env, store, pool.clone(), root, 3842, None);

    // Health check
    let health = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);

    // Admin login
    let login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "username": "admin", "password": "admin-pass-1234" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_res.status(), StatusCode::OK);
    let cookie = login_res
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // CSRF rejection without X-Requested-With
    let no_csrf = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/articles")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

    // Create event via admin API
    let ev_payload = json!({
        "event": {
            "id": "gant-2027-02-01-test-event",
            "slug": "test-event",
            "startDate": "2027-02-01T19:00:00+02:00",
            "endDate": "2027-02-01T21:00:00+02:00",
            "status": "scheduled",
            "category": "Дискуссия",
            "title": { "ru": "Тестовая встреча" },
            "description": { "ru": "Описание тестовой встречи." },
            "languages": ["ru"]
        }
    });
    let ev_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/events")
                .header(header::COOKIE, &cookie)
                .header("x-requested-with", "gant-admin")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(ev_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ev_res.status(), StatusCode::CREATED);
    let ev_json = json_body(ev_res).await;
    let ev_ver = ev_json["version"].as_str().unwrap().to_string();

    // 409 conflict on stale If-Match
    let conflict = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/api/admin/events/gant-2027-02-01-test-event")
                .header(header::COOKIE, &cookie)
                .header("x-requested-with", "gant-admin")
                .header(header::IF_MATCH, "stale-version")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    assert!(!ev_ver.is_empty());

    // Upload 1x1 PNG via ImageMagick (verifies IM7/IM6 fallback works!)
    let tiny_png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";
    let upload_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/upload-image")
                .header(header::COOKIE, &cookie)
                .header("x-requested-with", "gant-admin")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "dataUrl": format!("data:image/png;base64,{tiny_png_b64}"),
                        "filename": "hero-test.png"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upload_res.status(), StatusCode::CREATED);
    let up_json = json_body(upload_res).await;
    assert_eq!(up_json["width"], 1);
    assert_eq!(up_json["height"], 1);

    // Admin /api/admin/generate-image auth/CSRF, validation error, and 1200x675 WebP generation
    let gen_unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/generate-image")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"title":"No Auth"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(gen_unauth.status(), StatusCode::UNAUTHORIZED);

    let gen_bad = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/generate-image")
                .header(header::COOKIE, &cookie)
                .header("x-requested-with", "gant-admin")
                .header("origin", "https://gantclub.ee")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"title":"  "}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(gen_bad.status(), StatusCode::BAD_REQUEST);

    let gen_ok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/generate-image")
                .header(header::COOKIE, &cookie)
                .header("x-requested-with", "gant-admin")
                .header("origin", "https://gantclub.ee")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"title":"Безопасность и дизайн","subtitle":"Таллинн","theme":"editorial"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(gen_ok_resp.status(), StatusCode::CREATED);
    let gen_json = json_body(gen_ok_resp).await;
    assert_eq!(gen_json["width"], 1200);
    assert_eq!(gen_json["height"], 675);
    assert_eq!(gen_json["provider"], "editorial");

    // MCP tools/list -> 22 tools
    let mcp_call = |body: Value, bearer: Option<&str>| {
        let mut builder = Request::builder()
            .method(Method::POST)
            .uri("/api/mcp")
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(tok) = bearer {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
        }
        builder.body(Body::from(body.to_string())).unwrap()
    };

    let list_res = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(list_res["result"]["tools"].as_array().unwrap().len(), 22);

    // Authenticated generate_cover_image MCP tool + validation error branch
    let mcp_gen_err = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 103, "method": "tools/call",
                    "params": { "name": "generate_cover_image", "arguments": { "title": "  " } }
                }),
                Some("mcp-secret-xyz"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(mcp_gen_err["result"]["isError"], true);

    let mcp_gen_ok = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 104, "method": "tools/call",
                    "params": {
                        "name": "generate_cover_image",
                        "arguments": {
                            "title": "AI и архитектура",
                            "subtitle": "Вечерний практикум",
                            "theme": "ai",
                            "provider": "editorial",
                            "filename": "mcp-ai-cover"
                        }
                    }
                }),
                Some("mcp-secret-xyz"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(mcp_gen_ok["result"]["structuredContent"]["width"], 1200);
    assert_eq!(mcp_gen_ok["result"]["structuredContent"]["height"], 675);

    // Public list_ollama_models MCP tool returns local models only
    let llm_mcp_res = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 10, "method": "tools/call",
                    "params": { "name": "list_ollama_models", "arguments": {} }
                }),
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(llm_mcp_res["result"]["structuredContent"]["totalLocal"], 1);
    assert_eq!(
        llm_mcp_res["result"]["structuredContent"]["models"][0]["running"],
        true
    );

    // Admin /api/admin/llm-models gate + response
    let unauth_llm = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/llm-models")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_llm.status(), StatusCode::UNAUTHORIZED);
    let admin_llm = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/api/admin/llm-models")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(admin_llm["available"], true);
    assert_eq!(admin_llm["models"][0]["name"], "qwen3:30b-a3b");

    // Public POST /api/member/metrics through full app router (coexists with /api/member/{*route})
    let metric_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/member/metrics")
                .header(header::ORIGIN, "https://gantclub.ee")
                .body(Body::from(
                    r#"{"kind":"pageview","path":"/events/love-market"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(metric_res.status(), StatusCode::NO_CONTENT);

    // Public GET /api/member/calendar.ics + ?scope=upcoming (coexists with /api/member/{*route})
    for uri in [
        "/api/member/calendar.ics",
        "/api/member/calendar.ics?scope=upcoming",
    ] {
        let cal_res = app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(cal_res.status(), StatusCode::OK);
        assert_eq!(
            cal_res
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("text/calendar; charset=utf-8")
        );
        let cal_bytes = axum::body::to_bytes(cal_res.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let cal_text = String::from_utf8(cal_bytes.to_vec()).unwrap();
        assert!(cal_text.contains("BEGIN:VCALENDAR"));
        assert!(cal_text.contains("X-WR-CALNAME:GANT Club Tallinn"));
    }

    // Admin GET /api/admin/metrics gate + response
    let unauth_metrics = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_metrics.status(), StatusCode::UNAUTHORIZED);

    let admin_metrics = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/api/admin/metrics?days=7")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(admin_metrics["days"], 7);
    assert_eq!(admin_metrics["totals"]["pageviews"], 1);
    assert_eq!(admin_metrics["pages"][0]["path"], "/events/love-market/");

    // MCP get_site_metrics tool (read-only)
    let metrics_mcp_res = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 102, "method": "tools/call",
                    "params": { "name": "get_site_metrics", "arguments": { "days": 30 } }
                }),
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        metrics_mcp_res["result"]["structuredContent"]["totals"]["pageviews"],
        1
    );

    // Unauthenticated create_article must fail
    let unauth_write = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 2, "method": "tools/call",
                    "params": {
                        "name": "create_article",
                        "arguments": { "title": "X", "summary": "Y", "body": "Z" }
                    }
                }),
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(unauth_write["result"]["isError"], true);

    // Wrong bearer token must fail
    let bad_write = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 3, "method": "tools/call",
                    "params": {
                        "name": "create_article",
                        "arguments": { "title": "X", "summary": "Y", "body": "Z" }
                    }
                }),
                Some("wrong-token"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(bad_write["result"]["isError"], true);

    // Valid bearer token creates draft + published article
    let create_draft = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 4, "method": "tools/call",
                    "params": {
                        "name": "create_article",
                        "arguments": {
                            "slug": "secret-draft",
                            "kind": "article",
                            "status": "draft",
                            "title": "Секретный черновик",
                            "summary": "Только для редактора",
                            "body": "Внутренний текст."
                        }
                    }
                }),
                Some("mcp-secret-xyz"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_ne!(create_draft["result"]["isError"], true);

    let create_pub = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 5, "method": "tools/call",
                    "params": {
                        "name": "create_article",
                        "arguments": {
                            "slug": "mcp-published-news",
                            "kind": "news",
                            "status": "published",
                            "title": "Новость через MCP",
                            "summary": "Кратко",
                            "body": "Подробный текст новости."
                        }
                    }
                }),
                Some("mcp-secret-xyz"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_ne!(create_pub["result"]["isError"], true);

    // Public list_articles hides draft
    let pub_list = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 6, "method": "tools/call",
                    "params": { "name": "list_articles", "arguments": { "status": "all" } }
                }),
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(pub_list["result"]["structuredContent"]["count"], 1);

    // Admin list_articles sees both
    let admin_list = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 7, "method": "tools/call",
                    "params": { "name": "list_articles", "arguments": { "status": "all" } }
                }),
                Some("mcp-secret-xyz"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(admin_list["result"]["structuredContent"]["count"], 2);

    // Update & delete via MCP
    let upd = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 8, "method": "tools/call",
                    "params": {
                        "name": "update_article",
                        "arguments": { "slug": "mcp-published-news", "title": "Обновлённая новость" }
                    }
                }),
                Some("mcp-secret-xyz"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        upd["result"]["structuredContent"]["article"]["title"],
        "Обновлённая новость"
    );

    let del = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 9, "method": "tools/call",
                    "params": { "name": "delete_article", "arguments": { "slug": "secret-draft" } }
                }),
                Some("mcp-secret-xyz"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        del["result"]["structuredContent"]["deletedId"],
        "gant-article-secret-draft"
    );

    // Verify ICS/GCal helper works via MCP get_event_calendar
    let cal = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 10, "method": "tools/call",
                    "params": { "name": "get_event_calendar", "arguments": { "slug": "test-event" } }
                }),
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert!(cal["result"]["structuredContent"]["ics"]
        .as_str()
        .unwrap()
        .contains("BEGIN:VCALENDAR"));

    // Read resources
    let res_read = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 11, "method": "resources/read",
                    "params": { "uri": "gantclub://articles" }
                }),
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert!(res_read["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Обновлённая новость"));

    let unknown_res = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 12, "method": "resources/read",
                    "params": { "uri": "gantclub://unknown/resource" }
                }),
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert!(unknown_res["error"].is_object());

    let bad_create_art = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 13, "method": "tools/call",
                    "params": {
                        "name": "create_article",
                        "arguments": { "title": "", "summary": "s", "body": "b" }
                    }
                }),
                Some("mcp-secret-xyz"),
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(bad_create_art["result"]["isError"], true);

    // Non-object JSON body on PUT event / article hits 400 validation
    for uri in [
        "/api/admin/events/gant-2027-02-01-test-event",
        "/api/admin/articles/gant-article-mcp-published-news",
    ] {
        let bad_put = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri(uri)
                    .header(header::COOKIE, &cookie)
                    .header("x-requested-with", "gant-admin")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("[]"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_put.status(), StatusCode::BAD_REQUEST);
    }

    // Member offline apply + login
    let apply_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/member/apply")
                .header(header::ORIGIN, "http://127.0.0.1:5173")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "name": "Ирина",
                        "phone": "+372 555 1111",
                        "telegram": "@irina_club",
                        "email": "irina@example.org",
                        "occupation": "Фотограф",
                        "social": ""
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(apply_res.status(), StatusCode::OK);
    let apply_json = json_body(apply_res).await;
    assert!(apply_json["accessCode"].as_str().is_some());

    // Admin sees applicant
    let members_res = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/api/admin/members?page=1")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(members_res["total"], 1);

    // Metrics DB failure returns 500 on /api/admin/metrics and /api/member/calendar.ics and error on MCP get_site_metrics
    pool.close().await;
    let cal_err = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/member/calendar.ics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cal_err.status(), StatusCode::INTERNAL_SERVER_ERROR);

    let admin_metrics_err = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/metrics")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        admin_metrics_err.status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );

    let mcp_metrics_err = json_body(
        app.clone()
            .oneshot(mcp_call(
                json!({
                    "jsonrpc": "2.0", "id": 103, "method": "tools/call",
                    "params": { "name": "get_site_metrics", "arguments": {} }
                }),
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(mcp_metrics_err["result"]["isError"], true);

    drop_schema(&base, &schema).await;
}

#[test]
fn profile_from_and_parse_cookie_handle_fast_paths_and_boundaries() {
    let base_profile = |phone: &str, telegram: &str| {
        profile_from(
            &json!({
                "name": "Анна",
                "phone": phone,
                "telegram": telegram,
                "email": "anna@example.org",
                "occupation": "Инженер"
            }),
            Some("anna@example.org"),
        )
    };

    let long_ok = format!("@a{}", "b".repeat(31));
    let long_bad = format!("@a{}", "b".repeat(32));
    for (phone, telegram) in [
        ("+", "@valid"),
        ("12345", "@valid"),
        ("1234567890123456", "@valid"),
        ("+372 5555a123", "@valid"),
        ("+372 5555 1234", "@ab12"),
        ("+372 5555 1234", "@1abcd"),
        ("+372 5555 1234", "@abc_d!"),
        ("+372 5555 1234", &long_bad),
    ] {
        assert!(
            base_profile(phone, telegram).is_err(),
            "accepted phone={phone:?} telegram={telegram:?}"
        );
    }

    assert!(base_profile("+372 (555) 12-34", "@abcde").is_ok());
    assert!(base_profile("5551234", &long_ok).is_ok());

    assert_eq!(
        parse_cookie(
            "theme=light; gant_admin_session=plain_token_123",
            "gant_admin_session"
        )
        .as_deref(),
        Some("plain_token_123")
    );
    assert_eq!(
        parse_cookie("a=hello+world", "a").as_deref(),
        Some("hello world")
    );
    assert_eq!(parse_cookie("a=abc%2Edef", "a").as_deref(), Some("abc.def"));
}
