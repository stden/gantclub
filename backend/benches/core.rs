use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use gantclub_backend::{
    announcement::{clean_tracking_url, parse_announcement_text},
    auth::{parse_cookie, sign_session, verify_session, SESSION_COOKIE},
    config::parse_env_content,
    models::{
        build_event_ics, build_ticket_url, sanitize_event_record, slugify_russian, EventRecord,
        EventVenue,
    },
};

const ANNOUNCEMENT: &str = "\
GANT И CHATGPT\r\nКак работает ИИ?\r\n\
Дата: 5 июля 2027 | 9.30–11.00\n\
Место: Kultuurikatel, Tallinn.\n\
Стоимость: 12,50 EUR (в день мероприятия 17,50 €)\n\
[Билеты](https://fienta.com/et/talk?utm_source=fb&ticket=42)\n\
Главный спикер вечера — Анна. Экономист.\n\
О чём будем говорить:\n\
1. Расходы\n• Что купить? — Как сэкономить?\n\
2. Сбережения\nРазмер резерва\n\
Для кого эта встреча?\nДля семей\n\
Главный вопрос вечера:\nКак начать?\n\
Дополнительная информация и регистрация в Telegram. https://t.me/talk?fbclid=1";

const TRACKING_URL: &str = concat!(
    "https://lm.facebook.com/l.php?h=abc&u=https%3A%2F%2Ffienta.com%2Fdemo",
    "%3Fticket%3D7%26utm_source%3Dfb%26ticket%3D9%26code%3DA%252BB%23pay"
);

const ENV_FILE: &str = "\
# local template\n\
MEMBER_ORIGIN=https://gantclub.ee\n\
DATABASE_URL=\"postgresql://gantclub:change-me@127.0.0.1:5432/gantclub\"\n\
SMTP_PORT=587\n\
FIENTA_API_KEY=\n";

const SESSION_SECRET: &str = "bench-session-secret";
const SESSION_NOW_MS: i64 = 1_700_000_000_000;

fn preset_venue() -> EventVenue {
    EventVenue {
        name: Some("Kultuurikatel".to_string()),
        street_address: Some("Põhja pst 27a".to_string()),
        ..EventVenue::default()
    }
}

fn sample_event() -> EventRecord {
    serde_json::from_value(serde_json::json!({
        "id": "family-budget-2027",
        "slug": "family-budget",
        "startDate": "2027-07-05T18:30:00+03:00",
        "endDate": "2027-07-05T20:30:00+03:00",
        "status": "scheduled",
        "category": "Финансы",
        "title": { "ru": "Семейный бюджет" },
        "description": { "ru": "Учимся планировать расходы." },
        "venue": {
            "name": "Kultuurikatel",
            "streetAddress": "Põhja pst 27a",
            "postalCode": "10415"
        },
        "offers": [{
            "price": 12.5,
            "currency": "EUR",
            "url": "https://fienta.com/et/talk?ticket=42",
            "availability": "available"
        }],
        "registrationUrl": "https://t.me/GantClub",
        "languages": ["ru", "en"]
    }))
    .expect("event fixture")
}

fn bench_announcement(c: &mut Criterion) {
    let venues = [preset_venue()];
    let mut group = c.benchmark_group("announcement");
    group.bench_function("parse", |b| {
        b.iter(|| {
            black_box(parse_announcement_text(
                black_box(ANNOUNCEMENT),
                black_box(&venues),
            ))
        });
    });
    group.bench_function("clean_tracking_url", |b| {
        b.iter(|| black_box(clean_tracking_url(black_box(TRACKING_URL))));
    });
    group.bench_function("clean_tracking_url_passthrough", |b| {
        b.iter(|| {
            black_box(clean_tracking_url(black_box(
                "https://fienta.com/et/talk?ticket=42",
            )))
        });
    });
    group.finish();
}

fn bench_auth(c: &mut Criterion) {
    let token = sign_session("editor", SESSION_SECRET, Some(SESSION_NOW_MS));
    assert_eq!(
        verify_session(&token, SESSION_SECRET, Some(SESSION_NOW_MS)).as_deref(),
        Some("editor")
    );
    let cookie = format!("theme=light; {SESSION_COOKIE}={token}; other=1");
    let mut group = c.benchmark_group("auth");
    group.bench_function("sign_session", |b| {
        b.iter(|| {
            black_box(sign_session(
                black_box("editor"),
                black_box(SESSION_SECRET),
                black_box(Some(SESSION_NOW_MS)),
            ))
        });
    });
    group.bench_function("verify_session", |b| {
        b.iter(|| {
            black_box(verify_session(
                black_box(&token),
                black_box(SESSION_SECRET),
                black_box(Some(SESSION_NOW_MS)),
            ))
        });
    });
    let encoded_cookie = format!("theme=light; {SESSION_COOKIE}=abc%2Edef%2B123; other=1");
    group.bench_function("parse_cookie", |b| {
        b.iter(|| black_box(parse_cookie(black_box(&cookie), black_box(SESSION_COOKIE))));
    });
    group.bench_function("parse_cookie_encoded", |b| {
        b.iter(|| {
            black_box(parse_cookie(
                black_box(&encoded_cookie),
                black_box(SESSION_COOKIE),
            ))
        });
    });
    group.finish();
}

fn bench_models(c: &mut Criterion) {
    let event = sample_event();
    sanitize_event_record(event.clone()).expect("valid event fixture");
    let mut escaped_event = event.clone();
    escaped_event.title.ru = Some("Клуб, чай; кофе & сок".to_string());
    escaped_event.description.ru = Some("A\\B\r\nC; D, E".to_string());

    let mut group = c.benchmark_group("models");
    group.bench_function("slugify_russian", |b| {
        b.iter(|| black_box(slugify_russian(black_box("Семейный бюджет и ChatGPT"))));
    });
    group.bench_function("slugify_russian_long", |b| {
        b.iter(|| {
            black_box(slugify_russian(black_box(
                "Большая вечерняя дискуссия о будущем технологий, карьере, путешествиях и культуре в Таллинне",
            )))
        });
    });
    group.bench_function("sanitize_event", |b| {
        b.iter_batched(
            || event.clone(),
            sanitize_event_record,
            BatchSize::SmallInput,
        );
    });
    group.bench_function("build_event_ics", |b| {
        b.iter(|| black_box(build_event_ics(black_box(&event))));
    });
    group.bench_function("build_event_ics_escaped", |b| {
        b.iter(|| black_box(build_event_ics(black_box(&escaped_event))));
    });
    group.bench_function("build_ticket_url", |b| {
        b.iter(|| {
            black_box(build_ticket_url(
                black_box("https://fienta.com/et/talk?ticket=42"),
                black_box("family-budget"),
            ))
        });
    });
    group.finish();
}

fn bench_config(c: &mut Criterion) {
    c.bench_function("config/parse_env_content", |b| {
        b.iter(|| black_box(parse_env_content(black_box(ENV_FILE))));
    });
}

criterion_group!(
    benches,
    bench_announcement,
    bench_auth,
    bench_models,
    bench_config
);
criterion_main!(benches);
