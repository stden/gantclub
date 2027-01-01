use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use gantclub_backend::models::{
    build_club_calendar_ics, build_event_ics, build_google_calendar_url, build_ticket_url,
    event_display_status, format_event_date, format_event_time, sanitize_article_record,
    sanitize_event_record, slugify_russian, to_tallinn_iso, validate_articles, validate_events,
    venue_key, EventRecord, TicketOffer,
};
use serde_json::{from_value, json, to_value, Value};
use url::Url;

fn event() -> Value {
    json!({
        "id": "event-1",
        "slug": "summer-talk",
        "startDate": "2026-07-14T19:00:00+03:00",
        "category": "Дискуссия",
        "title": {"ru": "Встреча"},
        "description": {"ru": "Летняя дискуссия"}
    })
}

fn article() -> Value {
    json!({
        "id": "article-1",
        "slug": "summer-news",
        "kind": "news",
        "status": "published",
        "publishedAt": "2026-07-14T16:00:00Z",
        "title": {"ru": "Итоги"},
        "summary": {"ru": "Краткий обзор"},
        "body": {"ru": "О чём говорили на встрече"}
    })
}

#[test]
fn event_validation_rejects_bad_fields_and_compares_instants_across_offsets() {
    let mut valid = event();
    valid["endDate"] = json!("2026-07-14T16:01:00Z");
    valid["offers"] = json!([{"price": 0, "currency": "EUR", "url": "https://fienta.com/talk"}]);
    validate_events(&[from_value(valid.clone()).unwrap()]).unwrap();

    for (field, value) in [
        ("id", json!("")),
        ("slug", json!("two--dashes")),
        ("status", json!("draft")),
        ("category", json!("  ")),
        ("title", json!({"ru": " "})),
        ("description", json!({})),
        ("startDate", json!("2026-07-14T16:00:00")),
        ("endDate", json!("invalid")),
        ("endDate", json!("2026-07-14T16:00:00Z")),
        ("endDate", json!("2026-07-14T15:59:59Z")),
        ("previousStartDate", json!("2026-02-30T12:00:00Z")),
        ("registrationUrl", json!("/tickets")),
        ("sourceUrl", json!("mailto:test@example.org")),
        (
            "offers",
            json!([{"price": -1, "currency": "EUR", "url": ""}]),
        ),
        (
            "offers",
            json!([{"price": 1, "currency": "EUR", "url": "javascript:void(0)"}]),
        ),
    ] {
        let mut bad = valid.clone();
        bad[field] = value;
        assert!(
            validate_events(&[from_value(bad.clone()).unwrap()]).is_err(),
            "accepted {bad}"
        );
    }
}

#[test]
fn article_validation_requires_valid_metadata_and_nonblank_copy() {
    let mut valid = article();
    valid["updatedAt"] = json!("2026-07-14T18:00:00Z");
    valid["sourceUrl"] = json!("https://example.org/news");
    validate_articles(&[from_value(valid.clone()).unwrap()]).unwrap();

    for (field, value) in [
        ("id", json!("UPPER")),
        ("slug", json!("trailing-")),
        ("kind", json!("event")),
        ("status", json!("scheduled")),
        ("publishedAt", json!("2026-07-14")),
        ("updatedAt", json!("yesterday")),
        ("title", json!({})),
        ("summary", json!({"ru": " "})),
        ("body", json!({})),
        ("sourceUrl", json!("javascript:void(0)")),
    ] {
        let mut bad = valid.clone();
        bad[field] = value;
        assert!(
            validate_articles(&[from_value(bad.clone()).unwrap()]).is_err(),
            "accepted {bad}"
        );
    }
}

#[test]
fn each_catalog_requires_both_unique_ids_and_unique_slugs() {
    for (changed, valid) in [
        (&["id", "slug"][..], true),
        (&["id"], false),
        (&["slug"], false),
    ] {
        let mut second_event = event();
        let mut second_article = article();
        for &key in changed {
            second_event[key] = json!("other");
            second_article[key] = json!("other");
        }
        let events = [
            from_value(event()).unwrap(),
            from_value(second_event).unwrap(),
        ];
        assert_eq!(
            validate_events(&events).is_ok(),
            valid,
            "changed {changed:?}"
        );
        let articles = [
            from_value(article()).unwrap(),
            from_value(second_article).unwrap(),
        ];
        assert_eq!(
            validate_articles(&articles).is_ok(),
            valid,
            "changed {changed:?}"
        );
    }
}

