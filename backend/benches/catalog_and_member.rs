#![forbid(unsafe_code)]
//! Benchmarks for event/article catalog validation, formatting, and member utilities.

use std::{
    collections::{HashMap, HashSet},
    hint::black_box,
};

use chrono::{TimeZone, Utc};
use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use gantclub_backend::{
    auth::{check_rate_limit, new_login_limiter, verify_username},
    fienta_sync::{
        build_safe_slug, classify_event_topic, html_to_paragraphs, parse_fienta_datetime_tallinn,
        strip_legal_entities,
    },
    member::{
        availability::{subscription_flags, ticket_in_stock},
        email::normalize_email,
        fienta::fienta_payment_url,
        store::{digest_hex, profile_from},
    },
    models::{
        build_google_calendar_url, event_display_status, format_event_date, format_event_time,
        sanitize_article_record, to_tallinn_iso, validate_articles, validate_events, venue_key,
        venue_label, ArticleRecord, EventRecord,
    },
    ollama::is_loopback_ollama_url,
    site_texts::{is_valid_text_key, merge_site_texts, SiteTextOverride},
};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct SeedCatalog {
    events: Vec<EventRecord>,
    articles: Vec<ArticleRecord>,
}

fn load_seed_catalog() -> SeedCatalog {
    let seed: SeedCatalog =
        serde_json::from_str(include_str!("../../db/seed.json")).expect("valid db/seed.json");
    assert!(!seed.events.is_empty(), "seed events must be non-empty");
    assert!(!seed.articles.is_empty(), "seed articles must be non-empty");
    assert!(validate_events(&seed.events).is_ok());
    assert!(validate_articles(&seed.articles).is_ok());
    seed
}

fn bench_catalog(c: &mut Criterion) {
    let seed = load_seed_catalog();
    let sample_event = seed.events.last().expect("at least one seed event").clone();
    let sample_article = seed
        .articles
        .first()
        .expect("at least one seed article")
        .clone();
    let now = Utc
        .with_ymd_and_hms(2026, 12, 16, 12, 0, 0)
        .single()
        .expect("valid instant");

    let mut group = c.benchmark_group("catalog");
    group.bench_function("validate_events_seed", |b| {
        b.iter(|| validate_events(black_box(&seed.events)).expect("valid seed events"));
    });
    group.bench_function("validate_articles_seed", |b| {
        b.iter(|| validate_articles(black_box(&seed.articles)).expect("valid seed articles"));
    });
    group.bench_function("sanitize_article", |b| {
        b.iter_batched(
            || sample_article.clone(),
            |art| sanitize_article_record(black_box(art)),
            BatchSize::SmallInput,
        );
    });
    group.bench_function("event_display_status", |b| {
        b.iter(|| {
            for ev in &seed.events {
                black_box(event_display_status(black_box(ev), black_box(now)));
            }
        });
    });
    group.bench_function("format_event_date_time", |b| {
        b.iter(|| {
            let d = format_event_date(black_box(&sample_event.start_date));
            let t = format_event_time(
                black_box(&sample_event.start_date),
                black_box(sample_event.end_date.as_deref()),
            );
            (d, t)
        });
    });
    group.bench_function("to_tallinn_iso", |b| {
        b.iter(|| {
            to_tallinn_iso(black_box("2026-12-20"), black_box("18:30")).expect("valid Tallinn ISO")
        });
    });
    group.bench_function("to_tallinn_iso_summer_dst", |b| {
        b.iter(|| {
            to_tallinn_iso(black_box("2026-07-15"), black_box("18:30:45"))
                .expect("valid summer Tallinn ISO")
        });
    });
    group.bench_function("venue_key_and_label", |b| {
        b.iter(|| {
            for ev in &seed.events {
                black_box(venue_key(black_box(ev.venue.as_ref())));
                black_box(venue_label(black_box(ev)));
            }
        });
    });
    group.bench_function("build_google_calendar_url", |b| {
        b.iter(|| build_google_calendar_url(black_box(&sample_event)));
    });
    group.finish();
}

