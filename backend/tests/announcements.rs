use gantclub_backend::{
    announcement::{clean_tracking_url, parse_announcement_text},
    models::{EventVenue, TELEGRAM_URL},
};
use serde_json::json;

#[test]
fn tracking_cleanup_preserves_ticket_parameters_and_fragment() {
    let url = concat!(
        "https://lm.facebook.com/l.php?h=abc&u=https%3A%2F%2Ffienta.com%2Fdemo",
        "%3Fticket%3D7%26utm_source%3Dfb%26ticket%3D9%26code%3DA%252BB%23pay"
    );
    assert_eq!(
        clean_tracking_url(url),
        "https://fienta.com/demo?ticket=7&ticket=9&code=A%2BB#pay"
    );
    assert_eq!(clean_tracking_url("  invalid link  "), "invalid link");
}

#[test]
fn ticket_and_registration_links_are_extracted_separately() {
    let draft = parse_announcement_text(
        "GANT И CHATGPT\r\nКак работает ИИ?\r\n\
         Дата: 5 июля 2027 | 9.30–11.00\n\
         Место: Kultuurikatel, Tallinn.\n\
         Стоимость: 12,50 EUR (в день мероприятия 17,50 €)\n\
         [Билеты](https://fienta.com/et/talk?utm_source=fb&ticket=42)\n\
         Дополнительная информация и регистрация в Telegram. https://t.me/talk?fbclid=1",
        &[],
    );
    assert_eq!(draft["title"]["ru"], "GANT и ChatGPT. Как работает ИИ?");
    assert_eq!(draft["startDate"], "2027-07-05T09:30:00+03:00");
    assert_eq!(draft["endDate"], "2027-07-05T11:00:00+03:00");
    assert_eq!(draft["venue"], json!({ "streetAddress": "Kultuurikatel" }));
    assert_eq!(draft["offers"][0]["price"], 12.5);
    assert_eq!(
        draft["offers"][0]["url"],
        "https://fienta.com/et/talk?ticket=42"
    );
    assert_eq!(
        draft["ticketNote"],
        "В день мероприятия билет стоит 17.50 €."
    );
    assert_eq!(draft["registrationUrl"], "https://t.me/talk");
    assert_eq!(
        draft["registrationNote"],
        "Дополнительная информация и регистрация в Telegram."
    );
}

#[test]
fn numbered_topics_do_not_absorb_speakers_audience_or_closing_notes() {
    let draft = parse_announcement_text(
        "СЕМЕЙНЫЙ БЮДЖЕТ\n\
         Учимся планировать расходы.\n\
         Главный спикер вечера — Анна. Экономист.\n\
         Спикер: Иван\nКонсультант\n\
         О чём будем говорить:\n\
         1. Расходы\n• Что купить? — Как сэкономить?\n\
         2. Сбережения\nРазмер резерва\n\
         Для кого эта встреча?\nДля семей\n\
         Главный вопрос вечера:\nКак начать?\nПриходите с вопросами!\n\
         Формат: Дискуссия.\n\
         Дополнительная информация и регистрация в личных сообщениях.",
        &[],
    );
    assert_eq!(draft["title"]["ru"], "Семейный бюджет");
    assert_eq!(draft["category"], "Финансы");
    assert_eq!(draft["paragraphs"], json!(["Учимся планировать расходы."]));
    assert_eq!(
        draft["speakers"],
        json!([
            { "name": "Анна", "role": "Экономист" },
            { "name": "Иван", "role": "Консультант" }
        ])
    );
    assert_eq!(draft["topicsTitle"], "О чём будем говорить");
    assert_eq!(
        draft["topicSections"],
        json!([
            { "title": "1. Расходы", "items": ["Что купить?", "Как сэкономить?"] },
            { "title": "2. Сбережения", "items": ["Размер резерва"] }
        ])
    );
    assert!(draft.get("topics").is_none());
    assert_eq!(draft["audience"], json!(["Для семей"]));
    assert_eq!(draft["keyQuestion"], "Как начать?");
    assert_eq!(draft["closingNote"], "Приходите с вопросами!");
    assert_eq!(draft["format"], "Дискуссия");
    assert_eq!(draft["registrationUrl"], TELEGRAM_URL);
    assert!(draft.get("offers").is_none());
}

#[test]
fn venue_name_restores_preset_and_date_defaults_to_local_evening() {
    let venue = EventVenue {
        name: Some("Art Studio".into()),
        street_address: Some("Roseni 10".into()),
        ..Default::default()
    };
    let draft = parse_announcement_text(
        "Искусство города\nДата: 8 января 2027\nМесто: ART STUDIO\n\
         О чём поговорим:\n* Галереи\n- Граффити\nГлавный вопрос вечера: Что такое искусство?",
        std::slice::from_ref(&venue),
    );
    assert_eq!(draft["venue"], json!(venue));
    assert_eq!(draft["category"], "Искусство");
    assert_eq!(draft["startDate"], "2027-01-08T19:00:00+02:00");
    assert!(draft.get("endDate").is_none());
    assert_eq!(draft["topics"], json!(["Галереи", "Граффити"]));
    assert_eq!(draft["keyQuestion"], "Что такое искусство?");
}

#[test]
fn category_matching_distinguishes_the_ai_acronym_from_word_endings() {
    for (title, category) in [
        ("Путешествия по Эстонии", "Путешествия"),
        ("Истории ароматов", "Парфюмерия"),
        ("Традиции клуба", "Дискуссия"),
        ("ИИ в образовании", "Технологии"),
    ] {
        assert_eq!(
            parse_announcement_text(title, &[])["category"],
            category,
            "{title}"
        );
    }
}

