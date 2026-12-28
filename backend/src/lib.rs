#![forbid(unsafe_code)]
//! GANT Club Rust backend using `dara` (`dara-config`, `dara-service`, `dara-mcp-server`,
//! `dara-rate-limit`, `dara-http-client`, `dara-sanitize`) and PostgreSQL (`sqlx`).

pub mod admin_http;
pub mod announcement;
pub mod auth;
pub mod config;
pub mod db;
pub mod fienta_sync;
pub mod mcp;
pub mod member;
pub mod models;
pub mod ollama;
pub mod site_texts;
pub mod store;

use std::{collections::HashSet, path::PathBuf, sync::Arc};

use axum::{extract::DefaultBodyLimit, Json, Router};
use dara_mcp_server::mcp_rpc_router_at;
use dara_service::catch_panic_layer;

use crate::{
    admin_http::{admin_router, AdminState},
    auth::new_login_limiter,
    config::{AdminConfig, MemberEnv},
    fienta_sync::FientaSyncService,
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
    let members = MemberService::new(pool, member_env, custom_email_sender);
    let fienta_sync = FientaSyncService::from_env(member_env, store.clone());
    let ollama = OllamaClient::from_env(member_env);
    let mcp_server = build_mcp_server(
        store.clone(),
        config.mcp_admin_token.as_deref(),
        ollama.clone(),
    );
    let discovery_server = mcp_server.clone();

    let mut allowed = HashSet::new();
    allowed.insert("https://gantclub.ee".to_string());
    allowed.insert(format!("http://127.0.0.1:{bound_port}"));

    let admin_state = AdminState {
        config,
        store,
        members: members.clone(),
        fienta_sync: fienta_sync.clone(),
        ollama,
        public_dir: root_dir.join("server").join("public"),
        upload_dir: root_dir.join("static").join("images").join("events"),
        allowed_origins: Arc::new(allowed),
        login_limiter: Arc::new(new_login_limiter(1000)),
    };

    let router = Router::new()
        .merge(admin_router(admin_state))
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
