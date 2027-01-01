//! Membership rules shared with the Rattle checks in backend/BUILD.bazel.

pub fn ticket_in_stock(limit: Option<i64>, sold: i64, pending: i64) -> bool
// rattle: ensures stock {
// rattle:     result ≡ true ↔ (pos 0 ≤ℤ sold × pos 0 ≤ℤ pending ×
// rattle:         (elim limit [ None ↦ ⊤ | Some n ↦ sold +ℤ pending <ℤ n ]))
// rattle: }
{
    if sold < 0 || pending < 0 {
        return false;
    }
    match limit {
        Some(n) => i128::from(sold) + i128::from(pending) < i128::from(n),
        None => true,
    }
}

pub fn subscription_flags(period_end: i64, now: i64) -> (bool, bool)
// rattle: ensures active { result.0 ≡ true ↔ now <ℤ period_end }
// rattle: ensures renewable { result.1 ≡ true ↔ period_end ≤ℤ now +ℤ pos 604800 }
{
    let remaining = i128::from(period_end) - i128::from(now);
    (remaining > 0, remaining <= 7 * 86_400)
}

#[cfg(test)]
mod tests {
    use super::{subscription_flags, ticket_in_stock};

    #[test]
    fn ticket_in_stock_handles_limits_boundaries_and_overflow() {
        assert!(ticket_in_stock(None, 0, 0));
        assert!(ticket_in_stock(None, i64::MAX, i64::MAX));
        assert!(!ticket_in_stock(None, -1, 0));
        assert!(!ticket_in_stock(None, 0, -1));

        assert!(ticket_in_stock(Some(10), 4, 5));
        assert!(!ticket_in_stock(Some(10), 5, 5));
        assert!(!ticket_in_stock(Some(10), 6, 5));
        assert!(!ticket_in_stock(Some(i64::MAX), i64::MAX, 1));
        assert!(ticket_in_stock(Some(i64::MAX), i64::MAX - 1, 0));
    }

    #[test]
    fn subscription_flags_cover_expiry_and_renewal_window_boundaries() {
        let now = 1_700_000_000;
        let week = 7 * 86_400;

        assert_eq!(subscription_flags(now - 1, now), (false, true));
        assert_eq!(subscription_flags(now, now), (false, true));
        assert_eq!(subscription_flags(now + 1, now), (true, true));
        assert_eq!(subscription_flags(now + week, now), (true, true));
        assert_eq!(subscription_flags(now + week + 1, now), (true, false));
    }
}
