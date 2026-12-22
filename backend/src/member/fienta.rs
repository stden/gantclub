//! Fienta organizer API client and public checkout HTML scraper.

use std::{
    borrow::Cow,
    sync::LazyLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use chrono::DateTime;
use dara_http_client::HttpClientConfig;
use regex::Regex;
use scraper::{Html, Selector};
use serde::Deserialize;
use url::Url;

use crate::{
    config::MemberEnv,
    member::{availability::ticket_in_stock, email::normalize_email},
};

pub const CLUB_PLAN_AMOUNT_CENTS: i64 = 4_500;
pub const CLUB_PLAN_MONTHS: u32 = 12;
const LEGACY_PLAN_AMOUNT_CENTS: i64 = 2_000;
const LEGACY_PLAN_MONTHS: u32 = 6;
pub const CLUB_PLAN_CURRENCY: &str = "EUR";
const FIENTA_ORIGIN: &str = "https://fienta.com";

static FIENTA_EVENT_URL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^https://fienta\.com/(?:[a-z]{2}/)?[a-z0-9][a-z0-9_-]*$")
        .expect("static fienta url regex")
});

#[derive(Debug, Clone)]
pub struct FientaOrder {
    pub id: i64,
    pub email: String,
    pub paid_at: i64,
    pub months: u32,
}

#[derive(Clone)]
pub enum FientaClient {
    Api {
        http: reqwest::Client,
        api_key: String,
        event_id: i64,
        ticket_id: i64,
        annual_ticket_id: Option<i64>,
        api_origin: String,
    },
    Public {
        http: reqwest::Client,
        event_url: String,
        ticket_id: i64,
        annual_ticket_id: Option<i64>,
    },
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

#[must_use]
pub fn fienta_payment_url(event_url: &str, ticket_id: i64, email: &str) -> String {
    let Ok(mut url) = Url::parse(event_url) else {
        return event_url.to_string();
    };
    {
        let mut qp = url.query_pairs_mut();
        qp.append_pair("ticket", &ticket_id.to_string());
        qp.append_pair(
            "step",
            if email.is_empty() {
                "contacts"
            } else {
                "payment"
            },
        );
        if !email.is_empty() {
            qp.append_pair("email", email);
        }
    }
    url.to_string()
}

fn parse_pos_id(raw: Option<String>) -> Option<i64> {
    let s = raw?;
    let bytes = s.as_bytes();
    if bytes.is_empty() || !matches!(bytes[0], b'1'..=b'9') || !bytes.iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let val: i64 = s.parse().ok()?;
    (val > 0).then_some(val)
}

fn matches_amount_val(val: &serde_json::Value, cents: i64) -> bool {
    let s: Cow<'_, str> = match val {
        serde_json::Value::String(st) => Cow::Borrowed(st.as_str()),
        serde_json::Value::Number(n) => Cow::Owned(n.to_string()),
        _ => return false,
    };
    let valid_format = match s.split_once('.') {
        Some((whole, frac)) => {
            !whole.is_empty()
                && (1..=2).contains(&frac.len())
                && whole.bytes().all(|b| b.is_ascii_digit())
                && frac.bytes().all(|b| b.is_ascii_digit())
        }
        None => !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()),
    };
    if !valid_format {
        return false;
    }
    s.parse::<f64>()
        .is_ok_and(|parsed| ((parsed * 100.0).round() as i64) == cents)
}

