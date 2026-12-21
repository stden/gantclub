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
