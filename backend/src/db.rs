//! PostgreSQL connection pool and idempotent schema initialization.

use std::str::FromStr;

use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions},
    PgPool,
};
use thiserror::Error;
use url::Url;

/// Database initialization errors.
#[derive(Debug, Error)]
pub enum DbError {
    #[error("invalid DATABASE_URL: {0}")]
    InvalidUrl(String),
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
}

const SCHEMA_STATEMENTS: &[&str] = &[
    r"CREATE TABLE IF NOT EXISTS venues (
        position INTEGER PRIMARY KEY,
        name TEXT,
        street_address TEXT,
        postal_code TEXT,
        district TEXT,
        lat DOUBLE PRECISION,
        lon DOUBLE PRECISION
    )",
    r"CREATE TABLE IF NOT EXISTS events (
        position INTEGER NOT NULL,
        id TEXT PRIMARY KEY,
        slug TEXT NOT NULL UNIQUE,
        start_date TEXT NOT NULL,
        end_date TEXT,
        status TEXT NOT NULL,
        category TEXT NOT NULL,
        payload JSONB NOT NULL,
        updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
    )",
    r"CREATE INDEX IF NOT EXISTS events_position_idx ON events(position)",
    r"CREATE TABLE IF NOT EXISTS event_backups (
        filename TEXT PRIMARY KEY,
        created_at TIMESTAMPTZ NOT NULL,
        payload JSONB NOT NULL,
        size_bytes INTEGER NOT NULL
    )",
    r"CREATE TABLE IF NOT EXISTS articles (
        position INTEGER NOT NULL,
        id TEXT PRIMARY KEY,
        slug TEXT NOT NULL UNIQUE,
        kind TEXT NOT NULL CHECK (kind IN ('article', 'news')),
        status TEXT NOT NULL CHECK (status IN ('published', 'draft')),
        published_at TEXT NOT NULL,
        payload JSONB NOT NULL,
        updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
    )",
    r"CREATE INDEX IF NOT EXISTS articles_position_idx ON articles(position)",
    r"CREATE TABLE IF NOT EXISTS article_backups (
        filename TEXT PRIMARY KEY,
        created_at TIMESTAMPTZ NOT NULL,
        payload JSONB NOT NULL,
        size_bytes INTEGER NOT NULL
    )",
    r"CREATE TABLE IF NOT EXISTS members (
        email TEXT PRIMARY KEY,
        id TEXT NOT NULL UNIQUE,
        profile JSONB NOT NULL,
        updated BIGINT NOT NULL,
        role TEXT NOT NULL DEFAULT 'member' CHECK (role IN ('member', 'admin'))
    )",
    r"ALTER TABLE members
        ADD COLUMN IF NOT EXISTS role TEXT NOT NULL DEFAULT 'member'
        CHECK (role IN ('member', 'admin'))",
    r"CREATE INDEX IF NOT EXISTS members_updated_idx ON members(updated DESC)",
    r"CREATE TABLE IF NOT EXISTS identities (
        provider TEXT NOT NULL,
        subject TEXT NOT NULL,
        email TEXT NOT NULL REFERENCES members(email) ON DELETE CASCADE,
        PRIMARY KEY (provider, subject),
        UNIQUE (provider, email)
    )",
    r"CREATE TABLE IF NOT EXISTS sessions (
        token TEXT PRIMARY KEY,
        email TEXT NOT NULL REFERENCES members(email) ON DELETE CASCADE,
        expires BIGINT NOT NULL
    )",
    r"CREATE INDEX IF NOT EXISTS sessions_expiry ON sessions(expires)",
    r"CREATE TABLE IF NOT EXISTS flows (
        token TEXT PRIMARY KEY,
        data JSONB NOT NULL,
        expires BIGINT NOT NULL
    )",
    r"CREATE INDEX IF NOT EXISTS flows_expiry ON flows(expires)",
    r"CREATE TABLE IF NOT EXISTS applications (
        email TEXT PRIMARY KEY,
        profile JSONB NOT NULL,
        updated BIGINT NOT NULL,
        access_hash TEXT NOT NULL,
        session_hash TEXT UNIQUE,
        expires BIGINT
    )",
    r"CREATE TABLE IF NOT EXISTS member_email_codes (
        binding_hash BYTEA PRIMARY KEY,
        code_hash BYTEA,
        email TEXT NOT NULL,
        issued_at BIGINT NOT NULL,
        attempts INTEGER NOT NULL DEFAULT 0
    )",
    r"CREATE INDEX IF NOT EXISTS member_email_rate ON member_email_codes(email, issued_at)",
    r"CREATE INDEX IF NOT EXISTS member_email_time ON member_email_codes(issued_at)",
    r"CREATE TABLE IF NOT EXISTS site_texts (
        key TEXT PRIMARY KEY,
        ru TEXT NOT NULL DEFAULT '',
        en TEXT NOT NULL DEFAULT '',
        et TEXT NOT NULL DEFAULT '',
        uk TEXT NOT NULL DEFAULT '',
        updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
    )",
    r"ALTER TABLE site_texts ADD COLUMN IF NOT EXISTS uk TEXT NOT NULL DEFAULT ''",
    r"CREATE TABLE IF NOT EXISTS site_metrics_daily (
        metric_date DATE NOT NULL,
        event_kind TEXT NOT NULL CHECK (event_kind IN ('pageview', 'ticket_click', 'telegram_click', 'calendar_click', 'map_click')),
        page_path TEXT NOT NULL,
        target TEXT NOT NULL DEFAULT '',
        hits BIGINT NOT NULL DEFAULT 0,
        updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
        PRIMARY KEY (metric_date, event_kind, page_path, target)
    )",
    r"CREATE INDEX IF NOT EXISTS site_metrics_daily_date_idx ON site_metrics_daily(metric_date DESC)",
];