fn public_ticket_available(html: &str, ticket_id: i64) -> bool {
    let doc = Html::parse_document(html);
    let ticket_sel = Selector::parse(&format!(
        "form#cart #ticket-list div.ticket[data-id=\"{ticket_id}\"]"
    ))
    .expect("static ticket selector");
    let tickets: Vec<_> = doc.select(&ticket_sel).collect();
    if tickets.len() != 1 {
        return false;
    }
    let ticket = tickets[0];
    let el = ticket.value();
    let expected_price = format!("{:.2}", (CLUB_PLAN_AMOUNT_CENTS as f64) / 100.0);
    if el.attr("data-not-on-sale") != Some("0")
        || el.attr("data-requires-approval") != Some("0")
        || el.attr("data-price-qty") != Some("1")
        || el.attr("data-price") != Some(expected_price.as_str())
        || el.attr("data-currency") != Some("€")
    {
        return false;
    }
    let opt_sel = Selector::parse(&format!(
        "select[name=\"qty[{ticket_id}]\"] option[value=\"1\"]"
    ))
    .expect("static qty selector");
    let Some(opt) = ticket.select(&opt_sel).next() else {
        return false;
    };
    // Fail closed if option or any ancestor carries hiding/disabled/code markers.
    for node in opt.ancestors() {
        let Some(anc) = node.value().as_element() else {
            continue;
        };
        if anc.attr("disabled").is_some()
            || anc.attr("hidden").is_some()
            || anc.attr("style").is_some()
            || anc.attr("aria-hidden") == Some("true")
            || anc.attr("aria-disabled") == Some("true")
            || anc.attr("data-ticket-type-hiding-requirements").is_some()
            || anc.attr("data-ticket-type-hiding-exclusions").is_some()
            || anc
                .attr("data-ticket-type-disabling-requirements")
                .is_some()
            || anc.attr("data-ticket-type-disabling-exclusions").is_some()
        {
            return false;
        }
        if let Some(classes) = anc.attr("class") {
            if classes.split_whitespace().any(|c| {
                matches!(
                    c,
                    "disabled" | "hidden" | "d-none" | "has-code" | "sold-out"
                )
            }) {
                return false;
            }
        }
    }
    true
}

#[derive(Deserialize)]
struct ApiResponse<T> {
    success: SuccessCode,
    data: T,
}

#[derive(Deserialize)]
struct SuccessCode {
    code: i64,
}

#[derive(Deserialize)]
struct EventDetails {
    id: i64,
    organizer_id: i64,
    url: String,
    buy_tickets_url: Option<String>,
    is_published: bool,
    event_status: String,
    sale_status: String,
}

#[derive(Deserialize)]
struct TicketType {
    id: i64,
    event_id: i64,
    price: serde_json::Value,
    currency: String,
    is_donation: i64,
    ticket_limit: Option<i64>,
    tickets_sold: i64,
    tickets_pending: i64,
    is_hidden: bool,
    visible_code: Option<String>,
    visible_start_utc: Option<String>,
    visible_end_utc: Option<String>,
}

#[derive(Deserialize)]
struct OrdersPage {
    success: SuccessCode,
    orders: Vec<serde_json::Value>,
    pagination: Pagination,
}

#[derive(Deserialize)]
struct Pagination {
    page: i64,
    last_page: i64,
}

impl FientaClient {
    #[must_use]
    pub fn from_env(env: &MemberEnv) -> Option<Self> {
        let http = HttpClientConfig::new()
            .with_timeout(Duration::from_secs(8))
            .with_user_agent("gantclub-backend/0.1")
            .build_client()
            .ok()?;
        let ticket_id = parse_pos_id(env.get("FIENTA_TICKET_TYPE_ID"))?;
        // Never reinterpret the existing ticket as annual, even if its price changes.
        let annual_ticket_id =
            parse_pos_id(env.get("FIENTA_ANNUAL_TICKET_TYPE_ID")).filter(|id| *id != ticket_id);
        if let Some(api_key) = env.get("FIENTA_API_KEY") {
            let event_id = parse_pos_id(env.get("FIENTA_EVENT_ID"))?;
            return Some(Self::Api {
                http,
                api_key,
                event_id,
                ticket_id,
                annual_ticket_id,
                api_origin: FIENTA_ORIGIN.to_string(),
            });
        }
        let event_url = env.get("FIENTA_EVENT_URL")?;
        if !FIENTA_EVENT_URL_RE.is_match(&event_url) {
            return None;
        }
        Some(Self::Public {
            http,
            event_url,
            ticket_id,
            annual_ticket_id,
        })
    }

    #[must_use]
    pub fn supports_orders(&self) -> bool {
        matches!(self, Self::Api { .. })
    }

    pub async fn plan_available(&self) -> Result<bool, String> {
        match self {
            Self::Public {
                http,
                event_url,
                annual_ticket_id,
                ..
            } => {
                let Some(ticket_id) = annual_ticket_id else {
                    return Ok(false);
                };
                let res = http
                    .get(event_url)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if res.status().as_u16() != 200 || res.url().as_str() != event_url {
                    return Err("Fienta page request failed".to_string());
                }
                let html = res.text().await.map_err(|e| e.to_string())?;
                Ok(public_ticket_available(&html, *ticket_id))
            }
            Self::Api { .. } => Ok(self.api_sale_url().await?.is_some()),
        }
    }

