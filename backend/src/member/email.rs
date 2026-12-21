//! Email normalization, PostgreSQL-backed OTP codes, and SMTP delivery via `lettre`.

use std::{
    future::Future,
    pin::Pin,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use hmac::{Hmac, KeyInit, Mac};
use lettre::{
    message::header::ContentType, transport::smtp::authentication::Credentials, AsyncSmtpTransport,
    AsyncTransport, Message, Tokio1Executor,
};
use rand::RngExt;
use regex::Regex;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use thiserror::Error;

use crate::config::MemberEnv;

type HmacSha256 = Hmac<Sha256>;

const MINUTE_MS: i64 = 60_000;
const LIFETIME_MS: i64 = 10 * MINUTE_MS;

pub type SendCodeFn = Arc<
    dyn Fn(String, String) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>>
        + Send
        + Sync,
>;

#[derive(Debug, Error)]
pub enum EmailError {
    #[error("Email login rate limit reached")]
    RateLimit,
    #[error("Invalid email login request")]
    InvalidRequest,
    #[error("Email send failed: {0}")]
    Send(String),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Normalize and validate a single RFC-like email address.
#[must_use]
pub fn normalize_email(input: &str) -> Option<String> {
    if input.contains(['\r', '\n']) {
        return None;
    }
    let email = input.trim();
    if email.is_empty() || email.len() > 254 || !email.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
        return None;
    }
    let (local, domain) = email.split_once('@')?;
    if domain.contains('@') || local.is_empty() || local.len() > 64 {
        return None;
    }
    let local_ok =
        Regex::new(r"(?i)^[a-z0-9_+'-]+(?:\.[a-z0-9_+'-]+)*$").is_ok_and(|re| re.is_match(local));
    if !local_ok {
        return None;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return None;
    }
    let label_re = Regex::new(r"(?i)^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$").ok()?;
    if !labels.iter().all(|p| label_re.is_match(p)) {
        return None;
    }
    let tld_re = Regex::new(r"(?i)^(?:[a-z]{2,}|xn--[a-z0-9-]+)$").ok()?;
    if !tld_re.is_match(labels.last()?) {
        return None;
    }
    Some(email.to_lowercase())
}

fn binding_hash(binding: &str) -> Vec<u8> {
    Sha256::digest(binding.as_bytes()).to_vec()
}

fn code_hash(binding: &str, code: &str) -> Vec<u8> {
    let Ok(mut mac) = HmacSha256::new_from_slice(binding.as_bytes()) else {
        return Vec::new();
    };
    mac.update(code.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn build_smtp_sender(env: &MemberEnv) -> Option<SendCodeFn> {
    let host = env.get("SMTP_HOST")?;
    let user = env.get("SMTP_USER")?;
    let pass = env.get("SMTP_PASSWORD")?;
    let from = env.get("SMTP_FROM")?;
    let port: u16 = env.get_or("SMTP_PORT", "587").parse().ok()?;
    if port == 0 {
        return None;
    }
    let creds = Credentials::new(user, pass);
    let builder = if port == 465 {
        AsyncSmtpTransport::<Tokio1Executor>::relay(&host).ok()?
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host).ok()?
    };
    let transport = builder.port(port).credentials(creds).build();
    Some(Arc::new(move |to_email: String, code: String| {
        let transport = transport.clone();
        let from = from.clone();
        Box::pin(async move {
            let from_addr = from.parse().map_err(|e| format!("bad SMTP_FROM: {e}"))?;
            let to_addr = to_email
                .parse()
                .map_err(|e| format!("bad recipient: {e}"))?;
            let body = format!(
                "Ваш код для входа в GANT Club — {code}.\n\nВведите его на сайте в течение 10 минут. Никому не сообщайте код. Если вы не запрашивали вход, проигнорируйте это письмо."
            );
            let msg = Message::builder()
                .from(from_addr)
                .to(to_addr)
                .subject("Код для входа в GANT Club")
                .header(ContentType::TEXT_PLAIN)
                .body(body)
                .map_err(|e| format!("message build error: {e}"))?;
            transport
                .send(msg)
                .await
                .map_err(|e| format!("smtp send error: {e}"))?;
            Ok(())
        })
    }))
}

#[derive(Clone)]
pub struct MemberEmailService {
    pool: PgPool,
    sender: SendCodeFn,
}

impl MemberEmailService {
    #[must_use]
    pub fn from_env(
        pool: PgPool,
        env: &MemberEnv,
        custom_sender: Option<SendCodeFn>,
    ) -> Option<Self> {
        let sender = custom_sender.or_else(|| build_smtp_sender(env))?;
        Some(Self { pool, sender })
    }

    pub async fn start(&self, input_email: &str, binding: &str) -> Result<(), EmailError> {
        let email = normalize_email(input_email).ok_or(EmailError::InvalidRequest)?;
        if binding.is_empty() {
            return Err(EmailError::InvalidRequest);
        }
        let at = now_ms();
        let hash = binding_hash(binding);
        sqlx::query("DELETE FROM member_email_codes WHERE issued_at <= $1")
            .bind(at - 60 * MINUTE_MS)
            .execute(&self.pool)
            .await?;

        let inserted = sqlx::query(
            "INSERT INTO member_email_codes (binding_hash, email, issued_at)
             SELECT $1, $2, $3
             WHERE NOT EXISTS (SELECT 1 FROM member_email_codes WHERE email = $2 AND issued_at > $4)
               AND (SELECT COUNT(*) FROM member_email_codes WHERE email = $2) < 6",
        )
        .bind(&hash)
        .bind(&email)
        .bind(at)
        .bind(at - MINUTE_MS)
        .execute(&self.pool)
        .await?;
        if inserted.rows_affected() == 0 {
            return Err(EmailError::RateLimit);
        }

        let code_num: u32 = rand::rng().random_range(0..1_000_000);
        let code = format!("{code_num:06}");
        (self.sender)(email, code.clone())
            .await
            .map_err(EmailError::Send)?;

        sqlx::query("UPDATE member_email_codes SET code_hash = $1 WHERE binding_hash = $2")
            .bind(code_hash(binding, &code))
            .bind(&hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn verify(&self, binding: &str, code: &str) -> Result<Option<String>, EmailError> {
        let row = sqlx::query(
            "UPDATE member_email_codes
             SET attempts = attempts + 1,
                 code_hash = CASE WHEN code_hash = $1 THEN NULL ELSE code_hash END
             WHERE binding_hash = $2
               AND code_hash IS NOT NULL
               AND attempts < 5
               AND issued_at > $3
             RETURNING CASE WHEN code_hash IS NULL THEN email END AS email",
        )
        .bind(code_hash(binding, code))
        .bind(binding_hash(binding))
        .bind(now_ms() - LIFETIME_MS)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.and_then(|r| r.get::<Option<String>, _>("email")))
    }
}
