mod admin;
mod mcp;
mod member;
mod store;

use axum::{
    body::Body,
    http::{header, request::Builder, HeaderMap, Request},
    Router,
};
use gantclub_backend::{
    build_app,
    config::{AdminConfig, MemberEnv},
    db::init_schema,
    store::ContentStore,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tower::ServiceExt;

async fn test_pool() -> sqlx::PgPool {
    // Keep each test on one connection. PostgreSQL drops its temporary tables
    // on disconnect, including when a test panics.
    let options = super::test_base_pg_url()
        .parse::<PgConnectOptions>()
        .unwrap()
        .options([("search_path", "pg_temp")]);
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    init_schema(&pool).await.unwrap();
    pool
}

async fn app_with_pool() -> (Router, sqlx::PgPool, tempfile::TempDir) {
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
    let env = MemberEnv::from_map(Default::default());
    (
        build_app(config, &env, store, pool.clone(), root, 0, None),
        pool,
        dir,
    )
}

async fn app() -> (Router, tempfile::TempDir) {
    let (router, _pool, dir) = app_with_pool().await;
    (router, dir)
}

async fn send(app: &Router, req: Builder, body: Value, status: u16) -> (HeaderMap, Value) {
    let request = if body.is_null() {
        req.body(Body::empty())
    } else {
        req.header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
    }
    .unwrap();
    let uri = request.uri().clone();
    let (parts, body) = app.clone().oneshot(request).await.unwrap().into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    assert_eq!(
        parts.status,
        status,
        "{uri}: {}",
        String::from_utf8_lossy(&bytes)
    );
    let json = serde_json::from_slice(&bytes).expect("expected a JSON response");
    (parts.headers, json)
}