    pub async fn checkout_url(&self, email: &str) -> Result<String, String> {
        match self {
            Self::Public {
                event_url,
                annual_ticket_id,
                ..
            } => {
                let ticket_id = annual_ticket_id
                    .ok_or_else(|| "Annual ticket is not configured".to_string())?;
                if !self.plan_available().await? {
                    return Err("Fienta ticket unavailable or price mismatch".to_string());
                }
                Ok(fienta_payment_url(event_url, ticket_id, email))
            }
            Self::Api {
                annual_ticket_id, ..
            } => {
                let ticket_id = annual_ticket_id
                    .ok_or_else(|| "Annual ticket is not configured".to_string())?;
                let buyer = if email.is_empty() {
                    String::new()
                } else {
                    normalize_email(email)
                        .ok_or_else(|| "Invalid Fienta buyer email".to_string())?
                };
                let url = self
                    .api_sale_url()
                    .await?
                    .ok_or_else(|| "Fienta ticket is not on sale".to_string())?;
                Ok(fienta_payment_url(
                    &format!("{}{}", url.origin().ascii_serialization(), url.path()),
                    ticket_id,
                    &buyer,
                ))
            }
        }
    }

    async fn api_get<T: for<'de> Deserialize<'de>>(&self, path: &str) -> Result<T, String> {
        let Self::Api {
            http,
            api_key,
            api_origin,
            ..
        } = self
        else {
            return Err("Not configured with Fienta API key".to_string());
        };
        let url = format!("{api_origin}/api/v1{path}");
        let res = http
            .get(&url)
            .bearer_auth(api_key)
            .header("accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if res.status().as_u16() != 200 || res.url().as_str() != url {
            return Err("Fienta API request failed".to_string());
        }
        res.json::<T>().await.map_err(|e| e.to_string())
    }

    async fn api_sale_url(&self) -> Result<Option<Url>, String> {
        let Self::Api {
            event_id,
            annual_ticket_id,
            ..
        } = self
        else {
            return Ok(None);
        };
        let Some(ticket_id) = annual_ticket_id else {
            return Ok(None);
        };
        let ev_res: ApiResponse<EventDetails> =
            self.api_get(&format!("/events/{event_id}")).await?;
        if ev_res.success.code != 200 || ev_res.data.id != *event_id {
            return Err("Invalid Fienta event".to_string());
        }
        let ev = ev_res.data;
        if !ev.is_published || ev.event_status != "scheduled" || ev.sale_status != "onSale" {
            return Ok(None);
        }
        let raw_url = ev.buy_tickets_url.as_deref().unwrap_or(&ev.url);
        let url = Url::parse(raw_url).map_err(|_| "Invalid Fienta checkout URL".to_string())?;
        if url.origin().ascii_serialization() != FIENTA_ORIGIN
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Invalid Fienta checkout URL".to_string());
        }
        let tt_res: ApiResponse<Vec<TicketType>> = self
            .api_get(&format!("/events/{event_id}/ticket-types"))
            .await?;
        if tt_res.success.code != 200 {
            return Err("Invalid Fienta ticket list".to_string());
        }
        let Some(ticket) = tt_res.data.into_iter().find(|t| t.id == *ticket_id) else {
            return Err("Fienta ticket not found".to_string());
        };
        if ticket.event_id != *event_id
            || ticket.currency != CLUB_PLAN_CURRENCY
            || !matches_amount_val(&ticket.price, CLUB_PLAN_AMOUNT_CENTS)
            || ticket.is_donation != 0
        {
            return Err("Fienta ticket does not match membership plan".to_string());
        }
        let in_stock = ticket_in_stock(
            ticket.ticket_limit,
            ticket.tickets_sold,
            ticket.tickets_pending,
        );
        let now = now_ms();
        let started = ticket
            .visible_start_utc
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .is_none_or(|d| d.timestamp_millis() <= now);
        let open = ticket
            .visible_end_utc
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .is_none_or(|d| d.timestamp_millis() > now);
        if !in_stock
            || !started
            || !open
            || ticket.is_hidden
            || ticket
                .visible_code
                .as_deref()
                .is_some_and(|c| !c.is_empty())
        {
            return Ok(None);
        }
        Ok(Some(url))
    }

    pub async fn fetch_orders(&self) -> Result<Vec<FientaOrder>, String> {
        let Self::Api {
            event_id,
            ticket_id,
            annual_ticket_id,
            ..
        } = self
        else {
            return Ok(Vec::new());
        };
        let ev_res: ApiResponse<EventDetails> =
            self.api_get(&format!("/events/{event_id}")).await?;
        if ev_res.success.code != 200
            || ev_res.data.id != *event_id
            || ev_res.data.organizer_id <= 0
        {
            return Err("Invalid Fienta event".to_string());
        }
        let org_id = ev_res.data.organizer_id;
        let now = now_ms();
        let mut out = Vec::new();
        let mut last_page = 1i64;
        let mut page = 1i64;
        while page <= last_page {
            let path = format!(
                "/organizers/{org_id}/orders?event_id={event_id}&status=COMPLETED&per_page=1000&page={page}"
            );
            let body: OrdersPage = self.api_get(&path).await?;
            if body.success.code != 200 || body.pagination.page != page {
                return Err("Invalid Fienta order page".to_string());
            }
            if page == 1 && body.orders.is_empty() && body.pagination.last_page == 0 {
                return Ok(Vec::new());
            }
            if body.pagination.last_page < page {
                return Err("Invalid Fienta page count".to_string());
            }
            for order in body.orders {
                let legacy = parse_paid_order(&order, *event_id, *ticket_id, now, false);
                let annual = || {
                    annual_ticket_id
                        .and_then(|id| parse_paid_order(&order, *event_id, id, now, true))
                };
                if let Some(parsed) = legacy.or_else(annual) {
                    out.push(parsed);
                }
            }
            last_page = body.pagination.last_page;
            page += 1;
        }
        Ok(out)
    }
}

