//! Editable multilingual site UI texts stored in PostgreSQL and manageable via MCP.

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
    Uk,
}

impl SiteLocale {
    /// Parse a lowercase locale identifier (`ru`, `en`, `et`, `uk`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ru" => Some(Self::Ru),
            "en" => Some(Self::En),
            "et" => Some(Self::Et),
            "uk" => Some(Self::Uk),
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
            Self::Uk => "uk",
        }
    }
}

/// Built-in default copy for a single site text key in RU, EN, ET, and UK.
#[derive(Debug, Clone, Copy)]
pub struct SiteTextDefault {
    pub key: &'static str,
    pub ru: &'static str,
    pub en: &'static str,
    pub et: &'static str,
    pub uk: &'static str,
}

/// Merged view of a site text key returned by `ContentStore` and MCP tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteTextEntry {
    pub key: String,
    pub ru: String,
    pub en: String,
    pub et: String,
    pub uk: String,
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
    pub uk: String,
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
        ru: "Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.",
        en: "GANT Discussion Club in Tallinn is a living forum of ideas where different generations and worldviews meet. Here dialogue is born, knowledge is shared, and the art of self-expression is honed.",
        et: "Aruteluklubi Gant Tallinnas on elav ideede foorum, kus kohtuvad eri põlvkonnad ja maailmavaated. Siin sünnib dialoog, toimub teadmiste vahetus ja lihvitakse eneseväljenduskunsti.",
        uk: "Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.",
    },
    // Hero
    SiteTextDefault {
        key: "hero.eyebrow",
        ru: "Дискуссионный клуб в Таллинне",
        en: "Discussion club in Tallinn",
        et: "Aruteluklubi Tallinnas",
        uk: "Дискусійний клуб у Таллінні",
    },
    SiteTextDefault {
        key: "hero.titleLine1",
        ru: "GANT — место,",
        en: "GANT — a place",
        et: "GANT — koht,",
        uk: "GANT — місце,",
    },
    SiteTextDefault {
        key: "hero.titleAccent",
        ru: "где встречаются идеи и люди!",
        en: "where ideas and people meet!",
        et: "kus kohtuvad ideed ja inimesed!",
        uk: "де зустрічаються ідеї та люди!",
    },
    SiteTextDefault {
        key: "hero.subtitle",
        ru: "Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.",
        en: "GANT Discussion Club in Tallinn is a living forum of ideas where different generations and worldviews meet. Here dialogue is born, knowledge is shared, and the art of self-expression is honed.",
        et: "Aruteluklubi Gant Tallinnas on elav ideede foorum, kus kohtuvad eri põlvkonnad ja maailmavaated. Siin sünnib dialoog, toimub teadmiste vahetus ja lihvitakse eneseväljenduskunsti.",
        uk: "Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.",
    },
    SiteTextDefault {
        key: "hero.choose",
        ru: "Выбрать встречу",
        en: "Choose an event",
        et: "Vali kohtumine",
        uk: "Обрати зустріч",
    },
    SiteTextDefault {
        key: "hero.join",
        ru: "Вступить в клуб",
        en: "Join the club",
        et: "Liitu klubiga",
        uk: "Вступити до клубу",
    },
    SiteTextDefault {
        key: "hero.nextLabel",
        ru: "Ближайшая встреча",
        en: "Next event",
        et: "Järgmine kohtumine",
        uk: "Найближча зустріч",
    },
    SiteTextDefault {
        key: "hero.buyPrefix",
        ru: "Купить билет за",
        en: "Buy ticket for",
        et: "Osta pilet:",
        uk: "Купити квиток за",
    },
    SiteTextDefault {
        key: "hero.freeReg",
        ru: "Бесплатная регистрация",
        en: "Free registration",
        et: "Tasuta registreerimine",
        uk: "Безкоштовна реєстрація",
    },
    SiteTextDefault {
        key: "hero.register",
        ru: "Записаться",
        en: "Register",
        et: "Registreeru",
        uk: "Записатися",
    },
    SiteTextDefault {
        key: "hero.details",
        ru: "Подробнее",
        en: "Learn more",
        et: "Vaata lähemalt",
        uk: "Детальніше",
    },
    SiteTextDefault {
        key: "hero.allEvents",
        ru: "Вся афиша",
        en: "Full schedule",
        et: "Kogu kava",
        uk: "Вся афіша",
    },
    SiteTextDefault {
        key: "hero.cityFallback",
        ru: "Таллинн",
        en: "Tallinn",
        et: "Tallinn",
        uk: "Таллінн",
    },
    // Homepage sections
    SiteTextDefault {
        key: "home.metaTitle",
        ru: "GANT Club — дискуссионный клуб и лекции в Таллинне",
        en: "GANT Club Tallinn — Russian-Speaking Events & Talks",
        et: "GANT Club Tallinnas — aruteluõhtud ja kultuuriüritused",
        uk: "GANT Club Таллінн — дискусійний клуб та лекції",
    },
    SiteTextDefault {
        key: "home.metaDescription",
        ru: "Дискуссионный клуб GANT в Таллинне: открытые лекции, живые дискуссии и культурные встречи на русском языке. Афиша событий, спикеры и билеты онлайн.",
        en: "GANT Discussion Club in Tallinn: live lectures, open debates, and cultural events in Russian and English. Upcoming schedule, speakers, and tickets.",
        et: "Aruteluklubi GANT Tallinnas: avalikud loengud, aruteluõhtud ja kultuuriüritused. Tulevased kohtumised, esinejad, toimumiskohad ja piletid veebis.",
        uk: "Дискусійний клуб GANT у Таллінні: відкриті лекції, живі дискусії та культурні зустрічі. Афіша найближчих подій, спікери, локації та квитки онлайн.",
    },
    SiteTextDefault {
        key: "home.eventsHeading",
        ru: "Ближайшие встречи",
        en: "Upcoming Events",
        et: "Tulevased kohtumised",
        uk: "Найближчі зустрічі",
    },
    SiteTextDefault {
        key: "home.venuesMapLink",
        ru: "Карта площадок",
        en: "Venue map",
        et: "Kohtade kaart",
        uk: "Карта локацій",
    },
    SiteTextDefault {
        key: "home.telegramKicker",
        ru: "Следить за новыми датами",
        en: "Stay updated",
        et: "Jälgi uusi kuupäevi",
        uk: "Стежити за новими датами",
    },
    SiteTextDefault {
        key: "home.telegramText",
        ru: "Не подошла ближайшая дата? Публикуем свежие темы, открытые регистрации и напоминания о встречах в Telegram.",
        en: "Cannot make the next date? We post new topics, open registrations, and reminders on Telegram.",
        et: "Järgmine kuupäev ei sobi? Avaldame uued teemad, registreerimised ja meeldetuletused Telegramis.",
        uk: "Не підійшла найближча дата? Публікуємо свіжі теми, відкриті реєстрації та нагадування про зустрічі в Telegram.",
    },
    SiteTextDefault {
        key: "home.telegramCta",
        ru: "Подписаться на @GantClub",
        en: "Follow @GantClub",
        et: "Jälgi @GantClub",
        uk: "Підписатися на @GantClub",
    },
    SiteTextDefault {
        key: "home.archiveHeading",
        ru: "Прошедшие встречи",
        en: "Past Events",
        et: "Toimunud kohtumised",
        uk: "Минулі зустрічі",
    },
    SiteTextDefault {
        key: "home.archiveLink",
        ru: "Весь архив",
        en: "Full archive",
        et: "Kogu arhiiv",
        uk: "Весь архів",
    },
    SiteTextDefault {
        key: "home.venuesKicker",
        ru: "География клуба в Таллинне",
        en: "Club geography in Tallinn",
        et: "Klubi geograafia Tallinnas",
        uk: "Географія клубу в Таллінні",
    },
    SiteTextDefault {
        key: "home.venuesHeading",
        ru: "Где проходят встречи",
        en: "Where we meet",
        et: "Kus kohtume",
        uk: "Де проходять зустрічі",
    },
    SiteTextDefault {
        key: "home.venuesLink",
        ru: "Контакты и маршруты",
        en: "Contacts & directions",
        et: "Kontaktid ja juhised",
        uk: "Контакти та маршрути",
    },
    SiteTextDefault {
        key: "home.aboutKicker",
        ru: "О клубе",
        en: "About the club",
        et: "Klubist",
        uk: "Про клуб",
    },
    SiteTextDefault {
        key: "home.aboutHeading",
        ru: "Есть о чём поговорить.",
        en: "Always something worth talking about.",
        et: "Alati on, millest rääkida.",
        uk: "Є про що поговорити.",
    },
    SiteTextDefault {
        key: "home.aboutParagraph1",
        ru: "Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.",
        en: "GANT Discussion Club in Tallinn is a living forum of ideas where different generations and worldviews meet. Here dialogue is born, knowledge is shared, and the art of self-expression is honed.",
        et: "Aruteluklubi Gant Tallinnas on elav ideede foorum, kus kohtuvad eri põlvkonnad ja maailmavaated. Siin sünnib dialoog, toimub teadmiste vahetus ja lihvitakse eneseväljenduskunsti.",
        uk: "Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.",
    },
    SiteTextDefault {
        key: "home.aboutParagraph2",
        ru: "Можно прийти одному, послушать разговор или поделиться своей историей.",
        en: "You can come alone, listen to the conversation, or share your own story.",
        et: "Võid tulla üksi, lihtsalt kuulata või jagada oma lugu.",
        uk: "Можна прийти одному, послухати розмову або поділитися своєю історією.",
    },
    SiteTextDefault {
        key: "home.aboutLink",
        ru: "Как устроены встречи",
        en: "How evenings work",
        et: "Kuidas kohtumised toimuvad",
        uk: "Як проходять зустрічі",
    },
    // EN / ET / UK overview pages
    SiteTextDefault {
        key: "overview.breadcrumbHome",
        ru: "Главная",
        en: "Home",
        et: "Avaleht",
        uk: "Головна",
    },
    SiteTextDefault {
        key: "overview.heading",
        ru: "GANT Discussion Club в Таллинне",
        en: "GANT Discussion Club in Tallinn",
        et: "GANT Discussion Club Tallinnas",
        uk: "GANT Discussion Club у Таллінні",
    },
    SiteTextDefault {
        key: "overview.lead",
        ru: "Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.",
        en: "GANT Discussion Club in Tallinn is a living forum of ideas where different generations and worldviews meet. Here dialogue is born, knowledge is shared, and the art of self-expression is honed.",
        et: "Aruteluklubi Gant Tallinnas on elav ideede foorum, kus kohtuvad eri põlvkonnad ja maailmavaated. Siin sünnib dialoog, toimub teadmiste vahetus ja lihvitakse eneseväljenduskunsti.",
        uk: "Дискусійний клуб Gant у Таллінні — це живий форум ідей, де зустрічаються різні покоління та світогляди. Тут народжується діалог, відбувається обмін знаннями та відточується мистецтво самовираження.",
    },
    SiteTextDefault {
        key: "overview.scheduleCta",
        ru: "Вся афиша",
        en: "Full Schedule",
        et: "Kogu kava",
        uk: "Вся афіша",
    },
    SiteTextDefault {
        key: "overview.factsHeading",
        ru: "Коротко о клубе",
        en: "Quick Facts",
        et: "Lühidalt klubist",
        uk: "Коротко про клуб",
    },
    SiteTextDefault {
        key: "overview.philosophyHeading",
        ru: "Философия клуба и принципы диалога",
        en: "Club Philosophy & Dialogue Principles",
        et: "Klubi filosoofia ja vestluse põhimõtted",
        uk: "Філософія клубу та принципи діалогу",
    },
    SiteTextDefault {
        key: "overview.upcomingHeading",
        ru: "Ближайшие встречи",
        en: "Upcoming Events",
        et: "Tulevased kohtumised",
        uk: "Найближчі зустрічі",
    },
    SiteTextDefault {
        key: "overview.venuesHeading",
        ru: "Площадки в Таллинне",
        en: "Tallinn Venues",
        et: "Toimumiskohad Tallinnas",
        uk: "Локації в Таллінні",
    },
    SiteTextDefault {
        key: "overview.faqHeading",
        ru: "Частые вопросы",
        en: "Frequently Asked Questions",
        et: "Korduma kippuvad küsimused",
        uk: "Часті питання",
    },
    // Footer & layout chrome
    SiteTextDefault {
        key: "footer.eyebrow",
        ru: "Контакты",
        en: "Contacts",
        et: "Kontaktid",
        uk: "Контакти",
    },
    SiteTextDefault {
        key: "footer.heading",
        ru: "Увидимся\nна встрече.",
        en: "See you\nat the next evening.",
        et: "Kohtume\njärgmisel õhtul.",
        uk: "Побачимося\nна зустрічі.",
    },
    SiteTextDefault {
        key: "footer.telegramCta",
        ru: "GANT Club в Telegram",
        en: "GANT Club on Telegram",
        et: "GANT Club Telegramis",
        uk: "GANT Club у Telegram",
    },
    SiteTextDefault {
        key: "footer.sitemapLink",
        ru: "Карта сайта",
        en: "Sitemap",
        et: "Sisukaart",
        uk: "Карта сайту",
    },
    SiteTextDefault {
        key: "footer.partnerLabel",
        ru: "Партнёр: TBC EST",
        en: "Partner: TBC EST",
        et: "Partner: TBC EST",
        uk: "Партнер: TBC EST",
    },
    SiteTextDefault {
        key: "footer.techCredit",
        ru: "Разработка и техническая поддержка — Денис Степулёнок, Технический директор",
        en: "Development & Technical Support — Denis Stepulenok, Chief Technology Officer",
        et: "Arendus ja tehniline tugi — Denis Stepulenok, Tehnikadirektor",
        uk: "Розробка та технічна підтримка — Денис Степульонок, Технічний директор",
    },
    SiteTextDefault {
        key: "footer.location",
        ru: "Таллинн, Эстония",
        en: "Tallinn, Estonia",
        et: "Tallinn, Eesti",
        uk: "Таллінн, Естонія",
    },
    SiteTextDefault {
        key: "footer.skipLink",
        ru: "К содержанию",
        en: "Skip to content",
        et: "Sisu juurde",
        uk: "До змісту",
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
                uk: if ov.uk.trim().is_empty() {
                    def.uk.to_string()
                } else {
                    ov.uk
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
                uk: def.uk.to_string(),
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
            uk: ov.uk,
            overridden: true,
            updated_at: Some(ov.updated_at),
        });
    }
    out.sort_unstable_by(|a, b| a.key.cmp(&b.key));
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
        assert_eq!(SiteLocale::parse("UK"), Some(SiteLocale::Uk));
        assert_eq!(SiteLocale::parse("de"), None);
        assert_eq!(SiteLocale::Ru.as_str(), "ru");
        assert_eq!(SiteLocale::En.as_str(), "en");
        assert_eq!(SiteLocale::Et.as_str(), "et");
        assert_eq!(SiteLocale::Uk.as_str(), "uk");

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
                uk: "Нова назва".to_string(),
                updated_at: "2026-12-22T17:00:00Z".to_string(),
            },
        );
        overrides.insert(
            "custom.banner".to_string(),
            SiteTextOverride {
                ru: "Привет".to_string(),
                en: "Hello".to_string(),
                et: "Tere".to_string(),
                uk: "Привіт".to_string(),
                updated_at: "2026-12-22T17:01:00Z".to_string(),
            },
        );
        overrides.insert(
            "hero.subtitle".to_string(),
            SiteTextOverride {
                ru: "  ".to_string(),
                en: "Custom subtitle".to_string(),
                et: "".to_string(),
                uk: "\t".to_string(),
                updated_at: "2026-12-22T17:02:00Z".to_string(),
            },
        );
        let merged = merge_site_texts(overrides);
        let hero = merged.iter().find(|t| t.key == "hero.eyebrow").unwrap();
        assert!(hero.overridden);
        assert_eq!(hero.ru, "Новое имя");
        assert_eq!(hero.en, "Discussion club in Tallinn");
        assert_eq!(hero.et, "Uus nimi");
        assert_eq!(hero.uk, "Нова назва");
        let subtitle = merged.iter().find(|t| t.key == "hero.subtitle").unwrap();
        assert!(subtitle.overridden);
        assert_eq!(subtitle.en, "Custom subtitle");
        assert!(!subtitle.ru.trim().is_empty());
        assert!(!subtitle.et.trim().is_empty());
        assert!(!subtitle.uk.trim().is_empty());
        let custom = merged.iter().find(|t| t.key == "custom.banner").unwrap();
        assert!(custom.overridden);
        assert_eq!(custom.en, "Hello");
    }
}
