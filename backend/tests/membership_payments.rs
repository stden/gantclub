use gantclub_backend::{
    config::{parse_env_content, MemberEnv},
    member::{
        access::{MemberAccess, SubscriptionState},
        fienta::FientaClient,
    },
};
use wiremock::{
    matchers::{method, path},
    Mock, MockServer, ResponseTemplate,
};

const TICKET: &str = r#"<div class="ticket" data-id="57" data-price="45.00"
    data-currency="€" data-price-qty="1" data-not-on-sale="0" data-requires-approval="0">
    <select name="qty[57]"><option value="1">1</option></select>
</div>"#;

fn public_client(server: &MockServer) -> FientaClient {
    FientaClient::Public {
        http: reqwest::Client::builder().no_proxy().build().unwrap(),
        event_url: format!("{}/club", server.uri()),
        ticket_id: 56,
        annual_ticket_id: Some(57),
    }
}

fn ticket_page(tickets: &str) -> Mock {
    let html = format!(r#"<form id="cart"><div id="ticket-list">{tickets}</div></form>"#);
    Mock::given(method("GET"))
        .and(path("/club"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(html, "text/html"))
}

#[test]
fn configured_checkout_requires_an_exact_event_url_and_positive_ids() {
    let client = |env: &str| FientaClient::from_env(&MemberEnv::from_map(parse_env_content(env)));
    let public = |url: &str| client(&format!("FIENTA_EVENT_URL={url}\nFIENTA_TICKET_TYPE_ID=56"));
    assert!(!public("https://fienta.com/ru/club")
        .unwrap()
        .supports_orders());
    for url in [
        "http://fienta.com/club",
        "https://fienta.com.example.org/club",
        "https://user@fienta.com/club",
        "https://fienta.com/club?ticket=99",
        "https://fienta.com/club/extra",
    ] {
        assert!(public(url).is_none(), "{url}");
    }
    let api = |event: &str, ticket: &str| {
        client(&format!(
            "FIENTA_API_KEY=fixture\nFIENTA_EVENT_ID={event}\nFIENTA_TICKET_TYPE_ID={ticket}"
        ))
    };
    assert!(api("37", "56").unwrap().supports_orders());
    assert!(api("", "56").is_none());
    for id in ["0", "-1", "056", "1e3", "9223372036854775808"] {
        assert!(api("37", id).is_none(), "{id}");
        assert!(api(id, "56").is_none(), "{id}");
    }
}

#[tokio::test]
async fn existing_ticket_is_not_implicitly_annual() {
    for env in [
        "FIENTA_EVENT_URL=https://fienta.com/ru/club\nFIENTA_TICKET_TYPE_ID=56",
        "FIENTA_EVENT_URL=https://fienta.com/ru/club\nFIENTA_TICKET_TYPE_ID=56\nFIENTA_ANNUAL_TICKET_TYPE_ID=56",
        "FIENTA_EVENT_URL=https://fienta.com/ru/club\nFIENTA_TICKET_TYPE_ID=56\nFIENTA_ANNUAL_TICKET_TYPE_ID=invalid",
    ] {
        let client = FientaClient::from_env(&MemberEnv::from_map(parse_env_content(env))).unwrap();
        assert!(!client.plan_available().await.unwrap());
        assert!(client.checkout_url("").await.is_err());
    }
}

#[tokio::test]
async fn public_status_is_shared_but_each_checkout_rechecks_the_ticket_without_sending_email() {
    let server = MockServer::start().await;
    ticket_page(TICKET).expect(3).mount(&server).await;
    let access = MemberAccess::new(Some(public_client(&server)));
    let buyer = "member+test@example.org";
    let status = access.status(Some(buyer), true).await;
    assert!(status.billing_enabled);
    assert!(!status.billing_error && !status.billing_sync);
    assert!(status.subscription.is_none());
    assert!(access.clone().plan_available().await.unwrap());
    assert_eq!(
        access.checkout(buyer, true).await.unwrap(),
        format!(
            "{}/club?ticket=57&step=payment&email=member%2Btest%40example.org",
            server.uri()
        )
    );
    assert_eq!(
        access.checkout("", false).await.unwrap(),
        format!("{}/club?ticket=57&step=contacts", server.uri())
    );
    for request in server.received_requests().await.unwrap() {
        assert!(request.url.query().is_none());
        assert!(request.body.is_empty());
    }
}

#[tokio::test]
async fn ambiguous_mispriced_or_restricted_tickets_are_unavailable() {
    let server = MockServer::start().await;
    let client = public_client(&server);
    for html in [
        TICKET.repeat(2),
        TICKET.replace("57", "571"),
        TICKET.replace("45.00", "45.01"),
        TICKET.replace('€', "$"),
        TICKET.replace("price-qty=\"1\"", "price-qty=\"2\""),
        TICKET.replace("not-on-sale=\"0\"", "not-on-sale=\"1\""),
        TICKET.replace("requires-approval=\"0\"", "requires-approval=\"1\""),
        TICKET.replace("value=\"1\"", "value=\"2\""),
        TICKET.replace("<select", "<select disabled"),
        TICKET.replace("class=\"ticket\"", "class=\"ticket sold-out\""),
        format!("<div data-ticket-type-hiding-requirements=\"[12]\">{TICKET}</div>"),
    ] {
        let _page = ticket_page(&html).mount_as_scoped(&server).await;
        assert!(!client.plan_available().await.unwrap(), "{html}");
    }
}

#[tokio::test]
async fn missing_or_unavailable_plans_disable_checkout_without_reporting_a_service_error() {
    let server = MockServer::start().await;
    ticket_page("").expect(1).mount(&server).await;
    for client in [None, Some(public_client(&server))] {
        let access = MemberAccess::new(client);
        let status = access.status(Some("member@example.org"), false).await;
        assert!(!status.billing_enabled && !status.billing_error);
        assert_eq!(
            access.checkout("", false).await.unwrap_err().status_code(),
            503
        );
    }
}

#[tokio::test]
async fn errors_are_retried_and_a_cached_plan_cannot_authorize_a_changed_price() {
    let server = MockServer::start().await;
    let access = MemberAccess::new(Some(public_client(&server)));
    {
        let _failure = Mock::given(path("/club"))
            .respond_with(ResponseTemplate::new(503))
            .mount_as_scoped(&server)
            .await;
        let status = access.status(None, false).await;
        assert!(status.billing_error && !status.billing_enabled);
    }
    {
        let _available = ticket_page(TICKET).mount_as_scoped(&server).await;
        assert!(access.plan_available().await.unwrap());
    }
    ticket_page(&TICKET.replace("45.00", "20.00"))
        .mount(&server)
        .await;
    assert_eq!(
        access.checkout("", false).await.unwrap_err().status_code(),
        503
    );
}

#[tokio::test]
async fn organizer_api_fetches_tickets_orders_and_enforces_renewal_window() {
    use serde_json::json;

    let server = MockServer::start().await;
    let api_client = |event_id, ticket_id| FientaClient::Api {
        http: reqwest::Client::builder().no_proxy().build().unwrap(),
        api_key: "test-api-key".into(),
        event_id,
        ticket_id,
        annual_ticket_id: Some(57),
        api_origin: server.uri(),
    };
    let client = api_client(37, 56);
    assert!(client.supports_orders());
    assert!(
        FientaClient::from_env(&MemberEnv::from_map(parse_env_content(
            "FIENTA_EVENT_ID=37\nFIENTA_TICKET_TYPE_ID=56\nFIENTA_API_KEY=secret"
        )))
        .unwrap()
        .supports_orders()
    );

    // Event details + ticket types + 2-page orders
    let recent_iso = chrono::Utc::now().to_rfc3339();
    let old_iso = (chrono::Utc::now() - chrono::Duration::days(400)).to_rfc3339();
    let expiring_iso = (chrono::Utc::now() - chrono::Duration::days(180)).to_rfc3339();
    {
        let _ev = Mock::given(method("GET"))
            .and(path("/api/v1/events/37"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "data": {
                    "id": 37, "organizer_id": 9, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/club",
                    "buy_tickets_url": "https://fienta.com/ru/club"
                }
            })))
            .mount_as_scoped(&server)
            .await;
        let _tt = Mock::given(method("GET"))
            .and(path("/api/v1/events/37/ticket-types"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "data": [{
                    "id": 57, "event_id": 37, "currency": "EUR", "price": "45.00",
                    "is_donation": 0, "ticket_limit": 100, "tickets_sold": 1, "tickets_pending": 0,
                    "is_hidden": false, "visible_code": null,
                    "visible_start_utc": null, "visible_end_utc": null
                }]
            })))
            .mount_as_scoped(&server)
            .await;
        let _p1 = Mock::given(method("GET"))
            .and(path("/api/v1/organizers/9/orders"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "pagination": {"page": 1, "last_page": 1},
                "orders": [
                    {
                        "id": 1, "status": "COMPLETED", "event_id": 37, "event": {"id": 37},
                        "payment_source": "fienta", "currency": "EUR", "amount": "20.00",
                        "payment": {"currency": "EUR", "total": 2000}, "refunded_amount": 0,
                        "tickets": [{"price": 2000, "rows": [{"ticket_type": {"id": 56, "qty": 1}}]}],
                        "buyer": {"email": "active@example.org"}, "completed_at": recent_iso
                    },
                    {
                        "id": 2, "status": "COMPLETED", "event_id": 37, "event": {"id": 37},
                        "payment_source": "fienta", "currency": "EUR", "amount": "20.00",
                        "payment": {"currency": "EUR", "total": 2000}, "refunded_amount": 0,
                        "tickets": [{"price": 2000, "rows": [{"ticket_type": {"id": 56, "qty": 1}}]}],
                        "buyer": {"email": "expired@example.org"}, "completed_at": old_iso
                    },
                    {
                        "id": 3, "status": "COMPLETED", "event_id": 37, "event": {"id": 37},
                        "payment_source": "fienta", "currency": "EUR", "amount": "20.00",
                        "payment": {"currency": "EUR", "total": 2000}, "refunded_amount": 0,
                        "tickets": [{"price": 2000, "rows": [{"ticket_type": {"id": 56, "qty": 1}}]}],
                        "buyer": {"email": "soon@example.org"}, "completed_at": expiring_iso
                    },
                    {
                        "id": 4, "status": "COMPLETED", "event_id": 37, "event": {"id": 37},
                        "payment_source": "fienta", "currency": "EUR", "amount": "45.00",
                        "payment": {"currency": "EUR", "total": 4500}, "refunded_amount": 0,
                        "tickets": [{"price": 4500, "rows": [{"ticket_type": {"id": 57, "qty": 1}}]}],
                        "buyer": {"email": "annual@example.org"}, "completed_at": recent_iso
                    },
                    {
                        "id": 5, "status": "CANCELLED", "event_id": 37
                    }
                ]
            })))
            .mount_as_scoped(&server)
            .await;

        let access = MemberAccess::new(Some(client.clone()));
        let api_no_annual = FientaClient::Api {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            api_key: "test-api-key".into(),
            event_id: 37,
            ticket_id: 56,
            annual_ticket_id: None,
            api_origin: server.uri(),
        };
        assert!(!api_no_annual.plan_available().await.unwrap());
        let active = access.status(Some("active@example.org"), false).await;
        assert!(active.billing_enabled && active.billing_sync && !active.billing_error);
        assert_eq!(
            active.subscription.as_ref().unwrap().status,
            SubscriptionState::Active
        );
        assert!(!active.subscription.as_ref().unwrap().can_renew);
        assert_eq!(
            access
                .checkout("active@example.org", true)
                .await
                .unwrap_err()
                .status_code(),
            409
        );
        // Cached sync_orders hits cache cleanly
        assert!(access.sync_orders(false).await);
        assert_eq!(
            access.subscription("expired@example.org").unwrap().status,
            SubscriptionState::Expired
        );
        assert!(access.subscription("soon@example.org").unwrap().can_renew);
        assert!(
            access
                .subscription("annual@example.org")
                .unwrap()
                .period_end
                > active.subscription.as_ref().unwrap().period_end
        );
        let url = access.checkout("expired@example.org", true).await.unwrap();
        assert!(url.contains("ticket=57") && url.contains("email=expired%40example.org"));
        assert!(client.checkout_url("bad-email").await.is_err());
        assert!(client
            .checkout_url("")
            .await
            .unwrap()
            .contains("step=contacts"));
    }

    // Empty orders page + unpublished event + error statuses
    {
        let _ev = Mock::given(method("GET"))
            .and(path("/api/v1/events/37"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "data": {
                    "id": 37, "organizer_id": 9, "is_published": false,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/club"
                }
            })))
            .mount_as_scoped(&server)
            .await;
        let _p1 = Mock::given(method("GET"))
            .and(path("/api/v1/organizers/9/orders"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "pagination": {"page": 1, "last_page": 0},
                "orders": []
            })))
            .mount_as_scoped(&server)
            .await;
        assert!(!client.plan_available().await.unwrap());
        assert!(client.fetch_orders().await.unwrap().is_empty());
        assert!(client.checkout_url("a@example.org").await.is_err());
    }

    // API failure path sets billing_error
    {
        let _ev = Mock::given(method("GET"))
            .and(path("/api/v1/events/37"))
            .respond_with(ResponseTemplate::new(500))
            .mount_as_scoped(&server)
            .await;
        let access = MemberAccess::new(Some(client));
        let status = access.status(Some("a@example.org"), false).await;
        assert!(status.billing_error);
        assert_eq!(
            access
                .checkout("a@example.org", true)
                .await
                .unwrap_err()
                .status_code(),
            503
        );
    }

    // MemberAccess with None client
    let none_access = MemberAccess::new(None);
    assert!(none_access.sync_orders(true).await);
    assert_eq!(
        none_access
            .checkout("a@example.org", true)
            .await
            .unwrap_err()
            .status_code(),
        503
    );

    // Additional API mismatch & error guards
    let c = api_client(37, 56);
    // Event success.code != 200
    {
        let _ev = Mock::given(method("GET"))
            .and(path("/api/v1/events/37"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 500},
                "data": {
                    "id": 37, "organizer_id": 9, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/club"
                }
            })))
            .mount_as_scoped(&server)
            .await;
        assert!(c.plan_available().await.is_err());
        assert!(c.fetch_orders().await.is_err());
    }
    // Untrusted buy_tickets_url origin
    {
        let _ev = Mock::given(method("GET"))
            .and(path("/api/v1/events/37"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "data": {
                    "id": 37, "organizer_id": 9, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://evil.example/club"
                }
            })))
            .mount_as_scoped(&server)
            .await;
        assert!(c.plan_available().await.is_err());
    }
    // Ticket hidden / sold-out / VIP code / future start / past end / wrong price / missing
    let future_iso = (chrono::Utc::now() + chrono::Duration::days(10)).to_rfc3339();
    let past_iso = (chrono::Utc::now() - chrono::Duration::days(10)).to_rfc3339();
    {
        let _ev = Mock::given(method("GET"))
            .and(path("/api/v1/events/37"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "data": {
                    "id": 37, "organizer_id": 9, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/club"
                }
            })))
            .mount_as_scoped(&server)
            .await;
        let base_ticket = json!({
            "id": 57, "event_id": 37, "currency": "EUR", "price": "45.00",
            "is_donation": 0, "ticket_limit": 10, "tickets_sold": 0, "tickets_pending": 0,
            "is_hidden": false, "visible_code": null,
            "visible_start_utc": null, "visible_end_utc": null
        });
        let ticket_response = |ticket: &serde_json::Value| {
            Mock::given(method("GET"))
                .and(path("/api/v1/events/37/ticket-types"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "success": {"code": 200}, "data": [ticket]
                })))
        };
        for (limit, sold, pending, available) in [
            (Some(10), 7, 2, true),
            (Some(10), 7, 3, false),
            (Some(i64::MAX), i64::MAX - 2, 1, true),
            (Some(i64::MAX), i64::MAX, 1, false),
            (None, i64::MAX, 1, true),
            (Some(10), 10, -1, false),
            (None, -1, 0, false),
        ] {
            let mut ticket = base_ticket.clone();
            ticket["ticket_limit"] = json!(limit);
            ticket["tickets_sold"] = json!(sold);
            ticket["tickets_pending"] = json!(pending);
            let _tt = ticket_response(&ticket).mount_as_scoped(&server).await;
            assert_eq!(c.plan_available().await.unwrap(), available, "{ticket}");
        }
        for (field, val, expect_err) in [
            ("is_hidden", json!(true), false),
            ("visible_code", json!("VIP"), false),
            ("ticket_limit", json!(0), false),
            ("visible_start_utc", json!(future_iso), false),
            ("visible_end_utc", json!(past_iso), false),
            ("currency", json!("USD"), true),
            ("price", json!("30.00"), true),
            ("is_donation", json!(1), true),
            ("id", json!(999), true),
        ] {
            let mut t = base_ticket.clone();
            t[field] = val;
            let _tt = ticket_response(&t).mount_as_scoped(&server).await;
            let res = c.plan_available().await;
            if expect_err {
                assert!(res.is_err(), "{field}");
            } else {
                assert!(!res.unwrap(), "{field}");
            }
        }
        // Orders invalid pagination (last_page < page) & success.code != 200
        let _bad_page = Mock::given(method("GET"))
            .and(path("/api/v1/organizers/9/orders"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "pagination": {"page": 1, "last_page": 0},
                "orders": [{}]
            })))
            .mount_as_scoped(&server)
            .await;
        assert!(c.fetch_orders().await.is_err());
    }
    {
        let _ev = Mock::given(method("GET"))
            .and(path("/api/v1/events/37"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "data": {
                    "id": 37, "organizer_id": 9, "is_published": true,
                    "event_status": "scheduled", "sale_status": "onSale",
                    "url": "https://fienta.com/ru/club"
                }
            })))
            .mount_as_scoped(&server)
            .await;
        let _bad_code = Mock::given(method("GET"))
            .and(path("/api/v1/organizers/9/orders"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 500},
                "pagination": {"page": 1, "last_page": 1},
                "orders": []
            })))
            .mount_as_scoped(&server)
            .await;
        assert!(c.fetch_orders().await.is_err());
    }
}