fn parse_paid_order(
    order: &serde_json::Value,
    event_id: i64,
    ticket_id: i64,
    now_ms: i64,
    annual: bool,
) -> Option<FientaOrder> {
    let (price, months) = if annual {
        (CLUB_PLAN_AMOUNT_CENTS, CLUB_PLAN_MONTHS)
    } else {
        (LEGACY_PLAN_AMOUNT_CENTS, LEGACY_PLAN_MONTHS)
    };
    let id = order.get("id")?.as_i64()?;
    if id <= 0
        || order.get("status")?.as_str()? != "COMPLETED"
        || order.get("event_id")?.as_i64()? != event_id
        || order.get("event")?.get("id")?.as_i64()? != event_id
        || order.get("payment_source").and_then(|v| v.as_str()) == Some("complimentary")
        || order.get("currency")?.as_str()? != CLUB_PLAN_CURRENCY
        || order.get("payment")?.get("currency")?.as_str()? != CLUB_PLAN_CURRENCY
        || order.get("payment")?.get("total")?.as_i64()? != price
        || !matches_amount_val(order.get("amount")?, price)
        || !matches_amount_val(order.get("refunded_amount")?, 0)
    {
        return None;
    }
    let tickets = order.get("tickets")?.as_array()?;
    if tickets.len() != 1 {
        return None;
    }
    let ticket = &tickets[0];
    if ticket.get("price")?.as_i64()? != price {
        return None;
    }
    let rows = ticket.get("rows")?.as_array()?;
    if rows.len() != 1 {
        return None;
    }
    let tt = rows[0].get("ticket_type")?;
    if tt.get("id")?.as_i64()? != ticket_id || tt.get("qty")?.as_i64()? != 1 {
        return None;
    }
    let buyer_email = normalize_email(order.get("buyer")?.get("email")?.as_str()?)?;
    let completed_at = order.get("completed_at")?.as_str()?;
    let dt = DateTime::parse_from_rfc3339(completed_at).ok()?;
    let ms = dt.timestamp_millis();
    if ms <= 0 || ms > now_ms {
        return None;
    }
    Some(FientaOrder {
        id,
        email: buyer_email,
        paid_at: ms / 1000,
        months,
    })
}

#[cfg(test)]
mod tests {
    use super::parse_paid_order;
    use serde_json::{json, Value};

    const PAID_AT_MS: i64 = 1_735_689_600_000;

    fn paid_order() -> Value {
        json!({
            "id": 111, "status": "COMPLETED", "event_id": 37, "event": {"id": 37},
            "payment_source": "fienta", "currency": "EUR", "amount": "20.00",
            "payment": {"currency": "EUR", "total": 2000}, "refunded_amount": 0,
            "tickets": [{"price": 2000, "rows": [{"ticket_type": {"id": 56, "qty": 1}}]}],
            "buyer": {"email": "  Guest+Club@Example.org "},
            "completed_at": "2025-01-01T02:00:00+02:00"
        })
    }

