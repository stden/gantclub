//! Privacy-first daily pageview and outbound-click metrics backed by PostgreSQL.

use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
    time::Duration,
};

use axum::{
    body::Bytes,
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Router,
};
use dara_rate_limit::{KeyedRateLimiter, RateLimitConfig};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::auth::check_rate_limit;

pub const MAX_METRIC_PATH_LEN: usize = 180;
pub const MAX_METRIC_TARGET_LEN: usize = 180;
pub const MAX_METRIC_BODY_BYTES: usize = 2048;
pub const DEFAULT_METRICS_DAYS: i64 = 30;
pub const MAX_METRICS_DAYS: i64 = 365;
const MAX_REPORT_PAGES: usize = 200;
const MAX_REPORT_TARGETS: usize = 30;
const RATE_LIMIT_MAX_PER_MIN: u32 = 120;
const RATE_LIMIT_WINDOW_SECS: u64 = 60;

/// Build a metrics collector rate limiter (120 requests per minute per IP).
#[must_use]
pub fn new_metrics_limiter(max_entries: usize) -> KeyedRateLimiter {
    let cfg = RateLimitConfig::try_new(
        RATE_LIMIT_MAX_PER_MIN,
        Duration::from_secs(RATE_LIMIT_WINDOW_SECS),
    )
    .expect("static valid rate limit")
    .with_max_tracked_keys(max_entries.max(1))
    .expect("positive max_entries");
    KeyedRateLimiter::new(cfg)
}

const CRAWLER_TOKENS: &[&str] = &[
    "googlebot",
    "bingbot",
    "yandexbot",
    "ahrefsbot",
    "semrushbot",
    "bytespider",
    "gptbot",
    "claudebot",
];

