//! PostgreSQL-backed serialized store for events, articles, backups, uploads, and atomic rebuilds.

use std::{
    collections::{HashMap, HashSet},
    io::Write as _,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, SystemTime},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::Utc;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use thiserror::Error;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::{
    models::{
        sanitize_article_record, sanitize_event_record, validate_articles, validate_events,
        ArticleRecord, ArticlesCatalog, EventRecord, EventVenue, EventsCatalog,
    },
    site_texts::{
        is_valid_text_key, merge_site_texts, SiteTextEntry, SiteTextOverride, MAX_SITE_TEXT_LEN,
    },
    verified_rules::{if_match_allows, is_valid_backup_name_bytes},
};

const MAX_BACKUPS: i64 = 30;
const MAX_UPLOAD_BYTES: usize = 8 * 1024 * 1024;
const DEFAULT_ORPHAN_GRACE: Duration = Duration::from_secs(3600);

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("{message}")]
    Http { status: u16, message: String },
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

impl StoreError {
    #[must_use]
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::Http {
            status: 400,
            message: msg.into(),
        }
    }

    #[must_use]
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::Http {
            status: 404,
            message: msg.into(),
        }
    }

    #[must_use]
    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::Http {
            status: 409,
            message: msg.into(),
        }
    }

    #[must_use]
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Http { status, .. } => *status,
            _ => 500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishState {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_log: Option<String>,
}

impl Default for PublishState {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            started_at: None,
            finished_at: None,
            duration_ms: None,
            error: None,
            last_log: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub filename: String,
    pub created_at: String,
    pub size_bytes: i32,
}

#[derive(Debug, Clone)]
pub struct EventsSnapshot {
    pub venues: Vec<EventVenue>,
    pub events: Vec<EventRecord>,
    pub version: String,
}

#[derive(Debug, Clone)]
pub struct ArticlesSnapshot {
    pub articles: Vec<ArticleRecord>,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadedImage {
    pub url: String,
    pub preview_url: String,
    pub width: u32,
    pub height: u32,
}

type BuildRunnerFn =
    Arc<dyn Fn(PathBuf) -> futures_box::BoxFuture<'static, Result<String, String>> + Send + Sync>;

mod futures_box {
    use std::{future::Future, pin::Pin};
    pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
}

struct BuildStatusInner {
    building: bool,
    queued: bool,
    state: PublishState,
}

/// Shared PostgreSQL content store for events, articles/news, backups, uploads, and builds.
type EventsMutator<'a> = Box<
    dyn FnOnce(&EventsSnapshot) -> Result<(Vec<EventRecord>, Option<Vec<EventVenue>>), StoreError>
        + Send
        + 'a,
>;
type ArticlesMutator<'a> =
    Box<dyn FnOnce(&ArticlesSnapshot) -> Result<Vec<ArticleRecord>, StoreError> + Send + 'a>;

#[derive(Clone)]
pub struct ContentStore {
    pool: PgPool,
    root_dir: PathBuf,
    upload_dir: PathBuf,
    write_lock: Arc<AsyncMutex<()>>,
    build_status: Arc<Mutex<BuildStatusInner>>,
    build_runner: BuildRunnerFn,
    orphan_grace: Duration,
}

fn compute_catalog_version<T: Serialize>(value: &T) -> String {
    let mut hasher = Sha256Writer(Sha256::new());
    serde_json::to_writer(&mut hasher, value).expect("catalog serializes to JSON");
    hasher.flush().expect("infallible sha256 flush");
    let full_hex = hex::encode(hasher.0.finalize());
    full_hex[..16].to_string()
}

#[derive(Serialize)]
struct EventsCatalogRef<'a> {
    venues: &'a [EventVenue],
    events: &'a [EventRecord],
}

#[derive(Serialize)]
struct ArticlesCatalogRef<'a> {
    articles: &'a [ArticleRecord],
}

struct Sha256Writer(Sha256);

impl std::io::Write for Sha256Writer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

static DATA_IMAGE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^data:image/(jpeg|jpg|png|webp|avif);base64,([A-Za-z0-9+/=]+)$")
        .expect("static data image regex")
});
static FILE_EXT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.[a-z0-9]+$").expect("static file extension regex"));

fn is_valid_events_backup_name(name: &str) -> bool {
    is_valid_backup_name_bytes(name.as_bytes(), false)
}

fn is_valid_articles_backup_name(name: &str) -> bool {
    is_valid_backup_name_bytes(name.as_bytes(), true)
}

fn make_backup_filename(prefix: &str) -> String {
    let ts = Utc::now().format("%Y-%m-%dT%H-%M-%S-%3fZ");
    format!("{prefix}-{ts}.json")
}

async fn default_build_runner(root_dir: PathBuf) -> Result<String, String> {
    run_build_script_with_timeout(root_dir, Duration::from_secs(300)).await
}

