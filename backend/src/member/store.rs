//! PostgreSQL member store matching the exact `members`/`identities`/`sessions`/`flows`/`applications` schema.

use std::time::{SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use thiserror::Error;
use url::Url;
use uuid::Uuid;

use crate::member::email::normalize_email;

pub const SESSION_SECONDS: i64 = 30 * 86_400;
pub const FLOW_SECONDS: i64 = 600;

#[derive(Debug, Error)]
pub enum MemberError {
    #[error("{message}")]
    Http { status: u16, message: String },
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

impl MemberError {
    #[must_use]
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self::Http {
            status,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Http { status, .. } => *status,
            _ => 503,
        }
    }

    #[must_use]
    pub fn public_message(&self) -> String {
        match self {
            Self::Http { message, .. } => message.clone(),
            _ => "Сервис временно недоступен. Попробуйте позже.".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemberProfile {
    pub name: String,
    pub phone: String,
    pub telegram: String,
    pub email: String,
    pub occupation: String,
    pub social: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialIdentity {
    pub provider: String,
    pub subject: String,
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LoginFlow {
    Oauth {
        provider: String,
        state: String,
        nonce: String,
        verifier: String,
    },
    Link {
        identity: SocialIdentity,
    },
    Code {
        email: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        identity: Option<SocialIdentity>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<MemberProfile>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemberRole {
    #[default]
    Member,
    Admin,
}

impl MemberRole {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Admin => "admin",
        }
    }

    #[must_use]
    pub const fn is_admin(self) -> bool {
        matches!(self, Self::Admin)
    }

    #[must_use]
    pub fn from_db(raw: &str) -> Self {
        match raw {
            "admin" => Self::Admin,
            _ => Self::Member,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, MemberError> {
        match raw {
            "admin" => Ok(Self::Admin),
            "member" => Ok(Self::Member),
            _ => Err(MemberError::new(400, "Недопустимая роль участника.")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Member {
    pub id: String,
    pub profile: MemberProfile,
    pub role: MemberRole,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberListEntry {
    pub name: String,
    pub phone: String,
    pub telegram: String,
    pub email: String,
    pub occupation: String,
    pub social: String,
    pub role: MemberRole,
    pub verified: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemberListPage {
    pub page: i64,
    pub pages: i64,
    pub total: i64,
    pub members: Vec<MemberListEntry>,
}

#[must_use]
pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

#[must_use]
pub fn digest_hex(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Validate and normalize a member profile submission.
pub fn profile_from(
    body: &serde_json::Value,
    verified_email: Option<&str>,
) -> Result<MemberProfile, MemberError> {
    let obj = body
        .as_object()
        .ok_or_else(|| MemberError::new(400, "Проверьте данные формы."))?;
    let get_field =
        |key: &str, max: usize, required: bool, label: &str| -> Result<String, MemberError> {
            let raw = obj.get(key).and_then(|v| v.as_str()).unwrap_or("").trim();
            if raw.chars().any(|c| c.is_control() && c != '\t') {
                return Err(MemberError::new(400, format!("Проверьте поле «{label}».")));
            }
            if required && raw.is_empty() {
                return Err(MemberError::new(400, format!("Заполните поле «{label}».")));
            }
            if raw.chars().count() > max {
                return Err(MemberError::new(
                    400,
                    format!("Слишком длинное значение: «{label}»."),
                ));
            }
            Ok(raw.to_string())
        };

    let name = get_field("name", 120, true, "Имя и фамилия")?;
    let phone = get_field("phone", 32, true, "Телефон")?;
    let mut telegram = get_field("telegram", 33, false, "Ник в Telegram")?;
    let raw_email = get_field("email", 254, true, "Email")?;
    let occupation = get_field("occupation", 180, true, "Сфера деятельности")?;
    let social = get_field("social", 512, false, "Ссылка на социальные сети")?;

    let email = normalize_email(&raw_email)
        .ok_or_else(|| MemberError::new(400, "Проверьте адрес электронной почты."))?;
    if let Some(verified) = verified_email {
        if email != verified {
            return Err(MemberError::new(
                403,
                "Email должен совпадать с адресом для входа.",
            ));
        }
    }
    let phone_body = phone.strip_prefix('+').unwrap_or(&phone);
    let mut digit_count = 0usize;
    let phone_chars_ok = !phone_body.is_empty()
        && phone_body.bytes().all(|b| {
            if b.is_ascii_digit() {
                digit_count += 1;
                true
            } else {
                matches!(b, b' ' | b'(' | b')' | b'.' | b'-')
            }
        });
    if !phone_chars_ok || !(6..=15).contains(&digit_count) {
        return Err(MemberError::new(400, "Проверьте номер телефона."));
    }
    if !telegram.is_empty() {
        let stripped = telegram.trim_start_matches('@');
        let bytes = stripped.as_bytes();
        let valid_tg = (5..=32).contains(&bytes.len())
            && bytes[0].is_ascii_alphabetic()
            && bytes[1..]
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || *b == b'_');
        if !valid_tg {
            return Err(MemberError::new(400, "Проверьте ник в Telegram."));
        }
        telegram = format!("@{stripped}");
    }
    if !social.is_empty() {
        let parsed = Url::parse(&social).ok();
        let valid = parsed.is_some_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host_str().is_some_and(|h| h.contains('.'))
                && u.username().is_empty()
                && u.password().is_none()
                && !social.chars().any(char::is_whitespace)
                && u.as_str().len() <= 512
        });
        if !valid {
            return Err(MemberError::new(
                400,
                "Проверьте ссылку на профиль в соцсетях.",
            ));
        }
    }

    Ok(MemberProfile {
        name,
        phone,
        telegram,
        email,
        occupation,
        social,
    })
}

#[derive(Clone)]
pub struct MemberStore {
    pool: PgPool,
}

impl MemberStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn linked_email(
        &self,
        provider: &str,
        subject: &str,
    ) -> Result<Option<String>, MemberError> {
        let row = sqlx::query("SELECT email FROM identities WHERE provider = $1 AND subject = $2")
            .bind(provider)
            .bind(subject)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.get("email")))
    }

    pub async fn save(&self, profile: &MemberProfile) -> Result<(), MemberError> {
        let payload = serde_json::to_value(profile).expect("MemberProfile serializes to JSON");
        sqlx::query("UPDATE members SET profile = $1, updated = $2 WHERE email = $3")
            .bind(payload)
            .bind(now_secs())
            .bind(&profile.email)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM applications WHERE email = $1")
            .bind(&profile.email)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn login(
        &self,
        email: &str,
        identity: Option<&SocialIdentity>,
        profile: Option<&MemberProfile>,
    ) -> Result<String, MemberError> {
        let token = random_token();
        let now = now_secs();
        let first_profile = MemberProfile {
            email: email.to_string(),
            name: identity
                .map(|id| id.name.chars().take(120).collect())
                .unwrap_or_default(),
            phone: String::new(),
            occupation: String::new(),
            telegram: String::new(),
            social: String::new(),
        };

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO members (id, email, profile, updated) VALUES ($1, $2, $3, $4)
             ON CONFLICT (email) DO NOTHING",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(email)
        .bind(serde_json::to_value(&first_profile).expect("MemberProfile serializes to JSON"))
        .bind(now)
        .execute(&mut *tx)
        .await?;

        if let Some(id) = identity {
            sqlx::query(
                "INSERT INTO identities (provider, subject, email) VALUES ($1, $2, $3)
                 ON CONFLICT DO NOTHING",
            )
            .bind(&id.provider)
            .bind(&id.subject)
            .bind(email)
            .execute(&mut *tx)
            .await?;
            let linked =
                sqlx::query("SELECT email FROM identities WHERE provider = $1 AND subject = $2")
                    .bind(&id.provider)
                    .bind(&id.subject)
                    .fetch_optional(&mut *tx)
                    .await?
                    .map(|r| r.get::<String, _>("email"));
            if linked.as_deref() != Some(email) {
                return Err(MemberError::new(
                    409,
                    "Этот способ входа уже связан с другой учётной записью. Войдите по email.",
                ));
            }
        }

        if let Some(prof) = profile {
            sqlx::query("UPDATE members SET profile = $1, updated = $2 WHERE email = $3")
                .bind(serde_json::to_value(prof).expect("MemberProfile serializes to JSON"))
                .bind(now)
                .bind(email)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("DELETE FROM applications WHERE email = $1")
            .bind(email)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM sessions WHERE expires <= $1")
            .bind(now)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO sessions (token, email, expires) VALUES ($1, $2, $3)")
            .bind(digest_hex(&token))
            .bind(email)
            .bind(now + SESSION_SECONDS)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(token)
    }

    pub async fn member(&self, token: &str) -> Result<Option<Member>, MemberError> {
        if token.is_empty() {
            return Ok(None);
        }
        let row = sqlx::query(
            "SELECT m.id, m.profile, m.role FROM members m
             JOIN sessions s ON s.email = m.email
             WHERE s.token = $1 AND s.expires > $2",
        )
        .bind(digest_hex(token))
        .bind(now_secs())
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => {
                let id: String = r.get("id");
                let role = MemberRole::from_db(r.get::<String, _>("role").as_str());
                let val: serde_json::Value = r.get("profile");
                let profile: MemberProfile = serde_json::from_value(val)?;
                Ok(Some(Member { id, profile, role }))
            }
            None => Ok(None),
        }
    }

    pub async fn set_role(&self, email: &str, role: MemberRole) -> Result<bool, MemberError> {
        let res = sqlx::query("UPDATE members SET role = $1 WHERE email = $2")
            .bind(role.as_str())
            .bind(email)
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list(&self, requested_page: i64) -> Result<MemberListPage, MemberError> {
        let page_size: i64 = 25;
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::BIGINT FROM (
                SELECT email FROM members
                UNION ALL
                SELECT email FROM applications
             ) t",
        )
        .fetch_one(&self.pool)
        .await?;
        let pages = ((total + page_size - 1) / page_size).max(1);
        let page = requested_page.max(1).min(pages);
        let offset = (page - 1) * page_size;

        let rows = sqlx::query(
            "SELECT profile, role, verified, updated FROM (
                SELECT profile, role, TRUE AS verified, updated FROM members
                UNION ALL
                SELECT profile, 'member' AS role, FALSE AS verified, updated FROM applications
             ) combined
             ORDER BY updated DESC, profile::TEXT ASC
             LIMIT $1 OFFSET $2",
        )
        .bind(page_size)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        let mut members = Vec::with_capacity(rows.len());
        for r in rows {
            let val: serde_json::Value = r.get("profile");
            let prof: MemberProfile = serde_json::from_value(val)?;
            members.push(MemberListEntry {
                name: prof.name,
                phone: prof.phone,
                telegram: prof.telegram,
                email: prof.email,
                occupation: prof.occupation,
                social: prof.social,
                role: MemberRole::from_db(r.get::<String, _>("role").as_str()),
                verified: r.get("verified"),
                updated_at: r.get("updated"),
            });
        }
        Ok(MemberListPage {
            page,
            pages,
            total,
            members,
        })
    }

    pub async fn apply(&self, profile: &MemberProfile) -> Result<Option<String>, MemberError> {
        let mut code_bytes = [0u8; 16];
        rand::rng().fill(&mut code_bytes);
        let code = URL_SAFE_NO_PAD.encode(code_bytes);
        let res = sqlx::query(
            "INSERT INTO applications (email, profile, updated, access_hash)
             SELECT $1, $2, $3, $4
             WHERE NOT EXISTS (SELECT 1 FROM members WHERE email = $1)
             ON CONFLICT (email) DO NOTHING",
        )
        .bind(&profile.email)
        .bind(serde_json::to_value(profile).expect("MemberProfile serializes to JSON"))
        .bind(now_secs())
        .bind(digest_hex(&code))
        .execute(&self.pool)
        .await?;
        Ok((res.rows_affected() > 0).then_some(code))
    }

    pub async fn open_application(&self, email: &str, code: &str) -> Result<String, MemberError> {
        let session = random_token();
        let res = sqlx::query(
            "UPDATE applications SET session_hash = $1, expires = $2
             WHERE email = $3 AND access_hash = $4",
        )
        .bind(digest_hex(&session))
        .bind(now_secs() + SESSION_SECONDS)
        .bind(email)
        .bind(digest_hex(code))
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(MemberError::new(
                401,
                "Проверьте email и личный код анкеты.",
            ));
        }
        Ok(session)
    }

    pub async fn application(&self, token: &str) -> Result<Option<MemberProfile>, MemberError> {
        if token.is_empty() {
            return Ok(None);
        }
        let row = sqlx::query(
            "SELECT profile FROM applications WHERE session_hash = $1 AND expires > $2",
        )
        .bind(digest_hex(token))
        .bind(now_secs())
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => {
                let val: serde_json::Value = r.get("profile");
                Ok(Some(serde_json::from_value(val)?))
            }
            None => Ok(None),
        }
    }

    pub async fn update_application(
        &self,
        token: &str,
        profile: &MemberProfile,
    ) -> Result<(), MemberError> {
        let res = sqlx::query(
            "UPDATE applications SET profile = $1, updated = $2
             WHERE session_hash = $3 AND email = $4 AND expires > $5",
        )
        .bind(serde_json::to_value(profile).expect("MemberProfile serializes to JSON"))
        .bind(now_secs())
        .bind(digest_hex(token))
        .bind(&profile.email)
        .bind(now_secs())
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(MemberError::new(401, "Войдите в анкету ещё раз."));
        }
        Ok(())
    }

    pub async fn logout(&self, token: &str) -> Result<(), MemberError> {
        if token.is_empty() {
            return Ok(());
        }
        let h = digest_hex(token);
        sqlx::query("DELETE FROM sessions WHERE token = $1")
            .bind(&h)
            .execute(&self.pool)
            .await?;
        sqlx::query(
            "UPDATE applications SET session_hash = NULL, expires = NULL WHERE session_hash = $1",
        )
        .bind(&h)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn start_flow(&self, token: &str, flow: &LoginFlow) -> Result<(), MemberError> {
        let now = now_secs();
        sqlx::query("DELETE FROM flows WHERE expires <= $1")
            .bind(now)
            .execute(&self.pool)
            .await?;
        sqlx::query("INSERT INTO flows (token, data, expires) VALUES ($1, $2, $3)")
            .bind(digest_hex(token))
            .bind(serde_json::to_value(flow).expect("LoginFlow serializes to JSON"))
            .bind(now + FLOW_SECONDS)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn flow(&self, token: &str) -> Result<Option<LoginFlow>, MemberError> {
        if token.is_empty() {
            return Ok(None);
        }
        let row = sqlx::query("SELECT data FROM flows WHERE token = $1 AND expires > $2")
            .bind(digest_hex(token))
            .bind(now_secs())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => {
                let val: serde_json::Value = r.get("data");
                Ok(Some(serde_json::from_value(val)?))
            }
            None => Ok(None),
        }
    }

    /// Only the first matching callback can consume the pending OAuth request.
    pub async fn take_oauth_flow(
        &self,
        token: &str,
        provider: &str,
        state: &str,
    ) -> Result<Option<LoginFlow>, MemberError> {
        let data: Option<serde_json::Value> = sqlx::query_scalar(
            "DELETE FROM flows WHERE token = $1 AND expires > $2
               AND data->>'kind' = 'oauth' AND data->>'provider' = $3 AND data->>'state' = $4
             RETURNING data",
        )
        .bind(digest_hex(token))
        .bind(now_secs())
        .bind(provider)
        .bind(state)
        .fetch_optional(&self.pool)
        .await?;
        Ok(data.map(serde_json::from_value).transpose()?)
    }

    pub async fn clear_flow(&self, token: &str) -> Result<(), MemberError> {
        if token.is_empty() {
            return Ok(());
        }
        sqlx::query("DELETE FROM flows WHERE token = $1")
            .bind(digest_hex(token))
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_profile(email: &str) -> MemberProfile {
        MemberProfile {
            name: "Анна".to_string(),
            phone: "+372 5555 1234".to_string(),
            telegram: "@anna".to_string(),
            email: email.to_string(),
            occupation: "Инженер".to_string(),
            social: "https://example.org/anna".to_string(),
        }
    }

    #[test]
    fn profile_from_validates_all_fields_and_errors() {
        let ok = profile_from(
            &json!({
                "name": "Анна",
                "phone": "+372 5555 1234",
                "telegram": "anna_tg",
                "email": "anna@example.org",
                "occupation": "Инженер",
                "social": "https://example.org/anna"
            }),
            Some("anna@example.org"),
        )
        .unwrap();
        assert_eq!(ok.telegram, "@anna_tg");

        let ok_no_tg = profile_from(
            &json!({
                "name": "Анна",
                "phone": "+372 5555 1234",
                "telegram": "",
                "email": "anna@example.org",
                "occupation": "Инженер",
                "social": ""
            }),
            None,
        )
        .unwrap();
        assert!(ok_no_tg.telegram.is_empty());
        assert!(profile_from(
            &json!({"name": "A", "phone": "+372 5555 1234", "email": "a@example.org", "occupation": "IT", "social": "not-a-url"}),
            None
        )
        .is_err());

        assert!(profile_from(&json!("not-object"), None).is_err());
        assert!(profile_from(
            &json!({"name": "", "phone": "+372 5555 1234", "email": "a@example.org", "occupation": "IT"}),
            None
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A", "phone": "", "email": "a@example.org", "occupation": "IT"}),
            None
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A", "phone": "+372 5555 1234", "telegram": "bad\x07tg", "email": "a@example.org", "occupation": "IT"}),
            None
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A", "phone": "+372 5555 1234", "email": "", "occupation": "IT"}),
            None
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A", "phone": "+372 5555 1234", "email": "a@example.org", "occupation": ""}),
            None
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A", "phone": "+372 5555 1234", "email": "a@example.org", "occupation": "IT", "social": "bad\x07url"}),
            None
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A", "phone": "+372 5555 1234", "email": "not-email", "occupation": "IT"}),
            None
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A", "phone": "+372 5555 1234", "email": "a@example.org", "occupation": "IT"}),
            Some("other@example.org")
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A", "phone": "123", "email": "a@example.org", "occupation": "IT"}),
            None
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A", "phone": "+372 5555 1234", "telegram": "bad nick!", "email": "a@example.org", "occupation": "IT"}),
            None
        )
        .is_err());
        assert!(profile_from(
            &json!({"name": "A".repeat(121), "phone": "+372 5555 1234", "email": "a@example.org", "occupation": "IT"}),
            None
        )
        .is_err());
    }

    #[tokio::test]
    async fn member_store_covers_db_error_and_corrupt_json_paths() {
        let db_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
        let options = db_url
            .parse::<sqlx::postgres::PgConnectOptions>()
            .unwrap()
            .statement_cache_capacity(0)
            .options([("search_path", "pg_temp")]);
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        crate::db::init_schema(&pool).await.unwrap();
        let store = MemberStore::new(pool.clone());

        let prof = sample_profile("alice@example.org");
        let id = SocialIdentity {
            provider: "google".to_string(),
            subject: "sub-1".to_string(),
            name: "Alice".to_string(),
            email: "alice@example.org".to_string(),
        };

        // Happy paths in --lib compilation unit
        let app_code = store.apply(&prof).await.unwrap().unwrap();
        assert!(store.apply(&prof).await.unwrap().is_none());
        let app_tok = store
            .open_application(&prof.email, &app_code)
            .await
            .unwrap();
        assert!(store.open_application(&prof.email, "wrong").await.is_err());
        assert!(store.application("").await.unwrap().is_none());
        assert!(store.application(&app_tok).await.unwrap().is_some());
        assert!(store.application("missing").await.unwrap().is_none());
        store.update_application(&app_tok, &prof).await.unwrap();
        assert!(store.update_application("missing", &prof).await.is_err());

        let sess = store
            .login(&prof.email, Some(&id), Some(&prof))
            .await
            .unwrap();
        // Conflicting identity for different email -> 409
        let conflict = store
            .login("bob@example.org", Some(&id), None)
            .await
            .unwrap_err();
        assert_eq!(conflict.status_code(), 409);

        assert!(store.member("").await.unwrap().is_none());
        assert!(store.member(&sess).await.unwrap().is_some());
        assert!(store.member("missing").await.unwrap().is_none());
        store.save(&prof).await.unwrap();
        assert!(store
            .set_role(&prof.email, MemberRole::Admin)
            .await
            .unwrap());
        assert_eq!(store.list(1).await.unwrap().total, 1);

        let flow = LoginFlow::Oauth {
            provider: "google".to_string(),
            state: "st1".to_string(),
            nonce: "nn1".to_string(),
            verifier: "vf1".to_string(),
        };
        store.start_flow("ftok1", &flow).await.unwrap();
        assert!(store.flow("").await.unwrap().is_none());
        assert!(store.flow("ftok1").await.unwrap().is_some());
        assert!(store.flow("missing").await.unwrap().is_none());
        assert!(store
            .take_oauth_flow("ftok1", "google", "st1")
            .await
            .unwrap()
            .is_some());
        assert!(store
            .take_oauth_flow("ftok1", "google", "st1")
            .await
            .unwrap()
            .is_none());
        store.logout("").await.unwrap();
        store.logout(&sess).await.unwrap();
        store.clear_flow("").await.unwrap();
        store.clear_flow("ftok1").await.unwrap();

        // Corrupt JSONB in applications covers serde_json::from_value(val)? in application()
        let app_corrupt = sample_profile("app_corrupt@example.org");
        let app_c_code = store.apply(&app_corrupt).await.unwrap().unwrap();
        let app_c_tok = store
            .open_application(&app_corrupt.email, &app_c_code)
            .await
            .unwrap();
        sqlx::query("UPDATE applications SET profile = '{\"bad\":1}'::jsonb WHERE email = 'app_corrupt@example.org'")
            .execute(&pool)
            .await
            .unwrap();
        assert!(store.application(&app_c_tok).await.is_err());
        sqlx::query("DELETE FROM applications WHERE email = 'app_corrupt@example.org'")
            .execute(&pool)
            .await
            .unwrap();

        // Corrupt JSONB rows cover serde_json::from_value(val)? in member, list, application, flow, take_oauth_flow
        let sess2 = store
            .login("corrupt@example.org", None, None)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE members SET profile = '{\"bad\":1}'::jsonb WHERE email = 'corrupt@example.org'",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.member(&sess2).await.is_err());
        assert!(store.list(1).await.is_err());
        sqlx::query("DELETE FROM members WHERE email = 'corrupt@example.org'")
            .execute(&pool)
            .await
            .unwrap();

        let bad_flow_tok = "bad-flow";
        store.start_flow(bad_flow_tok, &flow).await.unwrap();
        sqlx::query(
            "UPDATE flows SET data = '{\"kind\":\"oauth\",\"provider\":\"google\",\"state\":\"st1\",\"broken\":true}'::jsonb WHERE token = $1",
        )
        .bind(digest_hex(bad_flow_tok))
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.flow(bad_flow_tok).await.is_err());
        assert!(store
            .take_oauth_flow(bad_flow_tok, "google", "st1")
            .await
            .is_err());

        // Trigger-driven error paths for every intermediate SQL query & tx.commit()
        sqlx::raw_sql(
            "CREATE FUNCTION pg_temp.fail_member_op() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN RAISE EXCEPTION 'forced member db error'; END; $$;",
        )
        .execute(&pool)
        .await
        .unwrap();

        // save() DELETE FROM applications failure (L314) & login() DELETE FROM applications failure (L385)
        let app_prof2 = sample_profile("app2@example.org");
        store.apply(&app_prof2).await.unwrap();
        sqlx::raw_sql(
            "CREATE TRIGGER trg_fail_app_del BEFORE DELETE ON applications
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_member_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.save(&app_prof2).await.is_err());
        assert!(store.login(&app_prof2.email, None, None).await.is_err());
        sqlx::raw_sql("DROP TRIGGER trg_fail_app_del ON applications;")
            .execute(&pool)
            .await
            .unwrap();

        // login() INSERT INTO members failure (L347)
        sqlx::raw_sql(
            "CREATE TRIGGER trg_fail_mem_ins BEFORE INSERT ON members
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_member_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.login("m_ins@example.org", None, None).await.is_err());
        sqlx::raw_sql("DROP TRIGGER trg_fail_mem_ins ON members;")
            .execute(&pool)
            .await
            .unwrap();

        // login() INSERT INTO identities failure (L358)
        let id2 = SocialIdentity {
            provider: "google".to_string(),
            subject: "sub-2".to_string(),
            name: "Two".to_string(),
            email: "two@example.org".to_string(),
        };
        sqlx::raw_sql(
            "CREATE TRIGGER trg_fail_id_ins BEFORE INSERT ON identities
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_member_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .login("id2@example.org", Some(&id2), None)
            .await
            .is_err());
        sqlx::raw_sql("DROP TRIGGER trg_fail_id_ins ON identities;")
            .execute(&pool)
            .await
            .unwrap();

        // login() SELECT email FROM identities failure (L364) via transaction-local search_path
        // switch to a shadow schema in an AFTER INSERT trigger (superuser-safe, unlike RLS).
        let fail_schema = format!(
            "fail_id_{}",
            &uuid::Uuid::new_v4().simple().to_string()[..12]
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "CREATE SCHEMA {fail_schema};
             CREATE TABLE {fail_schema}.identities (x integer);
             CREATE FUNCTION pg_temp.arm_id_select_fail() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN PERFORM set_config('search_path', '{fail_schema}, pg_temp', true); RETURN NEW; END; $$;
             CREATE TRIGGER trg_after_id_ins AFTER INSERT ON identities
             FOR EACH ROW EXECUTE FUNCTION pg_temp.arm_id_select_fail();"
        )))
        .execute(&pool)
        .await
        .unwrap();
        assert!(store
            .login("id3@example.org", Some(&id2), None)
            .await
            .is_err());
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "DROP TRIGGER trg_after_id_ins ON identities;
             DROP FUNCTION pg_temp.arm_id_select_fail();
             DROP SCHEMA {fail_schema} CASCADE;"
        )))
        .execute(&pool)
        .await
        .unwrap();

        // login() UPDATE members failure (L380)
        sqlx::raw_sql(
            "CREATE TRIGGER trg_fail_mem_upd BEFORE UPDATE ON members
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_member_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.login(&prof.email, None, Some(&prof)).await.is_err());
        sqlx::raw_sql("DROP TRIGGER trg_fail_mem_upd ON members;")
            .execute(&pool)
            .await
            .unwrap();

        // login() DELETE FROM sessions failure (L389)
        sqlx::query("INSERT INTO sessions (token, email, expires) VALUES ('oldtok', 'alice@example.org', 1)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::raw_sql(
            "CREATE TRIGGER trg_fail_sess_del BEFORE DELETE ON sessions
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_member_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.login(&prof.email, None, None).await.is_err());
        sqlx::raw_sql("DROP TRIGGER trg_fail_sess_del ON sessions;")
            .execute(&pool)
            .await
            .unwrap();

        // login() INSERT INTO sessions failure (L395)
        sqlx::raw_sql(
            "CREATE TRIGGER trg_fail_sess_ins BEFORE INSERT ON sessions
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_member_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.login(&prof.email, None, None).await.is_err());
        sqlx::raw_sql("DROP TRIGGER trg_fail_sess_ins ON sessions;")
            .execute(&pool)
            .await
            .unwrap();

        // login() tx.commit() failure (L396) via DEFERRABLE INITIALLY DEFERRED constraint trigger
        sqlx::raw_sql(
            "CREATE CONSTRAINT TRIGGER trg_fail_sess_commit AFTER INSERT ON sessions
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_member_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.login(&prof.email, None, None).await.is_err());
        sqlx::raw_sql("DROP TRIGGER trg_fail_sess_commit ON sessions;")
            .execute(&pool)
            .await
            .unwrap();

        // logout() UPDATE applications failure (L583)
        let app3 = sample_profile("app3@example.org");
        let app3_code = store.apply(&app3).await.unwrap().unwrap();
        let app3_tok = store
            .open_application(&app3.email, &app3_code)
            .await
            .unwrap();
        sqlx::raw_sql(
            "CREATE TRIGGER trg_fail_app_upd BEFORE UPDATE ON applications
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_member_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.logout(&app3_tok).await.is_err());
        sqlx::raw_sql("DROP TRIGGER trg_fail_app_upd ON applications;")
            .execute(&pool)
            .await
            .unwrap();

        // start_flow() INSERT INTO flows failure (L598)
        sqlx::raw_sql(
            "CREATE TRIGGER trg_fail_flow_ins BEFORE INSERT ON flows
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_member_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.start_flow("ftok_fail", &flow).await.is_err());
        sqlx::raw_sql("DROP TRIGGER trg_fail_flow_ins ON flows;")
            .execute(&pool)
            .await
            .unwrap();

        // list() second query failure (L461): COUNT(email) succeeds, SELECT updated fails
        sqlx::raw_sql("ALTER TABLE applications DROP COLUMN updated;")
            .execute(&pool)
            .await
            .unwrap();
        assert!(store.list(1).await.is_err());

        // Closed pool covers remaining initial .await? paths
        pool.close().await;
        assert!(store.login(&prof.email, None, None).await.is_err());
        assert!(store.open_application(&prof.email, "code").await.is_err());
        assert!(store.application("tok").await.is_err());
        assert!(store.update_application("tok", &prof).await.is_err());
        assert!(store.logout("tok").await.is_err());
        assert!(store.start_flow("tok", &flow).await.is_err());
        assert!(store.flow("tok").await.is_err());
        assert!(store.take_oauth_flow("tok", "google", "st").await.is_err());
    }
}
