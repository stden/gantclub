//! Automatic Fienta Public Events API synchronization into PostgreSQL with atomic rebuild.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Europe::Tallinn;
use dara_http_client::HttpClientConfig;
use regex::Regex;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex as AsyncMutex;
use tracing::{info, warn};
use url::Url;

use crate::{
    config::MemberEnv,
    models::{
        is_valid_ident, parse_iso_datetime, EventRecord, EventVenue, LocalizedText, MediaImage,
        TicketOffer,
    },
    store::ContentStore,
};

const DEFAULT_FIENTA_ORIGIN: &str = "https://fienta.com";
const DEFAULT_SYNC_INTERVAL_SECS: u64 = 900;
const MIN_SYNC_INTERVAL_SECS: u64 = 60;
const MAX_EVENT_DURATION_DAYS: i64 = 14;
const MAX_PARAGRAPHS: usize = 12;
const MAX_SUMMARY_CHARS: usize = 320;
const MAX_COVER_BYTES: usize = 8 * 1024 * 1024;
const SKIP_TITLE_KEYWORDS: &[&str] = &[
    "donate",
    "vip cub card",
    "vip club card",
    "club card",
    "клубная карта",
    "пожертвован",
    "абонемент",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventTopic {
    Psychology,
    CultureArt,
    BusinessFinance,
    Relationships,
    SocietyClub,
    TravelRelocation,
    PartiesClub,
    TechScience,
    GamesImprov,
}

impl EventTopic {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Psychology => "Психология и саморазвитие",
            Self::CultureArt => "Культура и искусство",
            Self::BusinessFinance => "Бизнес, карьера и финансы",
            Self::Relationships => "Отношения и семья",
            Self::SocietyClub => "Общество и открытые дискуссии",
            Self::TravelRelocation => "Путешествия и релокация",
            Self::PartiesClub => "Вечеринки и клубные встречи",
            Self::TechScience => "Технологии и наука",
            Self::GamesImprov => "Игры и импровизация",
        }
    }
}

static TOPIC_RULES: LazyLock<Vec<(EventTopic, Vec<Regex>)>> = LazyLock::new(|| {
    let compile = |patterns: &[&str]| -> Vec<Regex> {
        patterns
            .iter()
            .map(|p| Regex::new(p).expect("static topic regex"))
            .collect()
    };
    vec![
        (
            EventTopic::PartiesClub,
            compile(&[
                r"\bparty\b",
                r"вечеринк",
                r"halloween",
                r"afterparty",
                r"итоговая встреча",
                r"семейный день",
                r"летний день",
                r"день у моря",
                r"epic fail",
            ]),
        ),
        (
            EventTopic::GamesImprov,
            compile(&[
                r"импровизац",
                r"мафия",
                r"шахмат",
                r"codenames",
                r"жизнь как игра",
            ]),
        ),
        (
            EventTopic::TravelRelocation,
            compile(&[
                r"путешеств",
                r"яхт",
                r"морск",
                r"открой для себя море",
                r"найссаар",
                r"релокац",
                r"новая страна",
                r"южная корея",
            ]),
        ),
        (
            EventTopic::TechScience,
            compile(&[
                r"искусственн\w*\s+интеллект",
                r"нейросет",
                r"\bии\b",
                r"\bai\b",
                r"атомн\w*\s+энергет",
                r"\bастрономи",
                r"зв[её]зд",
                r"нейробиолог",
            ]),
        ),
        (
            EventTopic::BusinessFinance,
            compile(&[
                r"бизнес",
                r"карьер",
                r"рынок труда",
                r"рынке труда",
                r"этот рынок",
                r"гарантирует работу",
                r"финанс",
                r"инвестир",
                r"мошенник",
                r"крипто",
                r"недвижим",
                r"продаж",
                r"маркетинг",
                r"личный бренд",
                r"блогинг",
                r"экономик",
                r"автомобил",
                r"проекты.*реализоват",
                r"telegram-канал",
                r"заработ",
                r"выступления",
            ]),
        ),
        (
            EventTopic::Relationships,
            compile(&[
                r"отношения",
                r"отношений",
                r"отношениях",
                r"рынок любви",
                r"любов",
                r"мужчин",
                r"мужск",
                r"женщин",
                r"знакомств",
                r"семейн",
                r"примирени",
                r"поколени",
                r"реб[её]нок",
                r"притяжен",
                r"этикет",
            ]),
        ),
        (
            EventTopic::CultureArt,
            compile(&[
                r"искусств",
                r"культур",
                r"творчеств",
                r"творческий вечер",
                r"живопис",
                r"gallery",
                r"фотограф",
                r"литератур",
                r"спектакл",
                r"театр",
                r"музык",
                r"танц",
                r"аромат",
                r"духи",
                r"парфюм",
                r"вкуса",
                r"гастрономи",
                r"радио",
                r"обустройств",
                r"короли и игрушки",
                r"kuningad",
                r"две палитры",
                r"татами",
            ]),
        ),
        (
            EventTopic::Psychology,
            compile(&[
                r"психолог",
                r"психосоматик",
                r"психическ",
                r"эмоциональн\w*\s+интеллект",
                r"осознанн",
                r"саморазвит",
                r"кризис",
                r"тревожност",
                r"зависимост",
                r"одиночеств",
                r"счасть",
                r"сила мечты",
                r"мышлени",
                r"сознани",
                r"мозг",
                r"голос.*дыхани",
                r"энергия",
                r"призвани",
                r"дизайн человека",
                r"human design",
                r"перезагрузк",
                r"встреча с собой",
                r"красоты.*теле",
                r"гармоничн",
                r"ушедшие поезда",
                r"эффективност",
                r"правда или ложь",
                r"спортсообществ",
                r"стрельб",
                r"последний раунд",
            ]),
        ),
        (
            EventTopic::SocietyClub,
            compile(&[
                r"политич",
                r"геополитик",
                r"школ",
                r"образован",
                r"религ",
                r"журналистик",
                r"английский язык",
                r"живые истории",
                r"обычные истории",
                r"дискуссионн",
            ]),
        ),
    ]
});

fn has_cyrillic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
}

/// Classify a Fienta event into one of the unified GANT Club discussion topics.
#[must_use]
pub fn classify_event_topic(
    title: &str,
    description: &str,
    fienta_categories: &[String],
) -> EventTopic {
    let t = title.to_lowercase();
    for (topic, patterns) in TOPIC_RULES.iter() {
        if patterns.iter().any(|re| re.is_match(&t)) {
            return *topic;
        }
    }
    let d = description.to_lowercase();
    for (topic, patterns) in TOPIC_RULES.iter() {
        if *topic == EventTopic::SocietyClub {
            continue;
        }
        if patterns.iter().any(|re| re.is_match(&d)) {
            return *topic;
        }
    }
    for cat in fienta_categories {
        match cat.trim().to_ascii_lowercase().as_str() {
            "music" | "party" => return EventTopic::PartiesClub,
            "theatre" | "art" | "culture" => return EventTopic::CultureArt,
            "business" => return EventTopic::BusinessFinance,
            "psychology" | "spirituality" => return EventTopic::Psychology,
            _ => {}
        }
    }
    EventTopic::SocietyClub
}

static FIENTA_URL_SLUG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^/(?:(?:ru|et|en)/)?([a-z0-9][a-z0-9_-]*)/?$").expect("static fienta slug regex")
});
static PRICE_NUM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+(?:[.,]\d{1,2})?)").expect("static price regex"));
static BLOCK_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("p, li, h1, h2, h3, h4, h5, h6").expect("static selector"));
static LEGAL_ENTITY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i:\b(?:registrikood|reg\.?\s*(?:nr|kood|code)|kmkr(?:\s*nr)?)[:.\s-]*[A-Z0-9-]{4,16}\b)",
        r"|(?i:\bIBAN[:.\s-]*[A-Z]{2}\d{10,30}\b)",
        r"|\bEE\d{18}\b",
        r"|(?i:\b(?:osaühing|mittetulundusühing|aktsiaselts|sihtasutus|täisühing|usaldusühing)\b)",
        r"|(?i:\b(?:OÜ|MTÜ|FIE|SIA|UAB|LLC|GmbH|ООО|ОАО|ЗАО|ПАО|АНО|ТОО|ОЮ|МТЮ)\b)",
        r"|\b(?:AS|SA|TÜ|UÜ|Oy|OY|AB|AG|BV|Ltd\.?|LTD\.?|Inc\.?|INC\.?|Corp\.?|CORP\.?|НКО|ИП)\b",
    ))
    .expect("static legal entity regex")
});
static SPACE_BEFORE_PUNCT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+([,.;:!?])").expect("static punct space regex"));

static DUP_PUNCT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([,;:])\s*([,.;:!?])").expect("static dup punct regex"));

/// Remove Estonian, EU, and Russian legal entity suffixes, registration codes, and IBANs.
#[must_use]
pub fn strip_legal_entities(raw: &str) -> String {
    let cleaned = LEGAL_ENTITY_RE.replace_all(raw, "");
    let mut collapsed = String::with_capacity(cleaned.len());
    for word in cleaned.split_whitespace() {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }
    let no_space = SPACE_BEFORE_PUNCT_RE.replace_all(&collapsed, "$1");
    DUP_PUNCT_RE
        .replace_all(&no_space, "$2")
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':'))
        .to_string()
}

fn is_sales_ended(item: &MergedFientaEvent) -> bool {
    item.sale_status.eq_ignore_ascii_case("salesended")
        || item.sale_status.eq_ignore_ascii_case("sales_ended")
        || item.sale_status.eq_ignore_ascii_case("sales-ended")
}

#[derive(Debug, Clone)]
pub struct FientaSyncConfig {
    pub organizer_id: i64,
    pub interval_secs: u64,
    pub exclude_ids: HashSet<i64>,
    pub api_origin: String,
    pub api_key: Option<String>,
}

impl FientaSyncConfig {
    #[must_use]
    pub fn from_env(env: &MemberEnv) -> Option<Self> {
        let organizer_id = env
            .get("FIENTA_ORGANIZER_ID")
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|&id| id > 0)?;
        let interval_secs = match env
            .get("FIENTA_SYNC_INTERVAL_SECS")
            .and_then(|v| v.parse::<u64>().ok())
        {
            Some(0) => 0,
            Some(n) => n.max(MIN_SYNC_INTERVAL_SECS),
            None => DEFAULT_SYNC_INTERVAL_SECS,
        };
        let mut exclude_ids = HashSet::new();
        if let Some(card_id) = env
            .get("FIENTA_EVENT_ID")
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|&id| id > 0)
        {
            exclude_ids.insert(card_id);
        }
        if let Some(raw) = env.get("FIENTA_SYNC_EXCLUDE_IDS") {
            for part in raw.split(',') {
                if let Ok(id) = part.trim().parse::<i64>() {
                    if id > 0 {
                        exclude_ids.insert(id);
                    }
                }
            }
        }
        let api_origin = env
            .get("FIENTA_SYNC_ORIGIN")
            .map(|v| v.trim_end_matches('/').to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_FIENTA_ORIGIN.to_string());
        Some(Self {
            organizer_id,
            interval_secs,
            exclude_ids,
            api_origin,
            api_key: env.get("FIENTA_API_KEY"),
        })
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FientaSyncStatus {
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organizer_id: Option<i64>,
    pub interval_secs: u64,
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_run_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_success_at: Option<String>,
    pub last_changed: bool,
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
    pub total_fetched: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FientaSyncReport {
    pub changed: bool,
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
    pub total_fetched: usize,
    pub added_slugs: Vec<String>,
    pub updated_slugs: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct PublicEventsResponse {
    #[serde(default)]
    events: Vec<RawFientaEvent>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawFientaEvent {
    id: i64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    starts_at: Option<String>,
    #[serde(default)]
    starts_at_utc: Option<String>,
    #[serde(default)]
    ends_at: Option<String>,
    #[serde(default)]
    ends_at_utc: Option<String>,
    #[serde(default)]
    event_status: Option<String>,
    #[serde(default)]
    sale_status: Option<String>,
    #[serde(default)]
    attendance_mode: Option<String>,
    #[serde(default)]
    venue: Option<String>,
    #[serde(default)]
    address: Option<String>,
    #[serde(default)]
    address_postal_code: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    buy_tickets_url: Option<String>,
    #[serde(default)]
    image_url: Option<String>,
    #[serde(default)]
    series_id: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    price_from_string: Option<String>,
}

#[derive(Debug, Clone)]
struct MergedFientaEvent {
    id: i64,
    series_id: Option<String>,
    start_iso: String,
    end_iso: Option<String>,
    event_status: String,
    sale_status: String,
    attendance_mode: Option<String>,
    venue: Option<String>,
    address: Option<String>,
    postal_code: Option<String>,
    categories: Vec<String>,
    title: LocalizedText,
    description_html: LocalizedText,
    url: String,
    url_ru: Option<String>,
    image_url: Option<String>,
    price_raw: Option<String>,
}

#[derive(Debug)]
pub enum FientaSyncError {
    Disabled,
    Fetch(String),
    Store(String),
}

impl std::fmt::Display for FientaSyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disabled => write!(f, "Fienta sync is not configured (set FIENTA_ORGANIZER_ID)"),
            Self::Fetch(msg) => write!(f, "Fienta fetch error: {msg}"),
            Self::Store(msg) => write!(f, "Store error during Fienta sync: {msg}"),
        }
    }
}

