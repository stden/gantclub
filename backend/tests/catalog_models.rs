use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use gantclub_backend::models::{
    build_event_ics, build_google_calendar_url, build_ticket_url, event_display_status,
    format_event_date, format_event_time, sanitize_article_record, sanitize_event_record,
    slugify_russian, to_tallinn_iso, validate_articles, validate_events, venue_key, EventRecord,
    TicketOffer,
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

    let cleaned = sanitize_article_record(from_value(raw).unwrap()).unwrap();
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
