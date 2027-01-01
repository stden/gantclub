//! Axum HTTP handlers for `/admin/*` and `/api/admin/*` endpoints.

use std::{collections::HashSet, path::PathBuf, sync::Arc};

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use dara_rate_limit::KeyedRateLimiter;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    announcement::parse_announcement_text,
    auth::{
        check_rate_limit, parse_cookie, sign_session, verify_password, verify_session,
        verify_username, SESSION_COOKIE, SESSION_TTL_SEC,
    },
    config::AdminConfig,
    fienta_sync::{FientaSyncError, FientaSyncService},
    image_gen::{GenerateCoverRequest, ImageGenClient},
    member::http::MemberService,
    models::{is_valid_ident, ArticleRecord, EventRecord},
    ollama::OllamaClient,
    store::{ContentStore, StoreError},
    verified_rules::{admin_csrf_allowed, is_valid_preview_image_name},
};

#[derive(Clone)]
pub struct AdminState {
    pub config: AdminConfig,
    pub store: ContentStore,
    pub members: MemberService,
    pub fienta_sync: FientaSyncService,
    pub ollama: OllamaClient,
    pub image_gen: ImageGenClient,
    pub public_dir: PathBuf,
    pub upload_dir: PathBuf,
    pub allowed_origins: Arc<HashSet<String>>,
    pub login_limiter: Arc<KeyedRateLimiter>,
}

fn json_no_store(status: StatusCode, body: Value, extra_cookie: Option<String>) -> Response {
    let mut resp = (status, Json(body)).into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(c) = extra_cookie.and_then(|s| HeaderValue::from_str(&s).ok()) {
        resp.headers_mut().append(header::SET_COOKIE, c);
    }
    resp
}

fn store_err_resp(err: StoreError) -> Response {
    let status = StatusCode::from_u16(err.status_code()).unwrap_or(StatusCode::BAD_REQUEST);
    json_no_store(status, json!({ "error": err.to_string() }), None)
}

fn auth_user(state: &AdminState, headers: &HeaderMap) -> Option<String> {
    let cookie = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let tok = parse_cookie(cookie, SESSION_COOKIE)?;
    verify_session(&tok, &state.config.session_secret, None)
}

fn check_csrf(state: &AdminState, headers: &HeaderMap) -> bool {
    let has_header = headers
        .get("x-requested-with")
        .and_then(|v| v.to_str().ok())
        == Some("gant-admin");
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    admin_csrf_allowed(
        has_header,
        origin.is_some(),
        origin.is_some_and(|o| state.allowed_origins.contains(o)),
    )
}

fn require_auth_and_csrf(
    state: &AdminState,
    headers: &HeaderMap,
    is_mutating: bool,
) -> Result<String, Response> {
    let Some(user) = auth_user(state, headers) else {
        return Err(json_no_store(
            StatusCode::UNAUTHORIZED,
            json!({ "error": "Требуется авторизация." }),
            None,
        ));
    };
    if is_mutating && !check_csrf(state, headers) {
        return Err(json_no_store(
            StatusCode::FORBIDDEN,
            json!({ "error": "Отсутствует обязательный CSRF-заголовок." }),
            None,
        ));
    }
    Ok(user)
}

fn if_match(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::IF_MATCH)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn client_ip(headers: &HeaderMap) -> String {
    if let Some(ip) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        let trimmed = ip.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(fwd) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = fwd
            .split(',')
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return first.to_string();
        }
    }
    "127.0.0.1".to_string()
}

async fn serve_file(path: PathBuf, content_type: &'static str) -> Response {
    match tokio::fs::read(&path).await {
        Ok(bytes) => {
            let mut resp = (StatusCode::OK, bytes).into_response();
            let h = resp.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache, no-store, must-revalidate"),
            );
            h.insert(
                header::HeaderName::from_static("x-robots-tag"),
                HeaderValue::from_static("noindex, nofollow"),
            );
            resp
        }
        Err(_) => (StatusCode::NOT_FOUND, "Not found").into_response(),
    }
}

async fn health() -> Response {
    json_no_store(StatusCode::OK, json!({ "ok": true }), None)
}

async fn redirect_admin_slash() -> Response {
    let mut resp = StatusCode::PERMANENT_REDIRECT.into_response();
    resp.headers_mut()
        .insert(header::LOCATION, HeaderValue::from_static("/admin/"));
    resp
}

