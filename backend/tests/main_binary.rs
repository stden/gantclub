use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use gantclub_backend::{
    config::{load_admin_config_from, parse_env_content},
    db::connect_pool,
};
use tempfile::tempdir;
use uuid::Uuid;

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
    let cfg = load_admin_config_from(&root, &std::collections::HashMap::new()).unwrap();
    replace_db_name_with_test(&cfg.database_url)
}

#[tokio::test]
async fn binary_boots_serves_health_and_shuts_down_on_sigterm() {
    let base = test_base_pg_url();
    let schema = format!("bin_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let admin = connect_pool(&base).await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    let sep = if base.contains('?') { '&' } else { '?' };
    let schema_url = format!("{base}{sep}options=-c%20search_path%3D{schema}%2Cpublic");

    let root = tempdir().unwrap();
    let env_vars = parse_env_content("ADMIN_USER=ed\nADMIN_PASSWORD_HASH=s:aa\nSESSION_SECRET=sec");
    let _ = env_vars;
    std::fs::write(
        root.path().join(".env.admin"),
        format!(
            "ADMIN_USER=ed\nADMIN_PASSWORD_HASH=s:aa\nSESSION_SECRET=sec\nDATABASE_URL={schema_url}\n"
        ),
    )
    .unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_gantclub-backend"))
        .env("GANTCLUB_ROOT", root.path())
        .env("ADMIN_PORT", "0")
        .env_remove("DATABASE_URL")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn gantclub-backend");

    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let start = Instant::now();
    let port: u16 = loop {
        line.clear();
        let n = reader.read_line(&mut line).unwrap();
        if n == 0 || start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            panic!("binary failed to announce listen port: {line:?}");
        }
        if let Some(rest) = line.split("http://127.0.0.1:").nth(1) {
            let p = rest
                .split('/')
                .next()
                .unwrap()
                .trim()
                .parse::<u16>()
                .unwrap();
            break p;
        }
    };

    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let resp = client
        .get(format!("http://127.0.0.1:{port}/api/admin/health"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(body["ok"], true);

    // Graceful shutdown via SIGTERM so LLVM coverage flushes cleanly.
    let pid = child.id().to_string();
    let _ = Command::new("kill").args(["-TERM", &pid]).status();
    let status = child.wait().unwrap();
    assert!(status.success() || status.code().is_some());

    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA IF EXISTS {schema} CASCADE"
    )))
    .execute(&admin)
    .await;
    admin.close().await;
}

#[test]
fn binary_uses_current_dir_when_gantclub_root_unset_and_exits_on_bad_config() {
    let root = tempdir().unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_gantclub-backend"))
        .env_remove("GANTCLUB_ROOT")
        .env_remove("ADMIN_USER")
        .env_remove("ADMIN_PASSWORD_HASH")
        .env_remove("SESSION_SECRET")
        .env_remove("DATABASE_URL")
        .current_dir(root.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("spawn gantclub-backend");
    assert!(!status.success());
}

#[tokio::test]
async fn binary_exits_on_db_connect_schema_and_port_bind_errors() {
    // 1. connect_pool error (unreachable port)
    let root = tempdir().unwrap();
    std::fs::write(
        root.path().join(".env.admin"),
        "ADMIN_USER=ed\nADMIN_PASSWORD_HASH=s:aa\nSESSION_SECRET=sec\nDATABASE_URL=postgresql://u:p@127.0.0.1:1/db\n",
    )
    .unwrap();
    let st_connect = Command::new(env!("CARGO_BIN_EXE_gantclub-backend"))
        .env("GANTCLUB_ROOT", root.path())
        .env("ADMIN_PORT", "0")
        .env_remove("DATABASE_URL")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("spawn gantclub-backend");
    assert!(!st_connect.success());

    // 2. init_schema error (connect succeeds, nonexistent search_path rejects CREATE TABLE)
    let base = test_base_pg_url();
    let sep = if base.contains('?') { '&' } else { '?' };
    let missing_schema = format!("nonexistent_bin_test_{}", Uuid::new_v4().simple());
    let missing_schema_url = format!("{base}{sep}options=-c%20search_path%3D{missing_schema}");
    std::fs::write(
        root.path().join(".env.admin"),
        format!(
            "ADMIN_USER=ed\nADMIN_PASSWORD_HASH=s:aa\nSESSION_SECRET=sec\nDATABASE_URL={missing_schema_url}\n"
        ),
    )
    .unwrap();
    let st_schema = Command::new(env!("CARGO_BIN_EXE_gantclub-backend"))
        .env("GANTCLUB_ROOT", root.path())
        .env("ADMIN_PORT", "0")
        .env_remove("DATABASE_URL")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("spawn gantclub-backend");
    assert!(!st_schema.success());

    // 3. TcpListener::bind error (port already occupied)
    let schema = format!("binerr_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let admin = connect_pool(&base).await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    let schema_url = format!("{base}{sep}options=-c%20search_path%3D{schema}%2Cpublic");
    std::fs::write(
        root.path().join(".env.admin"),
        format!(
            "ADMIN_USER=ed\nADMIN_PASSWORD_HASH=s:aa\nSESSION_SECRET=sec\nDATABASE_URL={schema_url}\n"
        ),
    )
    .unwrap();
    let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let busy_port = occupied.local_addr().unwrap().port();
    let out_bind = Command::new(env!("CARGO_BIN_EXE_gantclub-backend"))
        .env("GANTCLUB_ROOT", root.path())
        .env("ADMIN_PORT", busy_port.to_string())
        .env_remove("DATABASE_URL")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn gantclub-backend");
    assert!(!out_bind.status.success());
    let bind_stderr = String::from_utf8_lossy(&out_bind.stderr);
    assert!(
        bind_stderr.contains("AddrInUse")
            || bind_stderr
                .to_lowercase()
                .contains("address already in use"),
        "expected address-in-use bind error, got stderr: {bind_stderr}"
    );
    drop(occupied);

    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA IF EXISTS {schema} CASCADE"
    )))
    .execute(&admin)
    .await;
    admin.close().await;
}