#[test]
fn event_cleanup_preserves_usable_nested_content_and_removes_empty_entries() {
    let mut raw = event();
    raw["status"] = json!(" ");
    raw["languages"] = json!(["et", "ru", "et", "fr"]);
    raw["speakers"] = json!([{"name":" "}, {"name":" Анна ", "role":" "}]);
    raw["venue"] = json!({"name":" ", "streetAddress":" Tondi 27 ", "lat":59.4, "lon":24.7});
    raw["topicSections"] = json!([
        {"title":" ", "items":["discard"]},
        {"title":"Empty", "items":[" "]},
        {"title":" Вопросы ", "items":[" ", " Почему? "]}
    ]);
    raw["audience"] = json!([" "]);
    raw["audienceTitle"] = json!("Для кого");
    raw["image"] = json!({"url":"photo.jpg", "alt":"Фото", "width":0, "height":100});
    raw["offers"] = json!([{"price":10, "currency":"USD", "url":" https://fienta.com/talk ", "availability":"unknown"}]);

    let cleaned = sanitize_event_record(from_value(raw).unwrap()).unwrap();
    validate_events(std::slice::from_ref(&cleaned)).unwrap();
    assert_eq!(
        venue_key(cleaned.venue.as_ref()).as_deref(),
        Some("tondi-27")
    );
    let data = to_value(cleaned).unwrap();
    assert_eq!(data["status"], "scheduled");
    assert_eq!(data["languages"], json!(["et", "ru"]));
    assert_eq!(data["speakers"], json!([{"name":"Анна"}]));
    assert_eq!(
        data["venue"],
        json!({"streetAddress":"Tondi 27", "lat":59.4, "lon":24.7})
    );
    assert_eq!(
        data["topicSections"],
        json!([{"title":"Вопросы", "items":["Почему?"]}])
    );
    assert_eq!(
        data["offers"],
        json!([{"price":10.0, "currency":"EUR", "url":"https://fienta.com/talk"}])
    );
    for key in ["audience", "audienceTitle", "image"] {
        assert!(data.get(key).is_none(), "retained {key}");
    }
}

#[test]
fn generated_slugs_collapse_separators_and_avoid_trailing_dashes_after_truncation() {
    assert_eq!(
        slugify_russian("Ёж, щука и чай — GANT 2026"),
        "yozh-shchuka-i-chay-gant-2026"
    );
    assert_eq!(slugify_russian("..."), "event");
    let prefix = "a".repeat(63);
    assert_eq!(slugify_russian(&format!("{prefix} - тест")), prefix);
}

#[test]
fn article_cleanup_defaults_to_a_draft_and_falls_back_to_available_translations() {
    let mut raw = article();
    raw["kind"] = json!(" ");
    raw["status"] = json!("");
    raw["title"] = json!({"ru":" ", "en":" News ", "et":" Uudised "});
    raw["tags"] = json!([" Tallinn ", " ", "club"]);
    raw["author"] = json!(" ");
    raw["image"] = json!({"url":" photo.jpg ", "alt":" Фото ", "width":100, "height":50});

    let cleaned = sanitize_article_record(from_value(raw).unwrap());
    validate_articles(std::slice::from_ref(&cleaned)).unwrap();
    assert_eq!(cleaned.kind, "news");
    assert_eq!(cleaned.status, "draft");
    assert_eq!(cleaned.title.localize("ru"), "News");
    assert_eq!(cleaned.title.localize("et"), "Uudised");
    assert_eq!(cleaned.tags.unwrap(), ["Tallinn", "club"]);
    assert!(cleaned.author.is_none());
    assert_eq!(cleaned.image.unwrap().alt, "Фото");
}

