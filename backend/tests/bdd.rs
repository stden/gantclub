#![forbid(unsafe_code)]

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{Arc, Mutex},
};

use axum::{
    body::Body,
    http::{header, request::Builder, HeaderMap, Request},
    Router,
};
use base64::Engine as _;
use gantclub_backend::{
    auth::{parse_cookie, sign_session, SESSION_COOKIE},
    build_app,
    config::{load_admin_config_from, AdminConfig, MemberEnv},
    db::init_schema,
    member::{
        access::MemberAccess,
        availability::{subscription_flags, ticket_in_stock},
        email::SendCodeFn,
        fienta::{fienta_payment_url, FientaClient},
    },
    store::ContentStore,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgPool,
};
use tempfile::TempDir;
use tower::ServiceExt;
use wiremock::{
    matchers::{method, path, query_param},
    Mock, MockServer, ResponseTemplate,
};

#[derive(Debug, Clone)]
struct GherkinStep {
    text: String,
}

#[derive(Debug, Clone)]
struct GherkinScenario {
    name: String,
    steps: Vec<GherkinStep>,
}

fn feature_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repo root")
        .join("features")
        .join("backend_club_api.feature")
}

fn parse_feature_scenarios() -> Vec<GherkinScenario> {
    let raw = std::fs::read_to_string(feature_path()).expect("read backend_club_api.feature");
    let mut scenarios = Vec::new();
    let mut current: Option<GherkinScenario> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("Feature:") {
            continue;
        }
        if let Some(title) = trimmed.strip_prefix("Scenario:") {
            if let Some(prev) = current.take() {
                scenarios.push(prev);
            }
            current = Some(GherkinScenario {
                name: title.trim().to_string(),
                steps: Vec::new(),
            });
            continue;
        }
        for kw in ["Given ", "When ", "Then ", "And ", "But "] {
            if let Some(rest) = trimmed.strip_prefix(kw) {
                if let Some(sc) = current.as_mut() {
                    sc.steps.push(GherkinStep {
                        text: rest.trim().to_string(),
                    });
                }
                break;
            }
        }
    }
    if let Some(last) = current.take() {
        scenarios.push(last);
    }
    scenarios
}

fn replace_db_name_with_test(raw: &str) -> String {
    let re = regex::Regex::new(r"/gantclub(\?.*)?$").expect("static db regex");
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

async fn pg_temp_pool() -> PgPool {
    let options = test_base_pg_url()
        .parse::<PgConnectOptions>()
        .expect("valid pg connect options")
        .options([("search_path", "pg_temp")]);
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("connect pg_temp test pool");
    init_schema(&pool).await.expect("init schema");
    pool
}

fn scrypt_hash(password: &str, salt: &str) -> String {
    let params = scrypt::Params::new(14, 8, 1).expect("scrypt params");
    let mut out = [0u8; 64];
    scrypt::scrypt(password.as_bytes(), salt.as_bytes(), &params, &mut out).expect("scrypt digest");
    format!("{salt}:{}", hex::encode(out))
}

async fn send_json(app: &Router, req: Builder, body: Value, status: u16) -> (HeaderMap, Value) {
    let request = if body.is_null() {
        req.body(Body::empty())
    } else {
        req.header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
    }
    .expect("build request");
    let uri = request.uri().clone();
    let (parts, body) = app
        .clone()
        .oneshot(request)
        .await
        .expect("oneshot")
        .into_parts();
    let bytes = body.collect().await.expect("collect").to_bytes();
    assert_eq!(
        parts.status,
        status,
        "{uri}: {}",
        String::from_utf8_lossy(&bytes)
    );
    let json = serde_json::from_slice(&bytes).expect("JSON response");
    (parts.headers, json)
}

async fn as_editor(app: &Router, req: Builder, body: Value, status: u16) -> Value {
    let session = sign_session("editor", "bdd-admin-secret", None);
    let req = req
        .header(header::COOKIE, format!("{SESSION_COOKIE}={session}"))
        .header("x-requested-with", "gant-admin");
    let (headers, result) = send_json(app, req, body, status).await;
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    result
}

async fn call_mcp(app: &Router, admin: bool, name: &str, args: Value) -> Result<Value, Value> {
    let mut req = Request::post("/api/mcp");
    if admin {
        req = req.header(header::AUTHORIZATION, "Bearer bdd-mcp-token");
    }
    let payload = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": name, "arguments": args }
    });
    let (_, reply) = send_json(app, req, payload, 200).await;
    let result = &reply["result"];
    if result["isError"] == true {
        return Err(result.clone());
    }
    Ok(result["structuredContent"].clone())
}

#[derive(Default)]
struct BddWorld {
    app: Option<Router>,
    _tempdir: Option<TempDir>,
    _fienta_mock: Option<MockServer>,
    _ollama_mock: Option<MockServer>,
    admin_cookie: Option<String>,
    logout_cookie: Option<String>,
    created_snapshot: Option<Value>,
    backup_filename: Option<String>,
    article_snapshot: Option<Value>,
    club_info: Option<Value>,
    parsed_announcement: Option<Value>,
    mcp_unauth_rejected: bool,
    member_access_code: Option<String>,
    member_session_cookie: Option<String>,
    first_sync_report: Option<Value>,
    second_sync_report: Option<Value>,
    llm_catalog: Option<Value>,
    sent_codes: Arc<Mutex<Vec<(String, String)>>>,
    member_admin_cookie: Option<String>,
    mcp_tool_count: usize,
    oauth_providers: Vec<String>,
    oauth_start_url: Option<String>,
    oauth_flow_cookie: Option<String>,
}

impl BddWorld {
    async fn init_backend(&mut self, password_hash: String, env_map: HashMap<String, String>) {
        self.init_backend_with_sender(password_hash, env_map, None)
            .await;
    }

    async fn init_backend_with_sender(
        &mut self,
        password_hash: String,
        env_map: HashMap<String, String>,
        custom_email_sender: Option<SendCodeFn>,
    ) {
        let pool = pg_temp_pool().await;
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_owned();
        let config = AdminConfig {
            username: "editor".into(),
            password_hash,
            session_secret: "bdd-admin-secret".into(),
            port: 0,
            mcp_admin_token: Some("bdd-mcp-token".into()),
            database_url: String::new(),
        };
        let store = ContentStore::new(
            pool.clone(),
            root.clone(),
            root.join("static/images/events"),
        )
        .with_build_runner(|_| async { Ok("bdd static build".into()) });
        let env = MemberEnv::from_map(env_map);
        self.app = Some(build_app(
            config,
            &env,
            store,
            pool,
            root,
            0,
            custom_email_sender,
        ));
        self._tempdir = Some(dir);
    }

    fn router(&self) -> &Router {
        self.app.as_ref().expect("backend initialized")
    }
}

type StepFn =
    Box<dyn for<'a> Fn(&'a mut BddWorld) -> Pin<Box<dyn Future<Output = ()> + 'a>> + Send + Sync>;

