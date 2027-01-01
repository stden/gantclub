//! Pure, zero-dependency business and security rules verified directly in Lean 4 via Charon + Aeneas.
//!
//! Keep functions in this module within the Aeneas-friendly safe Rust subset (primitives, `Option`,
//! tuples, `&[u8]`, explicit `while` loops, and overflow-checked/widened integer arithmetic).

/// Email OTP validity window in milliseconds (10 minutes).
pub const OTP_TTL_MS: i64 = 600_000;
/// Maximum verification attempts allowed for one OTP binding.
pub const OTP_MAX_ATTEMPTS: i32 = 5;
/// Maximum OTP codes issued per email inside a rolling 60-minute window.
pub const OTP_MAX_PER_HOUR: i64 = 6;
/// Maximum whole-euro value accepted by [`parse_eur_cents`] so `whole * 100 + frac <= i64::MAX`.
const MAX_EUR_WHOLE: i64 = 92_233_720_368_547_757;

/// Compute the start timestamp of a renewed subscription period:
/// early renewals stack on top of `prev_end`; late renewals restart from `paid_at`.
#[must_use]
pub fn period_start(prev_end: i64, paid_at: i64) -> i64 {
    if prev_end > paid_at {
        prev_end
    } else {
        paid_at
    }
}

/// Decide the HTTP status code for membership checkout:
/// `503` when billing or order sync is unavailable, `409` when already active outside
/// the 7-day renewal window, and `200` when checkout may proceed.
#[must_use]
pub fn checkout_decision(
    plan_available: bool,
    verified: bool,
    orders_synced: bool,
    has_subscription: bool,
    can_renew: bool,
) -> u16 {
    if !plan_available {
        return 503;
    }
    if verified && !orders_synced {
        return 503;
    }
    if verified && has_subscription && !can_renew {
        return 409;
    }
    200
}

/// Parse an ASCII decimal euro amount (`"45"`, `"45.0"`, `"45.00"`) into integer cents
/// without floating-point rounding or integer overflow.
#[must_use]
#[allow(clippy::manual_range_contains)]
pub fn parse_eur_cents(bytes: &[u8]) -> Option<i64> {
    let len = bytes.len();
    if len == 0 {
        return None;
    }

    let mut i: usize = 0;
    let mut whole: i64 = 0;
    let mut overflow = false;
    let mut scanning = true;
    while i < len && scanning {
        let b = bytes[i];
        if b >= b'0' && b <= b'9' {
            let d = (b - b'0') as i64;
            if whole > (MAX_EUR_WHOLE - d) / 10 {
                overflow = true;
                scanning = false;
            } else {
                whole = whole * 10 + d;
                i += 1;
            }
        } else {
            scanning = false;
        }
    }

    if overflow || i == 0 {
        return None;
    }
    if i == len {
        return Some(whole * 100);
    }
    if bytes[i] != b'.' {
        return None;
    }

    i += 1;
    let frac_len = len - i;
    if frac_len != 1 && frac_len != 2 {
        return None;
    }

    let b1 = bytes[i];
    if b1 < b'0' || b1 > b'9' {
        return None;
    }
    let d1 = (b1 - b'0') as i64;

    let frac = if frac_len == 1 {
        d1 * 10
    } else {
        let b2 = bytes[i + 1];
        if b2 < b'0' || b2 > b'9' {
            return None;
        }
        let d2 = (b2 - b'0') as i64;
        d1 * 10 + d2
    };

    Some(whole * 100 + frac)
}

/// Return `true` iff `bytes` parses as an exact non-negative euro amount equal to `expected_cents`.
#[must_use]
pub fn matches_eur_cents(bytes: &[u8], expected_cents: i64) -> bool {
    match parse_eur_cents(bytes) {
        Some(cents) => cents == expected_cents,
        None => false,
    }
}

/// Decide whether issuing a new Email OTP code is allowed by the PostgreSQL rate limits:
/// at most 1 code per minute and fewer than 6 codes in the last hour.
#[must_use]
pub fn otp_issue_allowed(recent_within_minute: bool, issued_last_hour: i64) -> bool {
    !recent_within_minute && issued_last_hour < OTP_MAX_PER_HOUR
}