fn bench_member(c: &mut Criterion) {
    let profile_payload = json!({
        "name": "Anna Tamm",
        "phone": "+372 5555 1234",
        "telegram": "@gant_member",
        "email": "Member.Name+club@Example.COM ",
        "occupation": "Software Architect",
        "social": "https://linkedin.com/in/gant-member"
    });
    let expected_email = normalize_email("member.name+club@example.com").expect("normalized email");
    let token = "gant_member_session_sample_token_0123456789abcdef";
    let limiter = new_login_limiter(1024);

    let mut group = c.benchmark_group("member");
    group.bench_function("normalize_email", |b| {
        b.iter(|| normalize_email(black_box("  Member.Name+club@Example.COM  ")));
    });
    group.bench_function("normalize_email_punycode", |b| {
        b.iter(|| normalize_email(black_box("  Guest+Club@Sub.Example.XN--P1AI  ")));
    });
    group.bench_function("availability_checks", |b| {
        b.iter(|| {
            let in_stock = ticket_in_stock(black_box(Some(100)), black_box(42), black_box(3));
            let flags = subscription_flags(black_box(1_700_500_000), black_box(1_700_000_000));
            (in_stock, flags)
        });
    });
    group.bench_function("profile_from", |b| {
        b.iter(|| {
            profile_from(black_box(&profile_payload), Some(&expected_email))
                .expect("valid profile payload")
        });
    });
    group.bench_function("digest_hex", |b| {
        b.iter(|| digest_hex(black_box(token)));
    });
    group.bench_function("fienta_payment_url", |b| {
        b.iter(|| {
            fienta_payment_url(
                black_box("https://fienta.com/et/gant-club-membership"),
                black_box(123_456),
                black_box("member@example.com"),
            )
        });
    });
    group.bench_function("verify_username", |b| {
        b.iter(|| verify_username(black_box("club-editor"), black_box("club-editor")));
    });
    group.bench_function("rate_limit_check", |b| {
        b.iter(|| check_rate_limit(&limiter, black_box("203.0.113.42")));
    });
    group.finish();
}

fn bench_fienta_sync(c: &mut Criterion) {
    let categories = vec!["Discussion".to_string(), "Culture".to_string()];
    let html = "\
        <p>Вечерняя встреча клуба о <strong>современных технологиях</strong> и ИИ.</p>\
        <ul><li>Разбор реальных кейсов</li><li>Живая дискуссия с гостями</li></ul>\
        <p>Билеты на Fienta. Организатор: Example OÜ.</p>";
    let mut used = HashSet::new();
    used.insert("christmas-party".to_string());

    let mut group = c.benchmark_group("fienta_sync");
    group.bench_function("classify_event_topic", |b| {
        b.iter(|| {
            classify_event_topic(
                black_box("ИИ и будущее работы"),
                black_box("Разговор про нейросети, продуктивность и психологию."),
                black_box(&categories),
            )
        });
    });
    group.bench_function("strip_legal_entities", |b| {
        b.iter(|| {
            strip_legal_entities(black_box(
                "GANT Club OÜ приглашает на вечер, организованный Sample MTÜ (reg. 12345678).",
            ))
        });
    });
    group.bench_function("html_to_paragraphs", |b| {
        b.iter(|| html_to_paragraphs(black_box(html)));
    });
    group.bench_function("parse_fienta_datetime_tallinn", |b| {
        b.iter(|| {
            parse_fienta_datetime_tallinn(
                black_box(Some("2027-01-17T14:00:00Z")),
                black_box(Some("2027-01-17 16:00:00")),
            )
        });
    });
    group.bench_function("build_safe_slug", |b| {
        b.iter(|| {
            build_safe_slug(
                black_box(Some("christmas-party")),
                black_box(42_001),
                black_box(&used),
            )
        });
    });
    group.finish();
}

fn bench_site_and_ollama(c: &mut Criterion) {
    let mut overrides = HashMap::new();
    overrides.insert(
        "hero.eyebrow".to_string(),
        SiteTextOverride {
            ru: "Дискуссионный клуб".to_string(),
            en: "Discussion Club".to_string(),
            et: "Aruteluklubi".to_string(),
            uk: "Дискусійний клуб".to_string(),
            updated_at: "2026-12-28T12:00:00Z".to_string(),
        },
    );
    overrides.insert(
        "custom.note".to_string(),
        SiteTextOverride {
            ru: "Тест".to_string(),
            en: String::new(),
            et: String::new(),
            uk: String::new(),
            updated_at: "2026-12-28T12:00:00Z".to_string(),
        },
    );

    let mut group = c.benchmark_group("site_and_ollama");
    group.bench_function("merge_site_texts", |b| {
        b.iter_batched(
            || overrides.clone(),
            |ov| merge_site_texts(black_box(ov)),
            BatchSize::SmallInput,
        );
    });
    group.bench_function("is_valid_text_key", |b| {
        b.iter(|| is_valid_text_key(black_box("hero.primary_cta")));
    });
    group.bench_function("is_loopback_ollama_url", |b| {
        b.iter(|| is_loopback_ollama_url(black_box("http://127.0.0.1:11434")));
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_catalog,
    bench_member,
    bench_fienta_sync,
    bench_site_and_ollama
);
criterion_main!(benches);