#[tokio::test]
async fn verified_checkout_refuses_to_continue_if_order_service_is_unavailable() {
    use serde_json::json;

    let server = MockServer::start().await;
    let client = FientaClient::Api {
        http: reqwest::Client::builder().no_proxy().build().unwrap(),
        api_key: "fixture".into(),
        event_id: 37,
        ticket_id: 56,
        annual_ticket_id: Some(57),
        api_origin: server.uri(),
    };
    Mock::given(method("GET"))
        .and(path("/api/v1/events/37"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "success": {"code": 200},
            "data": {
                "id": 37, "organizer_id": 9, "is_published": true,
                "event_status": "scheduled", "sale_status": "onSale",
                "url": "https://fienta.com/ru/club",
                "buy_tickets_url": "https://fienta.com/ru/club"
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/events/37/ticket-types"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": {"code": 200},
            "data": [{
                "id": 57, "event_id": 37, "currency": "EUR", "price": "45.00",
                "is_donation": 0, "ticket_limit": 100, "tickets_sold": 1, "tickets_pending": 0,
                "is_hidden": false, "visible_code": null,
                "visible_start_utc": null, "visible_end_utc": null
            }]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/organizers/9/orders"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    let access = MemberAccess::new(Some(client));
    assert!(access.plan_available().await.unwrap());
    let err = access
        .checkout("fixture@example.org", true)
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 503);
    assert_eq!(
        err.public_message(),
        "Не удалось проверить предыдущую оплату. Попробуйте позже."
    );
}

#[tokio::test]
async fn public_ticket_source_cannot_return_orders() {
    let server = MockServer::start().await;
    let client = public_client(&server);
    assert!(!client.supports_orders());
    assert!(client.fetch_orders().await.unwrap().is_empty());
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn fienta_payment_url_and_error_branches_are_covered() {
    assert_eq!(
        gantclub_backend::member::fienta::fienta_payment_url("not-a-url", 42, "a@b.ee"),
        "not-a-url"
    );

    let server = MockServer::start().await;
    let dead_public = FientaClient::Public {
        http: reqwest::Client::new(),
        event_url: "http://127.0.0.1:1/event".into(),
        ticket_id: 1,
        annual_ticket_id: Some(2),
    };
    assert!(dead_public.plan_available().await.is_err());
    assert!(dead_public.checkout_url("a@b.ee").await.is_err());

    let no_annual_api = FientaClient::Api {
        http: reqwest::Client::new(),
        api_key: "k".into(),
        event_id: 37,
        ticket_id: 41,
        annual_ticket_id: None,
        api_origin: server.uri(),
    };
    assert!(!no_annual_api.plan_available().await.unwrap());
    assert!(no_annual_api.checkout_url("a@b.ee").await.is_err());

    let dead_api = FientaClient::Api {
        http: reqwest::Client::new(),
        api_key: "k".into(),
        event_id: 37,
        ticket_id: 41,
        annual_ticket_id: Some(57),
        api_origin: "http://127.0.0.1:1".into(),
    };
    assert!(dead_api.plan_available().await.is_err());

    // Invalid ticket list success code != 200
    Mock::given(method("GET"))
        .and(path("/api/v1/events/37"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "success": {"code": 200},
            "data": {
                "id": 37, "organizer_id": 9, "is_published": true,
                "event_status": "scheduled", "sale_status": "onSale",
                "url": "https://fienta.com/ru/club",
                "buy_tickets_url": "https://fienta.com/ru/club"
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/events/37/ticket-types"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "success": {"code": 500},
            "data": []
        })))
        .mount(&server)
        .await;
    let bad_tt_api = FientaClient::Api {
        http: reqwest::Client::new(),
        api_key: "k".into(),
        event_id: 37,
        ticket_id: 41,
        annual_ticket_id: Some(57),
        api_origin: server.uri(),
    };
    assert!(bad_tt_api.plan_available().await.is_err());

    // Invalid buy_tickets_url in event response
    let bad_url_srv = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/events/37"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "success": {"code": 200},
            "data": {
                "id": 37, "organizer_id": 9, "is_published": true,
                "event_status": "scheduled", "sale_status": "onSale",
                "url": "https://fienta.com/ru/club",
                "buy_tickets_url": "not-a-url"
            }
        })))
        .mount(&bad_url_srv)
        .await;
    let bad_url_api = FientaClient::Api {
        http: reqwest::Client::new(),
        api_key: "k".into(),
        event_id: 37,
        ticket_id: 41,
        annual_ticket_id: Some(57),
        api_origin: bad_url_srv.uri(),
    };
    assert!(bad_url_api.plan_available().await.is_err());

    // Cover api_sale_url_inner ticket-types HTTP 500 error in integration crate
    let tt_err_srv = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/events/37"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "success": {"code": 200},
            "data": {
                "id": 37, "organizer_id": 9, "is_published": true,
                "event_status": "scheduled", "sale_status": "onSale",
                "url": "https://fienta.com/ru/club",
                "buy_tickets_url": "https://fienta.com/ru/club"
            }
        })))
        .mount(&tt_err_srv)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/events/37/ticket-types"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&tt_err_srv)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/organizers/9/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "success": {"code": 200},
            "pagination": {"page": 1, "last_page": 1},
            "orders": [
                {
                    "id": 1001, "status": "COMPLETED", "event_id": 37, "event": {"id": "not-int"},
                    "currency": "EUR", "amount": "45.00", "refunded_amount": 0,
                    "payment": {"currency": "EUR", "total": 4500},
                    "tickets": [{"price": 4500, "rows": [{"ticket_type": {"id": 57, "qty": 1}}]}],
                    "buyer": {"email": "ok@example.org"},
                    "completed_at": "2025-01-01T02:00:00+02:00"
                },
                {
                    "id": 1002, "status": "COMPLETED", "event_id": 37, "event": {"id": 37},
                    "currency": "EUR", "amount": "45.00", "refunded_amount": 0,
                    "payment": {"currency": "EUR"},
                    "tickets": [{"price": 4500, "rows": [{"ticket_type": {"id": 57, "qty": 1}}]}],
                    "buyer": {"email": "ok@example.org"},
                    "completed_at": "2025-01-01T02:00:00+02:00"
                },
                {
                    "id": 1003, "status": "COMPLETED", "event_id": 37, "event": {"id": 37},
                    "currency": "EUR", "amount": "45.00", "refunded_amount": 0,
                    "payment": {"currency": "EUR", "total": 4500},
                    "tickets": [{"price": 4500, "rows": [{"ticket_type": {"id": 57, "qty": 1}}]}],
                    "buyer": {"email": 123},
                    "completed_at": "2025-01-01T02:00:00+02:00"
                }
            ]
        })))
        .mount(&tt_err_srv)
        .await;
    let tt_err_api = FientaClient::Api {
        http: reqwest::Client::new(),
        api_key: "k".into(),
        event_id: 37,
        ticket_id: 41,
        annual_ticket_id: Some(57),
        api_origin: tt_err_srv.uri(),
    };
    assert!(tt_err_api.plan_available().await.is_err());
    assert!(tt_err_api.fetch_orders().await.unwrap().is_empty());

    // Cover public plan_available() truncated body res.text().await error in integration crate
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
        http: reqwest::Client::new(),
        event_url: format!("http://{addr}/trunc"),
        ticket_id: 41,
        annual_ticket_id: Some(57),
    };
    assert!(pub_trunc.plan_available().await.is_err());
    let _ = srv_task.await;
}