async fn run_build_script_with_timeout(
    root_dir: PathBuf,
    timeout: Duration,
) -> Result<String, String> {
    let script = root_dir.join("scripts").join("atomic-build.mjs");
    let output = tokio::time::timeout(
        timeout,
        tokio::process::Command::new("node")
            .arg(&script)
            .current_dir(&root_dir)
            .env("PATH", "/usr/local/bin:/usr/bin:/bin")
            .output(),
    )
    .await
    .map_err(|_| "Build timed out after 300s".to_string())?
    .map_err(|e| format!("Failed to spawn build script: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}").trim().to_string();
    let tail: String = combined
        .chars()
        .rev()
        .take(2500)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if output.status.success() {
        Ok(tail)
    } else {
        Err(if tail.is_empty() {
            format!("Build failed with exit code {:?}", output.status.code())
        } else {
            tail
        })
    }
}

fn magick_webp_cmd(
    has_magick7: bool,
    pre_args: &[&str],
    input: &Path,
    post_args: &[&str],
    output: &Path,
) -> tokio::process::Command {
    let limits = [
        "-limit", "memory", "256MiB", "-limit", "map", "512MiB", "-limit", "area", "64MP",
        "-limit", "time", "15",
    ];
    let mut conv_cmd = if has_magick7 {
        tokio::process::Command::new("/usr/bin/magick")
    } else {
        tokio::process::Command::new("convert")
    };
    conv_cmd
        .args(limits)
        .args(pre_args)
        .arg(input)
        .args(post_args)
        .arg(output);
    conv_cmd
}

fn magick_convert_cmd(has_magick7: bool, input: &Path, output: &Path) -> tokio::process::Command {
    magick_webp_cmd(
        has_magick7,
        &[],
        input,
        &[
            "-auto-orient",
            "-resize",
            "1200x1200>",
            "-strip",
            "-quality",
            "76",
            "-define",
            "webp:method=6",
        ],
        output,
    )
}

fn magick_svg_convert_cmd(
    has_magick7: bool,
    input: &Path,
    output: &Path,
) -> tokio::process::Command {
    magick_webp_cmd(
        has_magick7,
        &["-density", "144"],
        input,
        &[
            "-resize",
            "1200x675!",
            "-strip",
            "-quality",
            "82",
            "-define",
            "webp:method=6",
        ],
        output,
    )
}

fn magick_identify_cmd(has_magick7: bool, output: &Path) -> tokio::process::Command {
    let mut id_cmd = if has_magick7 {
        let mut c = tokio::process::Command::new("/usr/bin/magick");
        c.arg("identify");
        c
    } else {
        tokio::process::Command::new("identify")
    };
    id_cmd.args(["-format", "%w %h"]).arg(output);
    id_cmd
}

/// Convert an image file to WebP using ImageMagick 7 (`/usr/bin/magick`) or ImageMagick 6 (`convert`/`identify`).
pub async fn convert_image_to_webp(input: &Path, output: &Path) -> Result<(u32, u32), StoreError> {
    let has_magick7 = Path::new("/usr/bin/magick").exists();
    run_image_conversion(
        magick_convert_cmd(has_magick7, input, output),
        magick_identify_cmd(has_magick7, output),
        Duration::from_secs(15),
    )
    .await
}

/// Rasterize an SVG cover into a `1200x675` WebP file.
pub async fn convert_svg_to_webp(input: &Path, output: &Path) -> Result<(u32, u32), StoreError> {
    let has_magick7 = Path::new("/usr/bin/magick").exists();
    run_image_conversion(
        magick_svg_convert_cmd(has_magick7, input, output),
        magick_identify_cmd(has_magick7, output),
        Duration::from_secs(15),
    )
    .await
}

// Keep the production commands and timeout policy in the wrapper. Separating process
// execution from construction lets tests exercise real OS failures using local fixtures.
async fn run_image_conversion(
    mut conv_cmd: tokio::process::Command,
    mut id_cmd: tokio::process::Command,
    timeout: Duration,
) -> Result<(u32, u32), StoreError> {
    let conv_out = tokio::time::timeout(timeout, conv_cmd.output())
        .await
        .map_err(|_| StoreError::bad_request("Image conversion timed out"))?
        .map_err(|e| StoreError::bad_request(format!("ImageMagick unavailable: {e}")))?;

    if !conv_out.status.success() {
        let stderr = String::from_utf8_lossy(&conv_out.stderr);
        return Err(StoreError::bad_request(format!(
            "Image conversion failed: {}",
            stderr.trim()
        )));
    }

    let id_out = tokio::time::timeout(timeout, id_cmd.output())
        .await
        .map_err(|_| StoreError::bad_request("Image identify timed out"))?
        .map_err(|e| StoreError::bad_request(format!("ImageMagick identify unavailable: {e}")))?;

    if !id_out.status.success() {
        return Err(StoreError::bad_request(
            "Failed to measure converted WebP dimensions",
        ));
    }
    let dims = String::from_utf8_lossy(&id_out.stdout);
    let mut parts = dims.split_whitespace();
    let width: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let height: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    if width == 0 || height == 0 {
        return Err(StoreError::bad_request(
            "Failed to measure converted WebP dimensions",
        ));
    }
    Ok((width, height))
}

impl ContentStore {
    #[must_use]
    pub fn new(pool: PgPool, root_dir: PathBuf, upload_dir: PathBuf) -> Self {
        Self {
            pool,
            root_dir,
            upload_dir,
            write_lock: Arc::new(AsyncMutex::new(())),
            build_status: Arc::new(Mutex::new(BuildStatusInner {
                building: false,
                queued: false,
                state: PublishState::default(),
            })),
            build_runner: Arc::new(|root| Box::pin(default_build_runner(root))),
            orphan_grace: DEFAULT_ORPHAN_GRACE,
        }
    }

    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Override the build runner (for isolated tests).
    #[must_use]
    pub fn with_build_runner<F, Fut>(mut self, runner: F) -> Self
    where
        F: Fn(PathBuf) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<String, String>> + Send + 'static,
    {
        self.build_runner = Arc::new(move |root| Box::pin(runner(root)));
        self
    }

    #[must_use]
    pub fn publish_state(&self) -> PublishState {
        self.build_status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .state
            .clone()
    }

    pub fn trigger_rebuild(&self) -> PublishState {
        let should_spawn = {
            let mut inner = self
                .build_status
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if inner.building {
                inner.queued = true;
                false
            } else {
                inner.building = true;
                inner.state = PublishState {
                    status: "building".to_string(),
                    started_at: Some(Utc::now().to_rfc3339()),
                    finished_at: None,
                    duration_ms: None,
                    error: None,
                    last_log: inner.state.last_log.clone(),
                };
                true
            }
        };

        if should_spawn {
            let store = self.clone();
            tokio::spawn(async move {
                store.run_build_loop().await;
            });
        }
        self.publish_state()
    }

    async fn run_build_loop(&self) {
        loop {
            let started = std::time::Instant::now();
            let started_at = Utc::now().to_rfc3339();
            let res = (self.build_runner)(self.root_dir.clone()).await;
            let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
            let finished_at = Utc::now().to_rfc3339();

            let mut inner = self
                .build_status
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match res {
                Ok(log) => {
                    tracing::info!(duration_ms, "Static site rebuild succeeded");
                    inner.state = PublishState {
                        status: "success".to_string(),
                        started_at: Some(started_at),
                        finished_at: Some(finished_at),
                        duration_ms: Some(duration_ms),
                        error: None,
                        last_log: Some(log),
                    };
                }
                Err(err) => {
                    tracing::warn!(duration_ms, error = %err, "Static site rebuild failed");
                    inner.state = PublishState {
                        status: "error".to_string(),
                        started_at: Some(started_at),
                        finished_at: Some(finished_at),
                        duration_ms: Some(duration_ms),
                        error: Some(err),
                        last_log: inner.state.last_log.clone(),
                    };
                }
            }

            if inner.queued {
                inner.queued = false;
                inner.state.status = "building".to_string();
                continue;
            }
            inner.building = false;
            break;
        }
    }

    pub async fn read_events(&self) -> Result<EventsSnapshot, StoreError> {
        let (venue_rows, event_rows) = tokio::try_join!(
            sqlx::query(
                "SELECT name, street_address, postal_code, district, lat, lon FROM venues ORDER BY position ASC",
            )
            .fetch_all(&self.pool),
            sqlx::query("SELECT payload FROM events ORDER BY position ASC")
                .fetch_all(&self.pool),
        )?;

        let venues: Vec<EventVenue> = venue_rows
            .into_iter()
            .map(|r| EventVenue {
                name: r.get("name"),
                street_address: r.get("street_address"),
                postal_code: r.get("postal_code"),
                district: r.get("district"),
                lat: r.get("lat"),
                lon: r.get("lon"),
            })
            .collect();

        let mut events = Vec::with_capacity(event_rows.len());
        for r in event_rows {
            let val: serde_json::Value = r.get("payload");
            let ev: EventRecord = serde_json::from_value(val)?;
            events.push(ev);
        }
        let version = compute_catalog_version(&EventsCatalogRef {
            venues: &venues,
            events: &events,
        });
        Ok(EventsSnapshot {
            venues,
            events,
            version,
        })
    }

    pub async fn read_articles(&self) -> Result<ArticlesSnapshot, StoreError> {
        let rows = sqlx::query("SELECT payload FROM articles ORDER BY position ASC")
            .fetch_all(&self.pool)
            .await?;
        let mut articles = Vec::with_capacity(rows.len());
        for r in rows {
            let val: serde_json::Value = r.get("payload");
            let art: ArticleRecord = serde_json::from_value(val)?;
            articles.push(art);
        }
        let version = compute_catalog_version(&ArticlesCatalogRef {
            articles: &articles,
        });
        Ok(ArticlesSnapshot { articles, version })
    }

    pub async fn mutate_events<F>(
        &self,
        expected_version: Option<&str>,
        mutator: F,
    ) -> Result<EventsSnapshot, StoreError>
    where
        F: FnOnce(
                &EventsSnapshot,
            ) -> Result<(Vec<EventRecord>, Option<Vec<EventVenue>>), StoreError>
            + Send,
    {
        self.mutate_events_dyn(expected_version, Box::new(mutator))
            .await
    }

    async fn mutate_events_dyn(
        &self,
        expected_version: Option<&str>,
        mutator: EventsMutator<'_>,
    ) -> Result<EventsSnapshot, StoreError> {
        let _guard = self.write_lock.lock().await;
        let current = self.read_events().await?;
        if !if_match_allows(
            expected_version.is_some(),
            expected_version == Some(current.version.as_str()),
        ) {
            return Err(StoreError::conflict(
                "Данные были изменены в другой вкладке. Обновите список перед сохранением.",
            ));
        }
        let (raw_events, next_venues_opt) = mutator(&current)?;
        let mut sanitized = Vec::with_capacity(raw_events.len());
        for ev in raw_events {
            sanitized.push(
                sanitize_event_record(ev).map_err(|e| StoreError::bad_request(e.to_string()))?,
            );
        }
        validate_events(&sanitized).map_err(|e| StoreError::bad_request(e.to_string()))?;
        let venues = next_venues_opt.unwrap_or_else(|| current.venues.clone());

        self.write_events_backup(&current).await?;
        self.write_events_tx(&venues, &sanitized).await?;
        let _ = self.prune_orphaned_uploads().await;
        self.trigger_rebuild();

        let version = compute_catalog_version(&EventsCatalogRef {
            venues: &venues,
            events: &sanitized,
        });
        Ok(EventsSnapshot {
            venues,
            events: sanitized,
            version,
        })
    }

    pub async fn mutate_articles<F>(
        &self,
        expected_version: Option<&str>,
        mutator: F,
    ) -> Result<(ArticlesSnapshot, bool), StoreError>
    where
        F: FnOnce(&ArticlesSnapshot) -> Result<Vec<ArticleRecord>, StoreError> + Send,
    {
        self.mutate_articles_dyn(expected_version, Box::new(mutator))
            .await
    }

    async fn mutate_articles_dyn(
        &self,
        expected_version: Option<&str>,
        mutator: ArticlesMutator<'_>,
    ) -> Result<(ArticlesSnapshot, bool), StoreError> {
        let _guard = self.write_lock.lock().await;
        let current = self.read_articles().await?;
        if !if_match_allows(
            expected_version.is_some(),
            expected_version == Some(current.version.as_str()),
        ) {
            return Err(StoreError::conflict(
                "Статьи были изменены в другом запросе. Обновите список перед сохранением.",
            ));
        }
        let raw_articles = mutator(&current)?;
        let mut sanitized = Vec::with_capacity(raw_articles.len());
        for art in raw_articles {
            sanitized.push(sanitize_article_record(art));
        }
        validate_articles(&sanitized).map_err(|e| StoreError::bad_request(e.to_string()))?;
        sanitized.sort_by(|a, b| b.published_at.cmp(&a.published_at));

        let published_changed = current
            .articles
            .iter()
            .filter(|a| a.status == "published")
            .collect::<Vec<_>>()
            != sanitized
                .iter()
                .filter(|a| a.status == "published")
                .collect::<Vec<_>>();

        self.write_articles_backup(&current).await?;
        self.write_articles_tx(&sanitized).await?;
        let _ = self.prune_orphaned_uploads().await;
        if published_changed {
            self.trigger_rebuild();
        }

        let version = compute_catalog_version(&ArticlesCatalogRef {
            articles: &sanitized,
        });
        Ok((
            ArticlesSnapshot {
                articles: sanitized,
                version,
            },
            published_changed,
        ))
    }

    async fn write_events_tx(
        &self,
        venues: &[EventVenue],
        events: &[EventRecord],
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM events").execute(&mut *tx).await?;
        sqlx::query("DELETE FROM venues").execute(&mut *tx).await?;

        if !venues.is_empty() {
            let positions: Vec<i32> = (0..venues.len())
                .map(|i| i32::try_from(i).unwrap_or(0))
                .collect();
            let names: Vec<Option<&str>> = venues.iter().map(|v| v.name.as_deref()).collect();
            let streets: Vec<Option<&str>> =
                venues.iter().map(|v| v.street_address.as_deref()).collect();
            let postals: Vec<Option<&str>> =
                venues.iter().map(|v| v.postal_code.as_deref()).collect();
            let districts: Vec<Option<&str>> =
                venues.iter().map(|v| v.district.as_deref()).collect();
            let lats: Vec<Option<f64>> = venues.iter().map(|v| v.lat).collect();
            let lons: Vec<Option<f64>> = venues.iter().map(|v| v.lon).collect();

            sqlx::query(
                "INSERT INTO venues (position, name, street_address, postal_code, district, lat, lon)
                 SELECT * FROM UNNEST($1::int4[], $2::text[], $3::text[], $4::text[], $5::text[], $6::float8[], $7::float8[])",
            )
            .bind(&positions)
            .bind(&names)
            .bind(&streets)
            .bind(&postals)
            .bind(&districts)
            .bind(&lats)
            .bind(&lons)
            .execute(&mut *tx)
            .await?;
        }

        if !events.is_empty() {
            let positions: Vec<i32> = (0..events.len())
                .map(|i| i32::try_from(i).unwrap_or(0))
                .collect();
            let ids: Vec<&str> = events.iter().map(|e| e.id.as_str()).collect();
            let slugs: Vec<&str> = events.iter().map(|e| e.slug.as_str()).collect();
            let starts: Vec<&str> = events.iter().map(|e| e.start_date.as_str()).collect();
            let ends: Vec<Option<&str>> = events.iter().map(|e| e.end_date.as_deref()).collect();
            let statuses: Vec<&str> = events.iter().map(|e| e.status.as_str()).collect();
            let categories: Vec<&str> = events.iter().map(|e| e.category.as_str()).collect();
            let mut payloads = Vec::with_capacity(events.len());
            for ev in events {
                payloads.push(serde_json::to_string(ev).expect("EventRecord serializes to JSON"));
            }

            sqlx::query(
                "INSERT INTO events (position, id, slug, start_date, end_date, status, category, payload)
                 SELECT pos, id, slug, start_date, end_date, status, category, payload::jsonb
                 FROM UNNEST($1::int4[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::text[])
                   AS t(pos, id, slug, start_date, end_date, status, category, payload)",
            )
            .bind(&positions)
            .bind(&ids)
            .bind(&slugs)
            .bind(&starts)
            .bind(&ends)
            .bind(&statuses)
            .bind(&categories)
            .bind(&payloads)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    async fn write_articles_tx(&self, articles: &[ArticleRecord]) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM articles")
            .execute(&mut *tx)
            .await?;
        if !articles.is_empty() {
            let positions: Vec<i32> = (0..articles.len())
                .map(|i| i32::try_from(i).unwrap_or(0))
                .collect();
            let ids: Vec<&str> = articles.iter().map(|a| a.id.as_str()).collect();
            let slugs: Vec<&str> = articles.iter().map(|a| a.slug.as_str()).collect();
            let kinds: Vec<&str> = articles.iter().map(|a| a.kind.as_str()).collect();
            let statuses: Vec<&str> = articles.iter().map(|a| a.status.as_str()).collect();
            let published_ats: Vec<&str> =
                articles.iter().map(|a| a.published_at.as_str()).collect();
            let mut payloads = Vec::with_capacity(articles.len());
            for art in articles {
                payloads
                    .push(serde_json::to_string(art).expect("ArticleRecord serializes to JSON"));
            }

            sqlx::query(
                "INSERT INTO articles (position, id, slug, kind, status, published_at, payload)
                 SELECT pos, id, slug, kind, status, published_at, payload::jsonb
                 FROM UNNEST($1::int4[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[])
                   AS t(pos, id, slug, kind, status, published_at, payload)",
            )
            .bind(&positions)
            .bind(&ids)
            .bind(&slugs)
            .bind(&kinds)
            .bind(&statuses)
            .bind(&published_ats)
            .bind(&payloads)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn write_events_backup(&self, current: &EventsSnapshot) -> Result<(), StoreError> {
        let catalog = EventsCatalogRef {
            venues: &current.venues,
            events: &current.events,
        };
        let raw_bytes = serde_json::to_vec(&catalog).expect("EventsCatalogRef serializes to JSON");
        let raw_len = i32::try_from(raw_bytes.len()).unwrap_or(0);
        let payload: serde_json::Value =
            serde_json::to_value(&catalog).expect("EventsCatalogRef serializes to JSON");
        let filename = make_backup_filename("events");
        sqlx::query(
            "INSERT INTO event_backups (filename, created_at, payload, size_bytes)
             VALUES ($1, now(), $2, $3)",
        )
        .bind(&filename)
        .bind(payload)
        .bind(raw_len)
        .execute(&self.pool)
        .await?;

        sqlx::query(
            "DELETE FROM event_backups WHERE filename NOT IN (
                SELECT filename FROM event_backups ORDER BY created_at DESC LIMIT $1
            )",
        )
        .bind(MAX_BACKUPS)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn write_articles_backup(&self, current: &ArticlesSnapshot) -> Result<(), StoreError> {
        let catalog = ArticlesCatalogRef {
            articles: &current.articles,
        };
        let raw_bytes =
            serde_json::to_vec(&catalog).expect("ArticlesCatalogRef serializes to JSON");
        let raw_len = i32::try_from(raw_bytes.len()).unwrap_or(0);
        let payload: serde_json::Value =
            serde_json::to_value(&catalog).expect("ArticlesCatalogRef serializes to JSON");
        let filename = make_backup_filename("articles");
        sqlx::query(
            "INSERT INTO article_backups (filename, created_at, payload, size_bytes)
             VALUES ($1, now(), $2, $3)",
        )
        .bind(&filename)
        .bind(payload)
        .bind(raw_len)
        .execute(&self.pool)
        .await?;

        sqlx::query(
            "DELETE FROM article_backups WHERE filename NOT IN (
                SELECT filename FROM article_backups ORDER BY created_at DESC LIMIT $1
            )",
        )
        .bind(MAX_BACKUPS)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_backups(&self) -> Result<Vec<BackupInfo>, StoreError> {
        let rows = sqlx::query(
            "SELECT filename, created_at, size_bytes FROM event_backups ORDER BY created_at DESC LIMIT $1",
        )
        .bind(MAX_BACKUPS)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let ts: chrono::DateTime<Utc> = r.get("created_at");
                BackupInfo {
                    filename: r.get("filename"),
                    created_at: ts.to_rfc3339(),
                    size_bytes: r.get("size_bytes"),
                }
            })
            .collect())
    }

    pub async fn restore_backup(&self, filename: &str) -> Result<EventsSnapshot, StoreError> {
        if !is_valid_events_backup_name(filename) {
            return Err(StoreError::bad_request("Invalid backup filename"));
        }
        let _guard = self.write_lock.lock().await;
        let row = sqlx::query("SELECT payload FROM event_backups WHERE filename = $1")
            .bind(filename)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StoreError::not_found("Резервная копия не найдена."))?;
        let val: serde_json::Value = row.get("payload");
        let parsed: EventsCatalog = serde_json::from_value(val)?;
        validate_events(&parsed.events).map_err(|e| StoreError::bad_request(e.to_string()))?;
        let current = self.read_events().await?;
        self.write_events_backup(&current).await?;
        self.write_events_tx(&parsed.venues, &parsed.events).await?;
        let _ = self.prune_orphaned_uploads().await;
        self.trigger_rebuild();

        let version = compute_catalog_version(&parsed);
        Ok(EventsSnapshot {
            venues: parsed.venues,
            events: parsed.events,
            version,
        })
    }

    pub async fn restore_article_backup(
        &self,
        filename: &str,
    ) -> Result<ArticlesSnapshot, StoreError> {
        if !is_valid_articles_backup_name(filename) {
            return Err(StoreError::bad_request("Invalid article backup filename"));
        }
        let _guard = self.write_lock.lock().await;
        let row = sqlx::query("SELECT payload FROM article_backups WHERE filename = $1")
            .bind(filename)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StoreError::not_found("Резервная копия статей не найдена."))?;
        let val: serde_json::Value = row.get("payload");
        let parsed: ArticlesCatalog = serde_json::from_value(val)?;
        validate_articles(&parsed.articles).map_err(|e| StoreError::bad_request(e.to_string()))?;
        let current = self.read_articles().await?;
        self.write_articles_backup(&current).await?;
        self.write_articles_tx(&parsed.articles).await?;
        self.trigger_rebuild();

        let version = compute_catalog_version(&parsed);
        Ok(ArticlesSnapshot {
            articles: parsed.articles,
            version,
        })
    }

    pub async fn read_site_texts(&self) -> Result<Vec<SiteTextEntry>, StoreError> {
        let rows = sqlx::query(
            "SELECT key, ru, en, et, uk, updated_at::text AS updated_at FROM site_texts ORDER BY key ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut overrides = HashMap::with_capacity(rows.len());
        for r in rows {
            overrides.insert(
                r.get::<String, _>("key"),
                SiteTextOverride {
                    ru: r.get("ru"),
                    en: r.get("en"),
                    et: r.get("et"),
                    uk: r.get("uk"),
                    updated_at: r.get("updated_at"),
                },
            );
        }
        Ok(merge_site_texts(overrides))
    }

    pub async fn get_site_text(&self, key: &str) -> Result<Option<SiteTextEntry>, StoreError> {
        if !is_valid_text_key(key) {
            return Err(StoreError::bad_request("Invalid site text key"));
        }
        Ok(self
            .read_site_texts()
            .await?
            .into_iter()
            .find(|t| t.key == key))
    }

    pub async fn upsert_site_text(
        &self,
        key: &str,
        ru: Option<&str>,
        en: Option<&str>,
        et: Option<&str>,
        uk: Option<&str>,
    ) -> Result<SiteTextEntry, StoreError> {
        if !is_valid_text_key(key) {
            return Err(StoreError::bad_request("Invalid site text key"));
        }
        if ru.is_none() && en.is_none() && et.is_none() && uk.is_none() {
            return Err(StoreError::bad_request(
                "Provide at least one locale value (ru, en, et, or uk)",
            ));
        }
        for val in [ru, en, et, uk].into_iter().flatten() {
            if val.chars().count() > MAX_SITE_TEXT_LEN {
                return Err(StoreError::bad_request(
                    "Site text exceeds maximum length (4000 chars)",
                ));
            }
        }
        let existing = sqlx::query("SELECT ru, en, et, uk FROM site_texts WHERE key = $1")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        let (prev_ru, prev_en, prev_et, prev_uk) = existing.map_or_else(
            || (String::new(), String::new(), String::new(), String::new()),
            |r| (r.get("ru"), r.get("en"), r.get("et"), r.get("uk")),
        );
        let next_ru = ru.map_or(prev_ru, |v| v.trim().to_string());
        let next_en = en.map_or(prev_en, |v| v.trim().to_string());
        let next_et = et.map_or(prev_et, |v| v.trim().to_string());
        let next_uk = uk.map_or(prev_uk, |v| v.trim().to_string());

        sqlx::query(
            "INSERT INTO site_texts (key, ru, en, et, uk, updated_at)
             VALUES ($1, $2, $3, $4, $5, now())
             ON CONFLICT (key) DO UPDATE SET
               ru = EXCLUDED.ru,
               en = EXCLUDED.en,
               et = EXCLUDED.et,
               uk = EXCLUDED.uk,
               updated_at = now()",
        )
        .bind(key)
        .bind(&next_ru)
        .bind(&next_en)
        .bind(&next_et)
        .bind(&next_uk)
        .execute(&self.pool)
        .await?;
        self.trigger_rebuild();

        Ok(self
            .get_site_text(key)
            .await?
            .expect("upserted site text row exists"))
    }

    pub async fn reset_site_text(&self, key: &str) -> Result<bool, StoreError> {
        if !is_valid_text_key(key) {
            return Err(StoreError::bad_request("Invalid site text key"));
        }
        let res = sqlx::query("DELETE FROM site_texts WHERE key = $1")
            .bind(key)
            .execute(&self.pool)
            .await?;
        let deleted = res.rows_affected() > 0;
        if deleted {
            self.trigger_rebuild();
        }
        Ok(deleted)
    }

    async fn prune_orphaned_uploads(&self) -> Result<(), StoreError> {
        if !self.upload_dir.exists() {
            return Ok(());
        }
        let mut referenced = HashSet::new();
        for ev in self.read_events().await?.events {
            if let Some(im) = ev.image {
                if let Some(name) = im.url.strip_prefix("/images/events/") {
                    referenced.insert(name.to_string());
                }
            }
        }
        for art in self.read_articles().await?.articles {
            if let Some(im) = art.image {
                if let Some(name) = im.url.strip_prefix("/images/events/") {
                    referenced.insert(name.to_string());
                }
            }
        }
        let b_rows = sqlx::query("SELECT payload FROM event_backups")
            .fetch_all(&self.pool)
            .await?;
        for r in b_rows {
            let val: serde_json::Value = r.get("payload");
            if let Ok(cat) = serde_json::from_value::<EventsCatalog>(val) {
                for ev in cat.events {
                    if let Some(im) = ev.image {
                        if let Some(name) = im.url.strip_prefix("/images/events/") {
                            referenced.insert(name.to_string());
                        }
                    }
                }
            }
        }
        let ab_rows = sqlx::query("SELECT payload FROM article_backups")
            .fetch_all(&self.pool)
            .await?;
        for r in ab_rows {
            let val: serde_json::Value = r.get("payload");
            if let Ok(cat) = serde_json::from_value::<ArticlesCatalog>(val) {
                for art in cat.articles {
                    if let Some(im) = art.image {
                        if let Some(name) = im.url.strip_prefix("/images/events/") {
                            referenced.insert(name.to_string());
                        }
                    }
                }
            }
        }

        let mut dir = tokio::fs::read_dir(&self.upload_dir).await?;
        let now = SystemTime::now();
        while let Ok(Some(entry)) = dir.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_string();
            if referenced.contains(&name) || !name.ends_with(".webp") {
                continue;
            }
            if entry
                .metadata()
                .await
                .ok()
                .and_then(|m| m.modified().ok())
                .is_some_and(|modified| {
                    now.duration_since(modified).unwrap_or_default() >= self.orphan_grace
                })
            {
                let _ = tokio::fs::remove_file(entry.path()).await;
            }
        }
        Ok(())
    }

    pub async fn save_uploaded_image(
        &self,
        data_url: &str,
        filename_hint: Option<&str>,
    ) -> Result<UploadedImage, StoreError> {
        let caps = DATA_IMAGE_RE.captures(data_url).ok_or_else(|| {
            StoreError::bad_request("Unsupported image format; use JPEG, PNG, WebP, or AVIF")
        })?;
        let raw_ext = caps.get(1).map_or("png", |m| m.as_str()).to_lowercase();
        let ext = if raw_ext == "jpg" {
            "jpeg"
        } else {
            raw_ext.as_str()
        };
        let b64 = caps.get(2).map_or("", |m| m.as_str());
        let bytes = STANDARD
            .decode(b64)
            .map_err(|_| StoreError::bad_request("Invalid base64 image payload"))?;
        self.save_image_bytes(&bytes, ext, filename_hint).await
    }

    pub async fn save_image_bytes(
        &self,
        bytes: &[u8],
        ext: &str,
        filename_hint: Option<&str>,
    ) -> Result<UploadedImage, StoreError> {
        self.save_image_bytes_in(bytes, ext, filename_hint, &std::env::temp_dir())
            .await
    }

    /// Save a trusted server-generated SVG cover as a `1200x675` WebP asset.
    pub async fn save_svg_cover(
        &self,
        svg_xml: &str,
        filename_hint: Option<&str>,
    ) -> Result<UploadedImage, StoreError> {
        if svg_xml.trim().is_empty() {
            return Err(StoreError::bad_request("Empty SVG cover payload"));
        }
        self.write_and_convert_webp(
            svg_xml.as_bytes(),
            "svg",
            filename_hint,
            &std::env::temp_dir(),
            true,
        )
        .await
    }

    async fn save_image_bytes_in(
        &self,
        bytes: &[u8],
        ext: &str,
        filename_hint: Option<&str>,
        tmp_dir: &Path,
    ) -> Result<UploadedImage, StoreError> {
        if bytes.is_empty() || bytes.len() > MAX_UPLOAD_BYTES {
            return Err(StoreError::bad_request("Image exceeds 8 MB limit"));
        }
        let safe_ext = match ext.trim().to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => "jpeg",
            "png" => "png",
            "webp" => "webp",
            "avif" => "avif",
            _ => {
                return Err(StoreError::bad_request(
                    "Unsupported image format; use JPEG, PNG, WebP, or AVIF",
                ))
            }
        };
        self.write_and_convert_webp(bytes, safe_ext, filename_hint, tmp_dir, false)
            .await
    }

    async fn write_and_convert_webp(
        &self,
        bytes: &[u8],
        safe_ext: &str,
        filename_hint: Option<&str>,
        tmp_dir: &Path,
        svg: bool,
    ) -> Result<UploadedImage, StoreError> {
        tokio::fs::create_dir_all(&self.upload_dir).await?;
        let base_raw = filename_hint.unwrap_or("cover").to_lowercase();
        let base_stem = FILE_EXT_RE.replace(&base_raw, "").into_owned();
        let slug_base: String = base_stem
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let slug_base = slug_base
            .split('-')
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        let mut slug_base: String = slug_base.chars().take(40).collect();
        if slug_base.is_empty() {
            slug_base = "cover".to_string();
        }
        let stamp = &Uuid::new_v4().simple().to_string()[..8];
        let out_name = format!("{slug_base}-{stamp}.webp");
        let out_path = self.upload_dir.join(&out_name);
        let tmp_path = tmp_dir.join(format!("gant-upload-{stamp}.{safe_ext}"));

        tokio::fs::write(&tmp_path, bytes).await?;
        let res = if svg {
            convert_svg_to_webp(&tmp_path, &out_path).await
        } else {
            convert_image_to_webp(&tmp_path, &out_path).await
        };
        let _ = tokio::fs::remove_file(&tmp_path).await;
        let (width, height) = res?;

        Ok(UploadedImage {
            url: format!("/images/events/{out_name}"),
            preview_url: format!("/api/admin/preview-image/{out_name}"),
            width,
            height,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magick_command_builders_support_im7_and_im6() {
        let input = Path::new("/tmp/in.png");
        let output = Path::new("/tmp/out.webp");
        assert_eq!(
            magick_convert_cmd(true, input, output)
                .as_std()
                .get_program(),
            "/usr/bin/magick"
        );
        assert_eq!(
            magick_convert_cmd(false, input, output)
                .as_std()
                .get_program(),
            "convert"
        );
        assert_eq!(
            magick_svg_convert_cmd(true, input, output)
                .as_std()
                .get_program(),
            "/usr/bin/magick"
        );
        assert_eq!(
            magick_svg_convert_cmd(false, input, output)
                .as_std()
                .get_program(),
            "convert"
        );
        assert_eq!(
            magick_identify_cmd(true, output).as_std().get_program(),
            "/usr/bin/magick"
        );
        assert_eq!(
            magick_identify_cmd(false, output).as_std().get_program(),
            "identify"
        );
    }

    fn fixture_sh(script: &str) -> tokio::process::Command {
        let mut command = tokio::process::Command::new("/bin/sh");
        command.args(["-c", script]).kill_on_drop(true);
        command
    }

    #[tokio::test]
    async fn image_conversion_reports_process_failures_and_invalid_dimensions() {
        let root = tempfile::tempdir().unwrap();
        let unavailable = || tokio::process::Command::new(root.path().join("not-installed"));
        let timeout = Duration::from_secs(3);

        let err = run_image_conversion(unavailable(), fixture_sh(""), timeout)
            .await
            .unwrap_err();
        assert_eq!(err.status_code(), 400);
        assert!(err.to_string().contains("ImageMagick unavailable"));

        let err = run_image_conversion(fixture_sh(""), unavailable(), timeout)
            .await
            .unwrap_err();
        assert_eq!(err.status_code(), 400);
        assert!(err.to_string().contains("ImageMagick identify unavailable"));

        for script in ["exit 1", "printf '0 42'", "printf 'not dimensions'"] {
            let err = run_image_conversion(fixture_sh(""), fixture_sh(script), timeout)
                .await
                .unwrap_err();
            assert_eq!(err.status_code(), 400);
            assert_eq!(
                err.to_string(),
                "Failed to measure converted WebP dimensions"
            );
        }
        let dimensions =
            run_image_conversion(fixture_sh(""), fixture_sh("printf '16 24'"), timeout)
                .await
                .unwrap();
        assert_eq!(dimensions, (16, 24));
    }

    #[tokio::test]
    async fn image_conversion_distinguishes_conversion_and_identification_timeouts() {
        let timeout = Duration::from_millis(200);
        let slow = "sleep 10";
        let err = run_image_conversion(fixture_sh(slow), fixture_sh(""), timeout)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "Image conversion timed out");
        let err = run_image_conversion(fixture_sh(""), fixture_sh(slow), timeout)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "Image identify timed out");
    }

    #[tokio::test]
    async fn build_script_timeout_reports_error() {
        let missing_dir = tempfile::tempdir().unwrap();
        let gone = missing_dir.path().to_path_buf();
        drop(missing_dir);
        let spawn_err = run_build_script_with_timeout(gone, Duration::from_secs(2))
            .await
            .unwrap_err();
        assert!(spawn_err.starts_with("Failed to spawn build script:"));

        let root = tempfile::tempdir().unwrap();
        let scripts = root.path().join("scripts");
        std::fs::create_dir(&scripts).unwrap();
        std::fs::write(
            scripts.join("atomic-build.mjs"),
            "setTimeout(() => {}, 5000);",
        )
        .unwrap();
        let err = run_build_script_with_timeout(root.path().into(), Duration::from_millis(100))
            .await
            .unwrap_err();
        assert_eq!(err, "Build timed out after 300s");

        std::fs::write(
            scripts.join("atomic-build.mjs"),
            "process.stdout.write('ok build\\n');",
        )
        .unwrap();
        let ok = run_build_script_with_timeout(root.path().into(), Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(ok, "ok build");

        std::fs::write(scripts.join("atomic-build.mjs"), "process.exit(2);").unwrap();
        let empty_fail = run_build_script_with_timeout(root.path().into(), Duration::from_secs(5))
            .await
            .unwrap_err();
        assert_eq!(empty_fail, "Build failed with exit code Some(2)");
    }

    #[tokio::test]
    async fn prune_orphans_retains_recent_webp_and_default_build_runner_errors_fast() {
        let missing = tempfile::tempdir().unwrap();
        let build_err = default_build_runner(missing.path().to_path_buf())
            .await
            .unwrap_err();
        assert!(build_err.contains("atomic-build.mjs"));

        let db_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
        let options = db_url
            .parse::<sqlx::postgres::PgConnectOptions>()
            .unwrap()
            .statement_cache_capacity(0)
            .options([("search_path", "pg_temp")]);
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        crate::db::init_schema(&pool).await.unwrap();

        let root = tempfile::tempdir().unwrap();
        let upload_dir = root.path().join("up");
        std::fs::create_dir_all(&upload_dir).unwrap();
        let fresh_webp = upload_dir.join("fresh.webp");
        std::fs::write(&fresh_webp, b"webp-bytes").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            upload_dir.join("missing-target"),
            upload_dir.join("broken.webp"),
        )
        .unwrap();

        let store = ContentStore::new(pool.clone(), root.path().to_path_buf(), upload_dir.clone())
            .with_build_runner(|_| async { Ok("rebuilt".into()) });
        store.prune_orphaned_uploads().await.unwrap();
        assert!(fresh_webp.exists());

        // Exercise sanitize_article_record error mapping in mutate_articles
        let bad_art: ArticleRecord = serde_json::from_value(serde_json::json!({
            "id": "bad id!",
            "slug": "valid-slug",
            "kind": "news",
            "status": "published",
            "publishedAt": "2026-12-01T12:00:00Z",
            "title": {"ru": "Title"},
            "summary": {"ru": "Sum"},
            "body": {"ru": "Body"}
        }))
        .unwrap();
        let art_err = store
            .mutate_articles(None, |_| Ok(vec![bad_art]))
            .await
            .unwrap_err();
        assert_eq!(art_err.status_code(), 400);

        // Reusable helpers so error-path mutate_* calls do not create unexecuted test closures
        fn ok_empty_events(
            _: &EventsSnapshot,
        ) -> Result<(Vec<EventRecord>, Option<Vec<EventVenue>>), StoreError> {
            Ok((vec![], None))
        }
        fn ok_empty_articles(_: &ArticlesSnapshot) -> Result<Vec<ArticleRecord>, StoreError> {
            Ok(vec![])
        }
        store.mutate_events(None, ok_empty_events).await.unwrap();
        store
            .mutate_articles(None, ok_empty_articles)
            .await
            .unwrap();
        // Cover mutator(&current)? Err paths in mutate_events_dyn & mutate_articles_dyn
        assert!(store
            .mutate_events(None, |_| Err(StoreError::bad_request("m")))
            .await
            .is_err());
        assert!(store
            .mutate_articles(None, |_| Err(StoreError::bad_request("m")))
            .await
            .is_err());

        // Cover save_image_bytes_in all branches inside --lib
        let bad_tmp = root.path().join("no-such-tmp-dir");
        assert!(store
            .save_image_bytes_in(b"png", "png", Some("pic"), &bad_tmp)
            .await
            .is_err());
        assert_eq!(
            store
                .save_image_bytes_in(&vec![0u8; 8 * 1024 * 1024 + 1], "png", None, &bad_tmp)
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        assert_eq!(
            store
                .save_image_bytes_in(b"x", "gif", None, &bad_tmp)
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        for ext in ["jpg", "webp", "avif"] {
            assert!(store
                .save_image_bytes_in(b"x", ext, Some("!!!"), &bad_tmp)
                .await
                .is_err());
        }
        let file_as_dir_init = root.path().join("file-as-dir");
        std::fs::write(&file_as_dir_init, b"x").unwrap();
        let unwritable_store =
            ContentStore::new(pool.clone(), root.path().to_path_buf(), file_as_dir_init);
        assert!(unwritable_store
            .save_image_bytes_in(b"x", "png", Some("a"), &bad_tmp)
            .await
            .is_err());
        let tiny_png = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
        )
        .unwrap();
        let saved_img = store
            .save_image_bytes(&tiny_png, "png", Some("hero"))
            .await
            .unwrap();
        assert_eq!(saved_img.width, 1);
        assert!(store.save_svg_cover("   ", None).await.is_err());
        assert!(saved_img.url.starts_with("/images/events/"));

        // Cover mutate_events_dyn, mutate_articles_dyn, write_*_tx, write_*_backup, restore_*, site_texts, prune_orphaned_uploads error paths
        let sample_ev = |id: &str, slug: &str| -> EventRecord {
            serde_json::from_value(serde_json::json!({
                "id": id,
                "slug": slug,
                "startDate": "2028-09-01T18:00:00+03:00",
                "category": "Дискуссия",
                "title": {"ru": "T"},
                "description": {"ru": "D"},
                "image": {"url": "/images/events/ev-ref.webp", "width": 100, "height": 100, "alt": "a"}
            }))
            .unwrap()
        };
        let sample_art = |id: &str, slug: &str| -> ArticleRecord {
            serde_json::from_value(serde_json::json!({
                "id": id,
                "slug": slug,
                "kind": "news",
                "status": "published",
                "publishedAt": "2026-12-01T12:00:00Z",
                "title": {"ru": "Title"},
                "summary": {"ru": "Sum"},
                "body": {"ru": "Body"},
                "image": {"url": "/images/events/art-ref.webp", "width": 100, "height": 100, "alt": "a"}
            }))
            .unwrap()
        };
        let sample_venue = EventVenue {
            name: Some("Venue".to_string()),
            street_address: Some("Lootsi 8".to_string()),
            postal_code: None,
            district: None,
            lat: None,
            lon: None,
        };

        // Seed events (with local image, external image, and no image) + venue + articles + backups
        let mut ev_ext = sample_ev("e-ext", "e-ext");
        ev_ext.image.as_mut().unwrap().url = "https://example.org/ext.webp".to_string();
        let mut ev_none = sample_ev("e-none", "e-none");
        ev_none.image = None;
        let mut art_ext = sample_art("a-ext", "a-ext");
        art_ext.image.as_mut().unwrap().url = "https://example.org/art-ext.webp".to_string();
        let mut art_none = sample_art("a-none", "a-none");
        art_none.image = None;

        let ev_snap = store
            .mutate_events(None, |_| {
                Ok((
                    vec![sample_ev("e1", "e1"), ev_ext.clone(), ev_none.clone()],
                    Some(vec![sample_venue.clone()]),
                ))
            })
            .await
            .unwrap();
        // Version conflict in mutate_events_dyn + sanitize error + validate error
        assert_eq!(
            store
                .mutate_events(Some("stale"), ok_empty_events)
                .await
                .unwrap_err()
                .status_code(),
            409
        );
        let mut bad_ev = sample_ev("e2", "e2");
        bad_ev.id.clear();
        assert_eq!(
            store
                .mutate_events(None, |_| Ok((vec![bad_ev], None)))
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        assert_eq!(
            store
                .mutate_events(None, |_| Ok((
                    vec![sample_ev("dup", "s1"), sample_ev("dup", "s2")],
                    None
                )))
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        let art_snap = store
            .mutate_articles(None, |_| {
                Ok(vec![
                    sample_art("a1", "a1"),
                    art_ext.clone(),
                    art_none.clone(),
                ])
            })
            .await
            .unwrap()
            .0;
        // Version conflict + unchanged published articles in mutate_articles_dyn
        assert_eq!(
            store
                .mutate_articles(Some("stale"), ok_empty_articles)
                .await
                .unwrap_err()
                .status_code(),
            409
        );
        let (_, pub_changed) = store
            .mutate_articles(Some(&art_snap.version), |_| {
                Ok(vec![
                    sample_art("a1", "a1"),
                    art_ext.clone(),
                    art_none.clone(),
                ])
            })
            .await
            .unwrap();
        assert!(!pub_changed);
        // Second event mutation creates non-empty backup rows we can restore
        store
            .mutate_events(Some(&ev_snap.version), |_| {
                Ok((
                    vec![sample_ev("e1", "e1"), ev_ext.clone(), ev_none.clone()],
                    Some(vec![sample_venue.clone()]),
                ))
            })
            .await
            .unwrap();

        let ev_bkp = store.list_backups().await.unwrap()[0].filename.clone();
        let art_bkp: String = sqlx::query_scalar(
            "SELECT filename FROM article_backups ORDER BY created_at DESC LIMIT 1",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        // Cover prune_orphaned_uploads non-existent dir, referenced images, non-webp, and old unreferenced deletion
        let missing_dir_store = ContentStore::new(
            pool.clone(),
            root.path().to_path_buf(),
            root.path().join("nope"),
        );
        missing_dir_store.prune_orphaned_uploads().await.unwrap();
        std::fs::write(upload_dir.join("note.txt"), b"keep").unwrap();
        let old_orphan = upload_dir.join("old-orphan.webp");
        std::fs::File::create(&old_orphan)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH)
            .unwrap();
        store.prune_orphaned_uploads().await.unwrap();
        assert!(!old_orphan.exists());

        // Cover restore_backup & restore_article_backup validation/not-found/corrupt-json/invalid-data in --lib
        assert_eq!(
            store
                .restore_backup("bad.json")
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        assert_eq!(
            store
                .restore_backup("events-1999-01-01T00-00-00-000Z.json")
                .await
                .unwrap_err()
                .status_code(),
            404
        );
        assert_eq!(
            store
                .restore_article_backup("bad.json")
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        assert_eq!(
            store
                .restore_article_backup("articles-1999-01-01T00-00-00-000Z.json")
                .await
                .unwrap_err()
                .status_code(),
            404
        );
        sqlx::query("INSERT INTO event_backups (filename, created_at, payload, size_bytes) VALUES ('events-2001-01-01T00-00-00-000Z.json', now(), '{\"bad\":1}'::jsonb, 9)")
            .execute(&pool)
            .await
            .unwrap();
        assert!(store
            .restore_backup("events-2001-01-01T00-00-00-000Z.json")
            .await
            .is_err());
        sqlx::query("INSERT INTO event_backups (filename, created_at, payload, size_bytes) VALUES ('events-2002-01-01T00-00-00-000Z.json', now(), '{\"venues\":[],\"events\":[{\"id\":\"bad id\",\"slug\":\"s\",\"startDate\":\"2028-01-01T10:00:00+02:00\",\"category\":\"c\",\"title\":{\"ru\":\"t\"},\"description\":{\"ru\":\"d\"}}]}'::jsonb, 9)")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(
            store
                .restore_backup("events-2002-01-01T00-00-00-000Z.json")
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        sqlx::query("INSERT INTO article_backups (filename, created_at, payload, size_bytes) VALUES ('articles-2001-01-01T00-00-00-000Z.json', now(), '{\"bad\":1}'::jsonb, 9)")
            .execute(&pool)
            .await
            .unwrap();
        assert!(store
            .restore_article_backup("articles-2001-01-01T00-00-00-000Z.json")
            .await
            .is_err());
        sqlx::query("INSERT INTO article_backups (filename, created_at, payload, size_bytes) VALUES ('articles-2002-01-01T00-00-00-000Z.json', now(), '{\"articles\":[{\"id\":\"bad id\",\"slug\":\"s\",\"kind\":\"news\",\"status\":\"published\",\"publishedAt\":\"2026-01-01T10:00:00Z\",\"title\":{\"ru\":\"t\"},\"summary\":{\"ru\":\"s\"},\"body\":{\"ru\":\"b\"}}]}'::jsonb, 9)")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(
            store
                .restore_article_backup("articles-2002-01-01T00-00-00-000Z.json")
                .await
                .unwrap_err()
                .status_code(),
            400
        );

        // Happy restore in --lib
        store.restore_backup(&ev_bkp).await.unwrap();
        store.restore_article_backup(&art_bkp).await.unwrap();

        // Site texts validation + happy paths in --lib
        assert_eq!(
            store
                .get_site_text("bad key!")
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        assert_eq!(
            store
                .upsert_site_text("bad key!", Some("x"), None, None, None)
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        assert_eq!(
            store
                .upsert_site_text("hero.eyebrow", None, None, None, None)
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        let too_long = "a".repeat(4001);
        assert_eq!(
            store
                .upsert_site_text("hero.eyebrow", Some(&too_long), None, None, None)
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        assert_eq!(
            store
                .reset_site_text("bad key!")
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        assert!(!store.reset_site_text("hero.eyebrow").await.unwrap());
        store
            .upsert_site_text(
                "hero.eyebrow",
                Some("Привет"),
                Some("Hi"),
                Some("Tere"),
                Some("Привіт"),
            )
            .await
            .unwrap();
        store
            .upsert_site_text("hero.eyebrow", Some("Привет2"), None, None, None)
            .await
            .unwrap();
        assert!(store.get_site_text("hero.eyebrow").await.unwrap().is_some());
        assert!(store.reset_site_text("hero.eyebrow").await.unwrap());

        // Trigger function in pg_temp
        sqlx::raw_sql(
            "CREATE FUNCTION pg_temp.fail_store_op() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN RAISE EXCEPTION 'forced store db error'; END; $$;",
        )
        .execute(&pool)
        .await
        .unwrap();

        // Empty write_events_tx & write_articles_tx (covers empty branches) + INSERT events / INSERT articles failures
        store.write_events_tx(&[], &[]).await.unwrap();
        store.write_articles_tx(&[]).await.unwrap();
        store
            .write_events_tx(
                std::slice::from_ref(&sample_venue),
                &[sample_ev("e1", "e1")],
            )
            .await
            .unwrap();
        store
            .write_articles_tx(&[sample_art("a1", "a1")])
            .await
            .unwrap();

        sqlx::raw_sql(
            "CREATE TRIGGER trg_ev_ins BEFORE INSERT ON events
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .write_events_tx(
                std::slice::from_ref(&sample_venue),
                &[sample_ev("e1", "e1")]
            )
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_ev_ins ON events;")
            .execute(&pool)
            .await
            .unwrap();

        sqlx::raw_sql(
            "CREATE TRIGGER trg_art_ins BEFORE INSERT ON articles
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .write_articles_tx(&[sample_art("a1", "a1")])
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_art_ins ON articles;")
            .execute(&pool)
            .await
            .unwrap();

        // 1. write_events_tx DELETE events / DELETE venues / INSERT venues / tx.commit() errors
        sqlx::raw_sql(
            "CREATE TRIGGER trg_ev_del BEFORE DELETE ON events
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .write_events_tx(
                std::slice::from_ref(&sample_venue),
                &[sample_ev("e1", "e1")]
            )
            .await
            .is_err());
        assert!(store.restore_backup(&ev_bkp).await.is_err());
        assert!(store
            .mutate_events(None, |_| Ok((vec![sample_ev("e1", "e1")], None)))
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_ev_del ON events;")
            .execute(&pool)
            .await
            .unwrap();

        sqlx::raw_sql(
            "CREATE TRIGGER trg_ven_del BEFORE DELETE ON venues
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .write_events_tx(
                std::slice::from_ref(&sample_venue),
                &[sample_ev("e1", "e1")]
            )
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_ven_del ON venues;")
            .execute(&pool)
            .await
            .unwrap();

        sqlx::raw_sql(
            "CREATE TRIGGER trg_ven_ins BEFORE INSERT ON venues
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .write_events_tx(
                std::slice::from_ref(&sample_venue),
                &[sample_ev("e1", "e1")]
            )
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_ven_ins ON venues;")
            .execute(&pool)
            .await
            .unwrap();

        sqlx::raw_sql(
            "CREATE CONSTRAINT TRIGGER trg_ev_commit AFTER INSERT ON events
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .write_events_tx(
                std::slice::from_ref(&sample_venue),
                &[sample_ev("e1", "e1")]
            )
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_ev_commit ON events;")
            .execute(&pool)
            .await
            .unwrap();

        // 2. write_articles_tx DELETE articles / tx.commit() errors + restore_article_backup write_articles_tx error
        sqlx::raw_sql(
            "CREATE TRIGGER trg_art_del BEFORE DELETE ON articles
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .write_articles_tx(&[sample_art("a1", "a1")])
            .await
            .is_err());
        assert!(store.restore_article_backup(&art_bkp).await.is_err());
        assert!(store
            .mutate_articles(None, |_| Ok(vec![sample_art("a1", "a1")]))
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_art_del ON articles;")
            .execute(&pool)
            .await
            .unwrap();

        sqlx::raw_sql(
            "CREATE CONSTRAINT TRIGGER trg_art_commit AFTER INSERT ON articles
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .write_articles_tx(&[sample_art("a1", "a1")])
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_art_commit ON articles;")
            .execute(&pool)
            .await
            .unwrap();

        // 3. write_events_backup DELETE / INSERT errors + restore_backup write_events_backup error
        for i in 0..32 {
            sqlx::query("INSERT INTO event_backups (filename, created_at, payload, size_bytes) VALUES ($1, now() - interval '1 day', '{\"venues\":[],\"events\":[]}'::jsonb, 2)")
                .bind(format!("events-2020-01-01T00-00-{i:02}-000Z.json"))
                .execute(&pool)
                .await
                .unwrap();
        }
        sqlx::raw_sql(
            "CREATE TRIGGER trg_eb_del BEFORE DELETE ON event_backups
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.write_events_backup(&ev_snap).await.is_err());
        assert!(store.restore_backup(&ev_bkp).await.is_err());
        assert!(store
            .mutate_events(None, |_| Ok((vec![sample_ev("e1", "e1")], None)))
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_eb_del ON event_backups;")
            .execute(&pool)
            .await
            .unwrap();

        // 4. write_articles_backup INSERT / DELETE errors + restore_article_backup write_articles_backup error
        sqlx::raw_sql(
            "CREATE TRIGGER trg_ab_ins BEFORE INSERT ON article_backups
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.write_articles_backup(&art_snap).await.is_err());
        assert!(store.restore_article_backup(&art_bkp).await.is_err());
        assert!(store
            .mutate_articles(None, |_| Ok(vec![sample_art("a1", "a1")]))
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_ab_ins ON article_backups;")
            .execute(&pool)
            .await
            .unwrap();

        for i in 0..32 {
            sqlx::query("INSERT INTO article_backups (filename, created_at, payload, size_bytes) VALUES ($1, now() - interval '1 day', '{\"articles\":[]}'::jsonb, 2)")
                .bind(format!("articles-2020-01-01T00-00-{i:02}-000Z.json"))
                .execute(&pool)
                .await
                .unwrap();
        }
        sqlx::raw_sql(
            "CREATE TRIGGER trg_ab_del BEFORE DELETE ON article_backups
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.write_articles_backup(&art_snap).await.is_err());
        sqlx::raw_sql("DROP TRIGGER trg_ab_del ON article_backups;")
            .execute(&pool)
            .await
            .unwrap();

        // 5. restore_backup read_events error & restore_article_backup read_articles error
        // Use table rename (superuser-safe, unlike RLS which superusers bypass).
        sqlx::raw_sql("ALTER TABLE events RENAME TO events_bak;")
            .execute(&pool)
            .await
            .unwrap();
        assert!(store.restore_backup(&ev_bkp).await.is_err());
        sqlx::raw_sql("ALTER TABLE events_bak RENAME TO events;")
            .execute(&pool)
            .await
            .unwrap();

        sqlx::raw_sql("ALTER TABLE articles RENAME TO articles_bak;")
            .execute(&pool)
            .await
            .unwrap();
        assert!(store.restore_article_backup(&art_bkp).await.is_err());
        sqlx::raw_sql("ALTER TABLE articles_bak RENAME TO articles;")
            .execute(&pool)
            .await
            .unwrap();

        // 6. upsert_site_text INSERT error (L964) & post-upsert get_site_text error (L969)
        sqlx::raw_sql(
            "CREATE TRIGGER trg_st_ins BEFORE INSERT ON site_texts
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_store_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .upsert_site_text("hero.eyebrow", Some("Fail"), None, None, None)
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_st_ins ON site_texts;")
            .execute(&pool)
            .await
            .unwrap();

        let fail_schema = format!(
            "fail_st_{}",
            &uuid::Uuid::new_v4().simple().to_string()[..12]
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "CREATE SCHEMA {fail_schema};
             CREATE TABLE {fail_schema}.site_texts (x integer);
             CREATE FUNCTION pg_temp.arm_st_select_fail() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN PERFORM set_config('search_path', '{fail_schema}, pg_temp', false); RETURN NEW; END; $$;
             CREATE TRIGGER trg_st_after_ins AFTER INSERT OR UPDATE ON site_texts
             FOR EACH ROW EXECUTE FUNCTION pg_temp.arm_st_select_fail();"
        )))
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .upsert_site_text("hero.eyebrow", Some("ok-insert"), None, None, None)
            .await
            .is_err());
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "SET search_path TO pg_temp;
             DROP TRIGGER trg_st_after_ins ON site_texts;
             DROP FUNCTION pg_temp.arm_st_select_fail();
             DROP SCHEMA {fail_schema} CASCADE;"
        )))
        .execute(&pool)
        .await
        .unwrap();

        // 7. prune_orphaned_uploads read_dir ENOTDIR error (upload_dir is a regular file) + DB errors
        let file_as_dir = root.path().join("not-a-dir");
        std::fs::write(&file_as_dir, b"x").unwrap();
        let bad_dir_store = ContentStore::new(pool.clone(), root.path().to_path_buf(), file_as_dir);
        assert!(bad_dir_store.prune_orphaned_uploads().await.is_err());

        sqlx::raw_sql("DROP TABLE article_backups;")
            .execute(&pool)
            .await
            .unwrap();
        assert!(store.prune_orphaned_uploads().await.is_err());
        sqlx::raw_sql("DROP TABLE event_backups;")
            .execute(&pool)
            .await
            .unwrap();
        assert!(store.prune_orphaned_uploads().await.is_err());
        sqlx::raw_sql("DROP TABLE articles;")
            .execute(&pool)
            .await
            .unwrap();
        assert!(store.prune_orphaned_uploads().await.is_err());

        // 8. Closed pool covers remaining initial .await? paths
        pool.close().await;
        assert!(store.mutate_events(None, ok_empty_events).await.is_err());
        assert!(store
            .mutate_articles(None, ok_empty_articles)
            .await
            .is_err());
        assert!(store.write_events_tx(&[], &[]).await.is_err());
        assert!(store.write_articles_tx(&[]).await.is_err());
        assert!(store.list_backups().await.is_err());
        assert!(store.restore_backup(&ev_bkp).await.is_err());
        assert!(store.restore_article_backup(&art_bkp).await.is_err());
        assert!(store.get_site_text("hero.eyebrow").await.is_err());
        assert!(store
            .upsert_site_text("hero.eyebrow", Some("X"), None, None, None)
            .await
            .is_err());
        assert!(store.reset_site_text("hero.eyebrow").await.is_err());
        assert!(store.prune_orphaned_uploads().await.is_err());
    }
}