#[test]
fn event_status_prioritizes_manual_changes_then_time_then_ticket_availability() {
    let mut ev: EventRecord = from_value(event()).unwrap();
    let start: DateTime<Utc> = "2026-07-14T16:00:00Z".parse().unwrap();
    let before = start - Duration::seconds(1);
    let sold = TicketOffer {
        price: 10.0,
        currency: "EUR".into(),
        url: "https://fienta.com/talk".into(),
        availability: Some("sold-out".into()),
    };
    assert_eq!(event_display_status(&ev, before), "upcoming");
    ev.offers = Some(vec![sold.clone()]);
    assert_eq!(event_display_status(&ev, before), "sold-out");
    ev.offers = Some(vec![
        sold.clone(),
        TicketOffer {
            availability: Some("available".into()),
            ..sold
        },
    ]);
    assert_eq!(event_display_status(&ev, before), "registration-open");
    assert_eq!(event_display_status(&ev, start), "in-progress");
    assert_eq!(
        event_display_status(&ev, start + Duration::hours(2)),
        "completed"
    );
    ev.end_date = Some("2026-07-14T16:30:00Z".into());
    assert_eq!(
        event_display_status(&ev, start + Duration::minutes(30)),
        "completed"
    );
    for status in ["cancelled", "postponed", "completed"] {
        ev.status = status.into();
        assert_eq!(event_display_status(&ev, start), status);
    }
}

#[test]
fn tallinn_wall_clock_rejects_repeated_times_and_formats_across_date_changes() {
    assert_eq!(to_tallinn_iso("2026-10-25", "03:30"), None);
    assert_eq!(
        to_tallinn_iso("2026-10-25", "04:00:30").as_deref(),
        Some("2026-10-25T04:00:30+02:00")
    );
    assert_eq!(format_event_date("2026-12-31T22:30:00Z"), "1 января 2027");
    assert_eq!(
        format_event_time("2026-03-29T00:30:00Z", Some("2026-03-29T01:30:00Z")),
        "02:30–04:30"
    );
}

#[test]
fn calendar_exports_use_utc_and_escape_text_for_each_format() {
    let mut raw = event();
    raw["title"] = json!({"ru":"Клуб, чай; кофе & сок"});
    raw["description"] = json!({"ru":"A\\B\r\nC"});
    raw["venue"] = json!({"name":"GANT", "streetAddress":"Tondi 27"});
    let ev = from_value(raw).unwrap();
    let ics = build_event_ics(&ev);
    assert!(ics.contains("DTSTART:20260714T160000Z\r\nDTEND:20260714T180000Z\r\n"));
    assert!(ics.contains("SUMMARY:Клуб\\, чай\\; кофе & сок\r\n"));
    assert!(ics.contains("DESCRIPTION:A\\\\B\\nC\r\n"));
    assert!(ics.contains("LOCATION:GANT\\, Tondi 27\\, Таллинн\r\n"));
    assert!(ics.contains("URL:https://gantclub.ee/events/summer-talk/\r\n"));

    let url = Url::parse(&build_google_calendar_url(&ev)).unwrap();
    let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(query["dates"], "20260714T160000Z/20260714T180000Z");
    assert_eq!(query["text"], "Клуб, чай; кофе & сок");
    assert_eq!(query["details"], "A\\B\r\nC");
    assert_eq!(query["location"], "GANT, Tondi 27, Таллинн");

    let mut cancelled_raw = event();
    cancelled_raw["id"] = json!("event-cancelled");
    cancelled_raw["slug"] = json!("cancelled-talk");
    cancelled_raw["status"] = json!("cancelled");
    let cancelled_ev: EventRecord = from_value(cancelled_raw).unwrap();

    let mut postponed_raw = event();
    postponed_raw["id"] = json!("event-postponed");
    postponed_raw["slug"] = json!("postponed-talk");
    postponed_raw["status"] = json!("postponed");
    let postponed_ev: EventRecord = from_value(postponed_raw).unwrap();

    let mut completed_raw = event();
    completed_raw["id"] = json!("event-completed");
    completed_raw["slug"] = json!("completed-talk");
    completed_raw["startDate"] = json!("2026-06-01T19:00:00+03:00");
    let completed_ev: EventRecord = from_value(completed_raw).unwrap();

    let mid_now = DateTime::parse_from_rfc3339("2026-07-01T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let feed_all = build_club_calendar_ics(
        &[
            ev.clone(),
            completed_ev.clone(),
            cancelled_ev.clone(),
            postponed_ev.clone(),
        ],
        false,
        mid_now,
    );
    assert!(feed_all.contains("X-WR-CALNAME:GANT Club Tallinn\r\n"));
    assert!(feed_all.contains("UID:event-1@gantclub.ee\r\n"));
    assert!(feed_all.contains("UID:event-completed@gantclub.ee\r\n"));
    assert!(feed_all.contains("UID:event-cancelled@gantclub.ee\r\n"));
    assert!(feed_all.contains("STATUS:CONFIRMED\r\n"));
    assert!(feed_all.contains("STATUS:CANCELLED\r\n"));
    assert!(!feed_all.contains("UID:event-postponed@gantclub.ee"));

    let feed_upcoming = build_club_calendar_ics(
        &[ev, completed_ev, cancelled_ev, postponed_ev],
        true,
        mid_now,
    );
    assert!(feed_upcoming.contains("UID:event-1@gantclub.ee\r\n"));
    assert!(!feed_upcoming.contains("UID:event-completed@gantclub.ee"));
    assert!(!feed_upcoming.contains("UID:event-cancelled@gantclub.ee"));
    assert!(!feed_upcoming.contains("UID:event-postponed@gantclub.ee"));
}