async fn admin_index(State(s): State<AdminState>) -> Response {
    serve_file(s.public_dir.join("index.html"), "text/html; charset=utf-8").await
}
async fn admin_css(State(s): State<AdminState>) -> Response {
    serve_file(s.public_dir.join("admin.css"), "text/css; charset=utf-8").await
}
async fn admin_js(State(s): State<AdminState>) -> Response {
    serve_file(
        s.public_dir.join("admin.js"),
        "application/javascript; charset=utf-8",
    )
    .await
}
async fn admin_helpers(State(s): State<AdminState>) -> Response {
    serve_file(
        s.public_dir.join("admin-helpers.js"),
        "application/javascript; charset=utf-8",
    )
    .await
}

async fn login(
    State(s): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let ip = client_ip(&headers);
    let username = body
        .get("username")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let password = body.get("password").and_then(Value::as_str).unwrap_or("");
    let ok_user = verify_username(username, &s.config.username);
    let ok_pass = if ok_user {
        let pwd = password.to_string();
        let hash = s.config.password_hash.clone();
        tokio::task::spawn_blocking(move || verify_password(&pwd, &hash))
            .await
            .expect("scrypt verification task")
    } else {
        false
    };
    if !ok_pass {
        if !check_rate_limit(&s.login_limiter, &ip) {
            return json_no_store(
                StatusCode::TOO_MANY_REQUESTS,
                json!({ "error": "Слишком много попыток входа. Попробуйте через 15 минут." }),
                None,
            );
        }
        return json_no_store(
            StatusCode::UNAUTHORIZED,
            json!({ "error": "Неверный логин или пароль." }),
            None,
        );
    }

    let tok = sign_session(username, &s.config.session_secret, None);
    let encoded: String = url::form_urlencoded::byte_serialize(tok.as_bytes()).collect();
    let is_https = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        == Some("https");
    let secure_part = if is_https { "; Secure" } else { "" };
    let cookie = format!(
        "{SESSION_COOKIE}={encoded}; HttpOnly; Path=/; SameSite=Strict; Max-Age={SESSION_TTL_SEC}{secure_part}"
    );
    json_no_store(
        StatusCode::OK,
        json!({ "authenticated": true, "username": username }),
        Some(cookie),
    )
}

async fn logout(headers: HeaderMap) -> Response {
    let is_https = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        == Some("https");
    let secure_part = if is_https { "; Secure" } else { "" };
    let cookie =
        format!("{SESSION_COOKIE}=; HttpOnly; Path=/; SameSite=Strict; Max-Age=0{secure_part}");
    json_no_store(StatusCode::OK, json!({ "ok": true }), Some(cookie))
}

async fn me(State(s): State<AdminState>, headers: HeaderMap) -> Response {
    let user = match require_auth_and_csrf(&s, &headers, false) {
        Ok(u) => u,
        Err(r) => return r,
    };
    json_no_store(
        StatusCode::OK,
        json!({ "authenticated": true, "username": user }),
        None,
    )
}

#[derive(Deserialize)]
struct PageQuery {
    page: Option<i64>,
}

async fn list_members(
    State(s): State<AdminState>,
    Query(q): Query<PageQuery>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, false) {
        return r;
    }
    let billing_error = !s.members.access.sync_orders(true).await;
    match s
        .members
        .admin_list(q.page.unwrap_or(1), billing_error)
        .await
    {
        Ok(payload) => json_no_store(StatusCode::OK, payload, None),
        Err(e) => json_no_store(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "error": e.to_string() }),
            None,
        ),
    }
}

async fn get_events(State(s): State<AdminState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, false) {
        return r;
    }
    let snap = match s.store.read_events().await {
        Ok(v) => v,
        Err(e) => return store_err_resp(e),
    };
    let backups = s.store.list_backups().await.unwrap_or_default();
    json_no_store(
        StatusCode::OK,
        json!({
            "events": snap.events,
            "venues": snap.venues,
            "version": snap.version,
            "publishState": s.store.publish_state(),
            "backups": backups,
            "fientaSync": s.fienta_sync.status(),
        }),
        None,
    )
}

