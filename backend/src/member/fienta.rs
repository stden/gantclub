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
    verified_rules::matches_eur_cents,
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
    matches_eur_cents(s.as_bytes(), cents)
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
            .expect("static valid HTTP client");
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
            Self::Api {
                http,
                api_key,
                event_id,
                annual_ticket_id,
                api_origin,
                ..
            } => Ok(Self::api_sale_url_inner(
                http,
                api_key,
                api_origin,
                *event_id,
                *annual_ticket_id,
            )
            .await?
            .is_some()),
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
                http,
                api_key,
                event_id,
                annual_ticket_id,
                api_origin,
                ..
            } => {
                let ticket_id = annual_ticket_id
                    .ok_or_else(|| "Annual ticket is not configured".to_string())?;
                let buyer = if email.is_empty() {
                    String::new()
                } else {
                    normalize_email(email)
                        .ok_or_else(|| "Invalid Fienta buyer email".to_string())?
                };
                let url =
                    Self::api_sale_url_inner(http, api_key, api_origin, *event_id, Some(ticket_id))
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

    async fn api_get_inner<T: for<'de> Deserialize<'de>>(
        http: &reqwest::Client,
        api_key: &str,
        api_origin: &str,
        path: &str,
    ) -> Result<T, String> {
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

    async fn api_sale_url_inner(
        http: &reqwest::Client,
        api_key: &str,
        api_origin: &str,
        event_id: i64,
        annual_ticket_id: Option<i64>,
    ) -> Result<Option<Url>, String> {
        let Some(ticket_id) = annual_ticket_id else {
            return Ok(None);
        };
        let ev_res: ApiResponse<EventDetails> =
            Self::api_get_inner(http, api_key, api_origin, &format!("/events/{event_id}")).await?;
        if ev_res.success.code != 200 || ev_res.data.id != event_id {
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
        let tt_res: ApiResponse<Vec<TicketType>> = Self::api_get_inner(
            http,
            api_key,
            api_origin,
            &format!("/events/{event_id}/ticket-types"),
        )
        .await?;
        if tt_res.success.code != 200 {
            return Err("Invalid Fienta ticket list".to_string());
        }
        let Some(ticket) = tt_res.data.into_iter().find(|t| t.id == ticket_id) else {
            return Err("Fienta ticket not found".to_string());
        };
        if ticket.event_id != event_id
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
            http,
            api_key,
            event_id,
            ticket_id,
            annual_ticket_id,
            api_origin,
        } = self
        else {
            return Ok(Vec::new());
        };
        let ev_res: ApiResponse<EventDetails> =
            Self::api_get_inner(http, api_key, api_origin, &format!("/events/{event_id}")).await?;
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
            let body: OrdersPage = Self::api_get_inner(http, api_key, api_origin, &path).await?;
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
    let payment = order.get("payment")?;
    if id <= 0
        || order.get("status")?.as_str()? != "COMPLETED"
        || order.get("event_id")?.as_i64()? != event_id
        || order.get("event")?.get("id")?.as_i64()? != event_id
        || order.get("payment_source").and_then(|v| v.as_str()) == Some("complimentary")
        || order.get("currency")?.as_str()? != CLUB_PLAN_CURRENCY
        || payment.get("currency")?.as_str()? != CLUB_PLAN_CURRENCY
        || payment.get("total")?.as_i64()? != price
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
            ("/completed_at", json!("not-rfc3339")),
            ("/id", Value::Null),
            ("/status", Value::Null),
            ("/event_id", Value::Null),
            ("/event", Value::Null),
            ("/currency", Value::Null),
            ("/payment", Value::Null),
            ("/tickets", Value::Null),
            ("/tickets/0/price", Value::Null),
            ("/tickets/0/rows", Value::Null),
            ("/tickets/0/rows/0", json!({})),
            ("/tickets/0/rows/0/ticket_type/id", Value::Null),
            ("/tickets/0/rows/0/ticket_type/qty", Value::Null),
            ("/buyer", Value::Null),
        ] {
            let mut order = valid.clone();
            *order.pointer_mut(path).unwrap() = replacement;
            assert!(
                parse_paid_order(&order, 37, 56, PAID_AT_MS, false).is_none(),
                "{path}"
            );
        }
        for missing_key in [
            "id",
            "status",
            "event_id",
            "event",
            "currency",
            "payment",
            "amount",
            "refunded_amount",
            "tickets",
            "buyer",
            "completed_at",
        ] {
            let mut order = valid.clone();
            order.as_object_mut().unwrap().remove(missing_key);
            assert!(
                parse_paid_order(&order, 37, 56, PAID_AT_MS, false).is_none(),
                "missing {missing_key}"
            );
        }
        let mut missing_nested = valid.clone();
        missing_nested["event"]
            .as_object_mut()
            .unwrap()
            .remove("id");
        assert!(parse_paid_order(&missing_nested, 37, 56, PAID_AT_MS, false).is_none());
        let mut missing_pay_cur = valid.clone();
        missing_pay_cur["payment"]
            .as_object_mut()
            .unwrap()
            .remove("currency");
        assert!(parse_paid_order(&missing_pay_cur, 37, 56, PAID_AT_MS, false).is_none());
        let mut missing_pay_total = valid.clone();
        missing_pay_total["payment"]
            .as_object_mut()
            .unwrap()
            .remove("total");
        assert!(parse_paid_order(&missing_pay_total, 37, 56, PAID_AT_MS, false).is_none());
        let mut missing_buyer_email = valid;
        missing_buyer_email["buyer"]
            .as_object_mut()
            .unwrap()
            .remove("email");
        assert!(parse_paid_order(&missing_buyer_email, 37, 56, PAID_AT_MS, false).is_none());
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

    #[tokio::test]
    async fn disabled_and_unmatched_order_branches_are_covered() {
        use super::FientaClient;
        use wiremock::{
            matchers::{method, path},
            Mock, MockServer, ResponseTemplate,
        };

        let non_api = FientaClient::Public {
            http: reqwest::Client::new(),
            event_url: "https://fienta.com/e".into(),
            ticket_id: 41,
            annual_ticket_id: None,
        };
        assert!(!non_api.plan_available().await.unwrap());

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/events/37"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": {
                    "id": 37, "organizer_id": 9, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/club", "buy_tickets_url": null
                }
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/organizers/9/orders"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "pagination": { "page": 1, "last_page": 1 },
                "orders": [{ "id": 999, "status": "CANCELLED" }]
            })))
            .mount(&server)
            .await;

        let api = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 37,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(api.fetch_orders().await.unwrap().is_empty());

        // Missing FIENTA_EVENT_URL without API key returns None
        assert!(FientaClient::from_env(&super::MemberEnv::from_map(
            std::collections::HashMap::from([("FIENTA_TICKET_TYPE_ID".into(), "56".into())])
        ))
        .is_none());

        // Invalid JSON in api_get_inner triggers response decode error mapping
        Mock::given(method("GET"))
            .and(path("/api/v1/events/38"))
            .respond_with(ResponseTemplate::new(200).set_body_string("not-json"))
            .mount(&server)
            .await;
        assert!(
            FientaClient::api_get_inner::<super::ApiResponse<super::EventDetails>>(
                &reqwest::Client::new(),
                "k",
                &server.uri(),
                "/events/38"
            )
            .await
            .is_err()
        );

        // checkout_url propagates api_sale_url errors
        Mock::given(method("GET"))
            .and(path("/api/v1/events/39"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let failing_api = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 39,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(failing_api.checkout_url("a@example.org").await.is_err());

        // Truncated HTTP body in plan_available triggers res.text() error mapping
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let trunc_addr = listener.local_addr().unwrap();
        let trunc_task = tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 512];
            let _ = sock.read(&mut buf).await;
            let _ = sock
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\n<html>",
                )
                .await;
            let _ = sock.shutdown().await;
        });
        let trunc_client = FientaClient::Public {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            event_url: format!("http://{trunc_addr}/club"),
            ticket_id: 41,
            annual_ticket_id: Some(57),
        };
        assert!(trunc_client.plan_available().await.is_err());
        let _ = trunc_task.await;

        // Exercise remaining Public & Api methods directly in --lib so coverage never depends on cross-binary merging
        assert!(!non_api.supports_orders());
        assert!(api.supports_orders());

        assert!(FientaClient::from_env(&super::MemberEnv::from_map(
            std::collections::HashMap::from([
                ("FIENTA_TICKET_TYPE_ID".into(), "56".into()),
                ("FIENTA_EVENT_URL".into(), "https://evil.example/e".into()),
            ])
        ))
        .is_none());
        let pub_cfg = FientaClient::from_env(&super::MemberEnv::from_map(
            std::collections::HashMap::from([
                ("FIENTA_TICKET_TYPE_ID".into(), "56".into()),
                ("FIENTA_ANNUAL_TICKET_TYPE_ID".into(), "57".into()),
                (
                    "FIENTA_EVENT_URL".into(),
                    "https://fienta.com/ru/club".into(),
                ),
            ]),
        ))
        .unwrap();
        assert!(!pub_cfg.supports_orders());
        let api_cfg = FientaClient::from_env(&super::MemberEnv::from_map(
            std::collections::HashMap::from([
                ("FIENTA_TICKET_TYPE_ID".into(), "56".into()),
                ("FIENTA_API_KEY".into(), "secret".into()),
                ("FIENTA_EVENT_ID".into(), "37".into()),
            ]),
        ))
        .unwrap();
        assert!(api_cfg.supports_orders());
        assert!(FientaClient::from_env(&super::MemberEnv::from_map(
            std::collections::HashMap::from([
                ("FIENTA_TICKET_TYPE_ID".into(), "56".into()),
                ("FIENTA_API_KEY".into(), "secret".into()),
            ])
        ))
        .is_none());

        assert!(non_api.checkout_url("a@example.org").await.is_err());
        Mock::given(method("GET"))
            .and(path("/public-bad"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let pub_bad = FientaClient::Public {
            http: reqwest::Client::new(),
            event_url: format!("{}/public-bad", server.uri()),
            ticket_id: 41,
            annual_ticket_id: Some(57),
        };
        assert!(pub_bad.checkout_url("a@example.org").await.is_err());

        let pub_html = r#"<form id="cart"><div id="ticket-list"><div class="ticket" data-id="57" data-price="45.00" data-currency="€" data-price-qty="1" data-not-on-sale="0" data-requires-approval="0"><select name="qty[57]"><option value="1">1</option></select></div></div></form>"#;
        Mock::given(method("GET"))
            .and(path("/public-ok"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(pub_html, "text/html"))
            .mount(&server)
            .await;
        let pub_ok = FientaClient::Public {
            http: reqwest::Client::new(),
            event_url: format!("{}/public-ok", server.uri()),
            ticket_id: 41,
            annual_ticket_id: Some(57),
        };
        assert!(pub_ok.plan_available().await.unwrap());
        let pub_url = pub_ok.checkout_url("user@example.org").await.unwrap();
        assert!(pub_url.contains("ticket=57") && pub_url.contains("step=payment"));
        Mock::given(method("GET"))
            .and(path("/public-sold"))
            .respond_with(ResponseTemplate::new(200).set_body_raw("<html/>", "text/html"))
            .mount(&server)
            .await;
        let pub_sold = FientaClient::Public {
            http: reqwest::Client::new(),
            event_url: format!("{}/public-sold", server.uri()),
            ticket_id: 41,
            annual_ticket_id: Some(57),
        };
        assert!(pub_sold.checkout_url("user@example.org").await.is_err());

        assert!(non_api.fetch_orders().await.unwrap().is_empty());

        // Api api_sale_url, checkout_url, plan_available & fetch_orders branches
        let api_no_annual = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 37,
            ticket_id: 41,
            annual_ticket_id: None,
            api_origin: server.uri(),
        };
        assert!(!api_no_annual.plan_available().await.unwrap());
        assert!(api_no_annual.checkout_url("").await.is_err());
        assert!(api.checkout_url("not-an-email").await.is_err());

        Mock::given(method("GET"))
            .and(path("/api/v1/events/37/ticket-types"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": [{
                    "id": 57,
                    "event_id": 37,
                    "price": "45.00",
                    "currency": "EUR",
                    "ticket_limit": 50,
                    "tickets_sold": 10,
                    "tickets_pending": 0,
                    "is_donation": 0,
                    "is_hidden": false,
                    "visible_code": "",
                    "visible_start_utc": null,
                    "visible_end_utc": null
                }]
            })))
            .mount(&server)
            .await;
        assert!(api.plan_available().await.unwrap());
        let api_checkout = api.checkout_url("").await.unwrap();
        assert_eq!(
            api_checkout,
            "https://fienta.com/ru/club?ticket=57&step=contacts"
        );

        // api_sale_url edge failures & inactive states
        Mock::given(method("GET"))
            .and(path("/api/v1/events/40"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": {
                    "id": 40, "organizer_id": 0, "is_published": false,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/draft"
                }
            })))
            .mount(&server)
            .await;
        let api_40 = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 40,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(!api_40.plan_available().await.unwrap());
        assert!(api_40.checkout_url("").await.is_err());
        assert!(api_40.fetch_orders().await.is_err());

        Mock::given(method("GET"))
            .and(path("/api/v1/events/41"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": {
                    "id": 41, "organizer_id": 9, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://user:pass@fienta.com/bad"
                }
            })))
            .mount(&server)
            .await;
        let api_41 = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 41,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(api_41.plan_available().await.is_err());

        Mock::given(method("GET"))
            .and(path("/api/v1/events/42"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": {
                    "id": 42, "organizer_id": 9, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/e42"
                }
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/events/42/ticket-types"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": [{
                    "id": 57,
                    "event_id": 42,
                    "price": "45.00",
                    "currency": "EUR",
                    "ticket_limit": 10,
                    "tickets_sold": 10,
                    "tickets_pending": 0,
                    "is_donation": 0,
                    "is_hidden": false,
                    "visible_code": null,
                    "visible_start_utc": null,
                    "visible_end_utc": null
                }]
            })))
            .mount(&server)
            .await;
        let api_42 = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 42,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(!api_42.plan_available().await.unwrap());

        // Event 43: invalid ticket list / missing ticket / price mismatch + order pagination
        Mock::given(method("GET"))
            .and(path("/api/v1/events/43"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": {
                    "id": 43, "organizer_id": 11, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/e43"
                }
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/events/43/ticket-types"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 400 },
                "data": []
            })))
            .mount(&server)
            .await;
        let api_43 = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 43,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(api_43.plan_available().await.is_err());

        Mock::given(method("GET"))
            .and(path("/api/v1/events/44"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": {
                    "id": 44, "organizer_id": 12, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/e44"
                }
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/events/44/ticket-types"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": []
            })))
            .mount(&server)
            .await;
        let api_44 = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 44,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(api_44.plan_available().await.is_err());

        Mock::given(method("GET"))
            .and(path("/api/v1/events/45"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": {
                    "id": 45, "organizer_id": 13, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/e45"
                }
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/events/45/ticket-types"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": [{
                    "id": 57,
                    "event_id": 45,
                    "price": "10.00",
                    "currency": "EUR",
                    "ticket_limit": null,
                    "tickets_sold": 0,
                    "tickets_pending": 0,
                    "is_donation": 0,
                    "is_hidden": false,
                    "visible_code": null,
                    "visible_start_utc": null,
                    "visible_end_utc": null
                }]
            })))
            .mount(&server)
            .await;
        let api_45 = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 45,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(api_45.plan_available().await.is_err());

        // Orders: empty page 0 & invalid page & valid matching order
        Mock::given(method("GET"))
            .and(path("/api/v1/organizers/11/orders"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "pagination": { "page": 1, "last_page": 0 },
                "orders": []
            })))
            .mount(&server)
            .await;
        assert!(api_43.fetch_orders().await.unwrap().is_empty());

        Mock::given(method("GET"))
            .and(path("/api/v1/organizers/12/orders"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 500 },
                "pagination": { "page": 1, "last_page": 1 },
                "orders": []
            })))
            .mount(&server)
            .await;
        assert!(api_44.fetch_orders().await.is_err());

        Mock::given(method("GET"))
            .and(path("/api/v1/organizers/13/orders"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "pagination": { "page": 1, "last_page": 1 },
                "orders": [{
                    "id": 777,
                    "status": "COMPLETED",
                    "event_id": 45,
                    "event": { "id": 45 },
                    "payment_source": "fienta",
                    "currency": "EUR",
                    "amount": "45.00",
                    "payment": { "currency": "EUR", "total": 4500 },
                    "refunded_amount": 0,
                    "tickets": [{ "price": 4500, "rows": [{ "ticket_type": { "id": 57, "qty": 1 } }] }],
                    "buyer": { "email": "paid@example.org" },
                    "completed_at": "2025-01-01T02:00:00+02:00"
                }]
            })))
            .mount(&server)
            .await;
        let fetched = api_45.fetch_orders().await.unwrap();
        assert_eq!(fetched.len(), 1);
        assert_eq!(fetched[0].email, "paid@example.org");

        // Cover api_sale_url_inner ticket-types fetch error (line 411)
        Mock::given(method("GET"))
            .and(path("/api/v1/events/46"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": { "code": 200 },
                "data": {
                    "id": 46,
                    "organizer_id": 9,
                    "url": "https://fienta.com/e46",
                    "buy_tickets_url": "https://fienta.com/e46",
                    "is_published": true,
                    "event_status": "scheduled",
                    "sale_status": "onSale"
                }
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/events/46/ticket-types"))
            .respond_with(ResponseTemplate::new(500))
            .expect(1)
            .mount(&server)
            .await;
        let api_46 = FientaClient::Api {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            api_key: "k".into(),
            event_id: 46,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(api_46.plan_available().await.is_err());

        // Cover public plan_available() truncated body res.text().await error
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv_task = tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 512];
            let _ = sock.read(&mut buf).await;
            let _ = sock
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\n\r\nshort")
                .await;
        });
        let pub_trunc = FientaClient::Public {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            event_url: format!("http://{addr}/trunc"),
            ticket_id: 41,
            annual_ticket_id: Some(57),
        };
        assert!(pub_trunc.plan_available().await.is_err());
        let _ = srv_task.await;

        // Cover all remaining malformed JSON ? paths in parse_paid_order
        let base_order = || {
            json!({
                "id": 900,
                "status": "COMPLETED",
                "event_id": 45,
                "event": { "id": 45 },
                "payment_source": "fienta",
                "currency": "EUR",
                "amount": "45.00",
                "payment": { "currency": "EUR", "total": 4500 },
                "refunded_amount": 0,
                "tickets": [{ "price": 4500, "rows": [{ "ticket_type": { "id": 57, "qty": 1 } }] }],
                "buyer": { "email": "ok@example.org" },
                "completed_at": "2025-01-01T02:00:00+02:00"
            })
        };
        let now_ms = 2_000_000_000_000i64;
        assert!(parse_paid_order(&base_order(), 45, 57, now_ms, true).is_some());

        let mut bad = base_order();
        bad["event"] = json!({});
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["event"] = json!({ "id": "not-int" });
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["payment"]["currency"] = json!(123);
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["payment"] = json!({ "currency": "EUR" });
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["payment"]["total"] = json!("4500");
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["tickets"][0] = json!({ "rows": [{ "ticket_type": { "id": 57, "qty": 1 } }] });
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["tickets"][0] = json!({ "price": 4500 });
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["tickets"][0]["rows"][0]["ticket_type"] = json!({ "qty": 1 });
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["tickets"][0]["rows"][0]["ticket_type"] = json!({ "id": 57 });
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["buyer"]["email"] = json!("not-an-email");
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());

        let mut bad = base_order();
        bad["buyer"]["email"] = json!(123);
        assert!(parse_paid_order(&bad, 45, 57, now_ms, true).is_none());
    }

    #[tokio::test]
    async fn api_get_inner_reports_network_and_json_decode_errors() {
        use crate::member::fienta::FientaClient;
        use wiremock::{matchers::method, Mock, MockServer, ResponseTemplate};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_port = listener.local_addr().unwrap().port();
        drop(listener);

        let unreachable_client = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: String::from("test-fixture"),
            event_id: 123,
            ticket_id: 56,
            annual_ticket_id: Some(57),
            api_origin: format!("http://127.0.0.1:{closed_port}"),
        };
        assert!(unreachable_client.fetch_orders().await.is_err());
        assert!(unreachable_client.plan_available().await.is_err());
        assert!(unreachable_client.checkout_url("a@b.ee").await.is_err());

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_string("not-valid-json"))
            .mount(&server)
            .await;

        let bad_json_client = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: String::from("test-fixture"),
            event_id: 123,
            ticket_id: 56,
            annual_ticket_id: Some(57),
            api_origin: server.uri(),
        };
        assert!(bad_json_client.fetch_orders().await.is_err());
        assert!(bad_json_client.plan_available().await.is_err());
        assert!(bad_json_client.checkout_url("a@b.ee").await.is_err());

        // Exercise generic error-mapping instantiations for ticket lists and order pages.
        let http = reqwest::Client::new();
        let closed_origin = format!("http://127.0.0.1:{closed_port}");
        assert!(
            FientaClient::api_get_inner::<super::ApiResponse<Vec<super::TicketType>>>(
                &http,
                "test-fixture",
                &closed_origin,
                "/events/123/ticket-types",
            )
            .await
            .is_err()
        );
        assert!(FientaClient::api_get_inner::<super::OrdersPage>(
            &http,
            "test-fixture",
            &closed_origin,
            "/organizers/1/orders",
        )
        .await
        .is_err());
        assert!(
            FientaClient::api_get_inner::<super::ApiResponse<Vec<super::TicketType>>>(
                &http,
                "test-fixture",
                &server.uri(),
                "/events/123/ticket-types",
            )
            .await
            .is_err()
        );
        assert!(FientaClient::api_get_inner::<super::OrdersPage>(
            &http,
            "test-fixture",
            &server.uri(),
            "/organizers/1/orders",
        )
        .await
        .is_err());

        let unreachable_public = FientaClient::Public {
            http: reqwest::Client::new(),
            event_url: format!("http://127.0.0.1:{closed_port}/gant-club"),
            ticket_id: 56,
            annual_ticket_id: Some(57),
        };
        assert!(unreachable_public.plan_available().await.is_err());

        let bad_event_server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                r#"{"success":{"code":500},"data":{"id":123,"organizer_id":1,"url":"https://fienta.com/ev","buy_tickets_url":null,"is_published":true,"event_status":"scheduled","sale_status":"onSale"}}"#,
            ))
            .mount(&bad_event_server)
            .await;
        let bad_event_client = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: String::from("test-fixture"),
            event_id: 123,
            ticket_id: 56,
            annual_ticket_id: Some(57),
            api_origin: bad_event_server.uri(),
        };
        assert_eq!(
            bad_event_client.plan_available().await.unwrap_err(),
            "Invalid Fienta event"
        );

        let bad_url_server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                r#"{"success":{"code":200},"data":{"id":123,"organizer_id":1,"url":"https://fienta.com/ev","buy_tickets_url":"://not-a-valid-url","is_published":true,"event_status":"scheduled","sale_status":"onSale"}}"#,
            ))
            .mount(&bad_url_server)
            .await;
        let bad_url_client = FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: String::from("test-fixture"),
            event_id: 123,
            ticket_id: 56,
            annual_ticket_id: Some(57),
            api_origin: bad_url_server.uri(),
        };
        assert_eq!(
            bad_url_client.plan_available().await.unwrap_err(),
            "Invalid Fienta checkout URL"
        );
    }
}