#[test]
fn ticket_urls_preserve_existing_attribution_and_only_tag_fienta() {
    let tagged = build_ticket_url("https://fienta.com/talk?ticket=1", "summer-talk");
    assert_eq!(tagged, "https://fienta.com/talk?ticket=1&utm_source=gantclub.ee&utm_medium=site&utm_campaign=summer-talk");
    assert_eq!(build_ticket_url(&tagged, "other"), tagged);
    for url in [
        "https://fienta.com/talk?utm_source=partner",
        "https://fienta.com.example.org/talk",
        "/tickets",
    ] {
        assert_eq!(build_ticket_url(url, "summer-talk"), url);
    }
}

#[test]
fn remaining_model_fallbacks_status_labels_and_validation_edges() {
    use gantclub_backend::models::{status_label, venue_label, EventVenue, LocalizedText};

    // LocalizedText fallback branches
    let en_only = LocalizedText {
        ru: None,
        en: Some("Hello".into()),
        et: None,
        uk: None,
    };
    assert_eq!(en_only.localize("en"), "Hello");
    let et_only = LocalizedText {
        ru: None,
        en: None,
        et: Some("Tere".into()),
        uk: None,
    };
    assert_eq!(et_only.localize("et"), "Tere");
    assert_eq!(et_only.localize("ru"), "Tere");
    let uk_only = LocalizedText {
        ru: None,
        en: None,
        et: None,
        uk: Some("Привіт".into()),
    };
    assert_eq!(uk_only.localize("uk"), "Привіт");
    assert_eq!(LocalizedText::default().localize("ru"), "");

    // Missing id/slug sanitization errors
    let mut bad_ev: EventRecord = from_value(event()).unwrap();
    bad_ev.id = " ".into();
    assert!(sanitize_event_record(bad_ev.clone()).is_err());
    bad_ev.id = "ok".into();
    bad_ev.slug = " ".into();
    assert!(sanitize_event_record(bad_ev).is_err());

    // venue_key & venue_label edge cases
    assert_eq!(venue_key(None), None);
    assert_eq!(venue_key(Some(&Default::default())), None);
    assert_eq!(
        venue_key(Some(&EventVenue {
            street_address: Some("  Lootsi  8! ".into()),
            ..Default::default()
        }))
        .as_deref(),
        Some("lootsi-8")
    );
    let mut empty_venue_ev: EventRecord = from_value(event()).unwrap();
    empty_venue_ev.venue = None;
    assert_eq!(venue_label(&empty_venue_ev), "Таллинн");
    empty_venue_ev.venue = Some(EventVenue {
        name: Some("IMO Lounge".into()),
        ..Default::default()
    });
    assert_eq!(venue_label(&empty_venue_ev), "IMO Lounge");
    empty_venue_ev.venue = Some(EventVenue {
        street_address: Some("Lootsi 8".into()),
        ..Default::default()
    });
    assert_eq!(venue_label(&empty_venue_ev), "Lootsi 8");
    empty_venue_ev.venue = Some(Default::default());
    assert_eq!(venue_label(&empty_venue_ev), "Таллинн");

    // venue with only postalCode / district / lat / lon
    let mut v_ev = event();
    for (k, val) in [
        ("postalCode", json!("10111")),
        ("district", json!("Kalamaja")),
        ("lat", json!(59.4)),
        ("lon", json!(24.7)),
    ] {
        v_ev["venue"] = json!({ k: val });
        let cleaned = sanitize_event_record(from_value(v_ev.clone()).unwrap()).unwrap();
        assert!(cleaned.venue.is_some());
    }

    // Offers with NaN-like/empty url handling & image invalid cases
    let mut offer_ev: EventRecord = from_value(event()).unwrap();
    offer_ev.offers = Some(vec![TicketOffer {
        price: f64::NAN,
        currency: "EUR".into(),
        url: "https://fienta.com/x".into(),
        availability: Some("available".into()),
    }]);
    let cleaned_offer_ev = sanitize_event_record(offer_ev).unwrap();
    assert_eq!(cleaned_offer_ev.offers.unwrap()[0].price, 0.0);

    let mut invalid_img_ev = event();
    invalid_img_ev["image"] = json!({"url": " ", "alt": "x", "width": 10, "height": 10});
    assert!(sanitize_event_record(from_value(invalid_img_ev).unwrap())
        .unwrap()
        .image
        .is_none());

    // Validation: offer invalid http URL
    let mut bad_offer_url = event();
    bad_offer_url["offers"] = json!([{"price": 10, "currency": "EUR", "url": "ftp://bad"}]);
    assert!(validate_events(&[from_value(bad_offer_url).unwrap()]).is_err());

    // Validation: invalid previousStartDate
    let mut bad_prev = event();
    bad_prev["previousStartDate"] = json!("not-a-date");
    assert!(validate_events(&[from_value(bad_prev).unwrap()]).is_err());

    // event_display_status invalid startDate & all sold-out & status_label arms
    let mut bad_start_ev: EventRecord = from_value(event()).unwrap();
    bad_start_ev.start_date = "invalid".into();
    assert_eq!(event_display_status(&bad_start_ev, Utc::now()), "upcoming");
    assert_eq!(format_event_date("invalid"), "invalid");
    assert_eq!(format_event_time("invalid", None), "");
    assert_eq!(status_label("registration-open"), "Запись открыта");
    assert_eq!(status_label("sold-out"), "Мест нет");
    assert_eq!(status_label("cancelled"), "Отменено");
    assert_eq!(status_label("postponed"), "Перенесено");
    assert_eq!(status_label("in-progress"), "Идёт сейчас");
    assert_eq!(status_label("completed"), "Завершено");
    assert_eq!(status_label("upcoming"), "Запланировано");

    // slugify covering Cyrillic ф, ы, э, ю, я
    assert_eq!(slugify_russian("ф ы э ю я ъ ь"), "f-y-e-yu-ya");
}

