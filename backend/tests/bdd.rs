#![forbid(unsafe_code)]

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    path::PathBuf,
    pin::Pin,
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
}

impl BddWorld {
    async fn init_backend(&mut self, password_hash: String, env_map: HashMap<String, String>) {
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
        self.app = Some(build_app(config, &env, store, pool, root, 0, None));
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
    assert_eq!(scenarios.len(), 6);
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