/// Pure state transition of the atomic Email OTP verification `UPDATE`.
///
/// Returns `(accepted, still_active_after, attempts_after)`.
#[must_use]
pub fn otp_verify_step(
    has_active_code: bool,
    attempts: i32,
    issued_at_ms: i64,
    now_ms: i64,
    hash_matches: bool,
) -> (bool, bool, i32) {
    let elapsed = (now_ms as i128) - (issued_at_ms as i128);
    if !has_active_code || attempts >= OTP_MAX_ATTEMPTS || elapsed >= (OTP_TTL_MS as i128) {
        return (false, has_active_code, attempts);
    }
    let next_attempts = attempts + 1;
    if hash_matches {
        (true, false, next_attempts)
    } else {
        (false, true, next_attempts)
    }
}

/// Decide whether an admin session token payload passes final authorization checks.
#[must_use]
pub fn admin_session_valid(
    username_non_empty: bool,
    sig_matches: bool,
    now_ms: i64,
    exp_ms: i64,
) -> bool {
    username_non_empty && sig_matches && now_ms <= exp_ms
}

/// Decide whether an article or news item is visible in MCP read tools.
#[must_use]
pub fn mcp_article_visible(is_draft: bool, is_admin: bool) -> bool {
    !is_draft || is_admin
}

/// Decide whether a mutating MCP tool call is authorized.
#[must_use]
pub fn mcp_write_authorized(is_admin: bool) -> bool {
    is_admin
}

#[allow(clippy::manual_range_contains)]
fn is_ascii_digit(b: u8) -> bool {
    b >= b'0' && b <= b'9'
}

#[allow(clippy::manual_range_contains)]
fn is_ascii_lower(b: u8) -> bool {
    b >= b'a' && b <= b'z'
}

#[allow(clippy::manual_range_contains)]
fn is_ascii_upper(b: u8) -> bool {
    b >= b'A' && b <= b'Z'
}

fn is_ascii_alpha(b: u8) -> bool {
    is_ascii_lower(b) || is_ascii_upper(b)
}

fn is_ascii_alnum(b: u8) -> bool {
    is_ascii_alpha(b) || is_ascii_digit(b)
}

/// Validate an uploaded WebP preview filename (`[a-z0-9-.]+`, ends with `.webp`, no `..`).
#[must_use]
pub fn is_valid_preview_image_name(bytes: &[u8]) -> bool {
    let len = bytes.len();
    if len < 5 {
        return false;
    }
    if bytes[len - 5] != b'.'
        || bytes[len - 4] != b'w'
        || bytes[len - 3] != b'e'
        || bytes[len - 2] != b'b'
        || bytes[len - 1] != b'p'
    {
        return false;
    }
    let mut i: usize = 0;
    let mut prev_dot = false;
    let mut ok = true;
    while i < len && ok {
        let b = bytes[i];
        if b == b'.' {
            if prev_dot {
                ok = false;
            } else {
                prev_dot = true;
                i += 1;
            }
        } else if is_ascii_lower(b) || is_ascii_digit(b) || b == b'-' {
            prev_dot = false;
            i += 1;
        } else {
            ok = false;
        }
    }
    ok
}

/// Validate an identifier or slug (`^[a-z0-9]+(?:-[a-z0-9]+)*$`).
#[must_use]
pub fn is_valid_ident_bytes(bytes: &[u8]) -> bool {
    let len = bytes.len();
    if len == 0 {
        return false;
    }
    let mut i: usize = 0;
    let mut prev_dash = true;
    let mut ok = true;
    while i < len && ok {
        let b = bytes[i];
        if is_ascii_lower(b) || is_ascii_digit(b) {
            prev_dash = false;
            i += 1;
        } else if b == b'-' && !prev_dash {
            prev_dash = true;
            i += 1;
        } else {
            ok = false;
        }
    }
    ok && !prev_dash
}

/// Validate an editable site text key (`1..=80` bytes, `^[a-z0-9]+(?:[._-][a-z0-9]+)*$`).
#[must_use]
pub fn is_valid_text_key_bytes(bytes: &[u8]) -> bool {
    let len = bytes.len();
    if len == 0 || len > 80 {
        return false;
    }
    let mut i: usize = 0;
    let mut prev_sep = true;
    let mut ok = true;
    while i < len && ok {
        let b = bytes[i];
        if is_ascii_lower(b) || is_ascii_digit(b) {
            prev_sep = false;
            i += 1;
        } else if (b == b'.' || b == b'_' || b == b'-') && !prev_sep {
            prev_sep = true;
            i += 1;
        } else {
            ok = false;
        }
    }
    ok && !prev_sep
}