impl std::error::Error for FientaSyncError {}

#[derive(Clone)]
pub struct FientaSyncService {
    config: Option<FientaSyncConfig>,
    store: ContentStore,
    http: reqwest::Client,
    lock: Arc<AsyncMutex<()>>,
    status: Arc<Mutex<FientaSyncStatus>>,
}

impl FientaSyncService {
    #[must_use]
    pub fn from_env(env: &MemberEnv, store: ContentStore) -> Self {
        let config = FientaSyncConfig::from_env(env);
        let status = FientaSyncStatus {
            enabled: config.is_some(),
            organizer_id: config.as_ref().map(|c| c.organizer_id),
            interval_secs: config.as_ref().map_or(0, |c| c.interval_secs),
            ..FientaSyncStatus::default()
        };
        let http = HttpClientConfig::new()
            .with_timeout(Duration::from_secs(15))
            .with_user_agent("gantclub-backend/0.1")
            .build_client()
            .unwrap_or_default();
        Self {
            config,
            store,
            http,
            lock: Arc::new(AsyncMutex::new(())),
            status: Arc::new(Mutex::new(status)),
        }
    }

    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.config.is_some()
    }

    #[must_use]
    pub fn status(&self) -> FientaSyncStatus {
        self.status.lock().expect("fienta sync status lock").clone()
    }

    /// Spawn the periodic background synchronization task when enabled with a positive interval.
    pub fn spawn_background(&self) -> Option<tokio::task::JoinHandle<()>> {
        self.spawn_background_with_delay(Duration::from_secs(10))
    }

    /// Spawn the periodic background synchronization task with a custom initial delay.
    pub fn spawn_background_with_delay(
        &self,
        initial_delay: Duration,
    ) -> Option<tokio::task::JoinHandle<()>> {
        let cfg = self.config.as_ref()?;
        if cfg.interval_secs == 0 {
            return None;
        }
        let interval_secs = cfg.interval_secs;
        let organizer_id = cfg.organizer_id;
        let svc = self.clone();
        Some(tokio::spawn(run_background_loop(
            svc,
            organizer_id,
            interval_secs,
            initial_delay,
        )))
    }

    pub async fn sync_now(&self) -> Result<FientaSyncReport, FientaSyncError> {
        let Some(cfg) = self.config.clone() else {
            return Err(FientaSyncError::Disabled);
        };
        let _guard = self.lock.lock().await;
        let started = Utc::now().to_rfc3339();
        {
            let mut st = self.status.lock().expect("fienta sync status lock");
            st.running = true;
            st.last_run_at = Some(started);
        }

        let res = self.run_sync(&cfg).await;
        let finished = Utc::now().to_rfc3339();
        let mut st = self.status.lock().expect("fienta sync status lock");
        st.running = false;
        match &res {
            Ok(report) => {
                st.last_success_at = Some(finished);
                st.last_changed = report.changed;
                st.added = report.added;
                st.updated = report.updated;
                st.skipped = report.skipped;
                st.total_fetched = report.total_fetched;
                st.last_error = None;
            }
            Err(err) => {
                st.last_error = Some(err.to_string());
            }
        }
        res
    }

    async fn run_sync(&self, cfg: &FientaSyncConfig) -> Result<FientaSyncReport, FientaSyncError> {
        let (ru_res, et_res, en_res) = tokio::join!(
            fetch_locale_events(&self.http, cfg, "ru"),
            fetch_locale_events(&self.http, cfg, "et"),
            fetch_locale_events(&self.http, cfg, "en"),
        );
        let ru_events = ru_res?;
        let et_events = et_res.unwrap_or_else(|err| {
            warn!(error = %err, "Fienta ET locale fetch skipped");
            Vec::new()
        });
        let en_events = en_res.unwrap_or_else(|err| {
            warn!(error = %err, "Fienta EN locale fetch skipped");
            Vec::new()
        });

        let total_fetched = ru_events.len();
        let merged = merge_localized_events(ru_events, et_events, en_events);

        let current = self
            .store
            .read_events()
            .await
            .map_err(|e| FientaSyncError::Store(e.to_string()))?;

        let mut next_events = current.events.clone();
        let mut used_slugs: HashSet<String> = next_events.iter().map(|e| e.slug.clone()).collect();
        let mut added_slugs = Vec::new();
        let mut updated_slugs = Vec::new();
        let mut skipped = 0usize;

        for item in merged {
            if should_skip_fienta_event(&item, &cfg.exclude_ids) {
                skipped += 1;
                continue;
            }

            if let Some(idx) = find_matching_event_index(&next_events, &item) {
                let mut candidate = next_events[idx].clone();
                let mut ev_changed = merge_existing_event(&mut candidate, &item);
                if candidate.image.is_none() && !is_sales_ended(&item) {
                    if let Some(img_url) = item.image_url.as_deref() {
                        if let Some(media) = download_cover_image(
                            &self.http,
                            &self.store,
                            img_url,
                            &candidate.slug,
                            &cfg.api_origin,
                            &candidate.title.localize("ru"),
                        )
                        .await
                        {
                            candidate.image = Some(media);
                            ev_changed = true;
                        }
                    }
                }
                if ev_changed && candidate != next_events[idx] {
                    updated_slugs.push(candidate.slug.clone());
                    next_events[idx] = candidate;
                }
            } else {
                let slug = build_safe_slug(item.series_id.as_deref(), item.id, &used_slugs);
                used_slugs.insert(slug.clone());
                let title_ru = item.title.localize("ru");
                let cover = if is_sales_ended(&item) {
                    None
                } else {
                    match item.image_url.as_deref() {
                        Some(img_url) => {
                            download_cover_image(
                                &self.http,
                                &self.store,
                                img_url,
                                &slug,
                                &cfg.api_origin,
                                &title_ru,
                            )
                            .await
                        }
                        None => None,
                    }
                };
                let created = build_new_event(&item, &slug, &current.venues, cover);
                added_slugs.push(created.slug.clone());
                next_events.push(created);
            }
        }

        let changed = !added_slugs.is_empty() || !updated_slugs.is_empty();
        if changed {
            next_events.sort_by(|a, b| a.start_date.cmp(&b.start_date));
            let snapshot_events = next_events.clone();
            self.store
                .mutate_events(None, move |_cur| Ok((snapshot_events, None)))
                .await
                .map_err(|e| FientaSyncError::Store(e.to_string()))?;
        }

        Ok(FientaSyncReport {
            changed,
            added: added_slugs.len(),
            updated: updated_slugs.len(),
            skipped,
            total_fetched,
            added_slugs,
            updated_slugs,
        })
    }
}

async fn fetch_locale_events(
    http: &reqwest::Client,
    cfg: &FientaSyncConfig,
    locale: &str,
) -> Result<Vec<RawFientaEvent>, FientaSyncError> {
    if let Some(key) = cfg.api_key.as_deref() {
        let org_url = format!(
            "{}/api/v1/organizers/{}/events?locale={locale}",
            cfg.api_origin, cfg.organizer_id
        );
        let res = http
            .get(&org_url)
            .header("accept", "application/json")
            .bearer_auth(key)
            .send()
            .await
            .map_err(|e| FientaSyncError::Fetch(e.to_string()))?;
        if res.status().is_success() {
            let payload: PublicEventsResponse = res
                .json()
                .await
                .map_err(|e| FientaSyncError::Fetch(e.to_string()))?;
            return Ok(payload.events);
        }
        let code = res.status().as_u16();
        if !matches!(code, 401 | 403 | 404) {
            return Err(FientaSyncError::Fetch(format!(
                "HTTP {} for organizer events locale {locale}",
                res.status()
            )));
        }
    }

    let url = format!(
        "{}/api/v1/public/events?organizer={}&locale={locale}",
        cfg.api_origin, cfg.organizer_id
    );
    let mut req = http.get(&url).header("accept", "application/json");
    if let Some(key) = cfg.api_key.as_deref() {
        req = req.bearer_auth(key);
    }
    let res = req
        .send()
        .await
        .map_err(|e| FientaSyncError::Fetch(e.to_string()))?;
    if !res.status().is_success() {
        return Err(FientaSyncError::Fetch(format!(
            "HTTP {} for locale {locale}",
            res.status()
        )));
    }
    let payload: PublicEventsResponse = res
        .json()
        .await
        .map_err(|e| FientaSyncError::Fetch(e.to_string()))?;
    Ok(payload.events)
}

fn merge_localized_events(
    ru_events: Vec<RawFientaEvent>,
    et_events: Vec<RawFientaEvent>,
    en_events: Vec<RawFientaEvent>,
) -> Vec<MergedFientaEvent> {
    let et_by_id: HashMap<i64, RawFientaEvent> = et_events.into_iter().map(|e| (e.id, e)).collect();
    let en_by_id: HashMap<i64, RawFientaEvent> = en_events.into_iter().map(|e| (e.id, e)).collect();

    let mut out = Vec::with_capacity(ru_events.len());
    for ru in ru_events {
        let Some(start_iso) =
            parse_fienta_datetime_tallinn(ru.starts_at_utc.as_deref(), ru.starts_at.as_deref())
        else {
            continue;
        };
        let end_iso =
            parse_fienta_datetime_tallinn(ru.ends_at_utc.as_deref(), ru.ends_at.as_deref()).filter(
                |end| {
                    parse_iso_datetime(&start_iso)
                        .zip(parse_iso_datetime(end))
                        .is_some_and(|(s, e)| e > s)
                },
            );
        let et = et_by_id.get(&ru.id);
        let en = en_by_id.get(&ru.id);
        let mut ru_title = clean_non_empty(Some(ru.title));
        let mut ru_desc = clean_non_empty(ru.description);
        let et_title = et.and_then(|e| clean_non_empty(Some(e.title.clone())));
        let et_desc = et.and_then(|e| clean_non_empty(e.description.clone()));
        if let Some(ref et_t) = et_title {
            let ru_t = ru_title.as_deref().unwrap_or_default();
            let is_stale_clone =
                ru_t.to_lowercase().contains("голос, энергия, дыхание") || !has_cyrillic(ru_t);
            if is_stale_clone && has_cyrillic(et_t) && et_t != ru_t {
                ru_title = Some(et_t.clone());
                if et_desc.is_some() {
                    ru_desc = et_desc.clone();
                }
            }
        }
        let url_ru = clean_non_empty(Some(ru.url.clone()));
        let buy_url = clean_non_empty(ru.buy_tickets_url.clone())
            .or_else(|| url_ru.clone())
            .unwrap_or_default();
        if buy_url.is_empty() {
            continue;
        }
        out.push(MergedFientaEvent {
            id: ru.id,
            series_id: clean_non_empty(ru.series_id),
            start_iso,
            end_iso,
            event_status: ru
                .event_status
                .unwrap_or_else(|| "scheduled".to_string())
                .to_lowercase(),
            sale_status: ru
                .sale_status
                .unwrap_or_else(|| "onSale".to_string())
                .to_lowercase(),
            attendance_mode: clean_non_empty(ru.attendance_mode),
            venue: clean_non_empty(ru.venue),
            address: clean_non_empty(ru.address),
            postal_code: clean_non_empty(ru.address_postal_code),
            categories: ru.categories,
            title: LocalizedText {
                ru: ru_title,
                et: et_title,
                en: en.and_then(|e| clean_non_empty(Some(e.title.clone()))),
                uk: None,
            },
            description_html: LocalizedText {
                ru: ru_desc,
                et: et_desc,
                en: en.and_then(|e| clean_non_empty(e.description.clone())),
                uk: None,
            },
            url: buy_url,
            url_ru,
            image_url: clean_non_empty(ru.image_url),
            price_raw: clean_non_empty(ru.price_from_string),
        });
    }
    out
}