    #[test]
    fn paid_order_normalizes_email_and_checks_the_payment_instant() {
        let order = paid_order();
        assert!(parse_paid_order(&order, 37, 56, PAID_AT_MS - 1, false).is_none());
        let paid = parse_paid_order(&order, 37, 56, PAID_AT_MS, false).unwrap();
        assert_eq!(paid.id, 111);
        assert_eq!(paid.email, "guest+club@example.org");
        assert_eq!(paid.paid_at, PAID_AT_MS / 1000);
        assert_eq!(paid.months, 6);
    }

    #[test]
    fn annual_orders_require_the_distinct_ticket_and_exact_price() {
        let mut order = paid_order();
        order["amount"] = json!("45.00");
        order["payment"]["total"] = json!(4500);
        order["tickets"][0]["price"] = json!(4500);
        assert!(parse_paid_order(&order, 37, 56, PAID_AT_MS, false).is_none());
        assert!(parse_paid_order(&order, 37, 57, PAID_AT_MS, true).is_none());
        order["tickets"][0]["rows"][0]["ticket_type"]["id"] = json!(57);
        assert_eq!(
            parse_paid_order(&order, 37, 57, PAID_AT_MS, true)
                .unwrap()
                .months,
            12
        );
        assert!(parse_paid_order(&order, 37, 56, PAID_AT_MS, false).is_none());
        assert!(parse_paid_order(&paid_order(), 37, 57, PAID_AT_MS, true).is_none());
    }

    #[test]
    fn rejected_orders_include_refunds_mismatches_and_ambiguous_tickets() {
        let valid = paid_order();
        let ticket = &valid["tickets"][0];
        let row = &ticket["rows"][0];
        for (path, replacement) in [
            ("/id", json!(0)),
            ("/status", json!("PENDING")),
            ("/event_id", json!(38)),
            ("/event/id", json!(38)),
            ("/payment_source", json!("complimentary")),
            ("/currency", json!("USD")),
            ("/payment/currency", json!("USD")),
            ("/payment/total", json!(1999)),
            ("/amount", json!("20.000")),
            ("/amount", json!("19.99")),
            ("/refunded_amount", json!("0.01")),
            ("/refunded_amount", Value::Null),
            ("/tickets", json!([])),
            ("/tickets", json!([ticket, ticket])),
            ("/tickets/0/price", json!(0)),
            ("/tickets/0/rows", json!([row, row])),
            ("/tickets/0/rows/0/ticket_type/id", json!(57)),
            ("/tickets/0/rows/0/ticket_type/qty", json!(2)),
            ("/buyer/email", json!("invalid")),
            ("/completed_at", json!("1970-01-01T00:00:00Z")),
            ("/completed_at", Value::Null),
        ] {
            let mut order = valid.clone();
            *order.pointer_mut(path).unwrap() = replacement;
            assert!(
                parse_paid_order(&order, 37, 56, PAID_AT_MS, false).is_none(),
                "{path}"
            );
        }
    }

    #[test]
    fn parse_pos_id_and_amount_format_validation_cover_edge_cases() {
        use super::{matches_amount_val, parse_pos_id};

        for bad in [
            None,
            Some(""),
            Some("0"),
            Some("01"),
            Some("-5"),
            Some("12a"),
        ] {
            assert_eq!(parse_pos_id(bad.map(str::to_string)), None, "id {bad:?}");
        }
        assert_eq!(parse_pos_id(Some("1".into())), Some(1));
        assert_eq!(parse_pos_id(Some("999999".into())), Some(999_999));

        for valid in [
            json!(20),
            json!(20.0),
            json!("20"),
            json!("20.0"),
            json!("20.00"),
        ] {
            assert!(matches_amount_val(&valid, 2000), "rejected {valid}");
        }
        assert!(matches_amount_val(&json!(20.5), 2050));
        assert!(matches_amount_val(&json!("20.5"), 2050));

        for invalid in [
            json!(""),
            json!(".50"),
            json!("20."),
            json!("20.000"),
            json!("20.1a"),
            json!(true),
            Value::Null,
        ] {
            assert!(!matches_amount_val(&invalid, 2000), "accepted {invalid}");
        }
    }
}