fn is_backup_timestamp_json(bytes: &[u8], p: usize) -> bool {
    let len = bytes.len();
    if len < p || len - p != 29 {
        return false;
    }
    if !is_ascii_digit(bytes[p])
        || !is_ascii_digit(bytes[p + 1])
        || !is_ascii_digit(bytes[p + 2])
        || !is_ascii_digit(bytes[p + 3])
        || bytes[p + 4] != b'-'
    {
        return false;
    }
    if !is_ascii_digit(bytes[p + 5])
        || !is_ascii_digit(bytes[p + 6])
        || bytes[p + 7] != b'-'
        || !is_ascii_digit(bytes[p + 8])
        || !is_ascii_digit(bytes[p + 9])
        || bytes[p + 10] != b'T'
    {
        return false;
    }
    if !is_ascii_digit(bytes[p + 11])
        || !is_ascii_digit(bytes[p + 12])
        || bytes[p + 13] != b'-'
        || !is_ascii_digit(bytes[p + 14])
        || !is_ascii_digit(bytes[p + 15])
        || bytes[p + 16] != b'-'
    {
        return false;
    }
    if !is_ascii_digit(bytes[p + 17])
        || !is_ascii_digit(bytes[p + 18])
        || bytes[p + 19] != b'-'
        || !is_ascii_digit(bytes[p + 20])
        || !is_ascii_digit(bytes[p + 21])
        || !is_ascii_digit(bytes[p + 22])
        || bytes[p + 23] != b'Z'
    {
        return false;
    }
    bytes[p + 24] == b'.'
        && bytes[p + 25] == b'j'
        && bytes[p + 26] == b's'
        && bytes[p + 27] == b'o'
        && bytes[p + 28] == b'n'
}

/// Validate a backup filename matching
/// `^(events|articles)-\d{4}-\d{2}-\d{2}T\d{2}-\d{2}-\d{2}-\d{3}Z\.json$`.
#[must_use]
pub fn is_valid_backup_name_bytes(bytes: &[u8], is_articles: bool) -> bool {
    if is_articles {
        if bytes.len() != 38 {
            return false;
        }
        if bytes[0] != b'a'
            || bytes[1] != b'r'
            || bytes[2] != b't'
            || bytes[3] != b'i'
            || bytes[4] != b'c'
            || bytes[5] != b'l'
            || bytes[6] != b'e'
            || bytes[7] != b's'
            || bytes[8] != b'-'
        {
            return false;
        }
        is_backup_timestamp_json(bytes, 9)
    } else {
        if bytes.len() != 36 {
            return false;
        }
        if bytes[0] != b'e'
            || bytes[1] != b'v'
            || bytes[2] != b'e'
            || bytes[3] != b'n'
            || bytes[4] != b't'
            || bytes[5] != b's'
            || bytes[6] != b'-'
        {
            return false;
        }
        is_backup_timestamp_json(bytes, 7)
    }
}

/// Validate that a parsed Ollama endpoint strictly uses `http` on a loopback host.
#[must_use]
pub fn is_loopback_ollama_parts(scheme: &[u8], host: &[u8]) -> bool {
    if scheme.len() != 4
        || scheme[0] != b'h'
        || scheme[1] != b't'
        || scheme[2] != b't'
        || scheme[3] != b'p'
    {
        return false;
    }
    let hlen = host.len();
    if hlen == 9 {
        let is_v4 = host[0] == b'1'
            && host[1] == b'2'
            && host[2] == b'7'
            && host[3] == b'.'
            && host[4] == b'0'
            && host[5] == b'.'
            && host[6] == b'0'
            && host[7] == b'.'
            && host[8] == b'1';
        let is_lh = host[0] == b'l'
            && host[1] == b'o'
            && host[2] == b'c'
            && host[3] == b'a'
            && host[4] == b'l'
            && host[5] == b'h'
            && host[6] == b'o'
            && host[7] == b's'
            && host[8] == b't';
        return is_v4 || is_lh;
    }
    if hlen == 5 {
        return host[0] == b'['
            && host[1] == b':'
            && host[2] == b':'
            && host[3] == b'1'
            && host[4] == b']';
    }
    if hlen == 3 {
        return host[0] == b':' && host[1] == b':' && host[2] == b'1';
    }
    false
}