async fn create_event(
    State(s): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    let raw = body.get("event").cloned().unwrap_or(body);
    let ev: EventRecord = match serde_json::from_value(raw) {
        Ok(v) => v,
        Err(e) => {
            return json_no_store(
                StatusCode::BAD_REQUEST,
                json!({ "error": e.to_string() }),
                None,
            );
        }
    };
    let expected = if_match(&headers);
    match s
        .store
        .mutate_events(expected.as_deref(), |cur| {
            let mut next = cur.events.clone();
            next.push(ev);
            Ok((next, None))
        })
        .await
    {
        Ok(snap) => json_no_store(
            StatusCode::CREATED,
            json!({
                "event": snap.events.last(),
                "events": snap.events,
                "version": snap.version,
                "publishState": s.store.publish_state(),
            }),
            None,
        ),
        Err(e) => store_err_resp(e),
    }
}

async fn update_event(
    State(s): State<AdminState>,
    Path(event_id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    if !is_valid_ident(&event_id) {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            json!({ "error": "Некорректный ID события." }),
            None,
        );
    }
    let mut raw = body.get("event").cloned().unwrap_or(body);
    if let Some(obj) = raw.as_object_mut() {
        obj.entry("id").or_insert_with(|| json!(event_id));
    }
    let ev: EventRecord = match serde_json::from_value(raw) {
        Ok(v) => v,
        Err(e) => {
            return json_no_store(
                StatusCode::BAD_REQUEST,
                json!({ "error": e.to_string() }),
                None,
            );
        }
    };
    let target_id = ev.id.clone();
    let expected = if_match(&headers);
    match s
        .store
        .mutate_events(expected.as_deref(), |cur| {
            let idx = cur
                .events
                .iter()
                .position(|item| item.id == event_id)
                .ok_or_else(|| StoreError::not_found("Событие не найдено."))?;
            let mut next = cur.events.clone();
            next[idx] = ev;
            Ok((next, None))
        })
        .await
    {
        Ok(snap) => json_no_store(
            StatusCode::OK,
            json!({
                "event": snap.events.iter().find(|e| e.id == target_id),
                "events": snap.events,
                "version": snap.version,
                "publishState": s.store.publish_state(),
            }),
            None,
        ),
        Err(e) => store_err_resp(e),
    }
}

async fn delete_event(
    State(s): State<AdminState>,
    Path(event_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    if !is_valid_ident(&event_id) {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            json!({ "error": "Некорректный ID события." }),
            None,
        );
    }
    let expected = if_match(&headers);
    match s
        .store
        .mutate_events(expected.as_deref(), |cur| {
            let next: Vec<_> = cur
                .events
                .iter()
                .filter(|e| e.id != event_id)
                .cloned()
                .collect();
            if next.len() == cur.events.len() {
                return Err(StoreError::not_found("Событие не найдено."));
            }
            Ok((next, None))
        })
        .await
    {
        Ok(snap) => json_no_store(
            StatusCode::OK,
            json!({
                "deletedId": event_id,
                "events": snap.events,
                "version": snap.version,
                "publishState": s.store.publish_state(),
            }),
            None,
        ),
        Err(e) => store_err_resp(e),
    }
}

async fn get_articles(State(s): State<AdminState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, false) {
        return r;
    }
    match s.store.read_articles().await {
        Ok(snap) => json_no_store(
            StatusCode::OK,
            json!({
                "articles": snap.articles,
                "version": snap.version,
                "publishState": s.store.publish_state(),
            }),
            None,
        ),
        Err(e) => store_err_resp(e),
    }
}

async fn create_article(
    State(s): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    let raw = body.get("article").cloned().unwrap_or(body);
    let art: ArticleRecord = match serde_json::from_value(raw) {
        Ok(v) => v,
        Err(e) => {
            return json_no_store(
                StatusCode::BAD_REQUEST,
                json!({ "error": e.to_string() }),
                None,
            );
        }
    };
    let target_id = art.id.clone();
    let expected = if_match(&headers);
    match s
        .store
        .mutate_articles(expected.as_deref(), |cur| {
            let mut next = cur.articles.clone();
            next.push(art);
            Ok(next)
        })
        .await
    {
        Ok((snap, _)) => json_no_store(
            StatusCode::CREATED,
            json!({
                "article": snap.articles.iter().find(|a| a.id == target_id),
                "articles": snap.articles,
                "version": snap.version,
                "publishState": s.store.publish_state(),
            }),
            None,
        ),
        Err(e) => store_err_resp(e),
    }
}

