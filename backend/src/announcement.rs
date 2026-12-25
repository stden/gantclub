//! Russian event announcement text parser.

use std::{borrow::Cow, sync::LazyLock};

use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};
use url::Url;

use crate::models::{slugify_russian, to_tallinn_iso, EventVenue, TELEGRAM_URL};

static MD_LINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[([^\]]+)\]\((https?://[^\s)]+)\)").expect("static md regex"));
static BARE_URL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://[^\s)\]]+").expect("static url regex"));
static INLINE_BULLET_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([.!?])\s*[-–—]\s+").expect("static bullet regex"));
static VENUE_PLACE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)Место:\s*([^\n]+?)(?:\s+(?:Формат|Входной|Билет|Дата|Время|Дополнительная)|\n|$)",
    )
    .expect("static venue regex")
});
static AI_WORD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^\p{L}])ии(?:$|[^\p{L}])").expect("static ai word regex")
});
static SKIP_HEADER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^DISCUSSION CLUB GANT(?:\s+представляет|\s+—\s+пространство.*)?$")
        .expect("static skip header regex")
});
static META_HEAD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:Дата|Время|Место|Спикер|Главный спикер|О чём|Для кого|Формат)")
        .expect("static meta head regex")
});
static DATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\d{1,2})\s+(января|февраля|марта|апреля|мая|июня|июля|августа|сентября|октября|ноября|декабря)\s+(\d{4})")
        .expect("static date regex")
});
static TIME_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:Время:\s*|\|\s*|в\s+)?(\d{1,2})[.:](\d{2})(?:\s*[-–—]\s*(\d{1,2})[.:](\d{2}))?")
        .expect("static time regex")
});
static PRICE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:Входной\s+билет|Билет|Стоимость)[^\d\n]{0,20}(\d+(?:[.,]\d+)?)\s*(?:€|eur)")
        .expect("static price regex")
});
static DAY_PRICE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)в день мероприятия\s*(\d+(?:[.,]\d+)?)\s*(?:€|eur)")
        .expect("static day price regex")
});
static SPEAKER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:Главный\s+)?спикер(?:\s+вечера)?\s*[—–:-]?\s*(.*)$")
        .expect("static speaker regex")
});
static NUMBERED_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d+\.\s+.+)$").expect("static numbered regex"));

fn ru_month_number(name: &str) -> Option<&'static str> {
    const MONTHS: &[(&str, &str, &str)] = &[
        ("января", "январь", "01"),
        ("февраля", "февраль", "02"),
        ("марта", "март", "03"),
        ("апреля", "апрель", "04"),
        ("мая", "май", "05"),
        ("июня", "июнь", "06"),
        ("июля", "июль", "07"),
        ("августа", "август", "08"),
        ("сентября", "сентябрь", "09"),
        ("октября", "октябрь", "10"),
        ("ноября", "ноябрь", "11"),
        ("декабря", "декабрь", "12"),
    ];
    let lower = name.to_lowercase();
    MONTHS
        .iter()
        .find(|(gen, nom, _)| lower == *gen || lower == *nom)
        .map(|(_, _, num)| *num)
}

fn is_tracking_param(k: &str) -> bool {
    k.starts_with("utm_") || matches!(k, "fbclid" | "h" | "__tn__" | "__cft__[0]" | "c[0]")
}

/// Strip Facebook redirect wrappers and UTM/tracking query parameters.
#[must_use]
pub fn clean_tracking_url(raw_url: &str) -> String {
    let trimmed = raw_url.trim();
    let Ok(mut url) = Url::parse(trimmed) else {
        return trimmed.to_string();
    };
    if matches!(url.host_str(), Some("l.facebook.com" | "lm.facebook.com")) {
        if let Some((_, target)) = url.query_pairs().find(|(k, _)| k == "u") {
            if let Ok(inner) = Url::parse(&target) {
                url = inner;
            }
        }
    }
    if !url.query_pairs().any(|(k, _)| is_tracking_param(&k)) {
        return url.into();
    }
    let kept: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(k, _)| !is_tracking_param(k))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    url.set_query(None);
    if !kept.is_empty() {
        let mut qp = url.query_pairs_mut();
        for (k, v) in kept {
            qp.append_pair(&k, &v);
        }
    }
    url.into()
}