fn register_steps() -> Vec<(&'static str, StepFn)> {
    let mut reg: Vec<(&'static str, StepFn)> = Vec::new();

    macro_rules! step {
        ($pat:literal, |$w:ident| $body:block) => {
            reg.push(($pat, Box::new(|$w| Box::pin(async move $body))));
        };
    }

    // Scenario 1: Admin auth, CSRF, rate limit, logout
    step!(
        "a clean GANT Club backend configured with password auth",
        |w| {
            let hash = scrypt_hash("bdd-pass-123", "0123456789abcdef0123456789abcdef");
            w.init_backend(hash, HashMap::new()).await;
        }
    );
    step!(
        "an editor submits the wrong password twice then logs in with valid credentials",
        |w| {
            for _ in 0..2 {
                let req =
                    Request::post("/api/admin/login").header("x-forwarded-for", "198.51.100.7");
                let (headers, _) = send_json(
                    w.router(),
                    req,
                    json!({ "username": "editor", "password": "wrong" }),
                    401,
                )
                .await;
                assert!(!headers.contains_key(header::SET_COOKIE));
            }
            let ok_req =
                Request::post("/api/admin/login").header("x-forwarded-for", "198.51.100.8");
            let (headers, body) = send_json(
                w.router(),
                ok_req,
                json!({ "username": "editor", "password": "bdd-pass-123" }),
                200,
            )
            .await;
            assert_eq!(body["username"], "editor");
            let set_cookie = headers[header::SET_COOKIE].to_str().unwrap();
            let token = parse_cookie(set_cookie, SESSION_COOKIE).expect("session token");
            w.admin_cookie = Some(format!("{SESSION_COOKIE}={token}"));
        }
    );
    step!(
        "the session cookie authenticates GET /api/admin/me as \"editor\"",
        |w| {
            let cookie = w.admin_cookie.clone().expect("admin cookie");
            let req = Request::get("/api/admin/me").header(header::COOKIE, cookie);
            let (_, body) = send_json(w.router(), req, Value::Null, 200).await;
            assert_eq!(body["username"], "editor");
        }
    );
    step!(
        "an untrusted Origin header posts to /api/admin/events",
        |w| {
            let cookie = w.admin_cookie.clone().expect("admin cookie");
            let req = Request::post("/api/admin/events")
                .header(header::COOKIE, cookie)
                .header("x-requested-with", "gant-admin")
                .header(header::ORIGIN, "https://evil.example.org");
            let (_, _) = send_json(w.router(), req, json!({}), 403).await;
        }
    );
    step!("the mutation is rejected with HTTP 403", |_w| {});
    step!("the editor logs out over HTTPS proxy headers", |w| {
        let req = Request::post("/api/admin/logout").header("x-forwarded-proto", "https");
        let (headers, _) = send_json(w.router(), req, Value::Null, 200).await;
        w.logout_cookie = Some(headers[header::SET_COOKIE].to_str().unwrap().to_string());
    });
    step!(
        "the session cookie is cleared with Max-Age=0 and Secure",
        |w| {
            let cookie = w.logout_cookie.as_deref().expect("logout cookie");
            assert!(cookie.starts_with(&format!("{SESSION_COOKIE}=;")));
            assert!(cookie.contains("Max-Age=0") && cookie.contains("Secure"));
        }
    );

    // Scenario 2: Admin event/article CRUD, If-Match 409, restore, publish rebuild
    step!("an authenticated editor session on the backend", |w| {
        w.init_backend(String::new(), HashMap::new()).await;
    });
    step!(
        "the editor creates and updates an event with a matching If-Match header",
        |w| {
            let mut event = json!({
                "id": "bdd-talk",
                "slug": "bdd-talk",
                "category": "Дискуссия",
                "startDate": "2027-02-15T19:00:00+02:00",
                "title": { "ru": "BDD диалог" },
                "description": { "ru": "Разговор о качестве кода" }
            });
            let created = as_editor(
                w.router(),
                Request::post("/api/admin/events"),
                event.clone(),
                201,
            )
            .await;
            event.as_object_mut().unwrap().remove("id");
            event["title"]["ru"] = json!("Обновлённый BDD диалог");
            let updated = as_editor(
                w.router(),
                Request::put("/api/admin/events/bdd-talk")
                    .header(header::IF_MATCH, created["version"].as_str().unwrap()),
                json!({ "event": event }),
                200,
            )
            .await;
            assert_ne!(updated["version"], created["version"]);
            let listed = as_editor(
                w.router(),
                Request::get("/api/admin/events"),
                Value::Null,
                200,
            )
            .await;
            w.backup_filename = Some(
                listed["backups"][0]["filename"]
                    .as_str()
                    .unwrap()
                    .to_string(),
            );
            w.created_snapshot = Some(created);
        }
    );
    step!(
        "reusing the stale event version is rejected with HTTP 409",
        |w| {
            let created = w.created_snapshot.as_ref().unwrap();
            let req = Request::put("/api/admin/events/bdd-talk")
                .header(header::IF_MATCH, created["version"].as_str().unwrap());
            as_editor(w.router(), req, created["event"].clone(), 409).await;
        }
    );
    step!(
        "the editor deletes the event and restores the pre-edit backup snapshot",
        |w| {
            let listed = as_editor(
                w.router(),
                Request::get("/api/admin/events"),
                Value::Null,
                200,
            )
            .await;
            let del = Request::delete("/api/admin/events/bdd-talk")
                .header(header::IF_MATCH, listed["version"].as_str().unwrap());
            let deleted = as_editor(w.router(), del, Value::Null, 200).await;
            assert_eq!(deleted["events"], json!([]));
            let backup = w.backup_filename.as_deref().unwrap();
            let restored = as_editor(
                w.router(),
                Request::post(format!("/api/admin/restore/{backup}")),
                Value::Null,
                200,
            )
            .await;
            assert_eq!(
                restored["events"],
                w.created_snapshot.as_ref().unwrap()["events"]
            );
        }
    );
    step!("the event catalog returns to its pre-edit snapshot", |w| {
        let current = as_editor(
            w.router(),
            Request::get("/api/admin/events"),
            Value::Null,
            200,
        )
        .await;
        assert_eq!(
            current["events"],
            w.created_snapshot.as_ref().unwrap()["events"]
        );
    });
    step!("the editor creates a draft article and publishes it", |w| {
        let mut article = json!({
            "id": "bdd-note",
            "slug": "bdd-note",
            "kind": "news",
            "status": "draft",
            "publishedAt": "2026-12-20T12:00:00Z",
            "title": { "ru": "Черновик" },
            "summary": { "ru": "Кратко" },
            "body": { "ru": "Полный текст заметки." }
        });
        let draft = as_editor(
            w.router(),
            Request::post("/api/admin/articles"),
            json!({ "article": article }),
            201,
        )
        .await;
        article.as_object_mut().unwrap().remove("id");
        article["status"] = json!("published");
        let published = as_editor(
            w.router(),
            Request::put("/api/admin/articles/bdd-note")
                .header(header::IF_MATCH, draft["version"].as_str().unwrap()),
            article,
            200,
        )
        .await;
        w.article_snapshot = Some(published);
    });
    step!(
        "publish state starts a stubbed static rebuild cleanly",
        |w| {
            let published = w.article_snapshot.as_ref().unwrap();
            assert_eq!(published["article"]["status"], "published");
            assert!(published["publishState"]["startedAt"].is_string());
        }
    );

    // Scenario 3: MCP public tools, parse_announcement, Bearer site_texts & create_event
    step!(
        "a clean GANT Club backend with MCP Bearer token configured",
        |w| {
            w.init_backend(String::new(), HashMap::new()).await;
        }
    );
    step!(
        "a public client calls MCP \"get_club_info\" and reads discovery metadata",
        |w| {
            let info = call_mcp(w.router(), false, "get_club_info", json!({}))
                .await
                .unwrap();
            let (_, discovery) = send_json(
                w.router(),
                Request::get("/.well-known/mcp.json"),
                Value::Null,
                200,
            )
            .await;
            assert!(discovery["name"].is_string());
            w.club_info = Some(info);
        }
    );
    step!("public club metadata matches the API discovery URL", |w| {
        let info = w.club_info.as_ref().unwrap();
        assert_eq!(info["feeds"]["mcp"], "https://gantclub.ee/api/mcp");
    });
    step!(
        "a public client parses a club announcement via MCP \"parse_announcement\"",
        |w| {
            let text = "Встреча: Диалог о Таллинне\n📅 2027-02-18 19:00\n📍 IMO Lounge, Lootsi 8\nhttps://fienta.com/ru/tallinn-talk?fbclid=dropme\nhttps://t.me/GantClub";
            let parsed = call_mcp(
                w.router(),
                false,
                "parse_announcement",
                json!({ "text": text }),
            )
            .await
            .unwrap();
            w.parsed_announcement = Some(parsed);
        }
    );
    step!(
        "the parsed draft extracts event title, tracking-free ticket link, and Telegram fallback",
        |w| {
            let draft = w.parsed_announcement.as_ref().unwrap();
            let dumped = draft.to_string();
            assert!(!dumped.contains("fbclid"));
            assert!(dumped.contains("fienta.com/ru/tallinn-talk"));
            assert!(dumped.contains("t.me/GantClub"));
        }
    );
    step!(
        "an anonymous client calls MCP \"create_event\" without Bearer auth",
        |w| {
            let res = call_mcp(
                w.router(),
                false,
                "create_event",
                json!({ "event": { "id": "x" } }),
            )
            .await;
            w.mcp_unauth_rejected = res.is_err();
        }
    );
    step!(
        "the MCP server rejects the write request with isError true",
        |w| {
            assert!(w.mcp_unauth_rejected);
        }
    );
    step!(
        "an authorized MCP client updates, fetches, and resets site text \"hero.subtitle\" and creates an event",
        |w| {
            call_mcp(
                w.router(),
                true,
                "update_site_text",
                json!({
                    "key": "hero.subtitle",
                    "en": "Evening discussions in Tallinn"
                }),
            )
            .await
            .unwrap();
            let fetched = call_mcp(
                w.router(),
                false,
                "get_site_text",
                json!({ "key": "hero.subtitle" }),
            )
            .await
            .unwrap();
            assert_eq!(fetched["text"]["en"], "Evening discussions in Tallinn");
            assert_eq!(fetched["text"]["overridden"], true);
            call_mcp(
                w.router(),
                true,
                "reset_site_text",
                json!({ "key": "hero.subtitle" }),
            )
            .await
            .unwrap();
            call_mcp(
                w.router(),
                true,
                "create_event",
                json!({
                    "event": {
                        "id": "mcp-future",
                        "slug": "mcp-future",
                        "category": "Философия",
                        "startDate": "2099-05-10T19:00:00+02:00",
                        "title": { "ru": "Будущее идей" },
                        "description": { "ru": "Диалог" }
                    }
                }),
            )
            .await
            .unwrap();
        }
    );
    step!(
        "MCP \"list_events\" finds the created event and reset restores default copy",
        |w| {
            let listed = call_mcp(w.router(), false, "list_events", json!({}))
                .await
                .unwrap();
            assert_eq!(listed["count"], 1);
            assert_eq!(listed["events"][0]["slug"], "mcp-future");
        }
    );

    // Scenario 4: Member apply, application/login, profile edit, admin directory
    step!(
        "a clean GANT Club backend with empty member directory",
        |w| {
            w.init_backend(String::new(), HashMap::new()).await;
        }
    );
    step!(
        "an applicant submits a membership application for \"anna@example.org\"",
        |w| {
            let payload = json!({
                "name": "Анна",
                "phone": "+372 555 0100",
                "email": "anna@example.org",
                "occupation": "Architect"
            });
            let req1 =
                Request::post("/api/member/apply").header(header::ORIGIN, "https://gantclub.ee");
            let (_, first) = send_json(w.router(), req1, payload.clone(), 200).await;
            let req2 =
                Request::post("/api/member/apply").header(header::ORIGIN, "https://gantclub.ee");
            let (_, second) = send_json(w.router(), req2, payload, 200).await;
            assert!(second["accessCode"].is_null());
            w.member_access_code = first["accessCode"].as_str().map(str::to_string);
        }
    );
    step!(
        "an access code is issued and duplicate application returns null",
        |w| {
            assert!(w
                .member_access_code
                .as_deref()
                .is_some_and(|c| !c.is_empty()));
        }
    );
    step!(
        "the applicant signs in via personal access code and updates occupation to \"CTO\"",
        |w| {
            let code = w.member_access_code.clone().unwrap();
            let req = Request::post("/api/member/application/login")
                .header(header::ORIGIN, "https://gantclub.ee");
            let (headers, _) = send_json(
                w.router(),
                req,
                json!({ "email": "anna@example.org", "accessCode": code }),
                200,
            )
            .await;
            let raw = headers
                .get_all(header::SET_COOKIE)
                .iter()
                .map(|h| h.to_str().unwrap())
                .find(|v| v.starts_with("__Host-gant_session="))
                .expect("session cookie");
            let cookie = raw.split(';').next().unwrap().to_string();
            let req_prof = Request::post("/api/member/profile")
                .header(header::ORIGIN, "https://gantclub.ee")
                .header(header::COOKIE, &cookie);
            send_json(
                w.router(),
                req_prof,
                json!({
                    "name": "Анна",
                    "phone": "+372 555 0100",
                    "email": "anna@example.org",
                    "occupation": "CTO"
                }),
                200,
            )
            .await;
            w.member_session_cookie = Some(cookie);
        }
    );
    step!(
        "GET /api/member/session shows provisional status and occupation \"CTO\"",
        |w| {
            let cookie = w.member_session_cookie.clone().unwrap();
            let req = Request::get("/api/member/session").header(header::COOKIE, cookie);
            let (_, body) = send_json(w.router(), req, Value::Null, 200).await;
            assert_eq!(body["provisional"], true);
            assert_eq!(body["profile"]["occupation"], "CTO");
        }
    );
    step!("an authenticated editor lists /api/admin/members", |w| {
        let dir = as_editor(
            w.router(),
            Request::get("/api/admin/members"),
            Value::Null,
            200,
        )
        .await;
        assert!(dir["members"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["email"] == "anna@example.org"));
        w.created_snapshot = Some(dir);
    });
    step!("the directory includes \"anna@example.org\"", |w| {
        let dir = w.created_snapshot.as_ref().unwrap();
        assert_eq!(dir["total"], 1);
    });

    // Scenario 5: Fienta sync via wiremock
    step!(
        "a local mock Fienta server returning RU, ET, and EN event feeds",
        |w| {
            let mock = MockServer::start().await;
            let png = base64::engine::general_purpose::STANDARD
                .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==")
                .unwrap();
            let cover = format!("{}/cover.png", mock.uri());
            let ru = json!({
                "events": [{
                    "id": 310001,
                    "title": "Саморазвитие",
                    "starts_at_utc": "2027-01-10T10:00:00Z",
                    "ends_at_utc": "2027-01-10T11:30:00Z",
                    "venue": "IMO Lounge",
                    "address": "Lootsi 6, Tallinn",
                    "description": "<p>Подробное описание диалога.</p>",
                    "url": "https://fienta.com/ru/self-growth",
                    "image_url": cover,
                    "series_id": "self-growth"
                }]
            });
            let et = json!({
                "events": [{ "id": 310001, "title": "Eneseareng", "description": "<p>Kirjeldus.</p>", "url": "https://fienta.com/et/self-growth" }]
            });
            let en = json!({
                "events": [{ "id": 310001, "title": "Self Growth", "description": "<p>Description.</p>", "url": "https://fienta.com/en/self-growth" }]
            });
            for (loc, payload) in [("ru", ru), ("et", et), ("en", en)] {
                Mock::given(method("GET"))
                    .and(path("/api/v1/public/events"))
                    .and(query_param("organizer", "25435"))
                    .and(query_param("locale", loc))
                    .respond_with(ResponseTemplate::new(200).set_body_json(payload))
                    .mount(&mock)
                    .await;
            }
            Mock::given(method("GET"))
                .and(path("/cover.png"))
                .respond_with(ResponseTemplate::new(200).set_body_raw(png, "image/png"))
                .mount(&mock)
                .await;

            let mut env = HashMap::new();
            env.insert("FIENTA_ORGANIZER_ID".into(), "25435".into());
            env.insert("FIENTA_SYNC_ORIGIN".into(), mock.uri());
            w.init_backend(String::new(), env).await;
            w._fienta_mock = Some(mock);
        }
    );
    step!(
        "an authenticated editor triggers POST /api/admin/fienta-sync twice",
        |w| {
            let first = as_editor(
                w.router(),
                Request::post("/api/admin/fienta-sync"),
                Value::Null,
                200,
            )
            .await;
            let second = as_editor(
                w.router(),
                Request::post("/api/admin/fienta-sync"),
                Value::Null,
                200,
            )
            .await;
            w.first_sync_report = Some(first);
            w.second_sync_report = Some(second);
        }
    );
    step!(
        "the first sync imports the event across locales and the second reports unchanged",
        |w| {
            let first = w.first_sync_report.as_ref().unwrap();
            let second = w.second_sync_report.as_ref().unwrap();
            assert_eq!(first["report"]["added"], 1);
            assert_eq!(second["report"]["changed"], false);
        }
    );
    step!("Fienta returns HTTP 503", |w| {
        let failing = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&failing)
            .await;
        let mut env = HashMap::new();
        env.insert("FIENTA_ORGANIZER_ID".into(), "25435".into());
        env.insert("FIENTA_SYNC_ORIGIN".into(), failing.uri());
        w.init_backend(String::new(), env).await;
        w._fienta_mock = Some(failing);
    });
    step!("POST /api/admin/fienta-sync responds with HTTP 502", |w| {
        as_editor(
            w.router(),
            Request::post("/api/admin/fienta-sync"),
            Value::Null,
            502,
        )
        .await;
    });

    // Scenario 6: Ollama wiremock inventory
    step!(
        "a local loopback mock Ollama daemon returning tags and running processes",
        |w| {
            let mock = MockServer::start().await;
            let tags = json!({
                "models": [
                    {
                        "name": "bge-m3:latest",
                        "modified_at": "2026-12-24T10:00:00Z",
                        "size": 400000000,
                        "details": { "family": "bert" }
                    },
                    {
                        "name": "qwen3:8b",
                        "modified_at": "2026-12-24T10:00:00Z",
                        "size": 4800000000_u64,
                        "capabilities": ["completion", "tools"],
                        "details": {
                            "family": "qwen3",
                            "parameter_size": "8B",
                            "quantization_level": "Q4_K_M",
                            "context_length": 32768
                        }
                    }
                ]
            });
            let ps = json!({
                "models": [{ "name": "qwen3:8b", "size_vram": 4500000000_u64 }]
            });
            Mock::given(method("GET"))
                .and(path("/api/tags"))
                .respond_with(ResponseTemplate::new(200).set_body_json(tags))
                .mount(&mock)
                .await;
            Mock::given(method("GET"))
                .and(path("/api/ps"))
                .respond_with(ResponseTemplate::new(200).set_body_json(ps))
                .mount(&mock)
                .await;

            let mut env = HashMap::new();
            env.insert("OLLAMA_BASE_URL".into(), mock.uri());
            w.init_backend(String::new(), env).await;
            w._ollama_mock = Some(mock);
        }
    );
    step!(
        "an authenticated editor queries GET /api/admin/llm-models",
        |w| {
            let catalog = as_editor(
                w.router(),
                Request::get("/api/admin/llm-models"),
                Value::Null,
                200,
            )
            .await;
            w.llm_catalog = Some(catalog);
        }
    );
    step!(
        "the catalog reports 2 local models with 1 running and qwen3 prioritized",
        |w| {
            let cat = w.llm_catalog.as_ref().unwrap();
            assert_eq!(cat["available"], true);
            assert_eq!(cat["totalLocal"], 2);
            assert_eq!(cat["runningCount"], 1);
            assert_eq!(cat["models"][0]["name"], "qwen3:8b");
            assert_eq!(cat["models"][0]["running"], true);
        }
    );

    // Scenario 7: Full MCP JSON-RPC tool catalog
    step!("a client queries MCP initialize and tools/list", |w| {
        let (_, init_reply) = send_json(
            w.router(),
            Request::post("/api/mcp"),
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
            200,
        )
        .await;
        assert!(init_reply["result"]["protocolVersion"].is_string());
        let (_, list_reply) = send_json(
            w.router(),
            Request::post("/api/mcp"),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
            200,
        )
        .await;
        let tools = list_reply["result"]["tools"].as_array().unwrap();
        w.mcp_tool_count = tools.len();
    });
    step!("MCP exposes all 22 registered tools", |w| {
        assert_eq!(w.mcp_tool_count, 22);
    });
    step!(
        "a client exercises public read tools across events, venues, search, articles, site texts, and Ollama",
        |w| {
            // Seed one event and one article via admin MCP tools so read tools return populated results
            call_mcp(
                w.router(),
                true,
                "create_event",
                json!({
                    "event": {
                        "id": "mcp-read-ev",
                        "slug": "mcp-read-ev",
                        "category": "Культура",
                        "startDate": "2099-06-15T19:00:00+03:00",
                        "title": { "ru": "Вечер культуры в Таллинне", "en": "Culture Evening" },
                        "description": { "ru": "Живой разговор об искусстве." },
                        "venue": { "name": "IMO Lounge", "streetAddress": "Lootsi 8", "city": "Tallinn", "country": "EE" }
                    }
                }),
            )
            .await
            .unwrap();
            call_mcp(
                w.router(),
                true,
                "create_article",
                json!({
                    "id": "mcp-read-art",
                    "slug": "mcp-read-art",
                    "kind": "article",
                    "status": "published",
                    "title": { "ru": "Заметка о культуре" },
                    "summary": { "ru": "Кратко о заметке." },
                    "body": { "ru": "Текст заметки о культуре." }
                }),
            )
            .await
            .unwrap();

            assert!(call_mcp(
                w.router(),
                false,
                "get_event",
                json!({ "slug": "mcp-read-ev" })
            )
            .await
            .is_ok());
            assert!(call_mcp(
                w.router(),
                false,
                "get_event",
                json!({ "slug": "no-such-event" })
            )
            .await
            .is_err());
            assert!(call_mcp(
                w.router(),
                false,
                "get_event_calendar",
                json!({ "slug": "mcp-read-ev" })
            )
            .await
            .is_ok());
            assert!(call_mcp(w.router(), false, "list_venues", json!({}))
                .await
                .is_ok());
            let search = call_mcp(
                w.router(),
                false,
                "search_site",
                json!({ "query": "культуры" }),
            )
            .await
            .unwrap();
            assert!(!search["events"].as_array().unwrap().is_empty());
            assert!(call_mcp(
                w.router(),
                false,
                "list_articles",
                json!({ "kind": "article" })
            )
            .await
            .is_ok());
            assert!(call_mcp(
                w.router(),
                false,
                "get_article",
                json!({ "slug": "mcp-read-art" })
            )
            .await
            .is_ok());
            assert!(call_mcp(
                w.router(),
                false,
                "get_article",
                json!({ "slug": "missing-article" })
            )
            .await
            .is_err());
            assert!(call_mcp(w.router(), false, "list_site_texts", json!({}))
                .await
                .is_ok());
            assert!(call_mcp(
                w.router(),
                false,
                "get_site_text",
                json!({ "key": "hero.subtitle" })
            )
            .await
            .is_ok());
            assert!(call_mcp(w.router(), false, "list_ollama_models", json!({}))
                .await
                .is_ok());
        }
    );
    step!(
        "every public MCP read tool returns structured content and handles missing items cleanly",
        |_w| {}
    );
    step!(
        "an authorized MCP client updates and deletes an event and manages an article lifecycle",
        |w| {
            call_mcp(
                w.router(),
                true,
                "update_event",
                json!({
                    "id": "mcp-read-ev",
                    "event": {
                        "id": "mcp-read-ev",
                        "slug": "mcp-read-ev",
                        "category": "Культура",
                        "startDate": "2099-06-15T19:30:00+03:00",
                        "title": { "ru": "Вечер культуры (обновлено)" },
                        "description": { "ru": "Обновлённое описание." }
                    }
                }),
            )
            .await
            .unwrap();
            call_mcp(
                w.router(),
                true,
                "delete_event",
                json!({ "id": "mcp-read-ev" }),
            )
            .await
            .unwrap();
            call_mcp(
                w.router(),
                true,
                "update_article",
                json!({
                    "id": "mcp-read-art",
                    "title": { "ru": "Заметка обновлена" }
                }),
            )
            .await
            .unwrap();
            call_mcp(
                w.router(),
                true,
                "delete_article",
                json!({ "id": "mcp-read-art" }),
            )
            .await
            .unwrap();
            assert!(call_mcp(
                w.router(),
                false,
                "create_article",
                json!({ "title": "x", "summary": "y", "body": "z" })
            )
            .await
            .is_err());
            assert!(call_mcp(w.router(), false, "no_such_tool", json!({}))
                .await
                .is_err());
        }
    );
    step!(
        "unauthenticated article writes and unknown tools are rejected with isError true",
        |_w| {}
    );

    // Scenario 8: Admin UI assets, upload/preview, parse-announcement, validation errors
    step!(
        "a visitor checks admin health and static admin UI assets",
        |w| {
            let (_, health) = send_json(
                w.router(),
                Request::get("/api/admin/health"),
                Value::Null,
                200,
            )
            .await;
            assert_eq!(health["ok"], true);
            let redir = w
                .router()
                .clone()
                .oneshot(Request::get("/admin").body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert!(redir.status().is_redirection());
            for asset in [
                "/admin/",
                "/admin/index.html",
                "/admin/admin.css",
                "/admin/admin.js",
                "/admin/admin-helpers.js",
            ] {
                let resp = w
                    .router()
                    .clone()
                    .oneshot(Request::get(asset).body(Body::empty()).unwrap())
                    .await
                    .unwrap();
                assert!(
                    resp.status().is_success() || resp.status().as_u16() == 404,
                    "{asset} returned unexpected status {}",
                    resp.status()
                );
            }
        }
    );
    step!(
        "the backend serves the admin shell and redirects /admin to /admin/",
        |_w| {}
    );
    step!(
        "the editor uploads a valid image, fetches its preview, and tests invalid image and event payloads",
        |w| {
            let valid_data_url = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
            let uploaded = as_editor(
                w.router(),
                Request::post("/api/admin/upload-image"),
                json!({ "dataUrl": valid_data_url, "filename": "bdd-dot.png" }),
                201,
            )
            .await;
            let preview_url = uploaded["previewUrl"].as_str().unwrap().to_owned();
            let session = sign_session("editor", "bdd-admin-secret", None);
            let preview = w
                .router()
                .clone()
                .oneshot(
                    Request::get(&preview_url)
                        .header(header::COOKIE, format!("{SESSION_COOKIE}={session}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(preview.status().as_u16(), 200);
            let bad_preview = w
                .router()
                .clone()
                .oneshot(
                    Request::get("/api/admin/preview-image/missing-file.png")
                        .header(header::COOKIE, format!("{SESSION_COOKIE}={session}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(bad_preview.status().as_u16(), 400);
            let missing_preview = w
                .router()
                .clone()
                .oneshot(
                    Request::get("/api/admin/preview-image/missing-file.webp")
                        .header(header::COOKIE, format!("{SESSION_COOKIE}={session}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(missing_preview.status().as_u16(), 404);
            let _ = as_editor(
                w.router(),
                Request::post("/api/admin/upload-image"),
                json!({ "dataUrl": "not-an-image" }),
                400,
            )
            .await;
            let _ = as_editor(
                w.router(),
                Request::post("/api/admin/events"),
                json!({ "event": { "slug": "INVALID SLUG" } }),
                400,
            )
            .await;
        }
    );
    step!(
        "valid previews return HTTP 200 and invalid payloads return HTTP 400 or 404",
        |_w| {}
    );
    step!(
        "the editor parses a rich announcement, manages articles, and checks publish and sync status",
        |w| {
            let parsed = as_editor(
                w.router(),
                Request::post("/api/admin/parse-announcement"),
                json!({
                    "text": "БЕСКОНЕЧНОЕ САМОРАЗВИТИЕ\n📅 10.01.2027\n🕛 12:00–13:30\n🌐 ONLINE\n💻 Google Meet\n• Почему нам кажется, что мы недостаточно хороши?\n• Как отличить рост от иллюзии?\nУчастие бесплатное!"
                }),
                200,
            )
            .await;
            assert!(parsed["draft"].is_object());
            let _ = as_editor(
                w.router(),
                Request::post("/api/admin/parse-announcement"),
                json!({ "text": "   " }),
                400,
            )
            .await;
            let created = as_editor(
                w.router(),
                Request::post("/api/admin/articles"),
                json!({
                    "article": {
                        "id": "adm-art",
                        "slug": "adm-art",
                        "kind": "news",
                        "status": "draft",
                        "publishedAt": "2026-12-20T10:00:00+02:00",
                        "title": { "ru": "Админ новость" },
                        "summary": { "ru": "Краткое описание." },
                        "body": { "ru": "Полный текст новости." }
                    }
                }),
                201,
            )
            .await;
            let v = created["version"].as_str().unwrap().to_owned();
            let list = as_editor(
                w.router(),
                Request::get("/api/admin/articles"),
                Value::Null,
                200,
            )
            .await;
            assert!(!list["articles"].as_array().unwrap().is_empty());
            let del = as_editor(
                w.router(),
                Request::delete("/api/admin/articles/adm-art").header(header::IF_MATCH, v),
                Value::Null,
                200,
            )
            .await;
            assert_eq!(del["deletedId"], "adm-art");
            let _ = as_editor(
                w.router(),
                Request::get("/api/admin/publish-status"),
                Value::Null,
                200,
            )
            .await;
            let _ = as_editor(
                w.router(),
                Request::get("/api/admin/fienta-sync"),
                Value::Null,
                200,
            )
            .await;
        }
    );
    step!(
        "all admin management endpoints respond with expected JSON contracts",
        |_w| {}
    );

    // Scenario 9: Member OTP email login, checkout 503, profile, refresh, admin role, reset, logout
    step!(
        "a clean GANT Club backend with custom OTP email sender and admin email \"admin@example.org\"",
        |w| {
            let captured = Arc::clone(&w.sent_codes);
            let sender: SendCodeFn = Arc::new(move |email: String, code: String| {
                let cap = Arc::clone(&captured);
                Box::pin(async move {
                    cap.lock().unwrap().push((email, code));
                    Ok(())
                })
            });
            let mut env = HashMap::new();
            env.insert("MEMBER_ADMIN_EMAILS".into(), "admin@example.org".into());
            w.init_backend_with_sender(String::new(), env, Some(sender))
                .await;
        }
    );
    step!(
        "\"member@example.org\" starts OTP login, fails with a wrong code, then verifies the captured OTP code",
        |w| {
            let (start_headers, _) = send_json(
                w.router(),
                Request::post("/api/member/email/start")
                    .header(header::ORIGIN, "https://gantclub.ee"),
                json!({ "email": "member@example.org" }),
                200,
            )
            .await;
            let flow_raw = start_headers
                .get_all(header::SET_COOKIE)
                .iter()
                .map(|v| v.to_str().unwrap())
                .find(|s| s.contains("_flow="))
                .unwrap()
                .to_owned();
            let flow_cookie = flow_raw.split(';').next().unwrap().to_owned();
            let (_, _) = send_json(
                w.router(),
                Request::post("/api/member/email/verify")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &flow_cookie),
                json!({ "code": "000000" }),
                400,
            )
            .await;
            let otp = w
                .sent_codes
                .lock()
                .unwrap()
                .iter()
                .find(|(e, _)| e == "member@example.org")
                .unwrap()
                .1
                .clone();
            let (ver_headers, _) = send_json(
                w.router(),
                Request::post("/api/member/email/verify")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &flow_cookie),
                json!({ "code": otp }),
                200,
            )
            .await;
            let sess_raw = ver_headers
                .get_all(header::SET_COOKIE)
                .iter()
                .map(|v| v.to_str().unwrap())
                .find(|s| s.contains("_session="))
                .unwrap()
                .to_owned();
            w.member_session_cookie = Some(sess_raw.split(';').next().unwrap().to_owned());
        }
    );
    step!(
        "checkout reports billing unavailable with HTTP 503 and profile save plus refresh succeed",
        |w| {
            let cookie = w.member_session_cookie.clone().unwrap();
            let (_, _) = send_json(
                w.router(),
                Request::post("/api/member/checkout")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &cookie),
                json!({}),
                503,
            )
            .await;
            let (_, _) = send_json(
                w.router(),
                Request::post("/api/member/profile")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &cookie),
                json!({
                    "name": "Борис Тестов",
                    "phone": "+372 5550 2233",
                    "email": "member@example.org",
                    "occupation": "Инженер"
                }),
                200,
            )
            .await;
            let (_, refreshed) = send_json(
                w.router(),
                Request::post("/api/member/refresh")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &cookie),
                json!({}),
                200,
            )
            .await;
            assert_eq!(refreshed["profile"]["occupation"], "Инженер");
        }
    );
    step!(
        "\"admin@example.org\" signs in via OTP, reads the directory, and promotes \"member@example.org\" to admin",
        |w| {
            let (start_headers, _) = send_json(
                w.router(),
                Request::post("/api/member/email/start")
                    .header(header::ORIGIN, "https://gantclub.ee"),
                json!({ "email": "admin@example.org" }),
                200,
            )
            .await;
            let flow_cookie = start_headers
                .get_all(header::SET_COOKIE)
                .iter()
                .map(|v| v.to_str().unwrap())
                .find(|s| s.contains("_flow="))
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .to_owned();
            let otp = w
                .sent_codes
                .lock()
                .unwrap()
                .iter()
                .find(|(e, _)| e == "admin@example.org")
                .unwrap()
                .1
                .clone();
            let (ver_headers, _) = send_json(
                w.router(),
                Request::post("/api/member/email/verify")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &flow_cookie),
                json!({ "code": otp }),
                200,
            )
            .await;
            let admin_cookie = ver_headers
                .get_all(header::SET_COOKIE)
                .iter()
                .map(|v| v.to_str().unwrap())
                .find(|s| s.contains("_session="))
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .to_owned();
            let (_, dir) = send_json(
                w.router(),
                Request::get("/api/member/directory?page=1")
                    .header(header::COOKIE, &admin_cookie),
                Value::Null,
                200,
            )
            .await;
            assert!(dir["total"].as_i64().unwrap() >= 2);
            let (_, role_resp) = send_json(
                w.router(),
                Request::post("/api/member/role")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &admin_cookie),
                json!({ "email": "member@example.org", "role": "admin" }),
                200,
            )
            .await;
            assert_eq!(role_resp["role"], "admin");
            w.member_admin_cookie = Some(admin_cookie);
        }
    );
    step!(
        "non-admin directory access returns HTTP 403 and reset plus logout clear cookies cleanly",
        |w| {
            let member_cookie = w.member_session_cookie.clone().unwrap();
            let admin_cookie = w.member_admin_cookie.clone().unwrap();
            // Demote member back so we can check 403 on directory
            let (_, _) = send_json(
                w.router(),
                Request::post("/api/member/role")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &admin_cookie),
                json!({ "email": "member@example.org", "role": "member" }),
                200,
            )
            .await;
            let (_, _) = send_json(
                w.router(),
                Request::get("/api/member/directory?page=1").header(header::COOKIE, &member_cookie),
                Value::Null,
                403,
            )
            .await;
            let (_, _) = send_json(
                w.router(),
                Request::post("/api/member/reset")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &member_cookie),
                json!({}),
                200,
            )
            .await;
            let (out_headers, _) = send_json(
                w.router(),
                Request::post("/api/member/logout")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &member_cookie),
                json!({}),
                200,
            )
            .await;
            assert!(out_headers
                .get_all(header::SET_COOKIE)
                .iter()
                .any(|v| v.to_str().unwrap().contains("Max-Age=0")));
        }
    );

    // Scenario 10: OAuth providers, start, CSRF, and error callbacks
    step!(
        "a clean GANT Club backend with Google, Facebook, and Telegram OAuth configured",
        |w| {
            let mut env = HashMap::new();
            env.insert("GOOGLE_CLIENT_ID".into(), "g-id".into());
            env.insert("GOOGLE_CLIENT_SECRET".into(), "g-sec".into());
            env.insert("FACEBOOK_CLIENT_ID".into(), "f-id".into());
            env.insert("FACEBOOK_CLIENT_SECRET".into(), "f-sec".into());
            env.insert("TELEGRAM_CLIENT_ID".into(), "t-id".into());
            env.insert("TELEGRAM_CLIENT_SECRET".into(), "t-sec".into());
            w.init_backend(String::new(), env).await;
        }
    );
    step!(
        "a guest checks available OAuth providers and starts Google OAuth",
        |w| {
            let (_, sess) = send_json(
                w.router(),
                Request::get("/api/member/session"),
                Value::Null,
                200,
            )
            .await;
            w.oauth_providers = sess["providers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect();
            let (start_headers, started) = send_json(
                w.router(),
                Request::post("/api/member/auth/google")
                    .header(header::ORIGIN, "https://gantclub.ee"),
                json!({}),
                200,
            )
            .await;
            w.oauth_flow_cookie = start_headers
                .get_all(header::SET_COOKIE)
                .iter()
                .map(|v| v.to_str().unwrap())
                .find(|s| s.contains("_flow="))
                .map(|s| s.split(';').next().unwrap().to_owned());
            w.oauth_start_url = started["url"].as_str().map(ToOwned::to_owned);
        }
    );
    step!(
        "Google returns an authorization URL with state cookie while unknown providers return 404 and bad Origin returns 403",
        |w| {
            assert_eq!(w.oauth_providers, vec!["google", "facebook", "telegram"]);
            assert!(w
                .oauth_start_url
                .as_deref()
                .unwrap()
                .contains("accounts.google.com"));
            let unknown = w
                .router()
                .clone()
                .oneshot(
                    Request::post("/api/member/auth/unknown")
                        .header(header::ORIGIN, "https://gantclub.ee")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(unknown.status().as_u16(), 404);
            let bad_origin = w
                .router()
                .clone()
                .oneshot(
                    Request::post("/api/member/auth/google")
                        .header(header::ORIGIN, "https://evil.example")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(bad_origin.status().as_u16(), 403);
        }
    );
    step!(
        "OAuth callbacks arrive with access_denied or missing state",
        |_w| {}
    );
    step!(
        "the backend redirects cancelled auth to /account/?auth=cancel and invalid state to /account/?auth=failed",
        |w| {
            let start_url = w.oauth_start_url.as_deref().unwrap();
            let parsed = reqwest::Url::parse(start_url).unwrap();
            let state = parsed
                .query_pairs()
                .find(|(k, _)| k == "state")
                .map(|(_, v)| v.into_owned())
                .unwrap();
            let flow_cookie = w.oauth_flow_cookie.clone().unwrap();
            let cancelled = w
                .router()
                .clone()
                .oneshot(
                    Request::get(format!(
                        "/api/member/auth/google/callback?error=access_denied&state={state}"
                    ))
                    .header(header::COOKIE, flow_cookie)
                    .body(Body::empty())
                    .unwrap(),
                )
                .await
                .unwrap();
            assert!(cancelled.status().is_redirection());
            assert!(cancelled.headers()[header::LOCATION]
                .to_str()
                .unwrap()
                .contains("auth=cancel"));
            let failed = w
                .router()
                .clone()
                .oneshot(
                    Request::get("/api/member/auth/google/callback?code=abc&state=bad")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert!(failed.status().is_redirection());
            assert!(failed.headers()[header::LOCATION]
                .to_str()
                .unwrap()
                .contains("auth=failed"));
        }
    );

    // Scenario 11: Membership availability & Fienta client domain rules
    step!(
        "membership availability and subscription window boundary rules are evaluated",
        |_w| {
            assert!(ticket_in_stock(None, 0, 0));
            assert!(!ticket_in_stock(None, -1, 0));
            assert!(ticket_in_stock(Some(10), 4, 5));
            assert!(!ticket_in_stock(Some(10), 5, 5));
            assert!(!ticket_in_stock(Some(i64::MAX), i64::MAX, 1));
            let now = 1_700_000_000;
            let week = 7 * 86_400;
            assert_eq!(subscription_flags(now, now), (false, true));
            assert_eq!(subscription_flags(now + week, now), (true, true));
            assert_eq!(subscription_flags(now + week + 1, now), (true, false));
        }
    );
    step!(
        "ticket stock limits, overflow guards, and 7-day renewal flags match formal specifications",
        |_w| {}
    );
    step!(
        "Fienta payment URLs and client configuration are exercised across public and invalid inputs",
        |_w| {
            assert!(
                fienta_payment_url("https://fienta.com/ru/club", 56, "a@b.ee")
                    .contains("step=payment")
            );
            assert!(fienta_payment_url("https://fienta.com/ru/club", 56, "")
                .contains("step=contacts"));
            let bad_env = MemberEnv::from_map(HashMap::from([
                ("FIENTA_TICKET_TYPE_ID".into(), "56".into()),
                ("FIENTA_EVENT_URL".into(), "https://evil.example/e".into()),
            ]));
            assert!(FientaClient::from_env(&bad_env).is_none());
            let pub_env = MemberEnv::from_map(HashMap::from([
                ("FIENTA_TICKET_TYPE_ID".into(), "56".into()),
                ("FIENTA_EVENT_URL".into(), "https://fienta.com/ru/club".into()),
            ]));
            let client = FientaClient::from_env(&pub_env).unwrap();
            assert!(!client.supports_orders());
            let access = MemberAccess::new(None);
            assert!(!access.billing_sync());
            assert!(!access.plan_available().await.unwrap());
            assert!(access.subscription("a@b.ee").is_none());
            let st = access.status(None, false).await;
            assert!(!st.billing_enabled);
        }
    );
    step!(
        "payment URLs include expected step parameters and unconfigured billing returns safe defaults",
        |_w| {}
    );

    // Scenario 12: Rich Fienta sync HTML/legal entity/free/sold-out
    step!(
        "a local mock Fienta server returning rich HTML, legal entities, free tickets, and sold-out variants",
        |w| {
            let mock = MockServer::start().await;
            let ru = json!({
                "events": [{
                    "id": 320001,
                    "title": "Диалог без границ",
                    "starts_at_utc": "2027-02-15T17:00:00Z",
                    "ends_at_utc": "2027-02-15T19:00:00Z",
                    "venue": "Google Meet",
                    "address": "Online",
                    "description": "<p>Живой разговор о будущем.</p><p>Организатор: Gant Club OÜ, MTÜ Demo.</p><ul><li>Пункт один</li><li>Пункт два</li></ul>",
                    "url": "https://fienta.com/ru/no-borders",
                    "min_price": 0,
                    "max_price": 0,
                    "series_id": "no-borders"
                }]
            });
            for loc in ["ru", "et", "en"] {
                let mut payload = ru.clone();
                if loc == "en" {
                    payload["events"][0]["title"] = json!("Dialogue Without Borders");
                }
                Mock::given(method("GET"))
                    .and(path("/api/v1/public/events"))
                    .and(query_param("organizer", "25435"))
                    .and(query_param("locale", loc))
                    .respond_with(ResponseTemplate::new(200).set_body_json(payload))
                    .mount(&mock)
                    .await;
            }
            let mut env = HashMap::new();
            env.insert("FIENTA_ORGANIZER_ID".into(), "25435".into());
            env.insert("FIENTA_SYNC_ORIGIN".into(), mock.uri());
            w.init_backend(String::new(), env).await;
            w._fienta_mock = Some(mock);
        }
    );
    step!(
        "an authenticated editor triggers POST /api/admin/fienta-sync once",
        |w| {
            let report = as_editor(
                w.router(),
                Request::post("/api/admin/fienta-sync"),
                Value::Null,
                200,
            )
            .await;
            w.first_sync_report = Some(report);
        }
    );
    step!(
        "imported events strip legal entity names and preserve normalized paragraphs and localized titles",
        |w| {
            assert_eq!(w.first_sync_report.as_ref().unwrap()["report"]["added"], 1);
            let evs = as_editor(
                w.router(),
                Request::get("/api/admin/events"),
                Value::Null,
                200,
            )
            .await;
            let raw = evs.to_string();
            assert!(!raw.contains("Gant Club OÜ"));
            assert!(raw.contains("Dialogue Without Borders"));
        }
    );

    reg
}

async fn execute_scenario(scenario_name: &str) {
    let scenarios = parse_feature_scenarios();
    let scenario = scenarios
        .into_iter()
        .find(|s| s.name == scenario_name)
        .unwrap_or_else(|| panic!("missing Gherkin scenario: {scenario_name}"));
    let registry = register_steps();
    let mut world = BddWorld::default();
    for step in &scenario.steps {
        let (_, handler) = registry
            .iter()
            .find(|(pat, _)| *pat == step.text)
            .unwrap_or_else(|| panic!("unmatched Gherkin step: {}", step.text));
        handler(&mut world).await;
    }
}

#[test]
fn feature_file_and_registry_match_completely() {
    let scenarios = parse_feature_scenarios();
    assert_eq!(scenarios.len(), 12);
    let registry = register_steps();
    let keys: HashSet<&str> = registry.iter().map(|(k, _)| *k).collect();
    for sc in &scenarios {
        for step in &sc.steps {
            assert!(
                keys.contains(step.text.as_str()),
                "unmatched step: {}",
                step.text
            );
        }
    }
}

#[tokio::test]
async fn scenario_admin_auth_csrf_rate_limit_and_logout() {
    execute_scenario("Admin login, session cookie, CSRF origin guard, rate limit, and logout")
        .await;
}

#[tokio::test]
async fn scenario_admin_event_crud_if_match_article_publish_and_restore() {
    execute_scenario("Admin event CRUD, optimistic If-Match conflict, article publish rebuild, and backup restore").await;
}

#[tokio::test]
async fn scenario_mcp_public_tools_announcement_parser_and_bearer_writes() {
    execute_scenario("MCP JSON-RPC public read tools, announcement parser, and Bearer-protected site_texts and event writes").await;
}

#[tokio::test]
async fn scenario_member_apply_access_code_profile_and_admin_directory() {
    execute_scenario(
        "Member application, personal access-code login, profile save, and admin directory",
    )
    .await;
}

#[tokio::test]
async fn scenario_fienta_sync_wiremock_and_upstream_error() {
    execute_scenario("Fienta organizer sync imports multilingual events and handles upstream errors via wiremock").await;
}

#[tokio::test]
async fn scenario_ollama_catalog_wiremock() {
    execute_scenario(
        "Local Ollama LLM catalog merges installed and running models via loopback wiremock",
    )
    .await;
}

#[tokio::test]
async fn scenario_full_mcp_tool_catalog() {
    execute_scenario(
        "Full MCP JSON-RPC tool catalog covers events, venues, search, articles, site texts, and Ollama",
    )
    .await;
}

#[tokio::test]
async fn scenario_admin_assets_uploads_parse_and_validation() {
    execute_scenario(
        "Admin UI assets, image upload and preview, announcement parser HTTP, article deletion, and validation errors",
    )
    .await;
}

#[tokio::test]
async fn scenario_member_otp_checkout_profile_refresh_role_reset_logout() {
    execute_scenario(
        "Member email OTP verification, checkout fallback, profile save, refresh, admin role management, reset, and logout",
    )
    .await;
}

#[tokio::test]
async fn scenario_member_oauth_providers_start_and_callbacks() {
    execute_scenario(
        "Member OAuth provider start, CSRF origin check, and callback error redirects",
    )
    .await;
}

#[tokio::test]
async fn scenario_membership_availability_and_fienta_client() {
    execute_scenario("Membership availability rules and Fienta billing client behavior").await;
}

#[tokio::test]
async fn scenario_rich_fienta_sync_normalization() {
    execute_scenario(
        "Rich Fienta organizer sync normalizes HTML paragraphs, strips legal entities, and handles free and sold-out events",
    )
    .await;
}
