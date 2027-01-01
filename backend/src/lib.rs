#![forbid(unsafe_code)]
//! GANT Club Rust backend using `dara` (`dara-config`, `dara-service`, `dara-mcp-server`,
//! `dara-rate-limit`, `dara-http-client`, `dara-sanitize`) and PostgreSQL (`sqlx`).

pub mod admin_http;
pub mod announcement;
pub mod auth;
pub mod config;
pub mod db;
pub mod fienta_sync;
pub mod image_gen;
pub mod mcp;
pub mod member;
pub mod metrics;
pub mod models;
pub mod ollama;
pub mod site_texts;
pub mod store;
pub mod verified_rules;

use std::{collections::HashSet, path::PathBuf, sync::Arc};

use axum::{extract::DefaultBodyLimit, Json, Router};
use dara_mcp_server::mcp_rpc_router_at;
use dara_service::catch_panic_layer;

use crate::{
    admin_http::{admin_router, AdminState},
    auth::new_login_limiter,
    config::{AdminConfig, MemberEnv},
    fienta_sync::FientaSyncService,
    image_gen::ImageGenClient,
    mcp::build_mcp_server,
    member::http::{member_router, MemberService},
    ollama::OllamaClient,
    store::ContentStore,
};

/// Construct the full Axum application combining Admin, Member, and MCP routers.
pub fn build_app(
    config: AdminConfig,
    member_env: &MemberEnv,
    store: ContentStore,
    pool: sqlx::PgPool,
    root_dir: PathBuf,
    bound_port: u16,
    custom_email_sender: Option<member::email::SendCodeFn>,
) -> Router {
    build_app_with_sync(
        config,
        member_env,
        store,
        pool,
        root_dir,
        bound_port,
        custom_email_sender,
    )
    .0
}

/// Construct the full Axum application alongside its `FientaSyncService` handle.
pub fn build_app_with_sync(
    config: AdminConfig,
    member_env: &MemberEnv,
    store: ContentStore,
    pool: sqlx::PgPool,
    root_dir: PathBuf,
    bound_port: u16,
    custom_email_sender: Option<member::email::SendCodeFn>,
) -> (Router, FientaSyncService) {
    let members = MemberService::new(pool.clone(), member_env, custom_email_sender);
    let fienta_sync = FientaSyncService::from_env(member_env, store.clone());
    let ollama = OllamaClient::from_env(member_env);
    let image_gen = ImageGenClient::from_process_env();
    let mcp_server = build_mcp_server(
        store.clone(),
        config.mcp_admin_token.as_deref(),
        ollama.clone(),
        image_gen.clone(),
    );
    let discovery_server = mcp_server.clone();

    let mut allowed = HashSet::new();
    allowed.insert("https://gantclub.ee".to_string());
    allowed.insert(format!("http://127.0.0.1:{bound_port}"));

    let allowed_origins = Arc::new(allowed);
    let metrics_state = metrics::MetricsState {
        pool,
        allowed_origins: allowed_origins.clone(),
        limiter: Arc::new(metrics::new_metrics_limiter(10_000)),
    };
    let calendar_store = store.clone();
    let admin_state = AdminState {
        config,
        store,
        members: members.clone(),
        fienta_sync: fienta_sync.clone(),
        ollama,
        image_gen,
        public_dir: root_dir.join("server").join("public"),
        upload_dir: root_dir.join("static").join("images").join("events"),
        allowed_origins,
        login_limiter: Arc::new(new_login_limiter(1000)),
    };

    let router = Router::new()
        .merge(admin_router(admin_state))
        .merge(metrics::metrics_router(metrics_state))
        .route(
            "/api/member/calendar.ics",
            axum::routing::get({
                let store = calendar_store;
                move |query| member_calendar_ics(store.clone(), query)
            }),
        )
        .merge(member_router(members))
        .merge(mcp_rpc_router_at(mcp_server, "/api/mcp"))
        .route(
            "/.well-known/mcp.json",
            axum::routing::get(move || {
                let srv = discovery_server.clone();
                async move { Json(srv.discovery_document()) }
            }),
        )
        .layer(DefaultBodyLimit::max(12 * 1024 * 1024))
        .layer(catch_panic_layer());
    (router, fienta_sync)
}

#[derive(serde::Deserialize, Default)]
struct CalendarFeedQuery {
    scope: Option<String>,
}

async fn member_calendar_ics(
    store: ContentStore,
    axum::extract::Query(query): axum::extract::Query<CalendarFeedQuery>,
) -> axum::response::Response {
    use axum::{http::header, response::IntoResponse};

    let Ok(snapshot) = store.read_events().await else {
        return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let body = models::build_club_calendar_ics(
        &snapshot.events,
        query.scope.as_deref() == Some("upcoming"),
        chrono::Utc::now(),
    );
    (
        axum::http::StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "inline; filename=\"gantclub.ics\"",
            ),
            (header::CACHE_CONTROL, "public, max-age=900"),
        ],
        body,
    )
        .into_response()
}