fn clean_non_empty(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim().to_string();
        (!trimmed.is_empty()).then_some(trimmed)
    })
}

fn should_skip_fienta_event(item: &MergedFientaEvent, exclude_ids: &HashSet<i64>) -> bool {
    if exclude_ids.contains(&item.id) {
        return true;
    }
    for title in [&item.title.ru, &item.title.et, &item.title.en]
        .into_iter()
        .flatten()
    {
        let lower = title.to_lowercase();
        if SKIP_TITLE_KEYWORDS.iter().any(|kw| lower.contains(kw)) {
            return true;
        }
    }
    if !is_sales_ended(item) {
        if let (Some(start), Some(end)) = (
            parse_iso_datetime(&item.start_iso),
            item.end_iso.as_deref().and_then(parse_iso_datetime),
        ) {
            if (end - start).num_days() > MAX_EVENT_DURATION_DAYS {
                return true;
            }
        }
    }
    false
}

async fn run_background_loop(
    svc: FientaSyncService,
    organizer_id: i64,
    interval_secs: u64,
    initial_delay: Duration,
) {
    tokio::time::sleep(initial_delay).await;
    let startup = format!("organizer_id={organizer_id} interval_secs={interval_secs}");
    info!(%startup, "Fienta sync started");
    let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        match svc.sync_now().await {
            Ok(report) => {
                let summary = format!(
                    "changed={} added={} updated={} skipped={} total={}",
                    report.changed,
                    report.added,
                    report.updated,
                    report.skipped,
                    report.total_fetched
                );
                info!(%summary, "Fienta sync completed");
            }
            Err(err) => warn!(error = %err, "Fienta sync failed"),
        }
    }
}

fn find_matching_event_index(events: &[EventRecord], item: &MergedFientaEvent) -> Option<usize> {
    let fienta_id = format!("fienta-{}", item.id);
    if let Some(idx) = events.iter().position(|e| e.id == fienta_id) {
        return Some(idx);
    }
    let item_slug_key = fienta_url_slug_key(&item.url)
        .or_else(|| item.url_ru.as_deref().and_then(fienta_url_slug_key));
    if let Some(ref key) = item_slug_key {
        if let Some(idx) = events.iter().position(|e| {
            e.source_url
                .as_deref()
                .and_then(fienta_url_slug_key)
                .as_deref()
                == Some(key.as_str())
                || e.offers
                    .as_deref()
                    .into_iter()
                    .flatten()
                    .any(|o| fienta_url_slug_key(&o.url).as_deref() == Some(key.as_str()))
        }) {
            return Some(idx);
        }
    }
    let fi_marker = format!("/fi-{}", item.id);
    let item_start = parse_iso_datetime(&item.start_iso);
    if let Some(idx) = events.iter().position(|e| {
        if e.id.starts_with("fienta-") {
            return false;
        }
        let fi_match = e
            .source_url
            .as_deref()
            .is_some_and(|u| u.contains(&fi_marker));
        let start_match = match (item_start, parse_iso_datetime(&e.start_date)) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        };
        fi_match || start_match
    }) {
        return Some(idx);
    }
    if !is_sales_ended(item) {
        if let Some(ref series) = item.series_id {
            if series != "vecher-kluba-gant" {
                let normalized = sanitize_slug_raw(series);
                if let Some(idx) = events.iter().position(|e| e.slug == normalized) {
                    return Some(idx);
                }
            }
        }
    }
    None
}

fn merge_existing_event(ev: &mut EventRecord, item: &MergedFientaEvent) -> bool {
    let mut changed = false;

    if !(ev.status == "completed" && is_sales_ended(item)) {
        let next_offers = (!is_sales_ended(item))
            .then(|| build_ticket_offer(item))
            .flatten()
            .map(|offer| vec![offer]);
        if ev.offers != next_offers {
            ev.offers = next_offers;
            changed = true;
        }
    }

    if ev.source_url.is_none() {
        ev.source_url = Some(item.url_ru.clone().unwrap_or_else(|| item.url.clone()));
        changed = true;
    }

    if ev.title.en.is_none() {
        if let Some(en_title) = item
            .title
            .en
            .as_deref()
            .map(strip_legal_entities)
            .filter(|s| !s.is_empty())
        {
            ev.title.en = Some(en_title);
            changed = true;
        }
    }
    if ev.title.et.is_none() {
        if let Some(et_title) = item
            .title
            .et
            .as_deref()
            .map(strip_legal_entities)
            .filter(|s| !s.is_empty())
        {
            ev.title.et = Some(et_title);
            changed = true;
        }
    }

    if ev.description.en.is_none() {
        if let Some(html) = item.description_html.en.as_deref() {
            let paras = html_to_paragraphs(html);
            let fallback = strip_legal_entities(&item.title.localize("en"));
            let summary = summarize_paragraphs(&paras, &fallback);
            if !summary.is_empty() {
                ev.description.en = Some(summary);
                changed = true;
            }
        }
    }
    if ev.description.et.is_none() {
        if let Some(html) = item.description_html.et.as_deref() {
            let paras = html_to_paragraphs(html);
            let fallback = strip_legal_entities(&item.title.localize("et"));
            let summary = summarize_paragraphs(&paras, &fallback);
            if !summary.is_empty() {
                ev.description.et = Some(summary);
                changed = true;
            }
        }
    }

    let start_changed = match (
        parse_iso_datetime(&ev.start_date),
        parse_iso_datetime(&item.start_iso),
    ) {
        (Some(cur), Some(next)) => cur != next,
        _ => ev.start_date != item.start_iso,
    };

    if start_changed {
        ev.previous_start_date = Some(ev.start_date.clone());
        ev.start_date = item.start_iso.clone();
        if let Some(ref end) = item.end_iso {
            ev.end_date = Some(end.clone());
        }
        ev.status = match item.event_status.as_str() {
            "cancelled" | "canceled" => "cancelled".to_string(),
            "postponed" => "postponed".to_string(),
            _ => "rescheduled".to_string(),
        };
        changed = true;
    } else if matches!(
        item.event_status.as_str(),
        "cancelled" | "canceled" | "postponed"
    ) {
        let next_status = if item.event_status == "postponed" {
            "postponed"
        } else {
            "cancelled"
        };
        if ev.status != next_status {
            ev.status = next_status.to_string();
            changed = true;
        }
    }

    changed
}

fn build_new_event(
    item: &MergedFientaEvent,
    slug: &str,
    known_venues: &[EventVenue],
    image: Option<MediaImage>,
) -> EventRecord {
    let ru_title = strip_legal_entities(&item.title.localize("ru"));
    let ru_paras = item
        .description_html
        .ru
        .as_deref()
        .map(html_to_paragraphs)
        .unwrap_or_default();
    let ru_desc = summarize_paragraphs(&ru_paras, &ru_title);
    let en_desc = item.description_html.en.as_deref().map(|html| {
        let paras = html_to_paragraphs(html);
        summarize_paragraphs(&paras, &strip_legal_entities(&item.title.localize("en")))
    });
    let et_desc = item.description_html.et.as_deref().map(|html| {
        let paras = html_to_paragraphs(html);
        summarize_paragraphs(&paras, &strip_legal_entities(&item.title.localize("et")))
    });
    let (venue, format) = map_fienta_venue(
        item.attendance_mode.as_deref(),
        item.venue.as_deref(),
        item.address.as_deref(),
        item.postal_code.as_deref(),
        known_venues,
    );
    let is_past_start = parse_iso_datetime(&item.start_iso)
        .is_some_and(|dt| dt < Utc::now() - chrono::Duration::hours(24));
    let ended = is_sales_ended(item) || is_past_start;
    let status = match item.event_status.as_str() {
        "cancelled" | "canceled" => "cancelled".to_string(),
        "postponed" => "postponed".to_string(),
        _ if ended => "completed".to_string(),
        _ => "scheduled".to_string(),
    };

    let safe_end_date = item.end_iso.clone().filter(|end| {
        match (parse_iso_datetime(&item.start_iso), parse_iso_datetime(end)) {
            (Some(s), Some(e)) => (e - s).num_days() <= 7,
            _ => true,
        }
    });

    EventRecord {
        id: format!("fienta-{}", item.id),
        slug: slug.to_string(),
        start_date: item.start_iso.clone(),
        status,
        category: classify_event_topic(&ru_title, &ru_desc, &item.categories)
            .as_str()
            .to_string(),
        title: LocalizedText {
            ru: Some(ru_title),
            et: item
                .title
                .et
                .as_deref()
                .map(strip_legal_entities)
                .filter(|s| !s.is_empty()),
            en: item
                .title
                .en
                .as_deref()
                .map(strip_legal_entities)
                .filter(|s| !s.is_empty()),
            uk: None,
        },
        description: LocalizedText {
            ru: Some(ru_desc),
            et: et_desc.filter(|s| !s.is_empty()),
            en: en_desc.filter(|s| !s.is_empty()),
            uk: None,
        },
        end_date: safe_end_date,
        previous_start_date: None,
        paragraphs: (!ru_paras.is_empty()).then_some(ru_paras),
        topics_title: None,
        topics: None,
        topic_sections: None,
        audience_title: None,
        audience: None,
        key_question: None,
        closing_note: None,
        format,
        registration_url: None,
        registration_note: None,
        venue,
        speakers: None,
        languages: None,
        offers: (!ended)
            .then(|| build_ticket_offer(item))
            .flatten()
            .map(|offer| vec![offer]),
        ticket_note: None,
        source_url: Some(item.url_ru.clone().unwrap_or_else(|| item.url.clone())),
        image,
        gallery: None,
    }
}

fn build_ticket_offer(item: &MergedFientaEvent) -> Option<TicketOffer> {
    let price = match item.price_raw.as_deref() {
        Some(raw) => parse_fienta_price(Some(raw))?,
        None => 0.0,
    };
    let availability = match item.sale_status.as_str() {
        "soldout" | "sold_out" | "sold-out" => Some("sold-out".to_string()),
        "onsale" | "on_sale" | "on-sale" => Some("available".to_string()),
        _ => None,
    };
    Some(TicketOffer {
        price,
        currency: "EUR".to_string(),
        url: item.url.clone(),
        availability,
    })
}

/// Convert a Fienta UTC or Tallinn-local timestamp string into `Europe/Tallinn` RFC3339.
#[must_use]
pub fn parse_fienta_datetime_tallinn(utc: Option<&str>, local: Option<&str>) -> Option<String> {
    if let Some(raw) = utc.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
            return Some(
                dt.with_timezone(&Tallinn)
                    .format("%Y-%m-%dT%H:%M:%S%:z")
                    .to_string(),
            );
        }
    }
    let raw = local.map(str::trim).filter(|s| !s.is_empty())?;
    let naive = NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S"))
        .ok()?;
    let dt = Tallinn
        .from_local_datetime(&naive)
        .single()
        .or_else(|| Tallinn.from_local_datetime(&naive).earliest())?;
    Some(dt.format("%Y-%m-%dT%H:%M:%S%:z").to_string())
}

/// Extract clean, deduplicated text paragraphs from Fienta HTML descriptions.
#[must_use]
pub fn html_to_paragraphs(html: &str) -> Vec<String> {
    let doc = Html::parse_fragment(html);
    let mut out = Vec::with_capacity(8);
    let mut seen = HashSet::with_capacity(8);
    let mut raw = String::new();
    for node in doc.select(&BLOCK_SELECTOR) {
        raw.clear();
        for part in node.text() {
            if !raw.is_empty() {
                raw.push(' ');
            }
            raw.push_str(part);
        }
        let text = strip_legal_entities(&raw);
        if text.is_empty() || !seen.insert(text.clone()) {
            continue;
        }
        out.push(text);
        if out.len() >= MAX_PARAGRAPHS {
            break;
        }
    }
    out
}