/// Decide whether an admin mutating request passes CSRF header and origin checks.
#[must_use]
pub fn admin_csrf_allowed(has_header: bool, has_origin: bool, origin_allowed: bool) -> bool {
    has_header && (!has_origin || origin_allowed)
}

/// Decide the HTTP status code for member POST CSRF, content-type, and rate-limit guards.
#[must_use]
pub fn member_post_guard_status(
    origin_matches: bool,
    content_type_is_json: bool,
    rate_allowed: bool,
) -> u16 {
    if !origin_matches || !content_type_is_json {
        return 403;
    }
    if !rate_allowed {
        return 429;
    }
    200
}

/// Effective member admin privilege combining database role and configured admin emails.
#[must_use]
pub fn effective_is_admin(db_is_admin: bool, env_is_admin: bool) -> bool {
    db_is_admin || env_is_admin
}

/// Decide the HTTP status code for changing a member's RBAC role.
#[must_use]
pub fn member_role_change_status(
    actor_is_admin: bool,
    target_email_valid: bool,
    target_role_valid: bool,
    is_self: bool,
    target_is_admin: bool,
) -> u16 {
    if !actor_is_admin {
        return 403;
    }
    if !target_email_valid || !target_role_valid {
        return 400;
    }
    if is_self && !target_is_admin {
        return 400;
    }
    200
}

/// Compute `(pages, page, offset)` for member directory pagination without overflow or division by zero.
#[must_use]
pub fn directory_pagination(total: i64, requested_page: i64, page_size: i64) -> (i64, i64, i64) {
    let safe_size = if page_size > 0 { page_size } else { 1 };
    let safe_total = if total > 0 { total } else { 0 };
    let pages = if safe_total == 0 {
        1
    } else {
        let num = (safe_total as i128) - 1;
        let den = safe_size as i128;
        ((num / den) + 1) as i64
    };
    let page = if requested_page < 1 {
        1
    } else if requested_page > pages {
        pages
    } else {
        requested_page
    };
    let offset = (page - 1) * safe_size;
    (pages, page, offset)
}

/// Decide whether optimistic concurrency control (`If-Match`) allows a catalog mutation.
#[must_use]
pub fn if_match_allows(has_expected: bool, matches_current: bool) -> bool {
    !has_expected || matches_current
}

/// Validate the local part of an email address (`1..=64` bytes, no leading/trailing/double dots).
#[must_use]
pub fn is_valid_email_local_bytes(bytes: &[u8]) -> bool {
    let len = bytes.len();
    if len == 0 || len > 64 || bytes[0] == b'.' || bytes[len - 1] == b'.' {
        return false;
    }
    let mut i: usize = 0;
    let mut prev_dot = false;
    let mut ok = true;
    while i < len && ok {
        let b = bytes[i];
        if b == b'.' {
            if prev_dot {
                ok = false;
            } else {
                prev_dot = true;
                i += 1;
            }
        } else if is_ascii_alnum(b) || b == b'_' || b == b'+' || b == b'\'' || b == b'-' {
            prev_dot = false;
            i += 1;
        } else {
            ok = false;
        }
    }
    ok
}

/// Validate a single DNS label in an email domain (`1..=63` bytes, alnum edges, alnum or `-`).
#[must_use]
pub fn is_valid_email_label_bytes(bytes: &[u8]) -> bool {
    let len = bytes.len();
    if len == 0 || len > 63 {
        return false;
    }
    if !is_ascii_alnum(bytes[0]) || !is_ascii_alnum(bytes[len - 1]) {
        return false;
    }
    let mut i: usize = 0;
    let mut ok = true;
    while i < len && ok {
        let b = bytes[i];
        if is_ascii_alnum(b) || b == b'-' {
            i += 1;
        } else {
            ok = false;
        }
    }
    ok
}

fn has_punycode_prefix(bytes: &[u8]) -> bool {
    if bytes.len() <= 4 {
        return false;
    }
    let b0 = bytes[0];
    let b1 = bytes[1];
    (b0 == b'x' || b0 == b'X') && (b1 == b'n' || b1 == b'N') && bytes[2] == b'-' && bytes[3] == b'-'
}