#[test]
fn invalid_date_and_missing_title_use_draft_id_and_omit_times() {
    let draft = parse_announcement_text("Дата: 29 февраля 2027\nВремя: 18:00–19:00", &[]);
    assert_eq!(draft["title"]["ru"], "Новая встреча GANT Club");
    assert_eq!(draft["id"], "gant-draft-new-event");
    assert!(draft.get("startDate").is_none());
    assert!(draft.get("endDate").is_none());
}

#[test]
fn all_russian_months_and_unmatched_venue_and_shouty_symbols_are_handled() {
    for (idx, month) in [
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
    ]
    .iter()
    .enumerate()
    {
        let draft = parse_announcement_text(&format!("12345\nДата: 5 {month} 2027"), &[]);
        let expected_month = format!("{:02}", idx + 1);
        assert!(
            draft["startDate"]
                .as_str()
                .unwrap()
                .starts_with(&format!("2027-{expected_month}-05")),
            "{month}: {draft}"
        );
    }
    let bad_month = parse_announcement_text("Встреча\nДата: 5 несуществующего 2027", &[]);
    assert!(bad_month.get("startDate").is_none());

    // Preset with street_address & name miss; facebook redirect with non-URL u param
    let preset = EventVenue {
        name: Some("Gallery".into()),
        street_address: Some("Vene 1".into()),
        ..Default::default()
    };
    let draft = parse_announcement_text(
        "Тест\nМесто: Gallery\nДата: 10 мая 2027 | 18:00–20:00",
        std::slice::from_ref(&preset),
    );
    assert_eq!(draft["venue"], json!(preset));
    assert_eq!(
        clean_tracking_url("https://l.facebook.com/l.php?u=not-a-url"),
        "https://l.facebook.com/l.php?u=not-a-url"
    );
    assert_eq!(
        clean_tracking_url("https://l.facebook.com/l.php?u=https%3A%2F%2Ffienta.com%2Fx"),
        "https://fienta.com/x"
    );
}

#[test]
fn clean_tracking_url_passthrough_and_non_alpha_header_are_handled() {
    for raw in [
        "https://fienta.com/et/talk",
        "https://fienta.com/et/talk?ticket=42",
        "not-a-valid-url",
    ] {
        assert_eq!(clean_tracking_url(raw), raw);
    }
    assert_eq!(
        clean_tracking_url(
            "https://l.facebook.com/l.php?u=https%3A%2F%2Ffienta.com%2Fet%2Ftalk%3Fticket%3D42"
        ),
        "https://fienta.com/et/talk?ticket=42"
    );

    let draft = parse_announcement_text("12345 !!!\nКороткое описание встречи.", &[]);
    assert_eq!(draft["title"]["ru"], "12345 !!!");
}

#[test]
fn tracking_cleanup_removes_tracking_only_query_without_losing_fragment() {
    assert_eq!(
        clean_tracking_url("https://fienta.com/demo?utm_medium=email&fbclid=1#tickets"),
        "https://fienta.com/demo#tickets"
    );
}

#[test]
fn shortened_preset_address_single_start_time_and_empty_sections_are_consistent() {
    let venue = EventVenue {
        name: Some("Studio".into()),
        street_address: Some("Tondi tänav 27".into()),
        ..Default::default()
    };
    let draft = parse_announcement_text(
        "Открытая встреча?\nДата: 4 февраля 2027 | 18:30\nМесто: Tondi 27\n\
         О чём поговорим:\nДля кого эта встреча?\nФормат: Лекция.\n\
         Вход бесплатный. https://fienta.com/free",
        std::slice::from_ref(&venue),
    );
    assert_eq!(draft["venue"], json!(venue));
    assert_eq!(draft["startDate"], "2027-02-04T18:30:00+02:00");
    assert!(draft.get("endDate").is_none());
    assert!(draft.get("topicsTitle").is_none());
    assert!(draft.get("topics").is_none());
    assert!(draft.get("audience").is_none());
    assert_eq!(draft["format"], "Лекция");
    assert_eq!(draft["offers"][0]["price"].as_f64(), Some(0.0));
    assert_eq!(draft["offers"][0]["url"], "https://fienta.com/free");
}

#[test]
fn integration_covers_multiline_titles_links_presets_speakers_and_closing_notes() {
    assert_eq!(
        clean_tracking_url("https://l.facebook.com/l.php"),
        "https://l.facebook.com/l.php"
    );
    let nameless_venue = EventVenue::default();
    let missing_named = EventVenue {
        name: Some("Missing Club".into()),
        ..Default::default()
    };
    let named_venue = EventVenue {
        name: Some("Studio Aurora".into()),
        ..Default::default()
    };
    let text = "\
НАЗВАНИЕ ВСТРЕЧИ
GANT IT CHATGPT ВТОРАЯ СТРОКА
https://%zz
https://example.invalid/info
[Билеты](https://fienta.com/first?utm_source=club)
https://fienta.com/second
https://community.t.me/registration
https://t.me/other
Дата: 10 января 2027
Место: Studio Aurora
Спикер:
Спикер: Анна Петрова
О чём поговорим:
Обычная строка без буллита
- Тезис 1
1. Секция 1
Подпункт 1
Главный вопрос вечера:
Что дальше?
Короткое завершение.
И лишняя третья строка.
";
    let draft = parse_announcement_text(text, &[nameless_venue, missing_named, named_venue]);
    assert_eq!(
        draft["venue"],
        json!(EventVenue {
            name: Some("Studio Aurora".into()),
            ..Default::default()
        })
    );
    assert_eq!(draft["speakers"], json!([{ "name": "Анна Петрова" }]));
    assert_eq!(draft["offers"][0]["url"], "https://fienta.com/first");
    assert_eq!(
        draft["registrationUrl"],
        "https://community.t.me/registration"
    );
    assert_eq!(draft["closingNote"], "Короткое завершение.");
}