#[derive(Clone)]
pub struct MetricsState {
    pub pool: PgPool,
    pub allowed_origins: Arc<HashSet<String>>,
    pub limiter: Arc<KeyedRateLimiter>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CollectMetricPayload {
    pub kind: String,
    pub path: String,
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteMetricTotals {
    pub pageviews: i64,
    pub ticket_clicks: i64,
    pub telegram_clicks: i64,
    pub calendar_clicks: i64,
    pub map_clicks: i64,
    pub total_hits: i64,
    pub unique_pages: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageMetricRow {
    pub path: String,
    pub pageviews: i64,
    pub ticket_clicks: i64,
    pub telegram_clicks: i64,
    pub calendar_clicks: i64,
    pub map_clicks: i64,
    pub total_hits: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyMetricRow {
    pub date: String,
    pub pageviews: i64,
    pub ticket_clicks: i64,
    pub telegram_clicks: i64,
    pub calendar_clicks: i64,
    pub map_clicks: i64,
    pub total_hits: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetMetricRow {
    pub kind: String,
    pub target: String,
    pub hits: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteMetricsReport {
    pub days: i64,
    pub totals: SiteMetricTotals,
    pub pages: Vec<PageMetricRow>,
    pub daily: Vec<DailyMetricRow>,
    pub top_targets: Vec<TargetMetricRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawMetricRow {
    pub metric_date: String,
    pub event_kind: String,
    pub page_path: String,
    pub target: String,
    pub hits: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MetricKind {
    Pageview,
    TicketClick,
    TelegramClick,
    CalendarClick,
    MapClick,
}

fn parse_metric_kind(raw: &str) -> Option<MetricKind> {
    match raw.trim() {
        "pageview" => Some(MetricKind::Pageview),
        "ticket_click" => Some(MetricKind::TicketClick),
        "telegram_click" => Some(MetricKind::TelegramClick),
        "calendar_click" => Some(MetricKind::CalendarClick),
        "map_click" => Some(MetricKind::MapClick),
        _ => None,
    }
}

#[must_use]
pub fn normalize_event_kind(raw: &str) -> Option<&'static str> {
    match parse_metric_kind(raw)? {
        MetricKind::Pageview => Some("pageview"),
        MetricKind::TicketClick => Some("ticket_click"),
        MetricKind::TelegramClick => Some("telegram_click"),
        MetricKind::CalendarClick => Some("calendar_click"),
        MetricKind::MapClick => Some("map_click"),
    }
}

#[must_use]
pub fn normalize_page_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let without_suffix = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    if !without_suffix.starts_with('/')
        || without_suffix.contains('\\')
        || without_suffix.contains("..")
        || without_suffix.contains("//")
        || !without_suffix.is_ascii()
        || without_suffix
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return None;
    }
    let normalized = if without_suffix == "/" || without_suffix.ends_with('/') {
        without_suffix.to_string()
    } else {
        format!("{without_suffix}/")
    };
    if normalized.len() > MAX_METRIC_PATH_LEN {
        return None;
    }
    Some(normalized)
}

#[must_use]
pub fn normalize_target(raw: Option<&str>) -> Option<String> {
    let Some(value) = raw else {
        return Some(String::new());
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    if trimmed.len() > MAX_METRIC_TARGET_LEN || trimmed.bytes().any(|b| b.is_ascii_control()) {
        return None;
    }
    Some(trimmed.to_string())
}

#[must_use]
pub fn is_known_crawler_ua(ua: &str) -> bool {
    let lower = ua.to_ascii_lowercase();
    CRAWLER_TOKENS.iter().any(|token| lower.contains(token))
}

#[must_use]
pub fn clamp_days(days: Option<i64>) -> i64 {
    days.unwrap_or(DEFAULT_METRICS_DAYS)
        .clamp(1, MAX_METRICS_DAYS)
}

struct HitBucket<'a> {
    pageviews: &'a mut i64,
    ticket_clicks: &'a mut i64,
    telegram_clicks: &'a mut i64,
    calendar_clicks: &'a mut i64,
    map_clicks: &'a mut i64,
    total_hits: &'a mut i64,
}

fn add_hit(bucket: HitBucket<'_>, kind: MetricKind, hits: i64) {
    match kind {
        MetricKind::Pageview => *bucket.pageviews += hits,
        MetricKind::TicketClick => *bucket.ticket_clicks += hits,
        MetricKind::TelegramClick => *bucket.telegram_clicks += hits,
        MetricKind::CalendarClick => *bucket.calendar_clicks += hits,
        MetricKind::MapClick => *bucket.map_clicks += hits,
    }
    *bucket.total_hits += hits;
}

#[must_use]
pub fn aggregate_rows(days: i64, rows: &[RawMetricRow]) -> SiteMetricsReport {
    let mut totals = SiteMetricTotals::default();
    let mut page_map: BTreeMap<String, PageMetricRow> = BTreeMap::new();
    let mut daily_map: BTreeMap<String, DailyMetricRow> = BTreeMap::new();
    let mut target_map: BTreeMap<(String, String), i64> = BTreeMap::new();

    for row in rows {
        let Some(kind) = parse_metric_kind(&row.event_kind) else {
            continue;
        };
        if row.hits <= 0 {
            continue;
        }
        add_hit(
            HitBucket {
                pageviews: &mut totals.pageviews,
                ticket_clicks: &mut totals.ticket_clicks,
                telegram_clicks: &mut totals.telegram_clicks,
                calendar_clicks: &mut totals.calendar_clicks,
                map_clicks: &mut totals.map_clicks,
                total_hits: &mut totals.total_hits,
            },
            kind,
            row.hits,
        );

        let page_entry = page_map
            .entry(row.page_path.clone())
            .or_insert_with(|| PageMetricRow {
                path: row.page_path.clone(),
                ..PageMetricRow::default()
            });
        add_hit(
            HitBucket {
                pageviews: &mut page_entry.pageviews,
                ticket_clicks: &mut page_entry.ticket_clicks,
                telegram_clicks: &mut page_entry.telegram_clicks,
                calendar_clicks: &mut page_entry.calendar_clicks,
                map_clicks: &mut page_entry.map_clicks,
                total_hits: &mut page_entry.total_hits,
            },
            kind,
            row.hits,
        );

        let day_entry =
            daily_map
                .entry(row.metric_date.clone())
                .or_insert_with(|| DailyMetricRow {
                    date: row.metric_date.clone(),
                    ..DailyMetricRow::default()
                });
        add_hit(
            HitBucket {
                pageviews: &mut day_entry.pageviews,
                ticket_clicks: &mut day_entry.ticket_clicks,
                telegram_clicks: &mut day_entry.telegram_clicks,
                calendar_clicks: &mut day_entry.calendar_clicks,
                map_clicks: &mut day_entry.map_clicks,
                total_hits: &mut day_entry.total_hits,
            },
            kind,
            row.hits,
        );

        if !row.target.is_empty() {
            *target_map
                .entry((row.event_kind.clone(), row.target.clone()))
                .or_insert(0) += row.hits;
        }
    }

    totals.unique_pages = i64::try_from(page_map.len()).unwrap_or(0);

    let mut pages: Vec<PageMetricRow> = page_map.into_values().collect();
    pages.sort_by(|a, b| {
        (b.pageviews, b.total_hits, &a.path).cmp(&(a.pageviews, a.total_hits, &b.path))
    });
    pages.truncate(MAX_REPORT_PAGES);

    let mut daily: Vec<DailyMetricRow> = daily_map.into_values().collect();
    daily.sort_by(|a, b| b.date.cmp(&a.date));

    let mut top_targets: Vec<TargetMetricRow> = target_map
        .into_iter()
        .map(|((kind, target), hits)| TargetMetricRow { kind, target, hits })
        .collect();
    top_targets.sort_by(|a, b| (b.hits, &a.target).cmp(&(a.hits, &b.target)));
    top_targets.truncate(MAX_REPORT_TARGETS);

    SiteMetricsReport {
        days,
        totals,
        pages,
        daily,
        top_targets,
    }
}

pub async fn record_site_metric(
    pool: &PgPool,
    kind: &str,
    page_path: &str,
    target: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r"INSERT INTO site_metrics_daily (metric_date, event_kind, page_path, target, hits, updated_at)
          VALUES ((now() AT TIME ZONE 'Europe/Tallinn')::date, $1, $2, $3, 1, now())
          ON CONFLICT (metric_date, event_kind, page_path, target)
          DO UPDATE SET hits = site_metrics_daily.hits + 1, updated_at = now()",
    )
    .bind(kind)
    .bind(page_path)
    .bind(target)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn read_site_metrics(pool: &PgPool, days: i64) -> Result<SiteMetricsReport, sqlx::Error> {
    let clamped = clamp_days(Some(days));
    let lookback_days = i32::try_from(clamped - 1).unwrap_or(0);
    let rows: Vec<(String, String, String, String, i64)> = sqlx::query_as(
        r"SELECT metric_date::text, event_kind, page_path, target, hits
          FROM site_metrics_daily
          WHERE metric_date >= ((now() AT TIME ZONE 'Europe/Tallinn')::date - $1::integer)",
    )
    .bind(lookback_days)
    .fetch_all(pool)
    .await?;

    let raw_rows: Vec<RawMetricRow> = rows
        .into_iter()
        .map(
            |(metric_date, event_kind, page_path, target, hits)| RawMetricRow {
                metric_date,
                event_kind,
                page_path,
                target,
                hits,
            },
        )
        .collect();
    Ok(aggregate_rows(clamped, &raw_rows))
}

fn origin_allowed(headers: &HeaderMap, allowed_origins: &HashSet<String>) -> bool {
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        return allowed_origins.contains(origin.trim());
    }
    if headers
        .get("sec-fetch-site")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("same-origin"))
    {
        return true;
    }
    if let Some(referer) = headers.get(header::REFERER).and_then(|v| v.to_str().ok()) {
        let trimmed = referer.trim();
        return allowed_origins.iter().any(|allowed| {
            trimmed == allowed
                || trimmed
                    .strip_prefix(allowed.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        });
    }
    false
}

fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("local")
        .to_string()
}

fn no_store_status(status: StatusCode) -> Response {
    let mut resp = status.into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

async fn collect_metric(
    State(state): State<MetricsState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !origin_allowed(&headers, &state.allowed_origins) {
        return no_store_status(StatusCode::FORBIDDEN);
    }
    let ip = client_ip(&headers);
    if !check_rate_limit(&state.limiter, &ip) {
        return no_store_status(StatusCode::TOO_MANY_REQUESTS);
    }
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if is_known_crawler_ua(ua) {
        return no_store_status(StatusCode::NO_CONTENT);
    }
    if body.len() > MAX_METRIC_BODY_BYTES {
        return no_store_status(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let Ok(payload) = serde_json::from_slice::<CollectMetricPayload>(&body) else {
        return no_store_status(StatusCode::BAD_REQUEST);
    };
    let Some(kind) = normalize_event_kind(&payload.kind) else {
        return no_store_status(StatusCode::BAD_REQUEST);
    };
    let Some(page_path) = normalize_page_path(&payload.path) else {
        return no_store_status(StatusCode::BAD_REQUEST);
    };
    let Some(target) = normalize_target(payload.target.as_deref()) else {
        return no_store_status(StatusCode::BAD_REQUEST);
    };
    if record_site_metric(&state.pool, kind, &page_path, &target)
        .await
        .is_err()
    {
        return no_store_status(StatusCode::INTERNAL_SERVER_ERROR);
    }
    no_store_status(StatusCode::NO_CONTENT)
}

pub fn metrics_router(state: MetricsState) -> Router {
    Router::new()
        .route("/api/member/metrics", post(collect_metric))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Arc;

    use axum::{
        body::Body,
        http::{header, Request, StatusCode},
    };
    use tower::ServiceExt;
    use uuid::Uuid;

    use super::*;
    use crate::db::{connect_pool, init_schema};

    #[test]
    fn validators_normalize_and_reject_invalid_inputs() {
        assert_eq!(normalize_event_kind("pageview"), Some("pageview"));
        assert_eq!(normalize_event_kind(" ticket_click "), Some("ticket_click"));
        assert_eq!(
            normalize_event_kind("telegram_click"),
            Some("telegram_click")
        );
        assert_eq!(
            normalize_event_kind("calendar_click"),
            Some("calendar_click")
        );
        assert_eq!(normalize_event_kind("map_click"), Some("map_click"));
        assert_eq!(normalize_event_kind("unknown"), None);

        assert_eq!(normalize_page_path("/"), Some("/".to_string()));
        assert_eq!(normalize_page_path("/about"), Some("/about/".to_string()));
        assert_eq!(
            normalize_page_path(" /events/love-market/?utm=1#top "),
            Some("/events/love-market/".to_string())
        );
        assert_eq!(normalize_page_path("about"), None);
        assert_eq!(normalize_page_path("/../etc/passwd"), None);
        assert_eq!(normalize_page_path("/a//b"), None);
        assert_eq!(normalize_page_path("/a\\b"), None);
        assert_eq!(normalize_page_path("/a b"), None);
        assert_eq!(normalize_page_path("/a\nb"), None);
        assert_eq!(normalize_page_path("/привет"), None);
        assert_eq!(
            normalize_page_path(&format!("/{}", "a".repeat(MAX_METRIC_PATH_LEN))),
            None
        );

        assert_eq!(normalize_target(None), Some(String::new()));
        assert_eq!(normalize_target(Some("   ")), Some(String::new()));
        assert_eq!(
            normalize_target(Some(" https://t.me/GantClub ")),
            Some("https://t.me/GantClub".to_string())
        );
        assert_eq!(normalize_target(Some("bad\ntarget")), None);
        assert_eq!(
            normalize_target(Some(&"t".repeat(MAX_METRIC_TARGET_LEN + 1))),
            None
        );

        assert!(is_known_crawler_ua(
            "Mozilla/5.0 (compatible; Googlebot/2.1)"
        ));
        assert!(is_known_crawler_ua("ClaudeBot/1.0"));
        assert!(!is_known_crawler_ua("Mozilla/5.0 Chrome/130.0"));

        assert_eq!(clamp_days(None), DEFAULT_METRICS_DAYS);
        assert_eq!(clamp_days(Some(0)), 1);
        assert_eq!(clamp_days(Some(999)), MAX_METRICS_DAYS);
        assert_eq!(clamp_days(Some(7)), 7);

        let mut hdrs = HeaderMap::new();
        assert_eq!(client_ip(&hdrs), "local");
        hdrs.insert("x-real-ip", HeaderValue::from_static("   "));
        assert_eq!(client_ip(&hdrs), "local");
        hdrs.insert("x-real-ip", HeaderValue::from_static(" 203.0.113.10 "));
        assert_eq!(client_ip(&hdrs), "203.0.113.10");
    }

    #[test]
    fn aggregate_rows_computes_totals_pages_daily_and_top_targets() {
        let rows = vec![
            RawMetricRow {
                metric_date: "2026-12-29".to_string(),
                event_kind: "pageview".to_string(),
                page_path: "/".to_string(),
                target: String::new(),
                hits: 5,
            },
            RawMetricRow {
                metric_date: "2026-12-30".to_string(),
                event_kind: "ticket_click".to_string(),
                page_path: "/events/love-market/".to_string(),
                target: "https://fienta.com/love".to_string(),
                hits: 2,
            },
            RawMetricRow {
                metric_date: "2026-12-30".to_string(),
                event_kind: "telegram_click".to_string(),
                page_path: "/contacts/".to_string(),
                target: "https://t.me/GantClub".to_string(),
                hits: 3,
            },
            RawMetricRow {
                metric_date: "2026-12-30".to_string(),
                event_kind: "calendar_click".to_string(),
                page_path: "/".to_string(),
                target: "https://calendar.google.com".to_string(),
                hits: 1,
            },
            RawMetricRow {
                metric_date: "2026-12-30".to_string(),
                event_kind: "map_click".to_string(),
                page_path: "/contacts/".to_string(),
                target: "https://maps.google.com".to_string(),
                hits: 4,
            },
            RawMetricRow {
                metric_date: "2026-12-30".to_string(),
                event_kind: "ignored_kind".to_string(),
                page_path: "/".to_string(),
                target: "ignored".to_string(),
                hits: 99,
            },
            RawMetricRow {
                metric_date: "2026-12-30".to_string(),
                event_kind: "pageview".to_string(),
                page_path: "/zero/".to_string(),
                target: String::new(),
                hits: 0,
            },
        ];

        let report = aggregate_rows(30, &rows);
        assert_eq!(report.days, 30);
        assert_eq!(
            report.totals,
            SiteMetricTotals {
                pageviews: 5,
                ticket_clicks: 2,
                telegram_clicks: 3,
                calendar_clicks: 1,
                map_clicks: 4,
                total_hits: 15,
                unique_pages: 3,
            }
        );
        assert_eq!(report.pages[0].path, "/");
        assert_eq!(report.pages[1].path, "/contacts/");
        assert_eq!(report.pages[2].path, "/events/love-market/");
        assert_eq!(report.daily[0].date, "2026-12-30");
        assert_eq!(report.daily[1].date, "2026-12-29");
        assert_eq!(report.top_targets[0].hits, 4);
        assert_eq!(report.top_targets.len(), 4);

        let tied_rows = vec![
            RawMetricRow {
                metric_date: "2026-12-30".to_string(),
                event_kind: "pageview".to_string(),
                page_path: "/b/".to_string(),
                target: String::new(),
                hits: 2,
            },
            RawMetricRow {
                metric_date: "2026-12-30".to_string(),
                event_kind: "pageview".to_string(),
                page_path: "/a/".to_string(),
                target: String::new(),
                hits: 2,
            },
        ];
        let tied_report = aggregate_rows(7, &tied_rows);
        assert_eq!(tied_report.pages[0].path, "/a/");
        assert_eq!(tied_report.pages[1].path, "/b/");
    }

    #[tokio::test]
    async fn collector_and_store_handle_all_guard_and_db_branches() {
        let base = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
        let schema = format!("metrics_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let admin = connect_pool(&base).await.unwrap();
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
            .execute(&admin)
            .await
            .unwrap();
        let mut parsed_url = url::Url::parse(&base).unwrap();
        parsed_url
            .query_pairs_mut()
            .append_pair("options", &format!("-c search_path={schema},public"));
        let schema_url = parsed_url.to_string();
        let pool = connect_pool(&schema_url).await.unwrap();
        init_schema(&pool).await.unwrap();

        let mut allowed = HashSet::new();
        allowed.insert("https://gantclub.ee".to_string());
        let app = metrics_router(MetricsState {
            pool: pool.clone(),
            allowed_origins: Arc::new(allowed),
            limiter: Arc::new(new_metrics_limiter(100)),
        });

        // Missing Origin/Sec-Fetch-Site/Referer -> 403
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/member/metrics")
                    .body(Body::from(r#"{"kind":"pageview","path":"/"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        // Wrong Origin -> 403
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/member/metrics")
                    .header(header::ORIGIN, "https://evil.example")
                    .body(Body::from(r#"{"kind":"pageview","path":"/"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        // Valid Origin + pageview -> 204
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/member/metrics")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header("x-real-ip", "203.0.113.10")
                    .header(header::USER_AGENT, "Mozilla/5.0")
                    .body(Body::from(r#"{"kind":"pageview","path":"/about"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        // Sec-Fetch-Site: same-origin + ticket_click -> 204
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/member/metrics")
                    .header("sec-fetch-site", "same-origin")
                    .body(Body::from(
                        r#"{"kind":"ticket_click","path":"/","target":"https://fienta.com/x"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        // Referer match + duplicate pageview -> 204 (increments existing row)
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/member/metrics")
                    .header(header::REFERER, "https://gantclub.ee/about/")
                    .body(Body::from(r#"{"kind":"pageview","path":"/about/"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        // Crawler UA -> 204 without DB insert
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/member/metrics")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::USER_AGENT, "Googlebot/2.1")
                    .body(Body::from(r#"{"kind":"pageview","path":"/bot-only/"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        // Oversized body -> 413
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/member/metrics")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .body(Body::from("x".repeat(MAX_METRIC_BODY_BYTES + 1)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);

        // Invalid JSON / kind / path / target -> 400
        for bad in [
            "not-json",
            r#"{"kind":"bad","path":"/"}"#,
            r#"{"kind":"pageview","path":"no-slash"}"#,
            r#"{"kind":"pageview","path":"/","target":"bad\nvalue"}"#,
        ] {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/member/metrics")
                        .header(header::ORIGIN, "https://gantclub.ee")
                        .body(Body::from(bad))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::BAD_REQUEST, "payload: {bad}");
        }

        let report = read_site_metrics(&pool, 30).await.unwrap();
        assert_eq!(report.totals.pageviews, 2);
        assert_eq!(report.totals.ticket_clicks, 1);
        assert_eq!(report.totals.unique_pages, 2);
        assert!(!report.pages.iter().any(|p| p.path == "/bot-only/"));

        // Rate limit -> 429
        for _ in 0..RATE_LIMIT_MAX_PER_MIN {
            let _ = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/member/metrics")
                        .header(header::ORIGIN, "https://gantclub.ee")
                        .header("x-real-ip", "198.51.100.77")
                        .header(header::USER_AGENT, "Googlebot/2.1")
                        .body(Body::from(r#"{"kind":"pageview","path":"/"}"#))
                        .unwrap(),
                )
                .await
                .unwrap();
        }
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/member/metrics")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header("x-real-ip", "198.51.100.77")
                    .body(Body::from(r#"{"kind":"pageview","path":"/"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);

        // Closed pool -> 500
        pool.close().await;
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/member/metrics")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header("x-real-ip", "203.0.113.55")
                    .body(Body::from(r#"{"kind":"pageview","path":"/"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA IF EXISTS {schema} CASCADE"
        )))
        .execute(&admin)
        .await
        .unwrap();
    }
}
