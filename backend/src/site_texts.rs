//! Editable trilingual site UI texts stored in PostgreSQL and manageable via MCP.

use std::{collections::HashMap, sync::LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};

/// Supported site languages as a strongly-typed enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SiteLocale {
    Ru,
    En,
    Et,
}

impl SiteLocale {
    /// Parse a lowercase locale identifier (`ru`, `en`, `et`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ru" => Some(Self::Ru),
            "en" => Some(Self::En),
            "et" => Some(Self::Et),
            _ => None,
        }
    }

    /// Return the canonical BCP-47 short code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
            Self::Et => "et",
        }
    }
}

/// Built-in default copy for a single site text key in RU, EN, and ET.
#[derive(Debug, Clone, Copy)]
pub struct SiteTextDefault {
    pub key: &'static str,
    pub ru: &'static str,
    pub en: &'static str,
    pub et: &'static str,
}

/// Merged view of a site text key returned by `ContentStore` and MCP tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteTextEntry {
    pub key: String,
    pub ru: String,
    pub en: String,
    pub et: String,
    pub overridden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

/// Raw override values fetched from PostgreSQL `site_texts`.
#[derive(Debug, Clone)]
pub struct SiteTextOverride {
    pub ru: String,
    pub en: String,
    pub et: String,
    pub updated_at: String,
}

/// Maximum character length allowed per locale value.
pub const MAX_SITE_TEXT_LEN: usize = 4000;

static KEY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9]+(?:[._-][a-z0-9]+)*$").expect("static key regex"));

/// Validate an editable site text key (`1..=80` chars, lowercase ASCII segments).
#[must_use]
pub fn is_valid_text_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 80 && KEY_RE.is_match(key)
}

