//! Membership subscription period calculation (Tallinn calendar months) and shared Fienta caching.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use chrono::{DateTime, Months, Utc};
use chrono_tz::Europe::Tallinn;
use serde::{Deserialize, Serialize};

use crate::{
    member::{
        availability::subscription_flags,
        fienta::{FientaClient, FientaOrder},
        store::MemberError,
    },
    verified_rules::{checkout_decision, period_start},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubscriptionState {
    Active,
    Expired,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionStatus {
    pub status: SubscriptionState,
    pub period_end: i64,
    pub can_renew: bool,
}

#[derive(Debug, Clone)]
pub struct AccessStatus {
    pub billing_enabled: bool,
    pub billing_error: bool,
    pub billing_sync: bool,
    pub subscription: Option<SubscriptionStatus>,
}

struct AccessCache {
    plan_until_ms: i64,
    plan_ok: bool,
    orders_at_ms: i64,
    ends: HashMap<String, i64>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

fn compute_periods(mut orders: Vec<FientaOrder>) -> HashMap<String, i64> {
    orders.sort_by_key(|o| o.paid_at);
    let mut ends: HashMap<String, i64> = HashMap::new();
    for order in orders {
        let start = period_start(*ends.get(&order.email).unwrap_or(&0), order.paid_at);
        if let Some(utc) = DateTime::<Utc>::from_timestamp(start, 0) {
            let tallinn = utc.with_timezone(&Tallinn);
            if let Some(next) = tallinn.checked_add_months(Months::new(order.months)) {
                ends.insert(order.email, next.timestamp());
            }
        }
    }
    ends
}

#[derive(Clone)]
pub struct MemberAccess {
    fienta: Option<FientaClient>,
    cache: Arc<Mutex<AccessCache>>,
}

impl MemberAccess {
    #[must_use]
    pub fn new(fienta: Option<FientaClient>) -> Self {
        Self {
            fienta,
            cache: Arc::new(Mutex::new(AccessCache {
                plan_until_ms: 0,
                plan_ok: false,
                orders_at_ms: 0,
                ends: HashMap::new(),
            })),
        }
    }

    #[must_use]
    pub fn billing_sync(&self) -> bool {
        self.fienta
            .as_ref()
            .is_some_and(FientaClient::supports_orders)
    }

    pub async fn plan_available(&self) -> Result<bool, String> {
        let Some(client) = &self.fienta else {
            return Ok(false);
        };
        let now = now_ms();
        {
            let guard = self
                .cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard.plan_until_ms > now {
                return Ok(guard.plan_ok);
            }
        }
        let res = client.plan_available().await?;
        let mut guard = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.plan_ok = res;
        guard.plan_until_ms = now_ms() + 60_000;
        Ok(res)
    }

    pub async fn sync_orders(&self, force: bool) -> bool {
        let Some(client) = &self.fienta else {
            return true;
        };
        if !client.supports_orders() {
            return true;
        }
        let ttl = if force { 5_000 } else { 30_000 };
        let should_fetch = {
            let guard = self
                .cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            now_ms() - guard.orders_at_ms >= ttl
        };
        if !should_fetch {
            return true;
        }
        match client.fetch_orders().await {
            Ok(orders) => {
                let ends = compute_periods(orders);
                let mut guard = self
                    .cache
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.ends = ends;
                guard.orders_at_ms = now_ms();
                true
            }
            Err(_) => false,
        }
    }

    #[must_use]
    pub fn subscription(&self, email: &str) -> Option<SubscriptionStatus> {
        let guard = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let period_end = *guard.ends.get(email)?;
        let (active, can_renew) = subscription_flags(period_end, now_ms() / 1000);
        Some(SubscriptionStatus {
            status: if active {
                SubscriptionState::Active
            } else {
                SubscriptionState::Expired
            },
            period_end,
            can_renew,
        })
    }

    pub async fn status(&self, verified_email: Option<&str>, force: bool) -> AccessStatus {
        let mut billing_error = false;
        let billing_enabled = match self.plan_available().await {
            Ok(ok) => ok,
            Err(_) => {
                billing_error = true;
                false
            }
        };
        if verified_email.is_some() && !self.sync_orders(force).await {
            billing_error = true;
        }
        AccessStatus {
            billing_enabled,
            billing_error,
            billing_sync: self.billing_sync(),
            subscription: verified_email.and_then(|e| self.subscription(e)),
        }
    }

    pub async fn checkout(&self, email: &str, verified: bool) -> Result<String, MemberError> {
        let Some(client) = &self.fienta else {
            return Err(MemberError::new(
                503,
                "Оплата через Fienta пока недоступна.",
            ));
        };
        let plan_ok = self.plan_available().await.unwrap_or(false);
        let orders_synced = if plan_ok && verified {
            self.sync_orders(true).await
        } else {
            true
        };
        let (has_sub, can_renew) = match (plan_ok && verified && orders_synced)
            .then(|| self.subscription(email))
            .flatten()
        {
            Some(sub) => (true, sub.can_renew),
            None => (false, true),
        };
        match checkout_decision(plan_ok, verified, orders_synced, has_sub, can_renew) {
            503 if !plan_ok => {
                return Err(MemberError::new(
                    503,
                    "Оплата через Fienta пока недоступна.",
                ));
            }
            503 => {
                return Err(MemberError::new(
                    503,
                    "Не удалось проверить предыдущую оплату. Попробуйте позже.",
                ));
            }
            409 => {
                return Err(MemberError::new(
                    409,
                    "Карта уже действует. Продлить её можно за семь дней до окончания срока.",
                ));
            }
            _ => {}
        }
        client
            .checkout_url(email)
            .await
            .map_err(|_| MemberError::new(503, "Оплата через Fienta пока недоступна."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timestamp(iso: &str) -> i64 {
        DateTime::parse_from_rfc3339(iso).unwrap().timestamp()
    }

    #[test]
    fn renewal_opens_seven_days_before_expiry_and_stays_open() {
        let end = timestamp("2026-01-08T12:00:00+02:00");
        let opens = timestamp("2026-01-01T12:00:00+02:00");
        assert_eq!(subscription_flags(end, opens - 1), (true, false));
        assert_eq!(subscription_flags(end, opens), (true, true));
        assert_eq!(subscription_flags(end, opens + 1), (true, true));
        assert_eq!(subscription_flags(end, end - 1), (true, true));
        assert_eq!(subscription_flags(end, end), (false, true));
        assert_eq!(subscription_flags(end, end + 1), (false, true));
        assert_eq!(subscription_flags(i64::MAX, i64::MIN), (true, false));
        assert_eq!(subscription_flags(i64::MIN, i64::MAX), (false, true));
    }

    #[test]
    fn annual_renewal_preserves_legacy_expiry_and_extends_one_year() {
        let old = FientaOrder {
            id: 1,
            email: "legacy@example.org".into(),
            paid_at: timestamp("2026-01-31T10:00:00+02:00"),
            months: 6,
        };
        let annual = FientaOrder {
            id: 2,
            email: old.email.clone(),
            paid_at: timestamp("2026-07-26T10:00:00+03:00"),
            months: 12,
        };
        assert_eq!(
            compute_periods(vec![old.clone()])["legacy@example.org"],
            timestamp("2026-07-31T10:00:00+03:00")
        );
        assert_eq!(
            compute_periods(vec![annual, old])["legacy@example.org"],
            timestamp("2027-07-31T10:00:00+03:00")
        );
    }

    #[test]
    fn early_renewals_stack_in_payment_order_and_late_renewals_restart_the_period() {
        let order = |id, email: &str, time| FientaOrder {
            id,
            email: email.into(),
            paid_at: timestamp(time),
            months: 6,
        };
        let ends = compute_periods(vec![
            order(3, "early@example.org", "2025-02-25T10:00:00+02:00"),
            order(1, "early@example.org", "2024-08-31T19:00:00+03:00"),
            order(2, "late@example.org", "2024-02-01T10:00:00+02:00"),
            order(4, "late@example.org", "2024-09-15T19:00:00+03:00"),
        ]);
        // August 31 + 6 months clamps to February 28. Both renewals keep Tallinn
        // local time across daylight saving transitions.
        assert_eq!(
            ends["early@example.org"],
            timestamp("2025-08-28T19:00:00+03:00")
        );
        assert_eq!(
            ends["late@example.org"],
            timestamp("2025-03-15T19:00:00+02:00")
        );
    }

    #[test]
    fn compute_periods_skips_overflowing_timestamps_and_month_counts() {
        let ends = compute_periods(vec![
            FientaOrder {
                id: 1,
                email: "bad-ts@example.org".into(),
                paid_at: i64::MAX,
                months: 6,
            },
            FientaOrder {
                id: 2,
                email: "bad-months@example.org".into(),
                paid_at: timestamp("2026-01-15T10:00:00+02:00"),
                months: u32::MAX,
            },
        ]);
        assert!(ends.is_empty());
    }
}
