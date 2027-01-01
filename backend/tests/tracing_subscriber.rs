use std::{collections::HashMap, fs, time::Duration};

use gantclub_backend::{
    config::{load_admin_config_from, MemberEnv},
    db::{connect_pool, init_schema},
    fienta_sync::FientaSyncService,
    models::EventRecord,
    store::ContentStore,
};
use serde_json::json;
use tempfile::tempdir;
use uuid::Uuid;
use wiremock::{
    matchers::{method, path, query_param},
    Mock, MockServer, ResponseTemplate,
};

struct VisitAll;
impl tracing::field::Visit for VisitAll {
    fn record_debug(&mut self, _field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        let _ = format!("{value:?}");
    }
}

struct CaptureSubscriber;
impl tracing::Subscriber for CaptureSubscriber {
    fn enabled(&self, _metadata: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _span: &tracing::span::Id, values: &tracing::span::Record<'_>) {
        values.record(&mut VisitAll);
    }
    fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        event.record(&mut VisitAll);
    }
    fn enter(&self, _span: &tracing::span::Id) {}
    fn exit(&self, _span: &tracing::span::Id) {}
}

fn replace_db_name_with_test(raw: &str) -> String {
    let mut parsed = url::Url::parse(raw).expect("valid PostgreSQL URL");
    let db_name = parsed.path().trim_start_matches('/').to_string();
    if db_name.ends_with("_test") {
        return raw.to_string();
    }
    if db_name == "gantclub" {
        parsed.set_path("/gantclub_test");
        return parsed.to_string();
    }
    panic!(
        "refusing to use unmapped non-test database {db_name:?} from DATABASE_URL; set TEST_DATABASE_URL explicitly"
    );
}

