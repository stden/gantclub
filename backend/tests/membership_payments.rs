use gantclub_backend::{
    config::{parse_env_content, MemberEnv},
    member::{access::MemberAccess, fienta::FientaClient},
};
use wiremock::{
    matchers::{method, path},
    Mock, MockServer, ResponseTemplate,
};

const TICKET: &str = r#"<div class="ticket" data-id="56" data-price="25.00"
    data-currency="€" data-price-qty="1" data-not-on-sale="0" data-requires-approval="0">
    <select name="qty[56]"><option value="1">1</option></select>
</div>"#;

fn public_client(server: &MockServer) -> FientaClient {
    FientaClient::Public {
        http: reqwest::Client::builder().no_proxy().build().unwrap(),
        event_url: format!("{}/club", server.uri()),
        ticket_id: 56,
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
            "{}/club?ticket=56&step=payment&email=member%2Btest%40example.org",
            server.uri()
        )
    );
    assert_eq!(
        access.checkout("", false).await.unwrap(),
        format!("{}/club?ticket=56&step=contacts", server.uri())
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
        TICKET.replace("56", "561"),
        TICKET.replace("25.00", "25.01"),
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
    ticket_page(&TICKET.replace("25.00", "45.00"))
        .mount(&server)
        .await;
    assert_eq!(
        access.checkout("", false).await.unwrap_err().status_code(),
        503
    );
}