/// Summarize event paragraphs into a concise card description.
#[must_use]
pub fn summarize_paragraphs(paragraphs: &[String], fallback_title: &str) -> String {
    let mut summary = String::new();
    for para in paragraphs {
        if para.chars().count() < 12 {
            continue;
        }
        if !summary.is_empty() {
            summary.push(' ');
        }
        summary.push_str(para);
        if summary.chars().count() >= 180 {
            break;
        }
    }
    if summary.is_empty() {
        return fallback_title.trim().to_string();
    }
    if summary.chars().count() <= MAX_SUMMARY_CHARS {
        return summary;
    }
    let truncated: String = summary.chars().take(MAX_SUMMARY_CHARS - 1).collect();
    if let Some(pos) = truncated.rfind(' ') {
        format!("{}…", truncated[..pos].trim_end())
    } else {
        format!("{truncated}…")
    }
}

/// Parse Fienta localized `price_from_string` values into EUR.
#[must_use]
pub fn parse_fienta_price(raw: Option<&str>) -> Option<f64> {
    let text = raw?.trim();
    if text.is_empty() {
        return None;
    }
    let lower = text.to_lowercase();
    if lower.contains("free") || lower.contains("tasuta") || lower.contains("бесплат") {
        return Some(0.0);
    }
    let cap = PRICE_NUM_RE.captures(text)?;
    let normalized = cap[1].replace(',', ".");
    let val = normalized.parse::<f64>().ok()?;
    (val.is_finite() && val >= 0.0).then_some(val)
}

/// Map Fienta category slugs into GANT Club Russian display categories.
#[must_use]
pub fn map_fienta_category(categories: &[String]) -> String {
    for cat in categories {
        match cat.trim().to_ascii_lowercase().as_str() {
            "music" | "party" => return "Вечеринка".to_string(),
            "theatre" | "art" | "culture" => return "Культура".to_string(),
            "business" => return "Бизнес".to_string(),
            "psychology" | "spirituality" => return "Психология".to_string(),
            _ => {}
        }
    }
    "Дискуссия".to_string()
}

/// Normalize any localized Fienta event URL to its bare slug key.
#[must_use]
pub fn fienta_url_slug_key(raw: &str) -> Option<String> {
    let url = Url::parse(raw.trim()).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    if host != "fienta.com" && host != "www.fienta.com" {
        return None;
    }
    let caps = FIENTA_URL_SLUG_RE.captures(url.path())?;
    Some(caps[1].to_ascii_lowercase())
}

fn sanitize_slug_raw(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = true;
    for c in raw.trim().to_ascii_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').chars().take(60).collect()
}

fn is_broken_fienta_slug(slug: &str) -> bool {
    slug.starts_with("http") || slug.contains("fientacom")
}

/// Build a unique, valid GANT Club slug from a Fienta `series_id` or numeric event ID.
#[must_use]
pub fn build_safe_slug(series_id: Option<&str>, fienta_id: i64, used: &HashSet<String>) -> String {
    let candidate = series_id
        .map(sanitize_slug_raw)
        .filter(|s| is_valid_ident(s) && !is_broken_fienta_slug(s))
        .unwrap_or_else(|| format!("event-{fienta_id}"));
    if !used.contains(&candidate) {
        return candidate;
    }
    let fallback = format!("{candidate}-{fienta_id}");
    if is_valid_ident(&fallback) && !used.contains(&fallback) {
        return fallback;
    }
    format!("event-{fienta_id}")
}

/// Map Fienta attendance mode and address fields to `EventVenue` and optional `format`.
#[must_use]
pub fn map_fienta_venue(
    attendance_mode: Option<&str>,
    venue_name: Option<&str>,
    address: Option<&str>,
    postal_code: Option<&str>,
    known_venues: &[EventVenue],
) -> (Option<EventVenue>, Option<String>) {
    if matches!(
        attendance_mode.map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("online")
    ) {
        return (None, Some("Онлайн".to_string()));
    }
    let clean_name = venue_name
        .map(strip_legal_entities)
        .filter(|s| !s.is_empty());
    let name = clean_name.as_deref();
    let addr = address.map(str::trim).filter(|s| !s.is_empty());
    if name.is_none() && addr.is_none() {
        return (None, None);
    }
    let lower_name = name.map(str::to_lowercase);
    if let Some(ref target) = lower_name {
        if let Some(matched) = known_venues.iter().find(|v| {
            v.name
                .as_deref()
                .is_some_and(|n| n.to_lowercase() == *target)
        }) {
            return (Some(matched.clone()), None);
        }
    }
    let street = addr.or(name).map(String::from);
    (
        Some(EventVenue {
            name: name.map(String::from),
            street_address: street,
            postal_code: postal_code
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from),
            district: None,
            lat: None,
            lon: None,
        }),
        None,
    )
}

fn is_allowed_image_url(raw: &str, api_origin: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    let origin = url.origin().ascii_serialization();
    if origin == api_origin {
        return true;
    }
    url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case("fienta.com"))
}

fn detect_image_ext(content_type: Option<&str>, url: &str) -> &'static str {
    if let Some(ct) = content_type.map(str::to_ascii_lowercase) {
        if ct.contains("png") {
            return "png";
        }
        if ct.contains("webp") {
            return "webp";
        }
        if ct.contains("avif") {
            return "avif";
        }
        if ct.contains("jpeg") || ct.contains("jpg") {
            return "jpeg";
        }
    }
    let lower = url.to_ascii_lowercase();
    if lower.contains(".png") {
        "png"
    } else if lower.contains(".webp") {
        "webp"
    } else {
        "jpeg"
    }
}