/// Built-in defaults mirrored by `src/lib/site-texts.ts`.
pub const DEFAULT_SITE_TEXTS: &[SiteTextDefault] = &[
    // Club mission
    SiteTextDefault {
        key: "club.mission",
        ru: "GANT Discussion Club — камерный дискуссионный и культурный клуб в Таллинне для глубоких и уважительных разговоров людей разных поколений, профессий и взглядов.",
        en: "GANT Discussion Club is an intimate Russian-speaking discussion and cultural club in Tallinn for thoughtful, respectful conversations across generations and professions.",
        et: "GANT Discussion Club on kammerlik venekeelne arutelu- ja kultuuriklubi Tallinnas sisukateks ning lugupidavateks vestlusteks eri põlvkondade ja erialade vahel.",
    },
    // Hero
    SiteTextDefault {
        key: "hero.eyebrow",
        ru: "Дискуссионный клуб в Таллинне",
        en: "Discussion club in Tallinn",
        et: "Aruteluklubi Tallinnas",
    },
    SiteTextDefault {
        key: "hero.titleLine1",
        ru: "GANT — место,",
        en: "GANT — a place",
        et: "GANT — koht,",
    },
    SiteTextDefault {
        key: "hero.titleAccent",
        ru: "где встречаются идеи и люди!",
        en: "where ideas and people meet!",
        et: "kus kohtuvad ideed ja inimesed!",
    },
    SiteTextDefault {
        key: "hero.subtitle",
        ru: "Вечерние встречи о культуре, отношениях и жизни.",
        en: "Evening conversations about culture, relationships, and life.",
        et: "Õhtused kohtumised kultuurist, suhetest ja elust.",
    },
    SiteTextDefault {
        key: "hero.choose",
        ru: "Выбрать встречу",
        en: "Choose an event",
        et: "Vali kohtumine",
    },
    SiteTextDefault {
        key: "hero.join",
        ru: "Вступить в клуб",
        en: "Join the club",
        et: "Liitu klubiga",
    },
    SiteTextDefault {
        key: "hero.nextLabel",
        ru: "Ближайшая встреча",
        en: "Next event",
        et: "Järgmine kohtumine",
    },
    SiteTextDefault {
        key: "hero.buyPrefix",
        ru: "Купить билет за",
        en: "Buy ticket for",
        et: "Osta pilet:",
    },
    SiteTextDefault {
        key: "hero.freeReg",
        ru: "Бесплатная регистрация",
        en: "Free registration",
        et: "Tasuta registreerimine",
    },
    SiteTextDefault {
        key: "hero.register",
        ru: "Записаться",
        en: "Register",
        et: "Registreeru",
    },
    SiteTextDefault {
        key: "hero.details",
        ru: "Подробнее",
        en: "Learn more",
        et: "Vaata lähemalt",
    },
    SiteTextDefault {
        key: "hero.allEvents",
        ru: "Вся афиша",
        en: "Full schedule",
        et: "Kogu kava",
    },
    SiteTextDefault {
        key: "hero.cityFallback",
        ru: "Таллинн",
        en: "Tallinn",
        et: "Tallinn",
    },
    // Homepage sections
    SiteTextDefault {
        key: "home.metaTitle",
        ru: "GANT Club — дискуссионный клуб и лекции в Таллинне",
        en: "GANT Club Tallinn — Russian-Speaking Events & Talks",
        et: "GANT Club Tallinnas — aruteluõhtud ja kultuuriüritused",
    },
    SiteTextDefault {
        key: "home.metaDescription",
        ru: "GANT Discussion Club — дискуссионный клуб в Таллинне на русском языке. Лекции, дебаты, нетворкинг, афиша мероприятий, карта площадок и билеты.",
        en: "GANT Discussion Club is an intimate Russian-speaking discussion and cultural club in Tallinn, Estonia. Upcoming events, venues, Fienta tickets, and FAQ.",
        et: "GANT Discussion Club on Stanislav Kruzi asutatud venekeelne arutelu- ja kultuuriklubi Tallinnas. Kava, toimumiskohad, Fienta piletid ja KKK.",
    },
    SiteTextDefault {
        key: "home.eventsHeading",
        ru: "Ближайшие встречи",
        en: "Upcoming Events",
        et: "Tulevased kohtumised",
    },
    SiteTextDefault {
        key: "home.venuesMapLink",
        ru: "Карта площадок",
        en: "Venue map",
        et: "Kohtade kaart",
    },
    SiteTextDefault {
        key: "home.telegramKicker",
        ru: "Следить за новыми датами",
        en: "Stay updated",
        et: "Jälgi uusi kuupäevi",
    },
    SiteTextDefault {
        key: "home.telegramText",
        ru: "Не подошла ближайшая дата? Публикуем свежие темы, открытые регистрации и напоминания о встречах в Telegram.",
        en: "Cannot make the next date? We post new topics, open registrations, and reminders on Telegram.",
        et: "Järgmine kuupäev ei sobi? Avaldame uued teemad, registreerimised ja meeldetuletused Telegramis.",
    },
    SiteTextDefault {
        key: "home.telegramCta",
        ru: "Подписаться на @GantClub",
        en: "Follow @GantClub",
        et: "Jälgi @GantClub",
    },
    SiteTextDefault {
        key: "home.archiveHeading",
        ru: "Прошедшие встречи",
        en: "Past Events",
        et: "Toimunud kohtumised",
    },
    SiteTextDefault {
        key: "home.archiveLink",
        ru: "Весь архив",
        en: "Full archive",
        et: "Kogu arhiiv",
    },
    SiteTextDefault {
        key: "home.venuesKicker",
        ru: "География клуба в Таллинне",
        en: "Club geography in Tallinn",
        et: "Klubi geograafia Tallinnas",
    },
    SiteTextDefault {
        key: "home.venuesHeading",
        ru: "Где проходят встречи",
        en: "Where we meet",
        et: "Kus kohtume",
    },
    SiteTextDefault {
        key: "home.venuesLink",
        ru: "Контакты и маршруты",
        en: "Contacts & directions",
        et: "Kontaktid ja juhised",
    },
    SiteTextDefault {
        key: "home.aboutKicker",
        ru: "О клубе",
        en: "About the club",
        et: "Klubist",
    },
    SiteTextDefault {
        key: "home.aboutHeading",
        ru: "Есть о чём поговорить.",
        en: "Always something worth talking about.",
        et: "Alati on, millest rääkida.",
    },
    SiteTextDefault {
        key: "home.aboutParagraph1",
        ru: "GANT Club собирает людей разных поколений и взглядов. На встречах мы говорим о культуре, отношениях, технологиях и личном опыте, приглашаем спикеров и пробуем новые форматы.",
        en: "GANT Club brings together people of different generations and perspectives for conversations about culture, relationships, technology, and personal experience.",
        et: "GANT Club toob kokku eri põlvkondade ja vaadetega inimesed, et rääkida kultuurist, suhetest, tehnoloogiast ja isiklikest kogemustest.",
    },
    SiteTextDefault {
        key: "home.aboutParagraph2",
        ru: "Можно прийти одному, послушать разговор или поделиться своей историей.",
        en: "You can come alone, listen to the conversation, or share your own story.",
        et: "Võid tulla üksi, lihtsalt kuulata või jagada oma lugu.",
    },
    SiteTextDefault {
        key: "home.aboutLink",
        ru: "Как устроены встречи",
        en: "How evenings work",
        et: "Kuidas kohtumised toimuvad",
    },
    // EN / ET overview pages
    SiteTextDefault {
        key: "overview.breadcrumbHome",
        ru: "Главная",
        en: "Home",
        et: "Avaleht",
    },
    SiteTextDefault {
        key: "overview.heading",
        ru: "GANT Discussion Club в Таллинне",
        en: "GANT Discussion Club in Tallinn",
        et: "GANT Discussion Club Tallinnas",
    },
    SiteTextDefault {
        key: "overview.lead",
        ru: "GANT Club — вечерний дискуссионный и культурный клуб в Таллинне, основанный Станиславом Крузом.",
        en: "GANT Club is a Russian-speaking evening discussion and cultural club in Tallinn, Estonia, founded by Stanislav Kruz. Intimate conversations about culture, relationships, relocation, financial safety, and AI in modern careers.",
        et: "GANT Club on Stanislav Kruzi asutatud venekeelne arutelu- ja kultuuriklubi Tallinnas. Kammerlikud õhtused kohtumised kultuurist, suhetest, kolimisest, finantsturvalisusest ning tehisintellektist tööturul.",
    },
    SiteTextDefault {
        key: "overview.scheduleCta",
        ru: "Вся афиша",
        en: "Full Schedule",
        et: "Kogu kava",
    },
    SiteTextDefault {
        key: "overview.factsHeading",
        ru: "Коротко о клубе",
        en: "Quick Facts",
        et: "Lühidalt klubist",
    },
    SiteTextDefault {
        key: "overview.philosophyHeading",
        ru: "Философия клуба и принципы диалога",
        en: "Club Philosophy & Dialogue Principles",
        et: "Klubi filosoofia ja vestluse põhimõtted",
    },
    SiteTextDefault {
        key: "overview.upcomingHeading",
        ru: "Ближайшие встречи",
        en: "Upcoming Events",
        et: "Tulevased kohtumised",
    },
    SiteTextDefault {
        key: "overview.venuesHeading",
        ru: "Площадки в Таллинне",
        en: "Tallinn Venues",
        et: "Toimumiskohad Tallinnas",
    },
    SiteTextDefault {
        key: "overview.faqHeading",
        ru: "Частые вопросы",
        en: "Frequently Asked Questions",
        et: "Korduma kippuvad küsimused",
    },
    // Footer & layout chrome
    SiteTextDefault {
        key: "footer.eyebrow",
        ru: "Контакты",
        en: "Contacts",
        et: "Kontaktid",
    },
    SiteTextDefault {
        key: "footer.heading",
        ru: "Увидимся\nна встрече.",
        en: "See you\nat the next evening.",
        et: "Kohtume\njärgmisel õhtul.",
    },
    SiteTextDefault {
        key: "footer.telegramCta",
        ru: "GANT Club в Telegram",
        en: "GANT Club on Telegram",
        et: "GANT Club Telegramis",
    },
    SiteTextDefault {
        key: "footer.sitemapLink",
        ru: "Карта сайта",
        en: "Sitemap",
        et: "Sisukaart",
    },
    SiteTextDefault {
        key: "footer.partnerLabel",
        ru: "Партнёр: TBC EST",
        en: "Partner: TBC EST",
        et: "Partner: TBC EST",
    },
    SiteTextDefault {
        key: "footer.techCredit",
        ru: "Разработка и техническая поддержка — Денис Степулёнок, Технический директор",
        en: "Development & Technical Support — Denis Stepulenok, Chief Technology Officer",
        et: "Arendus ja tehniline tugi — Denis Stepulenok, Tehnikadirektor",
    },
    SiteTextDefault {
        key: "footer.location",
        ru: "Таллинн, Эстония",
        en: "Tallinn, Estonia",
        et: "Tallinn, Eesti",
    },
    SiteTextDefault {
        key: "footer.skipLink",
        ru: "К содержанию",
        en: "Skip to content",
        et: "Sisu juurde",
    },
];