async fn update_article(
    State(s): State<AdminState>,
    Path(article_id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    if !is_valid_ident(&article_id) {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            json!({ "error": "Некорректный ID публикации." }),
            None,
        );
    }
    let mut raw = body.get("article").cloned().unwrap_or(body);
    if let Some(obj) = raw.as_object_mut() {
        obj.entry("id").or_insert_with(|| json!(article_id));
    }
    let art: ArticleRecord = match serde_json::from_value(raw) {
        Ok(v) => v,
        Err(e) => {
            return json_no_store(
                StatusCode::BAD_REQUEST,
                json!({ "error": e.to_string() }),
                None,
            );
        }
    };
    let target_id = art.id.clone();
    let expected = if_match(&headers);
    match s
        .store
        .mutate_articles(expected.as_deref(), |cur| {
            let idx = cur
                .articles
                .iter()
                .position(|a| a.id == article_id)
                .ok_or_else(|| StoreError::not_found("Публикация не найдена."))?;
            let mut next = cur.articles.clone();
            next[idx] = art;
            Ok(next)
        })
        .await
    {
        Ok((snap, _)) => json_no_store(
            StatusCode::OK,
            json!({
                "article": snap.articles.iter().find(|a| a.id == target_id),
                "articles": snap.articles,
                "version": snap.version,
                "publishState": s.store.publish_state(),
            }),
            None,
        ),
        Err(e) => store_err_resp(e),
    }
}

async fn delete_article(
    State(s): State<AdminState>,
    Path(article_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    if !is_valid_ident(&article_id) {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            json!({ "error": "Некорректный ID публикации." }),
            None,
        );
    }
    let expected = if_match(&headers);
    match s
        .store
        .mutate_articles(expected.as_deref(), |cur| {
            let next: Vec<_> = cur
                .articles
                .iter()
                .filter(|a| a.id != article_id)
                .cloned()
                .collect();
            if next.len() == cur.articles.len() {
                return Err(StoreError::not_found("Публикация не найдена."));
            }
            Ok(next)
        })
        .await
    {
        Ok((snap, _)) => json_no_store(
            StatusCode::OK,
            json!({
                "deletedId": article_id,
                "articles": snap.articles,
                "version": snap.version,
                "publishState": s.store.publish_state(),
            }),
            None,
        ),
        Err(e) => store_err_resp(e),
    }
}

async fn upload_image(
    State(s): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    let data_url = body.get("dataUrl").and_then(Value::as_str).unwrap_or("");
    let hint = body.get("filename").and_then(Value::as_str);
    match s.store.save_uploaded_image(data_url, hint).await {
        Ok(up) => json_no_store(StatusCode::CREATED, json!(up), None),
        Err(e) => store_err_resp(e),
    }
}

async fn generate_image(
    State(s): State<AdminState>,
    headers: HeaderMap,
    Json(req): Json<GenerateCoverRequest>,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    match s.image_gen.generate_cover(&s.store, &req).await {
        Ok(generated) => json_no_store(StatusCode::CREATED, json!(generated), None),
        Err(e) => store_err_resp(e),
    }
}

async fn preview_image(
    State(s): State<AdminState>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, false) {
        return r;
    }
    if !is_valid_preview_image_name(name.as_bytes()) {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            json!({ "error": "Некорректное имя изображения." }),
            None,
        );
    }
    serve_file(s.upload_dir.join(name), "image/webp").await
}

async fn parse_announcement(
    State(s): State<AdminState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    let text = body.get("text").and_then(Value::as_str).unwrap_or("");
    if text.trim().is_empty() {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            json!({ "error": "Вставьте текст анонса для распознавания." }),
            None,
        );
    }
    let venues = s
        .store
        .read_events()
        .await
        .map(|v| v.venues)
        .unwrap_or_default();
    let draft = parse_announcement_text(text, &venues);
    json_no_store(StatusCode::OK, json!({ "draft": draft }), None)
}

async fn publish(State(s): State<AdminState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    let ps = s.store.trigger_rebuild();
    json_no_store(StatusCode::ACCEPTED, json!({ "publishState": ps }), None)
}

async fn publish_status(State(s): State<AdminState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, false) {
        return r;
    }
    json_no_store(
        StatusCode::OK,
        json!({ "publishState": s.store.publish_state() }),
        None,
    )
}

