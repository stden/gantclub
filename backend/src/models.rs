//! Domain models, validation, sanitization, Tallinn timezone formatting, and calendar builders.

use std::{collections::HashSet, fmt::Write as _};

use chrono::{DateTime, Datelike, Duration, FixedOffset, Timelike, Utc};
use chrono_tz::Europe::Tallinn;
use dara_sanitize::validate_safe_href;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

pub const SITE_ORIGIN: &str = "https://gantclub.ee";
pub const SITE_NAME: &str = "GANT Club";
pub const CONTACT_EMAIL: &str = "discussiongant@gmail.com";
pub const CONTACT_PHONE: &str = "+372 5352 0479";
pub const TELEGRAM_URL: &str = "https://t.me/GantClub";

/// Validation errors for events and articles.
#[derive(Debug, Error)]
pub enum ModelError {
    #[error("{0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LocalizedText {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ru: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub et: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uk: Option<String>,
}

impl LocalizedText {
    #[must_use]
    pub fn clean(self) -> Self {
        Self {
            ru: clean_opt(self.ru),
            en: clean_opt(self.en),
            et: clean_opt(self.et),
            uk: clean_opt(self.uk),
        }
    }

    #[must_use]
    pub fn localize(&self, locale: &str) -> String {
        let first = match locale {
            "en" => &self.en,
            "et" => &self.et,
            "uk" => &self.uk,
            _ => &self.ru,
        };
        [first, &self.ru, &self.en, &self.et, &self.uk]
            .into_iter()
            .filter_map(|v| v.as_deref())
            .map(str::trim)
            .find(|v| !v.is_empty())
            .unwrap_or("")
            .to_string()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EventVenue {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street_address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub district: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lat: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lon: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Speaker {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TopicSection {
    pub title: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TicketOffer {
    pub price: f64,
    pub currency: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub availability: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaImage {
    pub url: String,
    pub alt: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EventRecord {
    pub id: String,
    pub slug: String,
    pub start_date: String,
    #[serde(default = "default_event_status")]
    pub status: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub title: LocalizedText,
    #[serde(default)]
    pub description: LocalizedText,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_start_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paragraphs: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topics_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topics: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic_sections: Option<Vec<TopicSection>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_question: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub venue: Option<EventVenue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speakers: Option<Vec<Speaker>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offers: Option<Vec<TicketOffer>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<MediaImage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gallery: Option<Vec<MediaImage>>,
}

fn default_event_status() -> String {
    "scheduled".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArticleRecord {
    pub id: String,
    pub slug: String,
    pub kind: String,
    pub status: String,
    pub published_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub title: LocalizedText,
    #[serde(default)]
    pub summary: LocalizedText,
    #[serde(default)]
    pub body: LocalizedText,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<MediaImage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EventsCatalog {
    pub venues: Vec<EventVenue>,
    pub events: Vec<EventRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArticlesCatalog {
    pub articles: Vec<ArticleRecord>,
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim().to_string();
        (!trimmed.is_empty()).then_some(trimmed)
    })
}

fn clean_vec(value: Option<Vec<String>>) -> Option<Vec<String>> {
    let items: Vec<String> = value?
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    (!items.is_empty()).then_some(items)
}

pub fn is_valid_ident(s: &str) -> bool {
    crate::verified_rules::is_valid_ident_bytes(s.as_bytes())
}

pub fn validate_http_url(raw: &str) -> Result<(), ModelError> {
    validate_safe_href(raw).map_err(|e| ModelError::Invalid(e.to_string()))?;
    let parsed = Url::parse(raw).map_err(|e| ModelError::Invalid(format!("invalid URL: {e}")))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(ModelError::Invalid(format!(
            "unsupported URL scheme: {}",
            parsed.scheme()
        )));
    }
    Ok(())
}

/// Sanitize an event record from incoming JSON.
pub fn sanitize_event_record(mut ev: EventRecord) -> Result<EventRecord, ModelError> {
    ev.id = ev.id.trim().to_string();
    ev.slug = ev.slug.trim().to_string();
    if ev.id.is_empty() {
        return Err(ModelError::Invalid("Event id is required".to_string()));
    }
    if ev.slug.is_empty() {
        return Err(ModelError::Invalid("Event slug is required".to_string()));
    }
    ev.start_date = ev.start_date.trim().to_string();
    ev.status = ev.status.trim().to_string();
    if ev.status.is_empty() {
        ev.status = "scheduled".to_string();
    }
    ev.category = ev.category.trim().to_string();
    ev.title = ev.title.clean();
    ev.description = ev.description.clean();
    ev.end_date = clean_opt(ev.end_date);
    ev.previous_start_date = clean_opt(ev.previous_start_date);
    ev.paragraphs = clean_vec(ev.paragraphs);
    ev.topics = clean_vec(ev.topics);
    ev.topics_title = if ev.topics.is_some() || ev.topic_sections.is_some() {
        clean_opt(ev.topics_title)
    } else {
        None
    };
    ev.topic_sections = ev.topic_sections.and_then(|list| {
        let cleaned: Vec<TopicSection> = list
            .into_iter()
            .filter_map(|s| {
                let title = s.title.trim().to_string();
                let items = clean_vec(Some(s.items))?;
                (!title.is_empty()).then_some(TopicSection { title, items })
            })
            .collect();
        (!cleaned.is_empty()).then_some(cleaned)
    });
    ev.audience = clean_vec(ev.audience);
    ev.audience_title = if ev.audience.is_some() {
        clean_opt(ev.audience_title)
    } else {
        None
    };
    ev.key_question = clean_opt(ev.key_question);
    ev.closing_note = clean_opt(ev.closing_note);
    ev.format = clean_opt(ev.format);
    ev.registration_url = clean_opt(ev.registration_url);
    ev.registration_note = clean_opt(ev.registration_note);
    ev.ticket_note = clean_opt(ev.ticket_note);
    ev.source_url = clean_opt(ev.source_url);
    ev.venue = ev.venue.and_then(|v| {
        let cleaned = EventVenue {
            name: clean_opt(v.name),
            street_address: clean_opt(v.street_address),
            postal_code: clean_opt(v.postal_code),
            district: clean_opt(v.district),
            lat: v.lat.filter(|x| x.is_finite()),
            lon: v.lon.filter(|x| x.is_finite()),
        };
        let has_any = cleaned.name.is_some()
            || cleaned.street_address.is_some()
            || cleaned.postal_code.is_some()
            || cleaned.district.is_some()
            || cleaned.lat.is_some()
            || cleaned.lon.is_some();
        has_any.then_some(cleaned)
    });
    ev.speakers = ev.speakers.and_then(|list| {
        let cleaned: Vec<Speaker> = list
            .into_iter()
            .filter_map(|s| {
                let name = s.name.trim().to_string();
                (!name.is_empty()).then_some(Speaker {
                    name,
                    role: clean_opt(s.role),
                })
            })
            .collect();
        (!cleaned.is_empty()).then_some(cleaned)
    });
    ev.languages = ev.languages.and_then(|list| {
        let mut seen = HashSet::new();
        let cleaned: Vec<String> = list
            .into_iter()
            .filter(|l| matches!(l.as_str(), "ru" | "en" | "et") && seen.insert(l.clone()))
            .collect();
        (!cleaned.is_empty()).then_some(cleaned)
    });
    ev.offers = ev.offers.and_then(|list| {
        let cleaned: Vec<TicketOffer> = list
            .into_iter()
            .filter_map(|o| {
                let url = o.url.trim().to_string();
                let price = if o.price.is_finite() { o.price } else { 0.0 };
                let availability = o
                    .availability
                    .filter(|a| matches!(a.as_str(), "available" | "sold-out"));
                (!url.is_empty() || o.price.is_finite()).then_some(TicketOffer {
                    price,
                    currency: "EUR".to_string(),
                    url,
                    availability,
                })
            })
            .collect();
        (!cleaned.is_empty()).then_some(cleaned)
    });
    ev.image = ev.image.and_then(clean_media_image);
    ev.gallery = ev.gallery.and_then(|items| {
        let cleaned: Vec<_> = items.into_iter().filter_map(clean_media_image).collect();
        (!cleaned.is_empty()).then_some(cleaned)
    });
    Ok(ev)
}

fn clean_media_image(im: MediaImage) -> Option<MediaImage> {
    let url = im.url.trim().to_string();
    let alt = im.alt.trim().to_string();
    (!url.is_empty() && !alt.is_empty() && im.width > 0 && im.height > 0).then_some(MediaImage {
        url,
        alt,
        width: im.width,
        height: im.height,
    })
}

/// Validate a collection of events (unique IDs/slugs, valid dates, valid statuses, URLs).
pub fn validate_events(events: &[EventRecord]) -> Result<(), ModelError> {
    let mut ids = HashSet::with_capacity(events.len());
    let mut slugs = HashSet::with_capacity(events.len());
    for ev in events {
        if !is_valid_ident(&ev.id) {
            return Err(ModelError::Invalid(format!("Invalid event id: {}", ev.id)));
        }
        if !is_valid_ident(&ev.slug) {
            return Err(ModelError::Invalid(format!(
                "Invalid event slug: {}",
                ev.slug
            )));
        }
        if !ids.insert(&ev.id) {
            return Err(ModelError::Invalid(format!(
                "Duplicate event id: {}",
                ev.id
            )));
        }
        if !slugs.insert(&ev.slug) {
            return Err(ModelError::Invalid(format!(
                "Duplicate event slug: {}",
                ev.slug
            )));
        }
        if !matches!(
            ev.status.as_str(),
            "scheduled" | "cancelled" | "postponed" | "rescheduled" | "completed"
        ) {
            return Err(ModelError::Invalid(format!(
                "Invalid event status: {}",
                ev.status
            )));
        }
        if ev.category.trim().is_empty() {
            return Err(ModelError::Invalid(format!(
                "Event {} requires a category",
                ev.id
            )));
        }
        if ev.title.localize("ru").is_empty() {
            return Err(ModelError::Invalid(format!(
                "Event {} requires a title",
                ev.id
            )));
        }
        if ev.description.localize("ru").is_empty() {
            return Err(ModelError::Invalid(format!(
                "Event {} requires a description",
                ev.id
            )));
        }
        let start = parse_iso_datetime(&ev.start_date)
            .ok_or_else(|| ModelError::Invalid(format!("Invalid startDate: {}", ev.start_date)))?;
        if let Some(end_str) = &ev.end_date {
            let end = parse_iso_datetime(end_str)
                .ok_or_else(|| ModelError::Invalid(format!("Invalid endDate: {end_str}")))?;
            if end <= start {
                return Err(ModelError::Invalid(format!(
                    "Event {} endDate must be after startDate",
                    ev.id
                )));
            }
        }
        if let Some(prev) = &ev.previous_start_date {
            if parse_iso_datetime(prev).is_none() {
                return Err(ModelError::Invalid(format!(
                    "Invalid previousStartDate: {prev}"
                )));
            }
        }
        if let Some(url) = &ev.registration_url {
            validate_http_url(url)?;
        }
        if let Some(url) = &ev.source_url {
            validate_http_url(url)?;
        }
        if let Some(offers) = &ev.offers {
            for offer in offers {
                if !offer.price.is_finite() || offer.price < 0.0 {
                    return Err(ModelError::Invalid("Invalid offer price".to_string()));
                }
                if !offer.url.is_empty() {
                    validate_http_url(&offer.url)?;
                }
            }
        }
    }
    Ok(())
}

/// Sanitize an article or news record.
pub fn sanitize_article_record(mut art: ArticleRecord) -> ArticleRecord {
    art.id = art.id.trim().to_string();
    art.slug = art.slug.trim().to_string();
    art.kind = art.kind.trim().to_lowercase();
    art.status = art.status.trim().to_lowercase();
    if art.kind.is_empty() {
        art.kind = "news".to_string();
    }
    if art.status.is_empty() {
        art.status = "draft".to_string();
    }
    art.published_at = art.published_at.trim().to_string();
    art.updated_at = clean_opt(art.updated_at);
    art.author = clean_opt(art.author);
    art.tags = clean_vec(art.tags);
    art.title = art.title.clean();
    art.summary = art.summary.clean();
    art.body = art.body.clean();
    art.source_url = clean_opt(art.source_url);
    art.image = art.image.and_then(clean_media_image);
    art
}

/// Validate a collection of articles/news records.
pub fn validate_articles(articles: &[ArticleRecord]) -> Result<(), ModelError> {
    let mut ids = HashSet::with_capacity(articles.len());
    let mut slugs = HashSet::with_capacity(articles.len());
    for art in articles {
        if !is_valid_ident(&art.id) {
            return Err(ModelError::Invalid(format!(
                "Invalid article id: {}",
                art.id
            )));
        }
        if !is_valid_ident(&art.slug) {
            return Err(ModelError::Invalid(format!(
                "Invalid article slug: {}",
                art.slug
            )));
        }
        if !ids.insert(&art.id) {
            return Err(ModelError::Invalid(format!(
                "Duplicate article id: {}",
                art.id
            )));
        }
        if !slugs.insert(&art.slug) {
            return Err(ModelError::Invalid(format!(
                "Duplicate article slug: {}",
                art.slug
            )));
        }
        if !matches!(art.kind.as_str(), "article" | "news") {
            return Err(ModelError::Invalid(format!(
                "Invalid article kind: {}",
                art.kind
            )));
        }
        if !matches!(art.status.as_str(), "published" | "draft") {
            return Err(ModelError::Invalid(format!(
                "Invalid article status: {}",
                art.status
            )));
        }
        if parse_iso_datetime(&art.published_at).is_none() {
            return Err(ModelError::Invalid(format!(
                "Invalid article publishedAt: {}",
                art.published_at
            )));
        }
        if let Some(updated) = &art.updated_at {
            if parse_iso_datetime(updated).is_none() {
                return Err(ModelError::Invalid(format!(
                    "Invalid article updatedAt: {updated}"
                )));
            }
        }
        if art.title.localize("ru").is_empty() {
            return Err(ModelError::Invalid(format!(
                "Article {} requires a title",
                art.id
            )));
        }
        if art.summary.localize("ru").is_empty() {
            return Err(ModelError::Invalid(format!(
                "Article {} requires a summary",
                art.id
            )));
        }
        if art.body.localize("ru").is_empty() {
            return Err(ModelError::Invalid(format!(
                "Article {} requires a body",
                art.id
            )));
        }
        if let Some(src) = &art.source_url {
            validate_http_url(src)?;
        }
    }
    Ok(())
}

/// Parse an RFC 3339 timestamp with explicit timezone offset.
#[must_use]
pub fn parse_iso_datetime(raw: &str) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(raw.trim()).ok()
}

fn parse_ascii_digits(bytes: &[u8]) -> Option<u16> {
    let mut value = 0u16;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        value = value * 10 + u16::from(b - b'0');
    }
    Some(value)
}

/// Resolve a local `YYYY-MM-DD` and `HH:MM` wall-clock time in `Europe/Tallinn` to RFC 3339.
pub fn to_tallinn_iso(date_str: &str, time_str: &str) -> Option<String> {
    let d = date_str.as_bytes();
    if d.len() != 10 || d[4] != b'-' || d[7] != b'-' {
        return None;
    }
    let year = i32::from(parse_ascii_digits(&d[0..4])?);
    let month = u32::from(parse_ascii_digits(&d[5..7])?);
    let day = u32::from(parse_ascii_digits(&d[8..10])?);

    let t = time_str.as_bytes();
    let (hour, min, sec) = match t.len() {
        5 if t[2] == b':' => (
            u32::from(parse_ascii_digits(&t[0..2])?),
            u32::from(parse_ascii_digits(&t[3..5])?),
            0,
        ),
        8 if t[2] == b':' && t[5] == b':' => (
            u32::from(parse_ascii_digits(&t[0..2])?),
            u32::from(parse_ascii_digits(&t[3..5])?),
            u32::from(parse_ascii_digits(&t[6..8])?),
        ),
        _ => return None,
    };
    let naive = chrono::NaiveDate::from_ymd_opt(year, month, day)?.and_hms_opt(hour, min, sec)?;
    let dt = naive.and_local_timezone(Tallinn).single()?;
    Some(dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
}

/// Compute live display status for an event at instant `now`.
#[must_use]
pub fn event_display_status(ev: &EventRecord, now: DateTime<Utc>) -> &'static str {
    match ev.status.as_str() {
        "cancelled" => return "cancelled",
        "postponed" => return "postponed",
        "completed" => return "completed",
        _ => {}
    }
    let Some(start) = parse_iso_datetime(&ev.start_date).map(|d| d.with_timezone(&Utc)) else {
        return "upcoming";
    };
    let end = ev
        .end_date
        .as_deref()
        .and_then(parse_iso_datetime)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|| start + Duration::hours(2));
    if now >= end {
        return "completed";
    }
    if now >= start {
        return "in-progress";
    }
    if let Some(offers) = &ev.offers {
        if offers
            .iter()
            .any(|o| o.availability.as_deref() == Some("available"))
        {
            return "registration-open";
        }
        if !offers.is_empty()
            && offers
                .iter()
                .all(|o| o.availability.as_deref() == Some("sold-out"))
        {
            return "sold-out";
        }
    }
    "upcoming"
}

/// Return Russian human status label.
#[must_use]
pub fn status_label(status: &str) -> &'static str {
    match status {
        "registration-open" => "Запись открыта",
        "sold-out" => "Мест нет",
        "cancelled" => "Отменено",
        "postponed" => "Перенесено",
        "in-progress" => "Идёт сейчас",
        "completed" => "Завершено",
        _ => "Запланировано",
    }
}

/// Compute stable slug key for a venue.
#[must_use]
pub fn venue_key(venue: Option<&EventVenue>) -> Option<String> {
    let v = venue?;
    let source = v.street_address.as_deref().or(v.name.as_deref())?;
    let mut out = String::with_capacity(source.len());
    let mut prev_dash = true;
    for c in source.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    if out.ends_with('-') {
        out.pop();
    }
    (!out.is_empty()).then_some(out)
}

/// Build human-readable venue label.
#[must_use]
pub fn venue_label(ev: &EventRecord) -> String {
    let Some(v) = &ev.venue else {
        return "Таллинн".to_string();
    };
    match (v.name.as_deref(), v.street_address.as_deref()) {
        (Some(name), Some(street)) => format!("{name}, {street}"),
        (Some(name), None) => name.to_string(),
        (None, Some(street)) => street.to_string(),
        (None, None) => "Таллинн".to_string(),
    }
}

/// Format an event's start date in Russian (`DD <month> YYYY`).
#[must_use]
pub fn format_event_date(start_date: &str) -> String {
    let Some(dt) = parse_iso_datetime(start_date).map(|d| d.with_timezone(&Tallinn)) else {
        return start_date.to_string();
    };
    let months = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ];
    let month_name = months[(dt.month().saturating_sub(1)) as usize];
    format!("{} {month_name} {}", dt.day(), dt.year())
}

/// Format an event's time range (`HH:MM–HH:MM`) in `Europe/Tallinn`.
#[must_use]
pub fn format_event_time(start_date: &str, end_date: Option<&str>) -> String {
    let Some(start) = parse_iso_datetime(start_date).map(|d| d.with_timezone(&Tallinn)) else {
        return String::new();
    };
    let start_str = format!("{:02}:{:02}", start.hour(), start.minute());
    if let Some(end_dt) = end_date
        .and_then(parse_iso_datetime)
        .map(|d| d.with_timezone(&Tallinn))
    {
        format!("{start_str}–{:02}:{:02}", end_dt.hour(), end_dt.minute())
    } else {
        start_str
    }
}

/// Format a ticket URL adding UTM tags for `fienta.com`.
#[must_use]
pub fn build_ticket_url(raw: &str, slug: &str) -> String {
    let Ok(mut parsed) = Url::parse(raw) else {
        return raw.to_string();
    };
    if parsed.host_str() == Some("fienta.com")
        && !parsed.query_pairs().any(|(k, _)| k == "utm_source")
    {
        parsed
            .query_pairs_mut()
            .append_pair("utm_source", "gantclub.ee")
            .append_pair("utm_medium", "site")
            .append_pair("utm_campaign", slug);
    }
    parsed.to_string()
}

fn push_escaped_ics(out: &mut String, input: &str) {
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\r' => {}
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
}

fn write_ics_utc(out: &mut String, dt: DateTime<Utc>) {
    let _ = write!(
        out,
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        dt.year(),
        dt.month(),
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second()
    );
}

fn append_ics_vevent(out: &mut String, ev: &EventRecord, include_status: bool) {
    let start = parse_iso_datetime(&ev.start_date)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(Utc::now);
    let end = ev
        .end_date
        .as_deref()
        .and_then(parse_iso_datetime)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|| start + Duration::hours(2));
    out.push_str("BEGIN:VEVENT\r\nUID:");
    out.push_str(&ev.id);
    out.push_str("@gantclub.ee\r\nDTSTAMP:");
    write_ics_utc(out, start);
    out.push_str("\r\nDTSTART:");
    write_ics_utc(out, start);
    out.push_str("\r\nDTEND:");
    write_ics_utc(out, end);
    if include_status {
        out.push_str("\r\nSTATUS:");
        out.push_str(if ev.status == "cancelled" {
            "CANCELLED"
        } else {
            "CONFIRMED"
        });
    }
    out.push_str("\r\nSUMMARY:");
    push_escaped_ics(out, &ev.title.localize("ru"));
    out.push_str("\r\nDESCRIPTION:");
    push_escaped_ics(out, &ev.description.localize("ru"));
    out.push_str("\r\nLOCATION:");
    push_escaped_ics(out, &venue_label(ev));
    out.push_str("\\, Таллинн\r\nURL:");
    out.push_str(SITE_ORIGIN);
    out.push_str("/events/");
    out.push_str(&ev.slug);
    out.push_str("/\r\nEND:VEVENT\r\n");
}

/// Build an RFC 5545 `.ics` calendar document for an event.
#[must_use]
pub fn build_event_ics(ev: &EventRecord) -> String {
    let mut out = String::with_capacity(512);
    out.push_str(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//GANT Club//Events//RU\r\nCALSCALE:GREGORIAN\r\n",
    );
    append_ics_vevent(&mut out, ev, false);
    out.push_str("END:VCALENDAR\r\n");
    out
}

/// Build an RFC 5545 `.ics` subscription feed across club events.
#[must_use]
pub fn build_club_calendar_ics(
    events: &[EventRecord],
    upcoming_only: bool,
    now: DateTime<Utc>,
) -> String {
    let mut selected: Vec<&EventRecord> = events
        .iter()
        .filter(|ev| {
            if ev.status == "postponed" {
                return false;
            }
            if upcoming_only {
                return ev.status != "cancelled" && event_display_status(ev, now) != "completed";
            }
            true
        })
        .collect();
    selected.sort_by_key(|ev| parse_iso_datetime(&ev.start_date).map(|d| d.timestamp()));
    let mut out = String::with_capacity(512 + selected.len() * 384);
    out.push_str(
        "BEGIN:VCALENDAR\r\n\
         VERSION:2.0\r\n\
         PRODID:-//GANT Club Tallinn//Events Calendar//RU\r\n\
         CALSCALE:GREGORIAN\r\n\
         METHOD:PUBLISH\r\n\
         NAME:GANT Club Tallinn\r\n\
         X-WR-CALNAME:GANT Club Tallinn\r\n\
         X-WR-CALDESC:Дискуссионный клуб и встречи в Таллинне — https://gantclub.ee\r\n\
         X-WR-TIMEZONE:Europe/Tallinn\r\n\
         REFRESH-INTERVAL;VALUE=DURATION:PT6H\r\n\
         X-PUBLISHED-TTL:PT6H\r\n",
    );
    for ev in selected {
        append_ics_vevent(&mut out, ev, true);
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

/// Build a Google Calendar template URL for an event.
#[must_use]
pub fn build_google_calendar_url(ev: &EventRecord) -> String {
    let start = parse_iso_datetime(&ev.start_date)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(Utc::now);
    let end = ev
        .end_date
        .as_deref()
        .and_then(parse_iso_datetime)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|| start + Duration::hours(2));
    let mut dates = String::with_capacity(33);
    write_ics_utc(&mut dates, start);
    dates.push('/');
    write_ics_utc(&mut dates, end);
    let location = format!("{}, Таллинн", venue_label(ev));
    let mut ser = url::form_urlencoded::Serializer::new(String::from(
        "https://calendar.google.com/calendar/render?",
    ));
    ser.append_pair("action", "TEMPLATE")
        .append_pair("text", &ev.title.localize("ru"))
        .append_pair("dates", &dates)
        .append_pair("details", &ev.description.localize("ru"))
        .append_pair("location", &location);
    ser.finish()
}

/// Parse raw event-announcement text into an article/event slug (Cyrillic transliteration).
#[must_use]
pub fn slugify_russian(input: &str) -> String {
    let mut out = String::with_capacity(input.len().min(64));
    let mut prev_dash = true;
    for ch in input.trim().chars().flat_map(char::to_lowercase) {
        if out.len() >= 64 {
            break;
        }
        let mapped = match ch {
            'а' => "a",
            'б' => "b",
            'в' => "v",
            'г' => "g",
            'д' => "d",
            'е' => "e",
            'ё' => "yo",
            'ж' => "zh",
            'з' => "z",
            'и' => "i",
            'й' => "y",
            'к' => "k",
            'л' => "l",
            'м' => "m",
            'н' => "n",
            'о' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' => "u",
            'ф' => "f",
            'х' => "kh",
            'ц' => "ts",
            'ч' => "ch",
            'ш' => "sh",
            'щ' => "shch",
            'ъ' | 'ь' => "",
            'ы' => "y",
            'э' => "e",
            'ю' => "yu",
            'я' => "ya",
            c if c.is_ascii_alphanumeric() => {
                out.push(c);
                prev_dash = false;
                continue;
            }
            _ => {
                if !prev_dash {
                    out.push('-');
                    prev_dash = true;
                }
                continue;
            }
        };
        if !mapped.is_empty() {
            out.push_str(mapped);
            prev_dash = false;
        }
    }
    if out.len() > 64 {
        out.truncate(64);
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "event".to_string()
    } else {
        out
    }
}