fn to_sentence_case_if_shouty(line: &str) -> String {
    let mut letter_count = 0usize;
    let mut upper_count = 0usize;
    for c in line.chars() {
        if c.is_alphabetic() {
            letter_count += 1;
            if c.is_uppercase() {
                upper_count += 1;
            }
        }
    }
    if letter_count == 0 || (upper_count as f64) / (letter_count as f64) < 0.75 {
        return line.to_string();
    }
    let mut seen_word = false;
    let mut out = String::new();
    for chunk in line.split_inclusive(char::is_whitespace) {
        let trimmed = chunk.trim_end();
        let ws = &chunk[trimmed.len()..];
        let clean: String = trimmed
            .trim_matches(|c: char| !c.is_alphabetic())
            .to_uppercase();
        if matches!(clean.as_str(), "GANT" | "ИИ" | "AI" | "IT" | "EUR") {
            seen_word = true;
            out.push_str(&trimmed.to_uppercase());
        } else if clean == "CHATGPT" {
            seen_word = true;
            out.push_str("ChatGPT");
        } else {
            let lower = trimmed.to_lowercase();
            if !seen_word {
                seen_word = true;
                let mut capitalized = false;
                for ch in lower.chars() {
                    if !capitalized && ch.is_alphabetic() {
                        out.extend(ch.to_uppercase());
                        capitalized = true;
                    } else {
                        out.push(ch);
                    }
                }
            } else {
                out.push_str(&lower);
            }
        }
        out.push_str(ws);
    }
    out
}

fn extract_urls(text: &str) -> (Option<String>, Option<String>, String) {
    let mut urls = Vec::new();
    let after_md: Cow<'_, str> = MD_LINK_RE.replace_all(text, |caps: &regex::Captures<'_>| {
        urls.push(clean_tracking_url(&caps[2]));
        ""
    });

    let cleaned = BARE_URL_RE
        .replace_all(after_md.as_ref(), |caps: &regex::Captures<'_>| {
            urls.push(clean_tracking_url(&caps[0]));
            ""
        })
        .into_owned();

    let mut fienta_url = None;
    let mut tg_url = None;
    for u in urls {
        if fienta_url.is_some() && tg_url.is_some() {
            break;
        }
        let Ok(parsed) = Url::parse(&u) else {
            continue;
        };
        let host = parsed.host_str().unwrap_or_default();
        if fienta_url.is_none() && host.contains("fienta.com") {
            fienta_url = Some(u);
        } else if tg_url.is_none() && (host == "t.me" || host.ends_with(".t.me")) {
            tg_url = Some(u);
        }
    }

    (fienta_url, tg_url, cleaned)
}