/// Merge database overrides onto built-in defaults, returning entries sorted by key.
#[must_use]
pub fn merge_site_texts(mut overrides: HashMap<String, SiteTextOverride>) -> Vec<SiteTextEntry> {
    let mut out = Vec::with_capacity(DEFAULT_SITE_TEXTS.len() + overrides.len());
    for def in DEFAULT_SITE_TEXTS {
        if let Some(ov) = overrides.remove(def.key) {
            out.push(SiteTextEntry {
                key: def.key.to_string(),
                ru: if ov.ru.trim().is_empty() {
                    def.ru.to_string()
                } else {
                    ov.ru
                },
                en: if ov.en.trim().is_empty() {
                    def.en.to_string()
                } else {
                    ov.en
                },
                et: if ov.et.trim().is_empty() {
                    def.et.to_string()
                } else {
                    ov.et
                },
                overridden: true,
                updated_at: Some(ov.updated_at),
            });
        } else {
            out.push(SiteTextEntry {
                key: def.key.to_string(),
                ru: def.ru.to_string(),
                en: def.en.to_string(),
                et: def.et.to_string(),
                overridden: false,
                updated_at: None,
            });
        }
    }
    for (key, ov) in overrides {
        out.push(SiteTextEntry {
            key,
            ru: ov.ru,
            en: ov.en,
            et: ov.et,
            overridden: true,
            updated_at: Some(ov.updated_at),
        });
    }
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_locale_and_keys_validate_cleanly() {
        assert_eq!(SiteLocale::parse("ru"), Some(SiteLocale::Ru));
        assert_eq!(SiteLocale::parse("EN"), Some(SiteLocale::En));
        assert_eq!(SiteLocale::parse(" et "), Some(SiteLocale::Et));
        assert_eq!(SiteLocale::parse("de"), None);
        assert_eq!(SiteLocale::Ru.as_str(), "ru");
        assert_eq!(SiteLocale::En.as_str(), "en");
        assert_eq!(SiteLocale::Et.as_str(), "et");

        assert!(is_valid_text_key(
            "hero.titleLine1".to_ascii_lowercase().as_str()
        ));
        assert!(is_valid_text_key("hero.eyebrow"));
        assert!(is_valid_text_key("home.about-link_1"));
        assert!(!is_valid_text_key(""));
        assert!(!is_valid_text_key("Hero.Eyebrow"));
        assert!(!is_valid_text_key("hero..eyebrow"));
        assert!(!is_valid_text_key(".hero"));
        assert!(!is_valid_text_key(&"a".repeat(81)));
    }

    #[test]
    fn merge_site_texts_applies_overrides_and_keeps_custom_keys() {
        let mut overrides = HashMap::new();
        overrides.insert(
            "hero.eyebrow".to_string(),
            SiteTextOverride {
                ru: "Новое имя".to_string(),
                en: "".to_string(),
                et: "Uus nimi".to_string(),
                updated_at: "2026-12-22T17:00:00Z".to_string(),
            },
        );
        overrides.insert(
            "custom.banner".to_string(),
            SiteTextOverride {
                ru: "Привет".to_string(),
                en: "Hello".to_string(),
                et: "Tere".to_string(),
                updated_at: "2026-12-22T17:01:00Z".to_string(),
            },
        );
        let merged = merge_site_texts(overrides);
        let hero = merged.iter().find(|t| t.key == "hero.eyebrow").unwrap();
        assert!(hero.overridden);
        assert_eq!(hero.ru, "Новое имя");
        assert_eq!(hero.en, "Discussion club in Tallinn");
        assert_eq!(hero.et, "Uus nimi");
        let custom = merged.iter().find(|t| t.key == "custom.banner").unwrap();
        assert!(custom.overridden);
        assert_eq!(custom.en, "Hello");
    }
}