async fn download_cover_image(
    http: &reqwest::Client,
    store: &ContentStore,
    image_url: &str,
    slug: &str,
    api_origin: &str,
    alt_text: &str,
) -> Option<MediaImage> {
    if !is_allowed_image_url(image_url, api_origin) {
        warn!(url = image_url, "Skipping disallowed Fienta cover URL");
        return None;
    }
    let res = match http.get(image_url).send().await {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            warn!(status = %r.status(), url = image_url, "Fienta cover download failed");
            return None;
        }
        Err(err) => {
            warn!(error = %err, url = image_url, "Fienta cover download error");
            return None;
        }
    };
    let ct = res
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let bytes = match res.bytes().await {
        Ok(b) if !b.is_empty() && b.len() <= MAX_COVER_BYTES => b,
        _ => return None,
    };
    let ext = detect_image_ext(ct.as_deref(), image_url);
    match store.save_image_bytes(&bytes, ext, Some(slug)).await {
        Ok(uploaded) => Some(MediaImage {
            url: uploaded.url,
            alt: alt_text.trim().to_string(),
            width: uploaded.width,
            height: uploaded.height,
        }),
        Err(err) => {
            warn!(error = %err, slug, "Failed to optimize Fienta cover image");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datetime_converts_utc_and_local_to_tallinn_offset() {
        assert_eq!(
            parse_fienta_datetime_tallinn(Some("2027-01-10T10:00:00Z"), None).as_deref(),
            Some("2027-01-10T12:00:00+02:00")
        );
        assert_eq!(
            parse_fienta_datetime_tallinn(Some("2027-07-10T10:00:00Z"), None).as_deref(),
            Some("2027-07-10T13:00:00+03:00")
        );
        assert_eq!(
            parse_fienta_datetime_tallinn(None, Some("2026-12-23 19:00:00")).as_deref(),
            Some("2026-12-23T19:00:00+02:00")
        );
        assert_eq!(parse_fienta_datetime_tallinn(None, Some("bad")), None);
    }

    #[test]
    fn price_category_slug_and_url_helpers_cover_variants() {
        assert_eq!(parse_fienta_price(Some("15 EUR")), Some(15.0));
        assert_eq!(parse_fienta_price(Some("Alates 10,50 EUR")), Some(10.5));
        assert_eq!(parse_fienta_price(Some("Tasuta")), Some(0.0));
        assert_eq!(parse_fienta_price(Some("Free")), Some(0.0));
        assert_eq!(parse_fienta_price(Some("Бесплатно")), Some(0.0));
        assert_eq!(parse_fienta_price(Some("")), None);
        assert_eq!(parse_fienta_price(Some("TBD")), None);
        assert_eq!(parse_fienta_price(Some("١٥ EUR")), None);
        assert_eq!(parse_fienta_price(None), None);

        assert_eq!(map_fienta_category(&["music".into()]), "Вечеринка");
        assert_eq!(map_fienta_category(&["art".into()]), "Культура");
        assert_eq!(map_fienta_category(&["business".into()]), "Бизнес");
        assert_eq!(map_fienta_category(&["conference".into()]), "Дискуссия");

        assert_eq!(
            fienta_url_slug_key("https://fienta.com/et/christmas-party-2029").as_deref(),
            Some("christmas-party-2029")
        );
        assert_eq!(
            fienta_url_slug_key("https://fienta.com/ru/christmas-party-2029").as_deref(),
            Some("christmas-party-2029")
        );
        assert_eq!(fienta_url_slug_key("https://example.com/foo"), None);
        assert_eq!(fienta_url_slug_key("not a url"), None);
        assert_eq!(fienta_url_slug_key("mailto:test@fienta.com"), None);

        let mut used = HashSet::new();
        used.insert("my-event".to_string());
        assert_eq!(build_safe_slug(Some("my-event"), 42, &used), "my-event-42");
        assert_eq!(build_safe_slug(None, 99, &used), "event-99");
        assert_eq!(
            build_safe_slug(Some("httpsfientacomrudiskussionnyy-klub"), 124678, &used),
            "event-124678"
        );
        assert_eq!(
            build_safe_slug(Some("club-fientacom-talk"), 124679, &used),
            "event-124679"
        );
    }

    #[test]
    fn html_to_paragraphs_separates_text_around_inline_tags() {
        let html = "<p>Doors<strong>open</strong>tonight</p><p>Free entry</p>";
        assert_eq!(
            html_to_paragraphs(html),
            ["Doors open tonight", "Free entry"]
        );
    }

    #[test]
    fn html_summary_and_filtering_behave_as_expected() {
        let html = "<h1>Title</h1><p>First long description paragraph here.</p><p>Short</p><li>Second detailed item from schedule.</li>";
        let paras = html_to_paragraphs(html);
        assert_eq!(paras.len(), 4);
        assert_eq!(
            html_to_paragraphs("<p>Hello <strong>Tallinn</strong> club</p>"),
            vec!["Hello Tallinn club"]
        );
        let summary = summarize_paragraphs(&paras, "Fallback");
        assert!(summary.contains("First long description paragraph here."));
        assert_eq!(summarize_paragraphs(&[], "Fallback"), "Fallback");

        let mut excludes = HashSet::new();
        excludes.insert(178210);
        let card = MergedFientaEvent {
            id: 179523,
            series_id: Some("vecher-kluba-gant".into()),
            start_iso: "2026-04-01T06:00:00+03:00".into(),
            end_iso: Some("2027-12-31T23:00:00+02:00".into()),
            event_status: "scheduled".into(),
            sale_status: "onsale".into(),
            attendance_mode: Some("online".into()),
            venue: None,
            address: None,
            postal_code: None,
            categories: vec![],
            title: LocalizedText {
                ru: Some("Gant club Vip Cub Card".into()),
                ..LocalizedText::default()
            },
            description_html: LocalizedText::default(),
            url: "https://fienta.com/ru/vecher-kluba-gant-179523".into(),
            url_ru: None,
            image_url: None,
            price_raw: Some("10 EUR".into()),
        };
        assert!(should_skip_fienta_event(&card, &excludes));

        let real_event = MergedFientaEvent {
            id: 223952,
            series_id: Some("loputu-eneseareng".into()),
            start_iso: "2027-01-10T12:00:00+02:00".into(),
            end_iso: Some("2027-01-10T13:30:00+02:00".into()),
            title: LocalizedText {
                ru: Some("Бесконечное саморазвитие".into()),
                ..LocalizedText::default()
            },
            url: "https://fienta.com/ru/loputu-eneseareng".into(),
            ..card
        };
        assert!(!should_skip_fienta_event(&real_event, &excludes));
    }

    #[test]
    fn merge_existing_preserves_curated_copy_and_detects_reschedule() {
        let mut ev = EventRecord {
            id: "gant-2026-12-23-christmas-party".into(),
            slug: "christmas-party".into(),
            start_date: "2026-12-23T19:00:00+02:00".into(),
            end_date: Some("2026-12-24T02:00:00+02:00".into()),
            status: "scheduled".into(),
            category: "Вечеринка".into(),
            title: LocalizedText {
                ru: Some("CHRISTMAS PARTY".into()),
                ..LocalizedText::default()
            },
            description: LocalizedText {
                ru: Some("Curated Russian description".into()),
                ..LocalizedText::default()
            },
            previous_start_date: None,
            paragraphs: Some(vec!["Curated paragraph".into()]),
            topics_title: None,
            topics: None,
            topic_sections: None,
            audience_title: None,
            audience: None,
            key_question: None,
            closing_note: None,
            format: None,
            registration_url: None,
            registration_note: None,
            venue: None,
            speakers: None,
            languages: None,
            offers: Some(vec![TicketOffer {
                price: 15.0,
                currency: "EUR".into(),
                url: "https://fienta.com/et/christmas-party-2029".into(),
                availability: Some("available".into()),
            }]),
            ticket_note: None,
            source_url: Some("https://fienta.com/et/christmas-party-2029".into()),
            image: None,
            gallery: None,
        };
        let same_item = MergedFientaEvent {
            id: 222808,
            series_id: Some("christmas-party-2029".into()),
            start_iso: "2026-12-23T19:00:00+02:00".into(),
            end_iso: Some("2026-12-23T23:59:59+02:00".into()),
            event_status: "scheduled".into(),
            sale_status: "onsale".into(),
            attendance_mode: Some("offline".into()),
            venue: Some("IMO Lounge".into()),
            address: Some("Lootsi 6".into()),
            postal_code: None,
            categories: vec!["music".into()],
            title: LocalizedText {
                ru: Some("Different title".into()),
                et: Some("CHRISTMAS PARTY".into()),
                en: Some("Christmas Party".into()),
                uk: None,
            },
            description_html: LocalizedText::default(),
            url: "https://fienta.com/et/christmas-party-2029".into(),
            url_ru: Some("https://fienta.com/ru/christmas-party-2029".into()),
            image_url: None,
            price_raw: Some("15 EUR".into()),
        };
        assert!(merge_existing_event(&mut ev, &same_item));
        assert_eq!(ev.end_date.as_deref(), Some("2026-12-24T02:00:00+02:00"));
        assert_eq!(ev.title.ru.as_deref(), Some("CHRISTMAS PARTY"));
        assert_eq!(ev.title.en.as_deref(), Some("Christmas Party"));
        assert!(!merge_existing_event(&mut ev, &same_item));

        let moved = MergedFientaEvent {
            start_iso: "2026-12-30T19:00:00+02:00".into(),
            end_iso: Some("2026-12-30T22:00:00+02:00".into()),
            ..same_item
        };
        assert!(merge_existing_event(&mut ev, &moved));
        assert_eq!(ev.status, "rescheduled");
        assert_eq!(
            ev.previous_start_date.as_deref(),
            Some("2026-12-23T19:00:00+02:00")
        );
    }

    #[test]
    fn config_parses_defaults_clamping_and_exclusions() {
        let mut vars = HashMap::new();
        assert!(FientaSyncConfig::from_env(&MemberEnv::from_map(vars.clone())).is_none());

        vars.insert("FIENTA_ORGANIZER_ID".into(), "25435".into());
        vars.insert("FIENTA_EVENT_ID".into(), "179523".into());
        vars.insert(
            "FIENTA_SYNC_EXCLUDE_IDS".into(),
            "178210, invalid, 55".into(),
        );
        vars.insert("FIENTA_SYNC_INTERVAL_SECS".into(), "10".into());
        vars.insert("FIENTA_SYNC_ORIGIN".into(), "https://proxy.example/".into());
        let cfg = FientaSyncConfig::from_env(&MemberEnv::from_map(vars)).expect("config");
        assert_eq!(cfg.organizer_id, 25435);
        assert_eq!(cfg.interval_secs, 60);
        assert_eq!(cfg.api_origin, "https://proxy.example");
        assert!(cfg.exclude_ids.contains(&179523));
        assert!(cfg.exclude_ids.contains(&178210));
        assert!(cfg.exclude_ids.contains(&55));
    }

    #[test]
    fn venue_and_image_guards_work() {
        let known = vec![EventVenue {
            name: Some("IMO Lounge".into()),
            street_address: Some("Lootsi 6".into()),
            postal_code: Some("10151".into()),
            district: Some("Kesklinn".into()),
            lat: Some(59.442),
            lon: Some(24.766),
        }];
        let (v, fmt) = map_fienta_venue(Some("online"), Some("Zoom"), None, None, &known);
        assert!(v.is_none());
        assert_eq!(fmt.as_deref(), Some("Онлайн"));

        let (v, fmt) = map_fienta_venue(Some("offline"), Some("imo lounge"), None, None, &known);
        assert!(fmt.is_none());
        assert_eq!(v.and_then(|x| x.district).as_deref(), Some("Kesklinn"));

        assert!(is_allowed_image_url(
            "https://fienta.com/cf/img/a.png",
            "https://fienta.com"
        ));
        assert!(!is_allowed_image_url(
            "https://evil.example/a.png",
            "https://fienta.com"
        ));
        assert_eq!(
            detect_image_ext(Some("image/png"), "https://fienta.com/x"),
            "png"
        );
        assert_eq!(detect_image_ext(None, "https://fienta.com/x.webp"), "webp");
        assert_eq!(
            detect_image_ext(Some("image/avif"), "https://fienta.com/x"),
            "avif"
        );
        assert_eq!(
            detect_image_ext(Some("image/jpeg"), "https://fienta.com/x"),
            "jpeg"
        );
        assert_eq!(detect_image_ext(None, "https://fienta.com/x.png"), "png");
        assert_eq!(detect_image_ext(None, "https://fienta.com/x"), "jpeg");
        assert!(!is_allowed_image_url("not-a-url", "https://fienta.com"));
        assert!(is_allowed_image_url(
            "http://127.0.0.1:9999/img.png",
            "http://127.0.0.1:9999"
        ));

        let (v, fmt) = map_fienta_venue(Some("offline"), None, None, None, &known);
        assert!(v.is_none() && fmt.is_none());
        let (v, _) = map_fienta_venue(
            Some("offline"),
            Some("New Venue"),
            Some("Main st 1"),
            Some("10111"),
            &known,
        );
        let v = v.expect("venue");
        assert_eq!(v.name.as_deref(), Some("New Venue"));
        assert_eq!(v.postal_code.as_deref(), Some("10111"));
    }

    #[tokio::test]
    async fn error_display_service_flags_and_spawn_background_paths() {
        assert!(FientaSyncError::Disabled
            .to_string()
            .contains("FIENTA_ORGANIZER_ID"));
        assert!(FientaSyncError::Fetch("boom".into())
            .to_string()
            .contains("boom"));
        assert!(FientaSyncError::Store("db".into())
            .to_string()
            .contains("db"));

        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ContentStore::new(pool, dir.path().to_path_buf(), dir.path().join("up"));

        let disabled =
            FientaSyncService::from_env(&MemberEnv::from_map(HashMap::new()), store.clone());
        assert!(!disabled.is_enabled());
        assert!(!disabled.status().enabled);
        disabled.spawn_background();
        assert!(matches!(
            disabled.sync_now().await.unwrap_err(),
            FientaSyncError::Disabled
        ));

        let mut vars = HashMap::new();
        vars.insert("FIENTA_ORGANIZER_ID".into(), "25435".into());
        vars.insert("FIENTA_SYNC_INTERVAL_SECS".into(), "0".into());
        let manual = FientaSyncService::from_env(&MemberEnv::from_map(vars.clone()), store.clone());
        assert!(manual.is_enabled());
        manual.spawn_background();

        vars.insert("FIENTA_SYNC_INTERVAL_SECS".into(), "60".into());
        let periodic = FientaSyncService::from_env(&MemberEnv::from_map(vars), store);
        periodic.spawn_background();
    }

    #[test]
    fn localized_merge_skip_rules_matching_and_status_branches() {
        let raw_bad_date = RawFientaEvent {
            id: 1,
            title: "Bad".into(),
            starts_at: Some("not-a-date".into()),
            starts_at_utc: None,
            ends_at: None,
            ends_at_utc: None,
            event_status: None,
            sale_status: None,
            attendance_mode: None,
            venue: None,
            address: None,
            address_postal_code: None,
            description: None,
            url: "https://fienta.com/ru/bad".into(),
            buy_tickets_url: None,
            image_url: None,
            series_id: None,
            categories: vec![],
            price_from_string: None,
        };
        let raw_empty_url = RawFientaEvent {
            id: 2,
            starts_at: Some("2027-01-10 12:00:00".into()),
            url: "".into(),
            ..raw_bad_date.clone()
        };
        let raw_end_before_start = RawFientaEvent {
            id: 3,
            title: "Short".into(),
            starts_at: Some("2027-01-10 12:00:00".into()),
            ends_at: Some("2027-01-10 11:00:00".into()),
            url: "https://fienta.com/ru/short".into(),
            event_status: Some("cancelled".into()),
            sale_status: Some("soldout".into()),
            ..raw_bad_date.clone()
        };
        let merged = merge_localized_events(
            vec![raw_bad_date, raw_empty_url, raw_end_before_start],
            vec![],
            vec![],
        );
        assert_eq!(merged.len(), 1);
        assert!(merged[0].end_iso.is_none());
        let built = build_new_event(&merged[0], "short", &[], None);
        assert_eq!(built.status, "cancelled");
        assert_eq!(
            built.offers.as_ref().unwrap()[0].availability.as_deref(),
            Some("sold-out")
        );

        let mut postponed_item = merged[0].clone();
        postponed_item.event_status = "postponed".into();
        postponed_item.sale_status = "mystery".into();
        let postponed_ev = build_new_event(&postponed_item, "postponed", &[], None);
        assert_eq!(postponed_ev.status, "postponed");
        assert!(postponed_ev.offers.as_ref().unwrap()[0]
            .availability
            .is_none());

        // Skip by exclude_id, series_id, keyword, duration > 14 days
        let mut ex = HashSet::new();
        ex.insert(10);
        let mut item = merged[0].clone();
        item.id = 10;
        assert!(should_skip_fienta_event(&item, &ex));

        // vecher-kluba-gant series is kept so historical events sharing that template import cleanly
        item.id = 11;
        item.series_id = Some("vecher-kluba-gant".into());
        assert!(!should_skip_fienta_event(&item, &ex));

        item.series_id = None;
        item.title.ru = Some("Поддержка / пожертвование".into());
        assert!(should_skip_fienta_event(&item, &ex));

        item.title.ru = Some("Абонемент на 6 месяцев".into());
        assert!(should_skip_fienta_event(&item, &ex));

        item.title.ru = Some("Long pass".into());
        item.start_iso = "2027-01-01T12:00:00+02:00".into();
        item.end_iso = Some("2027-02-01T12:00:00+02:00".into());
        assert!(should_skip_fienta_event(&item, &ex));

        // Match by fienta id, source_url, offer url, series_id, and None
        let mut ev = built.clone();
        ev.id = "fienta-777".into();
        ev.slug = "custom-slug".into();
        ev.source_url = Some("https://fienta.com/et/src-match".into());
        ev.offers = Some(vec![TicketOffer {
            price: 10.0,
            currency: "EUR".into(),
            url: "https://fienta.com/en/offer-match".into(),
            availability: Some("available".into()),
        }]);
        let events = vec![ev];
        let mut probe = merged[0].clone();
        probe.id = 777;
        assert_eq!(find_matching_event_index(&events, &probe), Some(0));
        probe.id = 888;
        probe.url = "https://fienta.com/ru/src-match".into();
        assert_eq!(find_matching_event_index(&events, &probe), Some(0));
        probe.url = "https://fienta.com/ru/offer-match".into();
        assert_eq!(find_matching_event_index(&events, &probe), Some(0));
        probe.url = "https://fienta.com/ru/other".into();
        probe.url_ru = None;
        probe.series_id = Some("custom-slug".into());
        assert_eq!(find_matching_event_index(&events, &probe), Some(0));
        probe.series_id = Some("no-match".into());
        assert_eq!(find_matching_event_index(&events, &probe), None);

        // merge_existing_event: fill source_url, en/et descriptions, cancelled/postponed both with and without start change
        let mut target = built;
        target.source_url = None;
        target.description.en = None;
        target.description.et = None;
        target.status = "scheduled".into();
        let mut upd = merged[0].clone();
        upd.description_html = LocalizedText {
            ru: None,
            en: Some("<p>Long enough English description paragraph.</p>".into()),
            et: Some("<p>Piisavalt pikk eestikeelne kirjeldus.</p>".into()),
            uk: None,
        };
        upd.event_status = "postponed".into();
        assert!(merge_existing_event(&mut target, &upd));
        assert!(target.source_url.is_some());
        assert!(target.description.en.is_some());
        assert!(target.description.et.is_some());
        assert_eq!(target.status, "postponed");

        upd.start_iso = "2027-02-10T12:00:00+02:00".into();
        upd.event_status = "cancelled".into();
        assert!(merge_existing_event(&mut target, &upd));
        assert_eq!(target.status, "cancelled");

        // html_to_paragraphs deduplication & cap, summarize_paragraphs truncation with/without spaces
        let many: String = (0..15)
            .map(|i| format!("<p>Paragraph number {i} content</p>"))
            .collect();
        let paras = html_to_paragraphs(&format!("{many}<p>Paragraph number 0 content</p>"));
        assert_eq!(paras.len(), MAX_PARAGRAPHS);

        let long_spaced = vec!["word ".repeat(100)];
        let sum_spaced = summarize_paragraphs(&long_spaced, "fb");
        assert!(sum_spaced.ends_with('…'));
        assert!(sum_spaced.chars().count() <= MAX_SUMMARY_CHARS);

        let long_unspaced = vec!["x".repeat(400)];
        let sum_unspaced = summarize_paragraphs(&long_unspaced, "fb");
        assert!(sum_unspaced.ends_with('…'));

        assert_eq!(map_fienta_category(&["psychology".into()]), "Психология");
        let mut used = HashSet::new();
        used.insert("dup".into());
        used.insert("dup-5".into());
        assert_eq!(build_safe_slug(Some("dup"), 5, &used), "event-5");
    }

    #[tokio::test]
    async fn fetch_locale_and_download_cover_handle_errors_and_auth() {
        use wiremock::{
            matchers::{header, method, path},
            Mock, MockServer, ResponseTemplate,
        };
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .and(header("authorization", "Bearer secret-key"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{not-json"))
            .mount(&mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/missing.png"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/empty.png"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(Vec::<u8>::new()))
            .mount(&mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/corrupt.png"))
            .respond_with(
                ResponseTemplate::new(200).set_body_raw(b"not-a-real-png".to_vec(), "image/png"),
            )
            .mount(&mock)
            .await;

        let http = reqwest::Client::new();
        let cfg = FientaSyncConfig {
            organizer_id: 25435,
            interval_secs: 0,
            exclude_ids: HashSet::new(),
            api_origin: mock.uri(),
            api_key: Some("secret-key".into()),
        };
        assert!(fetch_locale_events(&http, &cfg, "ru").await.is_err());

        // Organizer events endpoint takes precedence when api_key is present
        let org_mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/organizers/25435/events"))
            .and(header("authorization", "Bearer secret-key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "events": [{"id": 1001, "title": "Old Event", "starts_at": "2025-01-10 18:00:00", "sale_status": "salesEnded"}]
            })))
            .mount(&org_mock)
            .await;
        let org_cfg = FientaSyncConfig {
            api_origin: org_mock.uri(),
            ..cfg.clone()
        };
        let fetched = fetch_locale_events(&http, &org_cfg, "ru").await.unwrap();
        assert_eq!(fetched.len(), 1);
        assert_eq!(fetched[0].id, 1001);

        // strip_legal_entities removes company forms, tax IDs, and IBANs cleanly
        assert_eq!(
            strip_legal_entities("Владелец VTM Konsult OÜ, registrikood 12345678."),
            "Владелец VTM Konsult."
        );
        assert_eq!(
            strip_legal_entities("Член правления MB ABI OÜ"),
            "Член правления MB ABI"
        );
        assert_eq!(
            strip_legal_entities("Swedbank AS (2007)"),
            "Swedbank (2007)"
        );
        assert_eq!(
            strip_legal_entities(
                "GANT MTÜ, osaühing Test, KMKR EE102030405, IBAN EE123456789012345678"
            ),
            "GANT, Test"
        );
        assert_eq!(
            strip_legal_entities("English as a language"),
            "English as a language"
        );
        assert_eq!(strip_legal_entities("Sa saadad CV"), "Sa saadad CV");

        // Topic classification covers nuanced Russian titles and avoids false positives
        assert_eq!(
            classify_event_topic(
                "Дискуссионный вечер \"Гастрономический экстаз с пользой для здоровья\"",
                "",
                &[]
            ),
            EventTopic::CultureArt
        );
        assert_eq!(
            classify_event_topic(
                "Дискуссионный вечер «Осознанность и отношение к себе»",
                "",
                &[]
            ),
            EventTopic::Psychology
        );
        assert_eq!(
            classify_event_topic(
                "Эмоциональный интеллект — ключ к осознанному общению",
                "",
                &[]
            ),
            EventTopic::Psychology
        );
        assert_eq!(
            classify_event_topic("Практический вечер «Астрономия под звёздами»", "", &[]),
            EventTopic::TechScience
        );
        assert_eq!(
            classify_event_topic("CHRISTMAS PARTY", "", &[]),
            EventTopic::PartiesClub
        );
        assert_eq!(
            classify_event_topic("Дискуссия о жизни", "", &["music".into()]),
            EventTopic::PartiesClub
        );
        assert_eq!(
            classify_event_topic("Вечер без ключевых слов", "", &[]),
            EventTopic::SocietyClub
        );

        // Stale cloned RU titles fall back to Cyrillic ET title/description
        let stale_ru = RawFientaEvent {
            id: 146079,
            title: "Голос, энергия, дыхание - Дискуссионный вечер клуба GANT".into(),
            description: Some("<p>Старый шаблон</p>".into()),
            starts_at: Some("2025-09-07 18:00:00".into()),
            starts_at_utc: None,
            ends_at: Some("2025-10-07 20:00:00".into()),
            ends_at_utc: None,
            event_status: Some("scheduled".into()),
            sale_status: Some("salesEnded".into()),
            attendance_mode: None,
            venue: None,
            address: None,
            address_postal_code: None,
            url: "https://fienta.com/ru/vecher-kluba-gant-146079".into(),
            buy_tickets_url: None,
            image_url: None,
            series_id: Some("vecher-kluba-gant".into()),
            categories: vec![],
            price_from_string: None,
        };
        let real_et = RawFientaEvent {
            title: "Гастрономический экстаз с пользой для здоровья".into(),
            description: Some("<p>Реальное описание вечера</p>".into()),
            url: "https://fienta.com/et/vecher-kluba-gant-146079".into(),
            ..stale_ru.clone()
        };
        let fixed = merge_localized_events(vec![stale_ru], vec![real_et], vec![]);
        assert_eq!(fixed.len(), 1);
        assert_eq!(
            fixed[0].title.ru.as_deref(),
            Some("Гастрономический экстаз с пользой для здоровья")
        );
        assert_eq!(
            fixed[0].description_html.ru.as_deref(),
            Some("<p>Реальное описание вечера</p>")
        );
        // Ended events with month-typo end dates are kept, and >7d end_date is cleared
        assert!(!should_skip_fienta_event(&fixed[0], &HashSet::new()));
        let fixed_ev = build_new_event(&fixed[0], "gastro", &[], None);
        assert!(fixed_ev.end_date.is_none());
        assert_eq!(fixed_ev.category, EventTopic::CultureArt.as_str());

        // Donate and VIP club card entries are skipped
        let mut donate = fixed[0].clone();
        donate.sale_status = "onSale".into();
        donate.end_iso = None;
        donate.title.ru = Some("Gant club donate".into());
        assert!(should_skip_fienta_event(&donate, &HashSet::new()));
        donate.title.ru = Some("Gant club Vip Cub Card".into());
        assert!(should_skip_fienta_event(&donate, &HashSet::new()));

        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ContentStore::new(pool, dir.path().to_path_buf(), dir.path().join("up"));

        for url in [
            "https://evil.example/a.png".to_string(),
            format!("{}/missing.png", mock.uri()),
            format!("{}/empty.png", mock.uri()),
            format!("{}/corrupt.png", mock.uri()),
            "http://127.0.0.1:1/img.png".to_string(),
        ] {
            let origin = if url.starts_with("http://127.0.0.1:1") {
                "http://127.0.0.1:1".to_string()
            } else {
                mock.uri()
            };
            assert!(
                download_cover_image(&http, &store, &url, "s", &origin, "alt")
                    .await
                    .is_none()
            );
        }
    }

    #[test]
    fn event_topic_labels_classification_and_helpers_cover_all_branches() {
        assert_eq!(EventTopic::Psychology.as_str(), "Психология и саморазвитие");
        assert_eq!(EventTopic::CultureArt.as_str(), "Культура и искусство");
        assert_eq!(
            EventTopic::BusinessFinance.as_str(),
            "Бизнес, карьера и финансы"
        );
        assert_eq!(EventTopic::Relationships.as_str(), "Отношения и семья");
        assert_eq!(
            EventTopic::SocietyClub.as_str(),
            "Общество и открытые дискуссии"
        );
        assert_eq!(
            EventTopic::TravelRelocation.as_str(),
            "Путешествия и релокация"
        );
        assert_eq!(
            EventTopic::PartiesClub.as_str(),
            "Вечеринки и клубные встречи"
        );
        assert_eq!(EventTopic::TechScience.as_str(), "Технологии и наука");
        assert_eq!(EventTopic::GamesImprov.as_str(), "Игры и импровизация");

        // Description-based match when title is neutral
        assert_eq!(
            classify_event_topic("Встреча", "Поговорим про бизнес и стартапы", &[]),
            EventTopic::BusinessFinance
        );
        // Fienta category fallback branches
        assert_eq!(
            classify_event_topic("X", "Y", &["music".into()]),
            EventTopic::PartiesClub
        );
        assert_eq!(
            classify_event_topic("X", "Y", &["theatre".into()]),
            EventTopic::CultureArt
        );
        assert_eq!(
            classify_event_topic("X", "Y", &["business".into()]),
            EventTopic::BusinessFinance
        );
        assert_eq!(
            classify_event_topic("X", "Y", &["psychology".into()]),
            EventTopic::Psychology
        );
        assert_eq!(
            classify_event_topic("X", "Y", &["unknown".into()]),
            EventTopic::SocietyClub
        );

        // Exclude IDs parsing with valid, zero, negative, and non-numeric values
        let env = MemberEnv::from_map(std::collections::HashMap::from([
            ("FIENTA_API_KEY".into(), "k".into()),
            ("FIENTA_ORGANIZER_ID".into(), "25435".into()),
            ("FIENTA_EVENT_ID".into(), "10".into()),
            ("FIENTA_SYNC_EXCLUDE_IDS".into(), "20,0,-5,abc,30".into()),
        ]));
        let cfg = FientaSyncConfig::from_env(&env).unwrap();
        assert!(cfg.exclude_ids.contains(&10));
        assert!(cfg.exclude_ids.contains(&20));
        assert!(cfg.exclude_ids.contains(&30));
        assert!(!cfg.exclude_ids.contains(&0));
        assert!(!cfg.exclude_ids.contains(&-5));

        // Ambiguous DST fall-back Tallinn local time -> earliest()
        assert!(parse_fienta_datetime_tallinn(None, Some("2026-10-25 03:30:00")).is_some());
        // Sanitize slug with repeated punctuation
        assert_eq!(sanitize_slug_raw("  Hello!!World  "), "hello-world");
        // Image extension detection
        assert_eq!(
            detect_image_ext(Some("image/webp"), "https://fienta.com/x"),
            "webp"
        );
        assert_eq!(
            detect_image_ext(Some("image/jpeg"), "https://fienta.com/x"),
            "jpeg"
        );
        assert_eq!(detect_image_ext(None, "https://fienta.com/x.webp"), "webp");
        assert_eq!(detect_image_ext(None, "https://fienta.com/x.png"), "png");
        // HTML duplicate / empty paragraphs skipped
        assert_eq!(html_to_paragraphs("<p></p><p>Hi</p><p>Hi</p>"), vec!["Hi"]);
        // Known venue match
        let known = vec![EventVenue {
            name: Some("IMO Lounge".into()),
            street_address: Some("Lootsi 6".into()),
            postal_code: None,
            district: None,
            lat: Some(59.4),
            lon: Some(24.7),
        }];
        let (matched, fmt) =
            map_fienta_venue(None, Some("IMO Lounge"), Some("Other"), None, &known);
        assert!(fmt.is_none());
        assert_eq!(matched.unwrap().street_address.as_deref(), Some("Lootsi 6"));
    }

    #[test]
    fn find_matching_and_merge_cover_url_ru_fi_marker_start_and_statuses() {
        let base_item = MergedFientaEvent {
            id: 777,
            series_id: Some("s-777".into()),
            url: "https://fienta.com/not-a-slug?a=1".into(),
            url_ru: Some("https://fienta.com/ru/slug-from-ru".into()),
            title: LocalizedText {
                ru: Some("Тема".into()),
                en: None,
                et: None,
                uk: None,
            },
            description_html: LocalizedText {
                ru: Some("<p>Описание</p>".into()),
                en: Some("<p>English description</p>".into()),
                et: Some("<p>Eesti kirjeldus</p>".into()),
                uk: None,
            },
            start_iso: "2027-05-01T18:00:00+03:00".into(),
            end_iso: Some("2027-05-01T20:00:00+03:00".into()),
            sale_status: "onSale".into(),
            event_status: "postponed".into(),
            price_raw: Some("15".into()),
            attendance_mode: None,
            venue: None,
            address: None,
            postal_code: None,
            categories: vec![],
            image_url: None,
        };

        // Match via url_ru slug fallback
        let ev_by_ru: EventRecord = serde_json::from_value(serde_json::json!({
            "id": "custom-1",
            "slug": "custom-1",
            "startDate": "2027-05-01T18:00:00+03:00",
            "status": "scheduled",
            "category": "Дискуссия",
            "title": {"ru": "Старая"},
            "description": {"ru": "Старое"},
            "sourceUrl": "https://fienta.com/ru/slug-from-ru"
        }))
        .unwrap();
        // Match via url_ru slug fallback (when primary url has no extractable slug)
        let mut item_ru_only_slug = base_item.clone();
        item_ru_only_slug.url = "https://fienta.com/".into();
        assert_eq!(
            find_matching_event_index(&[ev_by_ru], &item_ru_only_slug),
            Some(0)
        );

        // Match via /fi-<id> marker and via start timestamp
        let mut ev_fi: EventRecord = serde_json::from_value(serde_json::json!({
            "id": "manual-fi",
            "slug": "manual-fi",
            "startDate": "2027-05-02T18:00:00+03:00",
            "category": "Дискуссия",
            "title": {"ru": "T"},
            "description": {"ru": "D"},
            "sourceUrl": "https://example.com/fi-777"
        }))
        .unwrap();
        assert_eq!(
            find_matching_event_index(std::slice::from_ref(&ev_fi), &base_item),
            Some(0)
        );
        ev_fi.source_url = None;
        ev_fi.start_date = "2027-05-01T18:00:00+03:00".into();
        assert_eq!(
            find_matching_event_index(std::slice::from_ref(&ev_fi), &base_item),
            Some(0)
        );
        // Unmatched when start_date unparseable / different
        ev_fi.start_date = "not-a-date".into();
        assert_eq!(
            find_matching_event_index(std::slice::from_ref(&ev_fi), &base_item),
            None
        );

        // merge_existing_event: updates offers, source_url (fallback to item.url), en/et desc, unparseable start_date -> postponed
        let mut item_no_ru_url = base_item.clone();
        item_no_ru_url.url_ru = None;
        item_no_ru_url.url = "https://fienta.com/fallback-url".into();
        assert!(merge_existing_event(&mut ev_fi, &item_no_ru_url));
        assert_eq!(
            ev_fi.source_url.as_deref(),
            Some("https://fienta.com/fallback-url")
        );
        assert_eq!(ev_fi.status, "postponed");
        assert!(ev_fi.offers.is_some());
        assert!(ev_fi.description.en.is_some());
        assert!(ev_fi.description.et.is_some());

        // Same start_date with cancelled status
        let mut cancelled_item = item_no_ru_url.clone();
        cancelled_item.event_status = "cancelled".into();
        assert!(merge_existing_event(&mut ev_fi, &cancelled_item));
        assert_eq!(ev_fi.status, "cancelled");

        // build_new_event with unparseable end_date retains end_date and falls back source_url to item.url
        let mut odd = item_no_ru_url.clone();
        odd.end_iso = Some("not-a-date".into());
        let created = build_new_event(&odd, "odd", &[], None);
        assert_eq!(
            created.source_url.as_deref(),
            Some("https://fienta.com/fallback-url")
        );
        assert_eq!(created.end_date.as_deref(), Some("not-a-date"));

        // merge_localized_events: stale clone with Cyrillic ET description replaces RU title & desc, invalid end_iso ignored
        let ru: RawFientaEvent = serde_json::from_value(serde_json::json!({
            "id": 500,
            "url": "https://fienta.com/ru/500",
            "title": "Voice",
            "description": "<p>old</p>",
            "starts_at": "2027-06-01 18:00:00",
            "ends_at": "invalid",
            "sale_status": "onSale"
        }))
        .unwrap();
        let mut et = ru.clone();
        et.title = "Голос клуба".into();
        et.description = Some("<p>Новое описание</p>".into());
        let merged = merge_localized_events(vec![ru], vec![et], vec![]);
        assert_eq!(merged[0].title.ru.as_deref(), Some("Голос клуба"));
        assert_eq!(
            merged[0].description_html.ru.as_deref(),
            Some("<p>Новое описание</p>")
        );
        assert!(merged[0].end_iso.is_none());
    }

    #[tokio::test]
    async fn fetch_locale_errors_and_download_cover_network_error() {
        use wiremock::{
            matchers::{method, path},
            Mock, MockServer, ResponseTemplate,
        };
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/organizers/25435/events"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&mock)
            .await;

        let http = reqwest::Client::new();
        let cfg = FientaSyncConfig {
            organizer_id: 25435,
            interval_secs: 0,
            exclude_ids: HashSet::new(),
            api_origin: mock.uri(),
            api_key: Some("k".into()),
        };
        // Organizer HTTP 500
        let err = fetch_locale_events(&http, &cfg, "ru").await.unwrap_err();
        assert!(err.to_string().contains("500"));

        // Organizer HTTP 200 with invalid JSON
        let bad_json_mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/organizers/25435/events"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{bad"))
            .mount(&bad_json_mock)
            .await;
        let bad_cfg = FientaSyncConfig {
            api_origin: bad_json_mock.uri(),
            ..cfg.clone()
        };
        assert!(fetch_locale_events(&http, &bad_cfg, "ru").await.is_err());

        // Unreachable origin -> network error on both organizer & public paths and download_cover_image
        let dead_cfg = FientaSyncConfig {
            api_origin: "http://127.0.0.1:1".into(),
            ..cfg.clone()
        };
        assert!(fetch_locale_events(&http, &dead_cfg, "ru").await.is_err());
        let no_key_cfg = FientaSyncConfig {
            api_key: None,
            ..dead_cfg
        };
        assert!(fetch_locale_events(&http, &no_key_cfg, "ru").await.is_err());

        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ContentStore::new(pool, dir.path().to_path_buf(), dir.path().join("up"));
        assert!(download_cover_image(
            &http,
            &store,
            "http://127.0.0.1:1/img.png",
            "s",
            "http://127.0.0.1:1",
            "alt"
        )
        .await
        .is_none());
    }

    #[tokio::test]
    async fn sync_now_updates_existing_downloads_cover_and_handles_store_errors() {
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
        use wiremock::{
            matchers::{method, path},
            Mock, MockServer, ResponseTemplate,
        };

        let tiny_png = STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==")
            .unwrap();
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/cover.png"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(tiny_png, "image/png"))
            .mount(&mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "events": [
                    {
                        "id": 2001,
                        "title": "Existing Talk",
                        "url": "https://fienta.com/existing-talk",
                        "starts_at": "2028-01-10 18:00:00",
                        "sale_status": "onSale",
                        "image_url": format!("{}/cover.png", mock.uri())
                    },
                    {
                        "id": 2002,
                        "title": "Ended Talk",
                        "url": "https://fienta.com/ended-talk",
                        "starts_at": "2025-01-10 18:00:00",
                        "sale_status": "salesEnded",
                        "image_url": format!("{}/cover.png", mock.uri())
                    },
                    {
                        "id": 2003,
                        "title": "Donate Club",
                        "url": "https://fienta.com/donate-club",
                        "starts_at": "2028-02-01 18:00:00",
                        "sale_status": "onSale"
                    },
                    {
                        "id": 2004,
                        "title": "New Active With Cover",
                        "url": "https://fienta.com/new-active-cover",
                        "starts_at": "2028-03-01 18:00:00",
                        "sale_status": "onSale",
                        "image_url": format!("{}/cover.png", mock.uri())
                    },
                    {
                        "id": 2005,
                        "title": "Existing With Image",
                        "url": "https://fienta.com/existing-with-image",
                        "starts_at": "2028-04-01 18:00:00",
                        "sale_status": "onSale"
                    },
                    {
                        "id": 2006,
                        "title": "Existing No Image URL",
                        "url": "https://fienta.com/existing-no-image-url",
                        "starts_at": "2028-05-01 18:00:00",
                        "sale_status": "onSale"
                    }
                ]
            })))
            .mount(&mock)
            .await;

        let db_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
        let options = db_url
            .parse::<PgConnectOptions>()
            .unwrap()
            .options([("search_path", "pg_temp")]);
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        crate::db::init_schema(&pool).await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ContentStore::new(pool.clone(), dir.path().into(), dir.path().join("up"))
            .with_build_runner(|_| async { Ok("ok".into()) });
        let seed_ev: EventRecord = serde_json::from_value(serde_json::json!({
            "id": "fienta-2001",
            "slug": "existing-talk",
            "startDate": "2028-01-10T18:00:00+02:00",
            "category": "Дискуссия",
            "title": {"ru": "Existing Talk"},
            "description": {"ru": "Desc"}
        }))
        .unwrap();
        let seed_with_img: EventRecord = serde_json::from_value(serde_json::json!({
            "id": "fienta-2005",
            "slug": "existing-with-image",
            "startDate": "2028-04-01T19:00:00+03:00",
            "category": "Дискуссия",
            "title": {"ru": "Existing With Image"},
            "description": {"ru": "Existing With Image"},
            "image": {
                "url": "/images/events/existing-with-image.webp",
                "alt": "Existing With Image",
                "width": 100,
                "height": 100
            },
            "sourceUrl": "https://fienta.com/existing-with-image",
            "offers": [{
                "price": 0.0,
                "currency": "EUR",
                "url": "https://fienta.com/existing-with-image",
                "availability": "available"
            }]
        }))
        .unwrap();
        let seed_no_img_url: EventRecord = serde_json::from_value(serde_json::json!({
            "id": "fienta-2006",
            "slug": "existing-no-image-url",
            "startDate": "2028-05-01T19:00:00+03:00",
            "category": "Дискуссия",
            "title": {"ru": "Existing No Image URL"},
            "description": {"ru": "Existing No Image URL"},
            "sourceUrl": "https://fienta.com/existing-no-image-url",
            "offers": [{
                "price": 0.0,
                "currency": "EUR",
                "url": "https://fienta.com/existing-no-image-url",
                "availability": "available"
            }]
        }))
        .unwrap();
        store
            .mutate_events(None, |_| {
                Ok((vec![seed_ev, seed_with_img, seed_no_img_url], None))
            })
            .await
            .unwrap();

        let cfg = FientaSyncConfig {
            organizer_id: 25435,
            interval_secs: 60,
            exclude_ids: HashSet::new(),
            api_origin: mock.uri(),
            api_key: None,
        };
        let svc = FientaSyncService {
            config: Some(cfg),
            store: store.clone(),
            http: reqwest::Client::new(),
            lock: Arc::new(AsyncMutex::new(())),
            status: Arc::new(Mutex::new(FientaSyncStatus::default())),
        };
        let report = svc.sync_now().await.unwrap();
        assert!(report.changed);
        assert_eq!(report.added, 2);
        assert_eq!(report.updated, 3);
        assert_eq!(report.skipped, 1);
        let after = store.read_events().await.unwrap();
        let updated = after.events.iter().find(|e| e.id == "fienta-2001").unwrap();
        assert!(updated.image.is_some());
        let active_cover = after.events.iter().find(|e| e.id == "fienta-2004").unwrap();
        assert!(active_cover.image.is_some());
        let ended = after.events.iter().find(|e| e.id == "fienta-2002").unwrap();
        assert!(ended.image.is_none());

        // Second sync with identical payload produces !changed and skips updates
        let unchanged = svc.sync_now().await.unwrap();
        assert!(!unchanged.changed);
        assert_eq!(unchanged.added, 0);
        assert_eq!(unchanged.updated, 0);
        assert_eq!(unchanged.skipped, 1);

        // Closed pool -> Store error on read_events
        pool.close().await;
        let err = svc.sync_now().await.unwrap_err();
        assert!(matches!(err, FientaSyncError::Store(_)));
    }

    #[tokio::test]
    async fn spawn_background_logs_success_and_error_ticks() {
        use wiremock::{
            matchers::{method, path},
            Mock, MockServer, ResponseTemplate,
        };

        // Also cover ET/EN locale skip warn!
        let partial_mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .and(wiremock::matchers::query_param("locale", "ru"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "events": []
            })))
            .mount(&partial_mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .and(wiremock::matchers::query_param("locale", "et"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&partial_mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .and(wiremock::matchers::query_param("locale", "en"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&partial_mock)
            .await;

        let ok_mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "events": [
                    {
                        "id": 9101,
                        "title": "Async Background Meetup",
                        "url": "https://fienta.com/async-bg-meetup",
                        "starts_at": "2028-05-10 18:00:00",
                        "sale_status": "onSale"
                    }
                ]
            })))
            .mount(&ok_mock)
            .await;

        let err_mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&err_mock)
            .await;

        let db_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
        let options = db_url
            .parse::<sqlx::postgres::PgConnectOptions>()
            .unwrap()
            .options([("search_path", "pg_temp")]);
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        crate::db::init_schema(&pool).await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ContentStore::new(pool.clone(), dir.path().into(), dir.path().join("up"))
            .with_build_runner(|_| async { Ok("ok".into()) });

        let ok_svc = FientaSyncService {
            config: Some(FientaSyncConfig {
                organizer_id: 25435,
                interval_secs: 60,
                exclude_ids: HashSet::new(),
                api_origin: ok_mock.uri(),
                api_key: None,
            }),
            store: store.clone(),
            http: reqwest::Client::new(),
            lock: Arc::new(AsyncMutex::new(())),
            status: Arc::new(Mutex::new(FientaSyncStatus::default())),
        };
        let err_svc = FientaSyncService {
            config: Some(FientaSyncConfig {
                organizer_id: 25435,
                interval_secs: 60,
                exclude_ids: HashSet::new(),
                api_origin: err_mock.uri(),
                api_key: None,
            }),
            store: store.clone(),
            http: reqwest::Client::new(),
            lock: Arc::new(AsyncMutex::new(())),
            status: Arc::new(Mutex::new(FientaSyncStatus::default())),
        };
        let partial_svc = FientaSyncService {
            config: Some(FientaSyncConfig {
                organizer_id: 25435,
                interval_secs: 60,
                exclude_ids: HashSet::new(),
                api_origin: partial_mock.uri(),
                api_key: None,
            }),
            store: store.clone(),
            http: reqwest::Client::new(),
            lock: Arc::new(AsyncMutex::new(())),
            status: Arc::new(Mutex::new(FientaSyncStatus::default())),
        };
        partial_svc.sync_now().await.unwrap();

        let h1 = tokio::spawn(run_background_loop(
            ok_svc.clone(),
            25435,
            60,
            Duration::from_millis(5),
        ));
        let h2 = tokio::spawn(run_background_loop(
            err_svc.clone(),
            25435,
            60,
            Duration::from_millis(5),
        ));
        for _ in 0..100 {
            if ok_svc.status().last_success_at.is_some() && err_svc.status().last_error.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(ok_svc.status().last_success_at.is_some());
        assert!(err_svc.status().last_error.is_some());
        tokio::time::sleep(Duration::from_millis(50)).await;
        h1.abort();
        h2.abort();
        let _ = h1.await;
        let _ = h2.await;

        // Exercise mutate_events error mapping in sync_now while read_events succeeds
        sqlx::raw_sql("DELETE FROM events; DROP TABLE event_backups;")
            .execute(&pool)
            .await
            .unwrap();
        let err_sync = FientaSyncService {
            config: Some(FientaSyncConfig {
                organizer_id: 25435,
                interval_secs: 60,
                exclude_ids: HashSet::new(),
                api_origin: ok_mock.uri(),
                api_key: None,
            }),
            store: ContentStore::new(pool, dir.path().into(), dir.path().join("up2")),
            http: reqwest::Client::new(),
            lock: Arc::new(AsyncMutex::new(())),
            status: Arc::new(Mutex::new(FientaSyncStatus::default())),
        };
        let err = err_sync.sync_now().await.unwrap_err();
        assert!(matches!(err, FientaSyncError::Store(_)));
    }

    #[tokio::test]
    async fn sync_edge_cases_cover_missing_cover_matching_and_dst_dates() {
        use wiremock::{
            matchers::{method, path, query_param},
            Mock, MockServer, ResponseTemplate,
        };

        // Invalid RFC3339 falls back to local time; DST fall-back & spring-forward edge cases
        assert!(
            parse_fienta_datetime_tallinn(Some("not-rfc3339"), Some("2025-10-26 03:30:00"))
                .is_some()
        );
        assert!(parse_fienta_datetime_tallinn(None, Some("2025-03-30 03:30:00")).is_none());

        // Unsupported Content-Type falls back to URL extension
        assert_eq!(
            detect_image_ext(Some("image/gif"), "https://fienta.com/x"),
            "jpeg"
        );

        // Offline venue with address only (name = None)
        let (addr_only, _) = map_fienta_venue(Some("offline"), None, Some("Some st 1"), None, &[]);
        assert_eq!(
            addr_only.and_then(|v| v.street_address).as_deref(),
            Some("Some st 1")
        );

        // Stale RU clone with ET Cyrillic title and no ET description
        let stale_ru = RawFientaEvent {
            id: 5001,
            title: "Голос, энергия, дыхание - Дискуссионный вечер клуба GANT".into(),
            description: Some("<p>Шаблон</p>".into()),
            starts_at: Some("2028-06-01 18:00:00".into()),
            starts_at_utc: None,
            ends_at: None,
            ends_at_utc: None,
            event_status: None,
            sale_status: None,
            attendance_mode: None,
            venue: None,
            address: None,
            address_postal_code: None,
            url: "https://fienta.com/ru/e5001".into(),
            buy_tickets_url: None,
            image_url: None,
            series_id: None,
            categories: vec![],
            price_from_string: None,
        };
        let et_no_desc = RawFientaEvent {
            title: "Кириллический заголовок без описания".into(),
            description: None,
            ..stale_ru.clone()
        };
        let merged = merge_localized_events(vec![stale_ru], vec![et_no_desc], vec![]);
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].title.ru.as_deref(),
            Some("Кириллический заголовок без описания")
        );

        // find_matching_event_index: non-fienta URL (no slug key) and excluded generic series_id
        let item_no_slug = MergedFientaEvent {
            id: 5002,
            series_id: Some("vecher-kluba-gant".into()),
            start_iso: "2028-07-01T18:00:00+03:00".into(),
            end_iso: None,
            event_status: "cancelled".into(),
            sale_status: "salesEnded".into(),
            attendance_mode: None,
            venue: None,
            address: None,
            postal_code: None,
            categories: vec![],
            title: LocalizedText::default(),
            description_html: LocalizedText {
                ru: None,
                en: Some("<p></p>".into()),
                et: Some("<p></p>".into()),
                uk: None,
            },
            url: "https://example.com/other".into(),
            url_ru: None,
            image_url: None,
            price_raw: None,
        };
        let mut ev = build_new_event(&item_no_slug, "other", &[], None);
        let mut probe_ev = ev.clone();
        probe_ev.id = "manual-other".into();
        probe_ev.start_date = "2028-07-02T18:00:00+03:00".into();
        probe_ev.slug = "vecher-kluba-gant".into();
        let probe_item = MergedFientaEvent {
            sale_status: "onSale".into(),
            ..item_no_slug.clone()
        };
        assert!(find_matching_event_index(&[probe_ev], &probe_item).is_none());

        // Unparseable non-free price_raw rejects the offer instead of persisting a 0.0 free offer;
        // explicit free prices keep price = 0.0.
        let unparseable_price_item = MergedFientaEvent {
            sale_status: "onSale".into(),
            price_raw: Some("١٥ EUR".into()),
            ..item_no_slug.clone()
        };
        let mut unparseable_ev = build_new_event(&unparseable_price_item, "unparseable", &[], None);
        assert!(unparseable_ev.offers.is_none());
        let free_price_item = MergedFientaEvent {
            price_raw: Some("Free".into()),
            ..unparseable_price_item.clone()
        };
        assert!(merge_existing_event(&mut unparseable_ev, &free_price_item));
        assert_eq!(unparseable_ev.offers.as_ref().unwrap()[0].price, 0.0);
        assert!(merge_existing_event(
            &mut unparseable_ev,
            &unparseable_price_item
        ));
        assert!(unparseable_ev.offers.is_none());

        // merge_existing_event: completed+salesEnded skips offers, empty summaries skip en/et, unchanged cancelled skips status write
        ev.status = "completed".into();
        ev.offers = build_ticket_offer(&item_no_slug).map(|o| vec![o]);
        let scheduled_ended = MergedFientaEvent {
            event_status: "scheduled".into(),
            ..item_no_slug.clone()
        };
        assert!(!merge_existing_event(&mut ev, &scheduled_ended));
        ev.status = "cancelled".into();
        ev.offers = None;
        assert!(!merge_existing_event(&mut ev, &item_no_slug));

        // run_sync: missing cover download (404) on existing event & skipped et/en locale warnings
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .and(query_param("locale", "ru"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "events": [{
                    "id": 5003,
                    "title": "Existing No Cover",
                    "url": "https://fienta.com/existing-no-cover",
                    "starts_at": "2028-08-01 18:00:00",
                    "sale_status": "onSale",
                    "image_url": format!("{}/missing.png", mock.uri())
                }]
            })))
            .mount(&mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .and(query_param("locale", "et"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/public/events"))
            .and(query_param("locale", "en"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/missing.png"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&mock)
            .await;

        let db_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
        let options = db_url
            .parse::<sqlx::postgres::PgConnectOptions>()
            .unwrap()
            .options([("search_path", "pg_temp")]);
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        crate::db::init_schema(&pool).await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ContentStore::new(pool, dir.path().into(), dir.path().join("up"))
            .with_build_runner(|_| async { Ok("ok".into()) });
        let seed_ev: EventRecord = serde_json::from_value(serde_json::json!({
            "id": "fienta-5003",
            "slug": "existing-no-cover",
            "startDate": "2028-08-01T18:00:00+03:00",
            "category": "Дискуссия",
            "title": {"ru": "Existing No Cover"},
            "description": {"ru": "Desc"}
        }))
        .unwrap();
        store
            .mutate_events(None, |_| Ok((vec![seed_ev], None)))
            .await
            .unwrap();

        let svc = FientaSyncService {
            config: Some(FientaSyncConfig {
                organizer_id: 25435,
                interval_secs: 60,
                exclude_ids: HashSet::new(),
                api_origin: mock.uri(),
                api_key: None,
            }),
            store,
            http: reqwest::Client::new(),
            lock: Arc::new(AsyncMutex::new(())),
            status: Arc::new(Mutex::new(FientaSyncStatus::default())),
        };
        let rep = svc.sync_now().await.unwrap();
        assert_eq!(rep.total_fetched, 1);
    }
}