fn split_inline_bullets(raw: &str) -> Vec<String> {
    let norm = INLINE_BULLET_RE.replace_all(raw.trim(), "$1\n- ");
    norm.lines()
        .map(|line| {
            line.trim_start_matches(['•', '*', '-', '–', '—'])
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

fn match_venue(meta_text: &str, preset_venues: &[EventVenue]) -> Option<EventVenue> {
    let lower = meta_text.to_lowercase();
    for preset in preset_venues {
        if let Some(street) = &preset.street_address {
            let st_low = street.to_lowercase();
            let short = st_low.replace(" tänav", "");
            if lower.contains(&st_low) || (!short.is_empty() && lower.contains(&short)) {
                return Some(preset.clone());
            }
        }
        if let Some(name) = &preset.name {
            if lower.contains(&name.to_lowercase()) {
                return Some(preset.clone());
            }
        }
    }
    let caps = VENUE_PLACE_RE.captures(meta_text)?;
    let raw_place = caps
        .get(1)?
        .as_str()
        .trim_end_matches('.')
        .replace(", Tallinn", "")
        .replace(", Таллинн", "");
    let place = raw_place.trim();
    (!place.is_empty()).then(|| EventVenue {
        street_address: Some(place.to_string()),
        ..Default::default()
    })
}

fn infer_category(text: &str) -> &'static str {
    let lower = text.to_lowercase();
    if lower.contains("искусственн")
        || lower.contains("chatgpt")
        || lower.contains("нейросет")
        || lower.contains("it-индустри")
        || AI_WORD_RE.is_match(&lower)
    {
        return "Технологии";
    }
    if lower.contains("инвестиц")
        || lower.contains("финанс")
        || lower.contains("мошенник")
        || lower.contains("бюджет")
        || lower.contains("деньг")
    {
        return "Финансы";
    }
    if lower.contains("граффити")
        || lower.contains("искусств")
        || lower.contains("галере")
        || lower.contains("картин")
        || lower.contains("музык")
    {
        return "Искусство";
    }
    if lower.contains("парфюм") || lower.contains("аромат") || lower.contains("духи")
    {
        return "Парфюмерия";
    }
    if lower.contains("путешеств") || lower.contains("маршрут") || lower.contains("туризм")
    {
        return "Путешествия";
    }
    "Дискуссия"
}

#[derive(PartialEq, Eq)]
enum ParseMode {
    Intro,
    Topics,
    Audience,
    KeyQuestion,
    Speaker,
    Meta,
}

#[derive(Serialize)]
struct ParsedSpeaker {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<String>,
}

/// Parse raw Russian event announcement text into a structured draft JSON object.
#[must_use]
pub fn parse_announcement_text(raw_text: &str, preset_venues: &[EventVenue]) -> Value {
    let pre = raw_text.replace("\r\n", "\n");
    let pre = pre
        .trim()
        .trim_end_matches("See less")
        .trim_end_matches("Ещё")
        .trim();
    let (fienta_url, parsed_tg_url, cleaned_text) = extract_urls(pre);

    let raw_lines: Vec<String> = cleaned_text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !SKIP_HEADER_RE.is_match(l))
        .collect();

    let mut title_lines = Vec::new();
    let mut body_start = 0usize;
    for (i, line) in raw_lines.iter().take(3).enumerate() {
        let is_meta = META_HEAD_RE.is_match(line);
        if line.chars().count() <= 95
            && !is_meta
            && (i == 0 || (line.chars().count() <= 65 && !line.ends_with('.')))
        {
            title_lines.push(to_sentence_case_if_shouty(line));
            body_start = i + 1;
            if line.contains(':') || line.contains('?') {
                break;
            }
            continue;
        }
        break;
    }

    let title = if title_lines.len() == 2 && !title_lines[0].ends_with(['.', '?', '!']) {
        format!("{}. {}", title_lines[0], title_lines[1])
    } else {
        title_lines
            .join(". ")
            .replace("..?", "?")
            .trim()
            .to_string()
    };

    let mut start_date = None;
    let mut end_date = None;
    if let Some(dc) = DATE_RE.captures(pre) {
        let month = ru_month_number(&dc[2]).expect("DATE_RE guarantees a Russian month");
        let day = format!("{:02}", dc[1].parse::<u32>().unwrap_or(1));
        let date_iso = format!("{}-{month}-{day}", &dc[3]);
        if let Some(tc) = TIME_RE.captures(pre) {
            let sh = format!("{:02}", tc[1].parse::<u32>().unwrap_or(19));
            let start_time = format!("{sh}:{}", &tc[2]);
            start_date = to_tallinn_iso(&date_iso, &start_time);
            if let (Some(eh_m), Some(em_m)) = (tc.get(3), tc.get(4)) {
                let eh = format!("{:02}", eh_m.as_str().parse::<u32>().unwrap_or(21));
                end_date = to_tallinn_iso(&date_iso, &format!("{eh}:{}", em_m.as_str()));
            }
        } else {
            start_date = to_tallinn_iso(&date_iso, "19:00");
        }
    }

    let ticket_note = DAY_PRICE_RE.captures(pre).map(|c| {
        format!(
            "В день мероприятия билет стоит {} €.",
            c[1].replace(',', ".")
        )
    });
    let offers = fienta_url.map(|url| {
        let price: f64 = PRICE_RE
            .captures(pre)
            .and_then(|c| c[1].replace(',', ".").parse().ok())
            .unwrap_or(0.0);
        vec![json!({
            "price": price,
            "currency": "EUR",
            "url": url,
            "availability": "available"
        })]
    });

    let venue = match_venue(pre, preset_venues);
    let slug_base = slugify_russian(if title.is_empty() {
        "new-event"
    } else {
        &title
    });
    let date_prefix = start_date
        .as_deref()
        .map(|s| &s[..10.min(s.len())])
        .unwrap_or("draft");
    let id_raw = format!("gant-{date_prefix}-{slug_base}");
    let id = id_raw
        .chars()
        .take(80)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string();

    let mut intro = Vec::new();
    let mut topics_title: Option<String> = None;
    let mut topics = Vec::new();
    let mut topic_sections: Vec<(String, Vec<String>)> = Vec::new();
    let mut active_section: Option<(String, Vec<String>)> = None;
    let mut audience_title: Option<String> = None;
    let mut audience = Vec::new();
    let mut key_question: Option<String> = None;
    let mut closing_note: Option<String> = None;
    let mut format: Option<String> = None;
    let mut registration_url = parsed_tg_url;
    let mut registration_note: Option<String> = None;
    let mut speakers: Vec<ParsedSpeaker> = Vec::new();

    let mut mode = ParseMode::Intro;

    for line in raw_lines.iter().skip(body_start) {
        let lower = line.to_lowercase();
        if lower.starts_with("дата:")
            || lower.starts_with("время:")
            || lower.starts_with("место:")
            || DATE_RE.is_match(line)
        {
            mode = ParseMode::Meta;
        }
        if lower.starts_with("формат:") {
            let val = line
                .split_once(':')
                .map_or("", |(_, v)| v)
                .trim()
                .trim_end_matches('.')
                .to_string();
            format = Some(val);
            mode = ParseMode::Meta;
            continue;
        }
        if lower.starts_with("дополнительная информация и регистрация")
        {
            registration_note = Some(if line.contains("Telegram") {
                line.clone()
            } else {
                "Дополнительная информация и регистрация — в личных сообщениях Telegram."
                    .to_string()
            });
            if registration_url.is_none() {
                registration_url = Some(TELEGRAM_URL.to_string());
            }
            mode = ParseMode::Meta;
            continue;
        }
        if let Some(caps) = SPEAKER_RE.captures(line) {
            let stripped = caps[1].trim();
            if let Some((name, role)) = stripped.split_once('.') {
                let role_clean = role.trim().trim_end_matches('.');
                speakers.push(ParsedSpeaker {
                    name: name.trim().to_string(),
                    role: Some(role_clean.to_string()),
                });
                mode = ParseMode::Meta;
            } else if !stripped.is_empty() {
                speakers.push(ParsedSpeaker {
                    name: stripped.to_string(),
                    role: None,
                });
                mode = ParseMode::Speaker;
            }
            continue;
        }
        if mode == ParseMode::Speaker
            && !lower.starts_with("о чём")
            && !lower.starts_with("для кого")
            && !lower.starts_with("дата:")
            && !lower.starts_with("место:")
            && !lower.starts_with("формат:")
        {
            speakers
                .last_mut()
                .expect("speaker pushed before Speaker mode")
                .role = Some(line.clone());
            mode = ParseMode::Meta;
            continue;
        }
        if lower.starts_with("о чём будем говорить") || lower.starts_with("о чём поговорим")
        {
            topics_title = Some(line.trim_end_matches(':').trim().to_string());
            mode = ParseMode::Topics;
            continue;
        }
        if lower.starts_with("для кого эта встреча") {
            audience_title = Some(line.clone());
            mode = ParseMode::Audience;
            continue;
        }
        if lower.starts_with("главный вопрос вечера:") {
            mode = ParseMode::KeyQuestion;
            let inline = line.split_once(':').map_or("", |(_, v)| v).trim();
            if !inline.is_empty() {
                key_question = Some(inline.to_string());
            }
            continue;
        }
        if mode == ParseMode::Topics {
            if let Some(caps) = NUMBERED_RE.captures(line) {
                if let Some(prev) = active_section.replace((caps[1].trim().to_string(), Vec::new()))
                {
                    topic_sections.push(prev);
                }
                continue;
            }
            if let Some((_, items)) = &mut active_section {
                items.extend(split_inline_bullets(line));
                continue;
            }
            if line.starts_with(['•', '*', '-']) {
                topics.extend(split_inline_bullets(line));
                continue;
            }
        }
        match mode {
            ParseMode::Audience => audience.push(line.clone()),
            ParseMode::KeyQuestion => {
                if key_question.is_none() {
                    key_question = Some(line.clone());
                } else if closing_note.is_none() {
                    closing_note = Some(line.clone());
                }
            }
            ParseMode::Intro => intro.push(line.clone()),
            _ => {}
        }
    }
    if let Some(last) = active_section {
        topic_sections.push(last);
    }

    let description_ru = intro.first().cloned().unwrap_or_else(|| title.clone());
    let mut obj = serde_json::Map::from_iter([
        ("id".to_string(), json!(id)),
        ("slug".to_string(), json!(slug_base)),
        ("status".to_string(), json!("scheduled")),
        (
            "category".to_string(),
            json!(infer_category(&format!("{title} {raw_text}"))),
        ),
        (
            "title".to_string(),
            json!({ "ru": if title.is_empty() { "Новая встреча GANT Club" } else { &title } }),
        ),
        ("description".to_string(), json!({ "ru": description_ru })),
        ("languages".to_string(), json!(["ru"])),
    ]);
    if let Some(v) = start_date {
        obj.insert("startDate".to_string(), json!(v));
    }
    if let Some(v) = end_date {
        obj.insert("endDate".to_string(), json!(v));
    }
    if !intro.is_empty() {
        obj.insert("paragraphs".to_string(), json!(intro));
    }
    if let Some(tt) = topics_title {
        if !topics.is_empty() || !topic_sections.is_empty() {
            obj.insert("topicsTitle".to_string(), json!(tt));
        }
    }
    if !topics.is_empty() && topic_sections.is_empty() {
        obj.insert("topics".to_string(), json!(topics));
    }
    if !topic_sections.is_empty() {
        let secs: Vec<Value> = topic_sections
            .into_iter()
            .map(|(t, items)| json!({ "title": t, "items": items }))
            .collect();
        obj.insert("topicSections".to_string(), json!(secs));
    }
    if !audience.is_empty() {
        obj.insert(
            "audienceTitle".to_string(),
            json!(audience_title.as_deref().unwrap_or("Для кого эта встреча?")),
        );
        obj.insert("audience".to_string(), json!(audience));
    }
    if let Some(v) = key_question {
        obj.insert("keyQuestion".to_string(), json!(v));
    }
    if let Some(v) = closing_note {
        obj.insert("closingNote".to_string(), json!(v));
    }
    if let Some(v) = format {
        obj.insert("format".to_string(), json!(v));
    }
    if let Some(v) = registration_url {
        obj.insert("registrationUrl".to_string(), json!(v));
    }
    if let Some(v) = registration_note {
        obj.insert("registrationNote".to_string(), json!(v));
    }
    if let Some(v) = venue {
        obj.insert("venue".to_string(), json!(v));
    }
    if !speakers.is_empty() {
        obj.insert("speakers".to_string(), json!(speakers));
    }
    if let Some(v) = offers {
        obj.insert("offers".to_string(), json!(v));
    }
    if let Some(v) = ticket_note {
        obj.insert("ticketNote".to_string(), json!(v));
    }
    Value::Object(obj)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russian_month_lookup_accepts_names_and_rejects_unknown_words() {
        for (name, number) in [
            ("ЯНВАРЬ", "01"),
            ("февраль", "02"),
            ("март", "03"),
            ("апрель", "04"),
            ("май", "05"),
            ("июнь", "06"),
            ("июль", "07"),
            ("август", "08"),
            ("сентябрь", "09"),
            ("октябрь", "10"),
            ("ноябрь", "11"),
            ("декабрь", "12"),
        ] {
            assert_eq!(ru_month_number(name), Some(number));
        }
        assert_eq!(ru_month_number("неизвестно"), None);
    }

    #[test]
    fn announcement_prefers_first_ticket_and_registration_links() {
        let (ticket, registration, cleaned) = extract_urls(concat!(
            "Описание мероприятия.\n",
            "https://%zz\n",
            "https://example.invalid/info\n",
            "[Билеты](https://fienta.com/first?utm_source=club)\n",
            "https://fienta.com/second\n",
            "https://community.t.me/registration\n",
            "https://t.me/other"
        ));
        assert_eq!(ticket.as_deref(), Some("https://fienta.com/first"));
        assert_eq!(
            registration.as_deref(),
            Some("https://community.t.me/registration")
        );
        assert_eq!(cleaned.trim(), "Описание мероприятия.");
        assert_eq!(
            clean_tracking_url("https://l.facebook.com/l.php"),
            "https://l.facebook.com/l.php"
        );
    }

    #[test]
    fn name_only_preset_matches_and_speaker_without_role_is_retained() {
        let venue = EventVenue {
            name: Some("Studio Aurora".into()),
            ..Default::default()
        };
        let draft = parse_announcement_text(
            "Новая встреча?\nМесто: Studio Aurora\nСпикер: Анна\nДля кого эта встреча?\nДля всех",
            std::slice::from_ref(&venue),
        );
        assert_eq!(draft["venue"], json!(venue));
        assert_eq!(draft["speakers"], json!([{ "name": "Анна" }]));
        assert_eq!(draft["audienceTitle"], "Для кого эта встреча?");
        assert_eq!(draft["audience"], json!(["Для всех"]));
    }

    #[test]
    fn parser_covers_numbered_sections_speaker_role_and_multiline_closing_note() {
        let text = "\
Встреча о городе
Спикер: Иван Петров
Архитектор и исследователь
О чём поговорим:
1. Городская среда
• Свет и дворы
• Пешеходные маршруты
- Свободный микрофон
2. Сообщество
• Идеи встреч
Для кого эта встреча?
Горожане
Главный вопрос вечера:
Какой город нам нужен?
Финальная заметка вечера.
";
        let draft = parse_announcement_text(text, &[]);
        assert_eq!(draft["speakers"][0]["role"], "Архитектор и исследователь");
        assert_eq!(draft["topicSections"][0]["title"], "1. Городская среда");
        assert_eq!(draft["keyQuestion"], "Какой город нам нужен?");
        assert_eq!(draft["closingNote"], "Финальная заметка вечера.");
        assert!(draft["topics"].is_null());

        let bullets_only = "Тема дня\nО чём будем говорить:\n• Первый тезис\n• Второй тезис\nГлавный вопрос вечера: Зачем?\n";
        let draft2 = parse_announcement_text(bullets_only, &[]);
        assert_eq!(draft2["topics"], json!(["Первый тезис", "Второй тезис"]));
        assert_eq!(draft2["keyQuestion"], "Зачем?");
        assert_eq!(draft2["closingNote"], serde_json::Value::Null);
    }

    #[test]
    fn parser_covers_date_without_time_hostless_urls_and_edge_fallbacks() {
        let nameless_venue = EventVenue::default();
        let named_venue = EventVenue {
            name: Some("Missing Club".into()),
            ..Default::default()
        };
        let (_, _, cleaned) = extract_urls("Пишите на mailto:club@example.org пожалуйста.");
        assert!(cleaned.contains("Пишите"));

        let text = "\
НАЗВАНИЕ ВСТРЕЧИ
Дата: 10 января 2027
Место: Старое кафе
Спикер:
О чём поговорим:
Обычная строка без буллита
- Тезис 1
1. Секция 1
Подпункт 1
Главный вопрос вечера:
Что дальше?
Короткое завершение.
И лишняя третья строка.
Стоимость билета: 15 €
";
        let draft = parse_announcement_text(text, &[nameless_venue, named_venue]);
        assert!(draft["startDate"].as_str().unwrap().contains("19:00:00"));
        assert!(draft["speakers"].is_null());
        assert_eq!(draft["closingNote"], "Короткое завершение.");
        assert!(draft["ticketNote"].is_null());
    }
}