/// Validate an email TLD (at least 2 ASCII letters, or punycode `xn--` followed by alnum/`-`).
#[must_use]
pub fn is_valid_email_tld_bytes(bytes: &[u8]) -> bool {
    let len = bytes.len();
    if len >= 2 {
        let mut i: usize = 0;
        let mut all_alpha = true;
        while i < len && all_alpha {
            if !is_ascii_alpha(bytes[i]) {
                all_alpha = false;
            } else {
                i += 1;
            }
        }
        if all_alpha {
            return true;
        }
    }
    if has_punycode_prefix(bytes) {
        let mut i: usize = 4;
        let mut ok = true;
        while i < len && ok {
            let b = bytes[i];
            if is_ascii_alnum(b) || b == b'-' {
                i += 1;
            } else {
                ok = false;
            }
        }
        return ok;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn period_start_stacks_early_and_restarts_late() {
        assert_eq!(period_start(2_000, 1_000), 2_000);
        assert_eq!(period_start(2_000, 2_000), 2_000);
        assert_eq!(period_start(2_000, 3_000), 3_000);
    }

    #[test]
    fn checkout_decision_covers_all_statuses() {
        assert_eq!(checkout_decision(false, false, false, false, false), 503);
        assert_eq!(checkout_decision(true, true, false, false, false), 503);
        assert_eq!(checkout_decision(true, true, true, true, false), 409);
        assert_eq!(checkout_decision(true, true, true, true, true), 200);
        assert_eq!(checkout_decision(true, true, true, false, false), 200);
        assert_eq!(checkout_decision(true, false, false, true, false), 200);
    }

    #[test]
    fn parse_and_match_eur_cents_cover_boundaries_and_invalid_inputs() {
        assert_eq!(parse_eur_cents(b""), None);
        assert_eq!(parse_eur_cents(b".50"), None);
        assert_eq!(parse_eur_cents(b"-45"), None);
        assert_eq!(parse_eur_cents(b"45"), Some(4_500));
        assert_eq!(parse_eur_cents(b"45.0"), Some(4_500));
        assert_eq!(parse_eur_cents(b"45.00"), Some(4_500));
        assert_eq!(parse_eur_cents(b"45.5"), Some(4_550));
        assert_eq!(parse_eur_cents(b"45.99"), Some(4_599));
        assert_eq!(parse_eur_cents(b"0.05"), Some(5));
        assert_eq!(parse_eur_cents(b"45,00"), None);
        assert_eq!(parse_eur_cents(b"45."), None);
        assert_eq!(parse_eur_cents(b"45.000"), None);
        assert_eq!(parse_eur_cents(b"45.a"), None);
        assert_eq!(parse_eur_cents(b"45.1a"), None);
        assert_eq!(
            parse_eur_cents(b"92233720368547757.99"),
            Some(9_223_372_036_854_775_799)
        );
        assert_eq!(parse_eur_cents(b"92233720368547758.00"), None);

        assert!(matches_eur_cents(b"45.00", 4_500));
        assert!(!matches_eur_cents(b"45.01", 4_500));
        assert!(!matches_eur_cents(b"bad", 4_500));
    }

    #[test]
    fn otp_issue_and_verify_transitions_enforce_limits() {
        assert!(otp_issue_allowed(false, 0));
        assert!(otp_issue_allowed(false, 5));
        assert!(!otp_issue_allowed(false, 6));
        assert!(!otp_issue_allowed(true, 0));

        assert_eq!(
            otp_verify_step(false, 0, 1_000, 1_000, true),
            (false, false, 0)
        );
        assert_eq!(
            otp_verify_step(true, 5, 1_000, 1_000, true),
            (false, true, 5)
        );
        assert_eq!(
            otp_verify_step(true, 0, 1_000, 601_000, true),
            (false, true, 0)
        );
        assert_eq!(
            otp_verify_step(true, 0, 1_000, 600_999, true),
            (true, false, 1)
        );
        assert_eq!(
            otp_verify_step(true, 1, 1_000, 2_000, false),
            (false, true, 2)
        );
        // Extreme timestamps do not overflow.
        assert_eq!(
            otp_verify_step(true, 0, i64::MIN, i64::MAX, true),
            (false, true, 0)
        );
    }

    #[test]
    fn admin_session_and_mcp_guards_work() {
        assert!(admin_session_valid(true, true, 100, 100));
        assert!(!admin_session_valid(false, true, 100, 100));
        assert!(!admin_session_valid(true, false, 100, 100));
        assert!(!admin_session_valid(true, true, 101, 100));

        assert!(mcp_article_visible(false, false));
        assert!(!mcp_article_visible(true, false));
        assert!(mcp_article_visible(true, true));

        assert!(!mcp_write_authorized(false));
        assert!(mcp_write_authorized(true));
    }

    #[test]
    fn preview_image_ident_and_text_key_validators_work() {
        assert!(is_valid_preview_image_name(b"photo-01.webp"));
        assert!(is_valid_preview_image_name(b"a.b.webp"));
        assert!(!is_valid_preview_image_name(b".jpg"));
        assert!(!is_valid_preview_image_name(b"photo.png"));
        assert!(!is_valid_preview_image_name(b"photo.jpgx"));
        assert!(!is_valid_preview_image_name(b"photo.wxbp"));
        assert!(!is_valid_preview_image_name(b"photo.wexp"));
        assert!(!is_valid_preview_image_name(b"photo.webx"));
        assert!(!is_valid_preview_image_name(b"a..webp"));
        assert!(!is_valid_preview_image_name(b"../evil.webp"));
        assert!(!is_valid_preview_image_name(b"Upper.webp"));

        assert!(is_valid_ident_bytes(b"gant-2027-01"));
        assert!(!is_valid_ident_bytes(b""));
        assert!(!is_valid_ident_bytes(b"-bad"));
        assert!(!is_valid_ident_bytes(b"bad-"));
        assert!(!is_valid_ident_bytes(b"bad--id"));
        assert!(!is_valid_ident_bytes(b"bad_id"));

        assert!(is_valid_text_key_bytes(b"hero.title_1-a"));
        assert!(!is_valid_text_key_bytes(b""));
        assert!(!is_valid_text_key_bytes(&[b'a'; 81]));
        assert!(!is_valid_text_key_bytes(b".hero"));
        assert!(!is_valid_text_key_bytes(b"hero."));
        assert!(!is_valid_text_key_bytes(b"hero..title"));
        assert!(!is_valid_text_key_bytes(b"Hero.title"));
    }

    #[test]
    fn backup_name_validator_enforces_exact_format() {
        let ev = b"events-2026-12-28T23-49-05-123Z.json";
        let ar = b"articles-2026-12-28T23-49-05-123Z.json";
        assert!(is_valid_backup_name_bytes(ev, false));
        assert!(is_valid_backup_name_bytes(ar, true));
        assert!(!is_valid_backup_name_bytes(ev, true));
        assert!(!is_valid_backup_name_bytes(ar, false));
        assert!(!is_valid_backup_name_bytes(b"events-short.json", false));
        assert!(!is_valid_backup_name_bytes(b"articles-short.json", true));
        assert!(!is_backup_timestamp_json(b"short", 10));
        assert!(!is_backup_timestamp_json(b"short", 0));

        // Flip every byte position of events backup name to cover all mismatch branches.
        for idx in 0..ev.len() {
            let mut bad = *ev;
            bad[idx] = b'x';
            assert!(!is_valid_backup_name_bytes(&bad, false), "idx={idx}");
        }
        // Flip every prefix byte position of articles backup name.
        for idx in 0..9 {
            let mut bad = *ar;
            bad[idx] = b'x';
            assert!(!is_valid_backup_name_bytes(&bad, true), "idx={idx}");
        }
    }

    #[test]
    fn loopback_ollama_parts_checks_scheme_and_exact_hosts() {
        assert!(is_loopback_ollama_parts(b"http", b"127.0.0.1"));
        assert!(is_loopback_ollama_parts(b"http", b"localhost"));
        assert!(is_loopback_ollama_parts(b"http", b"[::1]"));
        assert!(is_loopback_ollama_parts(b"http", b"::1"));
        assert!(!is_loopback_ollama_parts(b"https", b"127.0.0.1"));
        assert!(!is_loopback_ollama_parts(b"htxp", b"127.0.0.1"));
        assert!(!is_loopback_ollama_parts(b"hxtp", b"127.0.0.1"));
        assert!(!is_loopback_ollama_parts(b"htpx", b"127.0.0.1"));
        assert!(!is_loopback_ollama_parts(b"xttp", b"127.0.0.1"));
        assert!(!is_loopback_ollama_parts(b"http", b"127.0.0.2"));
        assert!(!is_loopback_ollama_parts(b"http", b"localhosx"));
        assert!(!is_loopback_ollama_parts(b"http", b"[::2]"));
        assert!(!is_loopback_ollama_parts(b"http", b"::2"));
        assert!(!is_loopback_ollama_parts(b"http", b"example.com"));
    }

    #[test]
    fn csrf_rbac_pagination_and_if_match_guards_work() {
        assert!(admin_csrf_allowed(true, false, false));
        assert!(admin_csrf_allowed(true, true, true));
        assert!(!admin_csrf_allowed(true, true, false));
        assert!(!admin_csrf_allowed(false, false, true));

        assert_eq!(member_post_guard_status(false, true, true), 403);
        assert_eq!(member_post_guard_status(true, false, true), 403);
        assert_eq!(member_post_guard_status(true, true, false), 429);
        assert_eq!(member_post_guard_status(true, true, true), 200);

        assert!(!effective_is_admin(false, false));
        assert!(effective_is_admin(true, false));
        assert!(effective_is_admin(false, true));

        assert_eq!(
            member_role_change_status(false, true, true, false, true),
            403
        );
        assert_eq!(
            member_role_change_status(true, false, true, false, true),
            400
        );
        assert_eq!(
            member_role_change_status(true, true, false, false, true),
            400
        );
        assert_eq!(
            member_role_change_status(true, true, true, true, false),
            400
        );
        assert_eq!(member_role_change_status(true, true, true, true, true), 200);
        assert_eq!(
            member_role_change_status(true, true, true, false, false),
            200
        );

        assert_eq!(directory_pagination(0, 1, 25), (1, 1, 0));
        assert_eq!(directory_pagination(-5, 0, 0), (1, 1, 0));
        assert_eq!(directory_pagination(51, 99, 25), (3, 3, 50));
        assert_eq!(directory_pagination(50, 2, 25), (2, 2, 25));
        assert_eq!(directory_pagination(50, -3, 25), (2, 1, 0));
        assert_eq!(
            directory_pagination(i64::MAX, i64::MAX, 25).1,
            368_934_881_474_191_033
        );
        assert_eq!(
            directory_pagination(i64::MIN, i64::MIN, i64::MIN),
            (1, 1, 0)
        );

        assert!(if_match_allows(false, false));
        assert!(if_match_allows(true, true));
        assert!(!if_match_allows(true, false));
    }

    #[test]
    fn email_part_validators_cover_boundaries_and_punycode() {
        assert!(is_valid_email_local_bytes(b"User_1+tag'a-b.c"));
        assert!(!is_valid_email_local_bytes(b""));
        assert!(!is_valid_email_local_bytes(&[b'a'; 65]));
        assert!(!is_valid_email_local_bytes(b".abc"));
        assert!(!is_valid_email_local_bytes(b"abc."));
        assert!(!is_valid_email_local_bytes(b"a..b"));
        assert!(!is_valid_email_local_bytes(b"a b"));

        assert!(is_valid_email_label_bytes(b"sub-1"));
        assert!(!is_valid_email_label_bytes(b""));
        assert!(!is_valid_email_label_bytes(&[b'a'; 64]));
        assert!(!is_valid_email_label_bytes(b"-abc"));
        assert!(!is_valid_email_label_bytes(b"abc-"));
        assert!(!is_valid_email_label_bytes(b"ab_c"));

        assert!(is_valid_email_tld_bytes(b"ee"));
        assert!(is_valid_email_tld_bytes(b"ORG"));
        assert!(is_valid_email_tld_bytes(b"xn--p1ai"));
        assert!(is_valid_email_tld_bytes(b"XN--90A-3H"));
        assert!(!is_valid_email_tld_bytes(b"a"));
        assert!(!is_valid_email_tld_bytes(b"12"));
        assert!(!is_valid_email_tld_bytes(b"xn--"));
        assert!(!is_valid_email_tld_bytes(b"xn--bad_tld"));
        assert!(!is_valid_email_tld_bytes(b"ab--cd"));
    }
}