#[test]
fn tallinn_iso_parser_and_long_cyrillic_slug_handle_boundaries() {
    for (date, time) in [
        ("2026-12-1", "18:30"),
        ("2026-12-010", "18:30"),
        ("2026-12-01", "9:00"),
        ("2026-12-01", "18:30:0"),
        ("2026-12-01", "18:30:000"),
        ("2026/12/01", "18:30"),
        ("2026-12-01", "18.30"),
        ("2026-12-01", "18:30.00"),
        ("202a-12-01", "18:30"),
        ("2026-1a-01", "18:30"),
        ("2026-12-0a", "18:30"),
        ("2026-12-01", "1a:30"),
        ("2026-12-01", "18:3a"),
        ("2026-12-01", "1a:30:00"),
        ("2026-12-01", "18:3a:00"),
        ("2026-12-01", "18:30:0a"),
        ("2026-12-01", "25:00"),
        ("2026-02-29", "18:30"),
        ("2026-03-29", "03:30"),
    ] {
        assert_eq!(to_tallinn_iso(date, time), None, "accepted {date} {time}");
    }
    assert_eq!(
        to_tallinn_iso("2028-02-29", "18:30").as_deref(),
        Some("2028-02-29T18:30:00+02:00")
    );
    assert_eq!(
        to_tallinn_iso("2026-07-15", "18:30").as_deref(),
        Some("2026-07-15T18:30:00+03:00")
    );

    let long_slug = slugify_russian(&"щ".repeat(20));
    assert_eq!(long_slug.len(), 64);
    assert!(!long_slug.ends_with('-'));
    assert!(long_slug.chars().all(|c| c.is_ascii_lowercase()));
}
#[test]
fn populated_audience_and_unspecified_ticket_availability_remain_consistent() {
    let mut raw = event();
    raw["audience"] = json!(["  Для всех  "]);
    raw["audienceTitle"] = json!("  Кому интересно  ");
    raw["previousStartDate"] = json!("2026-07-14T18:00:00+03:00");
    raw["offers"] = json!([
        {"price": 0.0, "currency": "EUR", "url": ""},
        {"price": 10.0, "currency": "EUR", "url": "https://fienta.com/demo", "availability": "sold-out"}
    ]);
    let record = sanitize_event_record(from_value(raw).unwrap()).unwrap();
    validate_events(std::slice::from_ref(&record)).unwrap();
    assert_eq!(
        record.audience.as_deref(),
        Some(&["Для всех".to_string()][..])
    );
    assert_eq!(record.audience_title.as_deref(), Some("Кому интересно"));
    let before = DateTime::parse_from_rfc3339("2026-07-13T00:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    assert_eq!(event_display_status(&record, before), "upcoming");
}

#[test]
fn slug_truncates_multi_letter_transliteration_at_the_byte_limit() {
    assert_eq!(slugify_russian("Хор"), "khor");
    let slug = slugify_russian(&format!("{}х", "a".repeat(63)));
    assert_eq!(slug.len(), 64);
    assert!(slug.bytes().all(|b| b.is_ascii_lowercase()));
}

#[test]
fn gallery_sanitization_keeps_valid_images_and_drops_incomplete_entries() {
    let mut raw = event();
    raw["gallery"] = json!([
        {"url": " /images/gallery/christmas-speakeasy-bar.webp ", "alt": " Атмосфера ", "width": 1200, "height": 675},
        {"url": "", "alt": "Нет ссылки", "width": 1200, "height": 675},
        {"url": "/images/gallery/zero.webp", "alt": "Нулевой размер", "width": 0, "height": 675}
    ]);
    let cleaned = sanitize_event_record(from_value(raw.clone()).unwrap()).unwrap();
    let gallery = cleaned.gallery.unwrap();
    assert_eq!(gallery.len(), 1);
    assert_eq!(
        gallery[0].url,
        "/images/gallery/christmas-speakeasy-bar.webp"
    );
    assert_eq!(gallery[0].alt, "Атмосфера");

    raw["gallery"] = json!([{"url": " ", "alt": " ", "width": 0, "height": 0}]);
    let dropped = sanitize_event_record(from_value(raw).unwrap()).unwrap();
    assert!(dropped.gallery.is_none());
}

#[test]
fn seed_json_articles_pass_rust_validation_and_sanitization() {
    use gantclub_backend::models::ArticleRecord;

    let seed_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../db/seed.json");
    let seed_raw = std::fs::read_to_string(&seed_path).expect("read db/seed.json");
    let seed: Value = serde_json::from_str(&seed_raw).expect("parse db/seed.json");
    let articles: Vec<ArticleRecord> =
        from_value(seed["articles"].clone()).expect("deserialize seed articles");

    validate_articles(&articles).expect("seed articles must pass Rust validation");
    for article in &articles {
        let sanitized = sanitize_article_record(article.clone());
        assert!(!sanitized.slug.is_empty());
    }

    for expected_slug in [
        "modern-web-and-gantclub-stack",
        "rust-and-svelte-profiling",
        "ai-agents-security-and-design",
        "local-llm-ollama-and-mcp",
        "llm-providers-and-docker",
    ] {
        let found = articles
            .iter()
            .find(|item| item.slug == expected_slug)
            .unwrap_or_else(|| panic!("missing seed article slug: {expected_slug}"));
        assert_eq!(found.status, "published");
    }
}