fn test_base_pg_url() -> String {
    if let Ok(url) = std::env::var("TEST_DATABASE_URL") {
        let trimmed = url.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Ok(url) = std::env::var("DATABASE_URL") {
        let trimmed = url.trim();
        if !trimmed.is_empty() {
            return replace_db_name_with_test(trimmed);
        }
    }
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let cfg = load_admin_config_from(&root, &HashMap::new()).unwrap();
    replace_db_name_with_test(&cfg.database_url)
}

#[tokio::test]
async fn active_tracing_subscriber_covers_build_loop_and_fienta_sync_events() {
    let _ = tracing::subscriber::set_global_default(CaptureSubscriber);

    let base = test_base_pg_url();
    let schema = format!("trc_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let admin = connect_pool(&base).await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    let sep = if base.contains('?') { '&' } else { '?' };
    let schema_url = format!("{base}{sep}options=-c%20search_path%3D{schema}%2Cpublic");
    let pool = connect_pool(&schema_url).await.unwrap();
    init_schema(&pool).await.unwrap();

    let root = tempdir().unwrap();
    let uploads = root.path().join("uploads");
    fs::create_dir_all(&uploads).unwrap();

    let make_ev = |id: &str| -> EventRecord {
        serde_json::from_value(json!({
            "id": id,
            "slug": id,
            "startDate": "2028-09-01T18:00:00+03:00",
            "category": "Дискуссия",
            "title": {"ru": "T"},
            "description": {"ru": "D"}
        }))
        .unwrap()
    };

    // 1. ContentStore build loop success & failure under active global tracing subscriber
    let ok_store = ContentStore::new(pool.clone(), root.path().into(), uploads.clone())
        .with_build_runner(|_| async { Ok("ok".into()) });
    ok_store
        .mutate_events(None, |_| Ok((vec![make_ev("sub-ok")], None)))
        .await
        .unwrap();
    for _ in 0..80 {
        if ok_store.publish_state().status == "success" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(ok_store.publish_state().status, "success");

    let fail_store = ContentStore::new(pool.clone(), root.path().into(), uploads.clone())
        .with_build_runner(|_| async { Err("boom".into()) });
    fail_store
        .mutate_events(None, |_| Ok((vec![make_ev("sub-err")], None)))
        .await
        .unwrap();
    for _ in 0..80 {
        if fail_store.publish_state().status == "error" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(fail_store.publish_state().status, "error");

    // 2. FientaSyncService ET/EN skip + disallowed/404/corrupt covers + background loop ok/err
    let ok_mock = MockServer::start().await;
    let mock_uri = ok_mock.uri();
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("locale", "ru"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "events": [
                {
                    "id": 9301,
                    "title": "Evil Cover",
                    "url": "https://fienta.com/evil-cover-sub",
                    "starts_at": "2028-06-01 18:00:00",
                    "sale_status": "onSale",
                    "image_url": "https://evil.example/a.png"
                },
                {
                    "id": 9302,
                    "title": "Missing Cover",
                    "url": "https://fienta.com/missing-cover-sub",
                    "starts_at": "2028-06-02 18:00:00",
                    "sale_status": "onSale",
                    "image_url": format!("{mock_uri}/missing.png")
                },
                {
                    "id": 9303,
                    "title": "Corrupt Cover",
                    "url": "https://fienta.com/corrupt-cover-sub",
                    "starts_at": "2028-06-03 18:00:00",
                    "sale_status": "onSale",
                    "image_url": format!("{mock_uri}/corrupt.png")
                },
                {
                    "id": 9304,
                    "title": "Empty Cover",
                    "url": "https://fienta.com/empty-cover-sub",
                    "starts_at": "2028-06-04 18:00:00",
                    "sale_status": "onSale",
                    "image_url": format!("{mock_uri}/empty.png")
                }
            ]
        })))
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("locale", "et"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("locale", "en"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/missing.png"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/corrupt.png"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw(b"not-a-real-png".to_vec(), "image/png"),
        )
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/empty.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(Vec::<u8>::new()))
        .mount(&ok_mock)
        .await;

    let err_mock = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&err_mock)
        .await;

    let ok_env = MemberEnv::from_map(HashMap::from([
        ("FIENTA_ORGANIZER_ID".into(), "25435".into()),
        ("FIENTA_SYNC_INTERVAL_SECS".into(), "60".into()),
        ("FIENTA_SYNC_ORIGIN".into(), ok_mock.uri()),
    ]));
    let err_env = MemberEnv::from_map(HashMap::from([
        ("FIENTA_ORGANIZER_ID".into(), "25435".into()),
        ("FIENTA_SYNC_INTERVAL_SECS".into(), "60".into()),
        ("FIENTA_SYNC_ORIGIN".into(), err_mock.uri()),
    ]));
    let ok_svc = FientaSyncService::from_env(&ok_env, ok_store);
    let err_svc = FientaSyncService::from_env(&err_env, fail_store);

    let h1 = ok_svc
        .spawn_background_with_delay(Duration::from_millis(5))
        .unwrap();
    let h2 = err_svc
        .spawn_background_with_delay(Duration::from_millis(5))
        .unwrap();
    for _ in 0..100 {
        if ok_svc.status().last_success_at.is_some() && err_svc.status().last_error.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(ok_svc.status().last_success_at.is_some());
    assert!(err_svc.status().last_error.is_some());
    h1.abort();
    h2.abort();
    let _ = h1.await;
    let _ = h2.await;

    // Cover download_cover_image network error warn! under active global tracing subscriber
    let drop_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let drop_addr = drop_listener.local_addr().unwrap();
    let drop_origin = format!("http://{drop_addr}");
    let drop_origin_bg = drop_origin.clone();
    let drop_srv = tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for _ in 0..4 {
            let (mut sock, _) = drop_listener.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.starts_with("GET /drop.png") {
                drop(sock);
                break;
            }
            let body = if req.contains("locale=ru") {
                format!(
                    r#"{{"events":[{{"id":9305,"title":"Drop Cover","url":"https://fienta.com/drop-cover-sub","starts_at":"2028-06-05 18:00:00","sale_status":"onSale","image_url":"{drop_origin_bg}/drop.png"}}]}}"#
                )
            } else {
                r#"{"events":[]}"#.to_string()
            };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = sock.write_all(resp.as_bytes()).await;
        }
    });
    let drop_env = MemberEnv::from_map(HashMap::from([
        ("FIENTA_ORGANIZER_ID".into(), "25435".into()),
        ("FIENTA_SYNC_INTERVAL_SECS".into(), "60".into()),
        ("FIENTA_SYNC_ORIGIN".into(), drop_origin),
    ]));
    let drop_store = ContentStore::new(pool.clone(), root.path().into(), uploads)
        .with_build_runner(|_| async { Ok("ok".into()) });
    let drop_svc = FientaSyncService::from_env(&drop_env, drop_store);
    drop_svc.sync_now().await.unwrap();
    let _ = drop_srv.await;

    pool.close().await;
    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA IF EXISTS {schema} CASCADE"
    )))
    .execute(&admin)
    .await;
    admin.close().await;
}
