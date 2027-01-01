//! Password verification (Node `scrypt` compatible), HMAC session tokens, CSRF, and rate limiting.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use dara_rate_limit::{KeyedRateLimiter, RateLimitConfig, RateLimitDecision};
use dara_service::constant_time_eq_str;
use hmac::{Hmac, KeyInit, Mac};
use scrypt::{scrypt, Params};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::verified_rules::admin_session_valid;

type HmacSha256 = Hmac<Sha256>;

/// Session lifetime matching the legacy admin server (7 days).
pub const SESSION_TTL_SEC: i64 = 604_800;
/// Admin session cookie name.
pub const SESSION_COOKIE: &str = "gant_admin_session";

#[derive(Debug, Serialize, Deserialize)]
struct SessionPayload {
    u: String,
    exp: i64,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Verify a password against Node's `crypto.scryptSync(password, salt, 64)` `<salt>:<hex>` format.
///
/// NOTE: Node treats the hex `salt` string as UTF-8 bytes (not hex-decoded) with N=16384 (log_n=14), r=8, p=1.
#[must_use]
pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    let Some((salt, hex_digest)) = stored_hash.split_once(':') else {
        return false;
    };
    if salt.is_empty() || hex_digest.is_empty() {
        return false;
    }
    let Ok(expected) = hex::decode(hex_digest) else {
        return false;
    };
    let params = Params::new(14, 8, 1).expect("static valid scrypt params");
    let mut actual = vec![0u8; expected.len()];
    scrypt(password.as_bytes(), salt.as_bytes(), &params, &mut actual).expect("scrypt output len");
    bool::from(expected.ct_eq(&actual))
}

/// Check username equality in constant time (length-hiding via SHA-256).
#[must_use]
pub fn verify_username(candidate: &str, expected: &str) -> bool {
    constant_time_eq_str(candidate, expected)
}

/// Sign a session token containing `{"u": username, "exp": epoch_ms}` with HMAC-SHA256.
#[must_use]
pub fn sign_session(username: &str, secret: &str, now_epoch_ms: Option<i64>) -> String {
    let exp = now_epoch_ms.unwrap_or_else(now_ms) + SESSION_TTL_SEC * 1000;
    let payload = SessionPayload {
        u: username.to_string(),
        exp,
    };
    let payload_bytes = serde_json::to_vec(&payload).unwrap_or_default();
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_bytes);
    let sig = compute_hmac(payload_b64.as_bytes(), secret.as_bytes());
    format!("{payload_b64}.{sig}")
}

/// Verify an HMAC-SHA256 signed session token and return the username if valid and unexpired.
#[must_use]
pub fn verify_session(token: &str, secret: &str, now_epoch_ms: Option<i64>) -> Option<String> {
    let (payload_b64, sig) = token.split_once('.')?;
    if payload_b64.is_empty() || sig.is_empty() {
        return None;
    }
    let expected_sig = compute_hmac(payload_b64.as_bytes(), secret.as_bytes());
    if !bool::from(sig.as_bytes().ct_eq(expected_sig.as_bytes())) {
        return None;
    }
    let decoded = URL_SAFE_NO_PAD.decode(payload_b64).ok()?;
    let parsed: SessionPayload = serde_json::from_slice(&decoded).ok()?;
    let current = now_epoch_ms.unwrap_or_else(now_ms);
    if !admin_session_valid(!parsed.u.is_empty(), true, current, parsed.exp) {
        return None;
    }
    Some(parsed.u)
}

fn compute_hmac(data: &[u8], secret: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(data);
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// Parse a named cookie value from an HTTP `Cookie` header.
#[must_use]
pub fn parse_cookie(cookie_header: &str, target: &str) -> Option<String> {
    for part in cookie_header.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        if k.trim() == target {
            let raw = v.trim();
            if !raw.contains(['%', '+']) {
                return Some(raw.to_string());
            }
            return Some(urlencoding_decode(raw));
        }
    }
    None
}

fn urlencoding_decode(input: &str) -> String {
    url::form_urlencoded::parse(format!("v={input}").as_bytes())
        .find(|(k, _)| k == "v")
        .map(|(_, v)| v.into_owned())
        .expect("prefixed query always contains v")
}

/// Build an admin login rate limiter (10 attempts per 15 minutes per IP) via `dara-rate-limit`.
#[must_use]
pub fn new_login_limiter(max_entries: usize) -> KeyedRateLimiter {
    let cfg = RateLimitConfig::try_new(10, Duration::from_secs(15 * 60))
        .expect("static valid rate limit")
        .with_max_tracked_keys(max_entries.max(1))
        .expect("positive max_entries");
    KeyedRateLimiter::new(cfg)
}

/// Returns `true` when the request is allowed under the rate limiter.
#[must_use]
pub fn check_rate_limit(limiter: &KeyedRateLimiter, key: &str) -> bool {
    matches!(limiter.check(key), RateLimitDecision::Allowed { .. })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_session_rejects_malformed_base64_and_json_with_valid_signature() {
        let secret = "test-secret";
        let bad_b64 = "!!!not-base64!!!";
        let bad_b64_sig = compute_hmac(bad_b64.as_bytes(), secret.as_bytes());
        assert_eq!(
            verify_session(&format!("{bad_b64}.{bad_b64_sig}"), secret, Some(0)),
            None
        );

        let non_json = URL_SAFE_NO_PAD.encode(b"not-json");
        let non_json_sig = compute_hmac(non_json.as_bytes(), secret.as_bytes());
        assert_eq!(
            verify_session(&format!("{non_json}.{non_json_sig}"), secret, Some(0)),
            None
        );

        assert_eq!(verify_session("no-dot-token", secret, Some(0)), None);
        assert_eq!(verify_session(".sig", secret, Some(0)), None);
        assert_eq!(verify_session("payload.", secret, Some(0)), None);

        let token = sign_session("alice", secret, Some(1_000));
        assert_eq!(verify_session(&token, "wrong-secret", Some(1_000)), None);
        assert_eq!(
            verify_session(&token, secret, Some(1_000)),
            Some("alice".to_string())
        );
        assert_eq!(
            verify_session(&token, secret, Some(1_000 + SESSION_TTL_SEC * 1000 + 1)),
            None
        );

        let empty_user = sign_session("", secret, Some(1_000));
        assert_eq!(verify_session(&empty_user, secret, Some(1_000)), None);

        let live_token = sign_session("bob", secret, None);
        assert_eq!(
            verify_session(&live_token, secret, None),
            Some("bob".to_string())
        );
    }
}
