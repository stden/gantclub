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

fn is_valid_local(local: &str) -> bool {
    let bytes = local.as_bytes();
    if bytes.is_empty() || bytes[0] == b'.' || bytes[bytes.len() - 1] == b'.' {
        return false;
    }
    let mut prev_dot = false;
    for &b in bytes {
        if b == b'.' {
            if prev_dot {
                return false;
            }
            prev_dot = true;
        } else if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'\'' | b'-') {
            prev_dot = false;
        } else {
            return false;
        }
    }
    true
}

fn is_valid_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return false;
    }
    if !bytes[0].is_ascii_alphanumeric() || !bytes[bytes.len() - 1].is_ascii_alphanumeric() {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
}

fn is_valid_tld(tld: &str) -> bool {
    let bytes = tld.as_bytes();
    if bytes.len() >= 2 && bytes.iter().all(u8::is_ascii_alphabetic) {
        return true;
    }
    bytes.len() > 4
        && bytes[..4].eq_ignore_ascii_case(b"xn--")
        && bytes[4..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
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
    if domain.contains('@') || local.is_empty() || local.len() > 64 || !is_valid_local(local) {
        return None;
    }
    let mut count = 0usize;
    let mut last = "";
    for label in domain.split('.') {
        if !is_valid_label(label) {
            return None;
        }
        count += 1;
        last = label;
    }
    if count < 2 || !is_valid_tld(last) {
        return None;
    }
    Some(email.to_ascii_lowercase())
}

fn binding_hash(binding: &str) -> Vec<u8> {
    Sha256::digest(binding.as_bytes()).to_vec()
}

fn code_hash(binding: &str, code: &str) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(binding.as_bytes()).expect("HMAC accepts any key");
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
        AsyncSmtpTransport::<Tokio1Executor>::relay(&host).expect("static rustls TLS parameters")
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host)
            .expect("static rustls TLS parameters")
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
                .expect("valid plain text email");
            transport
                .send(msg)
                .await
                .map(drop)
                .map_err(|e| format!("smtp send error: {e}"))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_email_rejects_malformed_addresses_and_smtp_builder_checks_config() {
        assert_eq!(normalize_email("a\nb@example.org"), None);
        assert_eq!(normalize_email("a@b@example.org"), None);
        assert_eq!(normalize_email("no-tld@localhost"), None);
        assert_eq!(normalize_email("user@example.123"), None);
        assert_eq!(
            normalize_email("user@example.org"),
            Some("user@example.org".into())
        );

        let empty = MemberEnv::from_map(std::collections::HashMap::new());
        assert!(build_smtp_sender(&empty).is_none());

        let base = std::collections::HashMap::from([
            ("SMTP_HOST".into(), "127.0.0.1".into()),
            ("SMTP_USER".into(), "u".into()),
            ("SMTP_PASSWORD".into(), "p".into()),
            ("SMTP_FROM".into(), "from@example.org".into()),
        ]);
        let mut p0 = base.clone();
        p0.insert("SMTP_PORT".into(), "0".into());
        assert!(build_smtp_sender(&MemberEnv::from_map(p0)).is_none());

        for drop_key in ["SMTP_USER", "SMTP_PASSWORD", "SMTP_FROM"] {
            let mut m = base.clone();
            m.remove(drop_key);
            assert!(build_smtp_sender(&MemberEnv::from_map(m)).is_none());
        }
        let mut bad_port = base.clone();
        bad_port.insert("SMTP_PORT".into(), "not-a-port".into());
        assert!(build_smtp_sender(&MemberEnv::from_map(bad_port)).is_none());

        let mut p465 = base.clone();
        p465.insert("SMTP_PORT".into(), "465".into());
        assert!(build_smtp_sender(&MemberEnv::from_map(p465)).is_some());

        let p587 = MemberEnv::from_map(base);
        assert!(build_smtp_sender(&p587).is_some());
    }

    #[tokio::test]
    async fn smtp_sender_reports_bad_addresses_and_connection_errors() {
        let bad_from = MemberEnv::from_map(std::collections::HashMap::from([
            ("SMTP_HOST".into(), "127.0.0.1".into()),
            ("SMTP_USER".into(), "u".into()),
            ("SMTP_PASSWORD".into(), "p".into()),
            ("SMTP_FROM".into(), "not-an-address".into()),
            ("SMTP_PORT".into(), "1".into()),
        ]));
        let sender = build_smtp_sender(&bad_from).unwrap();
        assert!(sender("to@example.org".into(), "123456".into())
            .await
            .is_err());

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_port = listener.local_addr().unwrap().port();
        drop(listener);
        let closed = MemberEnv::from_map(std::collections::HashMap::from([
            ("SMTP_HOST".into(), "127.0.0.1".into()),
            ("SMTP_USER".into(), "u".into()),
            ("SMTP_PASSWORD".into(), "p".into()),
            ("SMTP_FROM".into(), "from@example.org".into()),
            ("SMTP_PORT".into(), closed_port.to_string()),
        ]));
        let sender = build_smtp_sender(&closed).unwrap();
        assert!(sender("bad-to".into(), "123456".into()).await.is_err());
        assert!(sender("to@example.org".into(), "123456".into())
            .await
            .is_err());
    }

    #[test]
    fn normalize_email_handles_local_domain_label_and_punycode_edges() {
        let local_64 = "a".repeat(64);
        let local_65 = "a".repeat(65);
        let label_63 = "b".repeat(63);
        let label_64 = "b".repeat(64);
        let too_long = format!("{local_64}@{label_63}.{label_63}.{label_63}.example.org");

        for invalid in [
            "",
            ".a@example.org",
            "a.@example.org",
            "a..b@example.org",
            "a!b@example.org",
            "a\rb@example.org",
            "иван@example.org",
            &format!("{local_65}@example.org"),
            &too_long,
            "a@.example.org",
            "a@example..org",
            "a@-example.org",
            "a@example-.org",
            &format!("a@{label_64}.org"),
            "a@ex_ample.org",
            "a@example.c",
            "a@example.xn--",
            "a@example.xn--a_b",
        ] {
            assert_eq!(normalize_email(invalid), None, "accepted {invalid:?}");
        }

        assert_eq!(
            normalize_email("  A_b+c'd-e.f@Sub-1.Example.EE "),
            Some("a_b+c'd-e.f@sub-1.example.ee".into())
        );
        assert_eq!(
            normalize_email(&format!("a@{label_63}.org")),
            Some(format!("a@{label_63}.org"))
        );
        assert_eq!(
            normalize_email("User@Example.XN--P1AI"),
            Some("user@example.xn--p1ai".into())
        );
        assert_eq!(
            normalize_email("User@Example.xn--p1a-i"),
            Some("user@example.xn--p1a-i".into())
        );
    }

    #[tokio::test]
    async fn email_service_covers_validation_and_db_error_paths() {
        let db_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
        let options = db_url
            .parse::<sqlx::postgres::PgConnectOptions>()
            .unwrap()
            .options([("search_path", "pg_temp")]);
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        crate::db::init_schema(&pool).await.unwrap();

        let captured = Arc::new(std::sync::Mutex::new(String::new()));
        let cap_clone = captured.clone();
        let sender: SendCodeFn = Arc::new(move |_to, code| {
            let cap = cap_clone.clone();
            Box::pin(async move {
                *cap.lock().unwrap() = code;
                Ok(())
            })
        });
        let env = MemberEnv::from_map(std::collections::HashMap::new());
        let svc = MemberEmailService::from_env(pool.clone(), &env, Some(sender.clone())).unwrap();

        // Invalid email & empty binding
        assert!(matches!(
            svc.start("not-an-email", "b1").await,
            Err(EmailError::InvalidRequest)
        ));
        assert!(matches!(
            svc.start("valid@example.org", "").await,
            Err(EmailError::InvalidRequest)
        ));

        // Happy path + rate limit + verify
        svc.start("valid@example.org", "b1").await.unwrap();
        let code = captured.lock().unwrap().clone();
        assert!(matches!(
            svc.start("valid@example.org", "b2").await,
            Err(EmailError::RateLimit)
        ));
        assert_eq!(
            svc.verify("b1", &code).await.unwrap().as_deref(),
            Some("valid@example.org")
        );
        assert_eq!(svc.verify("b1", &code).await.unwrap(), None);

        // Sender error path
        let fail_sender: SendCodeFn =
            Arc::new(|_, _| Box::pin(async { Err("smtp fail".to_string()) }));
        let fail_svc = MemberEmailService::from_env(pool.clone(), &env, Some(fail_sender)).unwrap();
        assert!(matches!(
            fail_svc.start("other@example.org", "b3").await,
            Err(EmailError::Send(_))
        ));

        // Trigger INSERT failure on member_email_codes (covers INSERT .await?)
        sqlx::raw_sql(
            "CREATE FUNCTION pg_temp.fail_email_op() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN RAISE EXCEPTION 'forced email db error'; END; $$;
             CREATE TRIGGER trg_fail_email_ins BEFORE INSERT ON member_email_codes
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_email_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(matches!(
            svc.start("ins@example.org", "b4").await,
            Err(EmailError::Db(_))
        ));

        // Switch to UPDATE failure on member_email_codes (covers UPDATE .await?)
        sqlx::raw_sql(
            "DROP TRIGGER trg_fail_email_ins ON member_email_codes;
             CREATE TRIGGER trg_fail_email_upd BEFORE UPDATE ON member_email_codes
             FOR EACH ROW EXECUTE FUNCTION pg_temp.fail_email_op();",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(matches!(
            svc.start("upd@example.org", "b5").await,
            Err(EmailError::Db(_))
        ));

        // Closed pool covers initial DELETE .await? in start() and UPDATE .await? in verify()
        pool.close().await;
        assert!(matches!(
            svc.start("closed@example.org", "b6").await,
            Err(EmailError::Db(_))
        ));
        assert!(matches!(
            svc.verify("b6", "123456").await,
            Err(EmailError::Db(_))
        ));
    }
}