async fn fienta_sync_status(State(s): State<AdminState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, false) {
        return r;
    }
    json_no_store(
        StatusCode::OK,
        json!({ "fientaSync": s.fienta_sync.status() }),
        None,
    )
}

#[derive(Deserialize)]
struct MetricsQuery {
    days: Option<i64>,
}

async fn get_site_metrics(
    State(s): State<AdminState>,
    headers: HeaderMap,
    Query(query): Query<MetricsQuery>,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, false) {
        return r;
    }
    let days = crate::metrics::clamp_days(query.days);
    match crate::metrics::read_site_metrics(s.store.pool(), days).await {
        Ok(report) => json_no_store(StatusCode::OK, json!(report), None),
        Err(e) => json_no_store(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "error": e.to_string() }),
            None,
        ),
    }
}

async fn list_llm_models(State(s): State<AdminState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, false) {
        return r;
    }
    let catalog = s.ollama.list_local_models().await;
    json_no_store(StatusCode::OK, json!(catalog), None)
}

async fn run_fienta_sync(State(s): State<AdminState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    match s.fienta_sync.sync_now().await {
        Ok(report) => {
            let snap = match s.store.read_events().await {
                Ok(v) => v,
                Err(e) => return store_err_resp(e),
            };
            json_no_store(
                StatusCode::OK,
                json!({
                    "report": report,
                    "fientaSync": s.fienta_sync.status(),
                    "events": snap.events,
                    "venues": snap.venues,
                    "version": snap.version,
                    "publishState": s.store.publish_state(),
                }),
                None,
            )
        }
        Err(FientaSyncError::Disabled) => json_no_store(
            StatusCode::BAD_REQUEST,
            json!({ "error": "Синхронизация с Fienta не настроена (FIENTA_ORGANIZER_ID)." }),
            None,
        ),
        Err(err) => json_no_store(
            StatusCode::BAD_GATEWAY,
            json!({ "error": err.to_string(), "fientaSync": s.fienta_sync.status() }),
            None,
        ),
    }
}

async fn restore_backup(
    State(s): State<AdminState>,
    Path(filename): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = require_auth_and_csrf(&s, &headers, true) {
        return r;
    }
    match s.store.restore_backup(&filename).await {
        Ok(snap) => json_no_store(
            StatusCode::OK,
            json!({
                "events": snap.events,
                "venues": snap.venues,
                "version": snap.version,
                "publishState": s.store.publish_state(),
            }),
            None,
        ),
        Err(e) => store_err_resp(e),
    }
}

pub fn admin_router(state: AdminState) -> Router {
    Router::new()
        .route("/api/admin/health", get(health))
        .route("/admin", get(redirect_admin_slash))
        .route("/admin/", get(admin_index))
        .route("/admin/index.html", get(admin_index))
        .route("/admin/admin.css", get(admin_css))
        .route("/admin/admin.js", get(admin_js))
        .route("/admin/admin-helpers.js", get(admin_helpers))
        .route("/api/admin/login", post(login))
        .route("/api/admin/logout", post(logout))
        .route("/api/admin/me", get(me))
        .route("/api/admin/members", get(list_members))
        .route("/api/admin/metrics", get(get_site_metrics))
        .route("/api/admin/llm-models", get(list_llm_models))
        .route("/api/admin/events", get(get_events).post(create_event))
        .route(
            "/api/admin/events/{id}",
            put(update_event).delete(delete_event),
        )
        .route(
            "/api/admin/articles",
            get(get_articles).post(create_article),
        )
        .route(
            "/api/admin/articles/{id}",
            put(update_article).delete(delete_article),
        )
        .route("/api/admin/upload-image", post(upload_image))
        .route("/api/admin/generate-image", post(generate_image))
        .route("/api/admin/preview-image/{name}", get(preview_image))
        .route("/api/admin/parse-announcement", post(parse_announcement))
        .route("/api/admin/publish", post(publish))
        .route("/api/admin/publish-status", get(publish_status))
        .route(
            "/api/admin/fienta-sync",
            get(fienta_sync_status).post(run_fienta_sync),
        )
        .route("/api/admin/restore/{filename}", post(restore_backup))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::client_ip;
    use axum::http::{HeaderMap, HeaderValue};

    #[test]
    fn client_ip_falls_back_when_headers_blank() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_static(" , 10.0.0.1"));
        assert_eq!(client_ip(&headers), "127.0.0.1");
    }
}