fn extract_search_path(raw_url: &str) -> Option<String> {
    let parsed = Url::parse(raw_url).ok()?;
    for (k, v) in parsed.query_pairs() {
        if k == "options" {
            let trimmed = v.trim();
            if let Some(rest) = trimmed.strip_prefix("-c search_path=") {
                let candidate = rest.trim();
                if !candidate.is_empty()
                    && candidate
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ',')
                {
                    return Some(candidate.to_string());
                }
            }
        }
    }
    None
}

/// Connect to PostgreSQL honoring optional `options=-c search_path=...` query params.
pub async fn connect_pool(database_url: &str) -> Result<PgPool, DbError> {
    let search_path = extract_search_path(database_url);
    let connect_options =
        PgConnectOptions::from_str(database_url).map_err(|e| DbError::InvalidUrl(e.to_string()))?;

    let mut pool_opts = PgPoolOptions::new().max_connections(10);
    if let Some(sp) = search_path {
        pool_opts = pool_opts.after_connect(move |conn, _meta| {
            let stmt = format!("SET search_path TO {sp}");
            Box::pin(async move {
                sqlx::query(sqlx::AssertSqlSafe(stmt)).execute(conn).await?;
                Ok(())
            })
        });
    }

    let pool = pool_opts.connect_with(connect_options).await?;
    Ok(pool)
}

/// Ensure all 11 GANT Club PostgreSQL tables and indexes exist.
pub async fn init_schema(pool: &PgPool) -> Result<(), DbError> {
    for stmt in SCHEMA_STATEMENTS {
        sqlx::query(sqlx::AssertSqlSafe(*stmt))
            .execute(pool)
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_search_path_validates_query_param() {
        assert_eq!(
            extract_search_path(
                "postgresql://u:p@localhost/db?options=-c%20search_path%3Ds1%2Cpublic"
            ),
            Some("s1,public".to_string())
        );
        assert_eq!(
            extract_search_path(
                "postgresql://u:p@localhost/db?options=-c%20search_path%3Dbad%3Bdrop"
            ),
            None
        );
        assert_eq!(
            extract_search_path("postgresql://u:p@localhost/db?options=other"),
            None
        );
        assert_eq!(
            extract_search_path("postgresql://u:p@localhost/db?sslmode=disable"),
            None
        );
        assert_eq!(extract_search_path("not-a-url"), None);
    }

    #[tokio::test]
    async fn connect_pool_and_init_schema_report_errors() {
        assert!(matches!(
            connect_pool("not-a-valid-url").await,
            Err(DbError::InvalidUrl(_))
        ));
        assert!(matches!(
            connect_pool("postgresql://user:pass@127.0.0.1:1/db").await,
            Err(DbError::Sqlx(_))
        ));
        let lazy = PgPoolOptions::new()
            .connect_lazy("postgresql://user:pass@127.0.0.1:1/db")
            .unwrap();
        lazy.close().await;
        assert!(matches!(init_schema(&lazy).await, Err(DbError::Sqlx(_))));

        let base = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
        let with_search_path = |sp: &str| {
            let mut url = Url::parse(&base).expect("valid TEST_DATABASE_URL");
            url.query_pairs_mut()
                .append_pair("options", &format!("-c search_path={sp}"));
            url.to_string()
        };
        let ok_url = with_search_path("public");
        let pool = connect_pool(&ok_url).await.unwrap();
        pool.close().await;

        // PostgreSQL startup `-c search_path=select` accepts `select` as a GUC value,
        // while `SET search_path TO select` inside `after_connect` fails SQL parsing.
        let bad_sp_url = with_search_path("select");
        assert!(matches!(
            connect_pool(&bad_sp_url).await,
            Err(DbError::Sqlx(_))
        ));
    }
}
