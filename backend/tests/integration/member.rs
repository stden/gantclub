use super::*;
use gantclub_backend::member::{
    email::{MemberEmailService, SendCodeFn},
    http::{member_router, MemberService},
};
use std::sync::Arc;
use tokio::sync::mpsc;
use url::Url;

fn profile() -> Value {
    json!({
        "name": "Анна",
        "phone": "+372 555 0100",
        "email": "anna@example.org",
        "occupation": "Designer"
    })
}

fn post(action: &str, cookie: &str) -> Builder {
    Request::post(format!("/api/member/{action}"))
        .header(header::ORIGIN, "https://gantclub.ee")
        .header(header::COOKIE, cookie)
}

fn cookie(headers: &HeaderMap, key: &str) -> String {
    let prefix = format!("__Host-gant_{key}=");
    let value = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|h| h.to_str().unwrap())
        .find(|v| v.starts_with(&prefix))
        .expect("missing member cookie");
    for attr in ["HttpOnly", "Secure", "SameSite=Lax", "Path=/"] {
        assert!(value.split("; ").any(|s| s == attr), "missing {attr}");
    }
    value.split(';').next().unwrap().to_string()
}

async fn session(app: &Router, cookies: &str) -> Value {
    let req = Request::get("/api/member/session").header(header::COOKIE, cookies);
    let (headers, data) = send(app, req, Value::Null, 200).await;
    assert_eq!(headers[header::CACHE_CONTROL], "private, no-store");
    assert_eq!(headers[header::REFERRER_POLICY], "no-referrer");
    data
}

fn mailbox() -> (SendCodeFn, mpsc::UnboundedReceiver<(String, String)>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let sender: SendCodeFn = Arc::new(move |address, code| {
        tx.send((address, code)).unwrap();
        Box::pin(async { Ok(()) })
    });
    (sender, rx)
}

#[tokio::test]
async fn email_sign_in_binds_the_code_to_one_flow_and_logout_revokes_the_session() {
    let (sender, mut inbox) = mailbox();
    let env = MemberEnv::from_map(Default::default());
    let app = member_router(MemberService::new(test_pool().await, &env, Some(sender)));
    let mut form = profile();
    form["email"] = json!("Anna@Example.ORG");
    let (headers, _) = send(&app, post("email/start", ""), form, 200).await;
    let flow = cookie(&headers, "flow");
    let (address, code) = inbox.try_recv().unwrap();
    assert_eq!(address, "anna@example.org");
    assert_eq!(code.len(), 6);
    assert!(code.bytes().all(|b| b.is_ascii_digit()));
    assert_eq!(session(&app, &flow).await["codeSentTo"], address);
    send(&app, post("email/start", ""), profile(), 429).await;
    assert!(inbox.is_empty());

    let verify = json!({"code": code});
    send(&app, post("email/verify", ""), verify.clone(), 400).await;
    send(
        &app,
        post("email/verify", &flow),
        json!({"code": "invalid"}),
        400,
    )
    .await;
    let (headers, _) = send(&app, post("email/verify", &flow), verify.clone(), 200).await;
    let token = cookie(&headers, "session");
    assert_eq!(cookie(&headers, "flow"), "__Host-gant_flow=");
    send(&app, post("email/verify", &flow), verify, 400).await;
    let logged_in = session(&app, &token).await;
    assert_eq!(logged_in["profile"]["name"], "Анна");
    assert_eq!(logged_in["provisional"], false);

    let mut updated = profile();
    updated["email"] = json!("other@example.org");
    send(&app, post("profile", &token), updated.clone(), 403).await;
    updated["email"] = json!(address);
    updated["occupation"] = json!("Engineer");
    send(&app, post("profile", &token), updated, 200).await;
    let (_, refreshed) = send(&app, post("refresh", &token), json!({}), 200).await;
    assert_eq!(refreshed["profile"]["occupation"], "Engineer");
    let (headers, _) = send(&app, post("reset", &flow), json!({}), 200).await;
    assert_eq!(cookie(&headers, "flow"), "__Host-gant_flow=");
    let (headers, _) = send(&app, post("logout", &token), json!({}), 200).await;
    assert_eq!(cookie(&headers, "session"), "__Host-gant_session=");
    assert_eq!(session(&app, &token).await["profile"], Value::Null);
    send(&app, post("refresh", &token), json!({}), 401).await;

    // email/start validation paths when email service is enabled
    send(&app, post("email/start", ""), json!({"name": ""}), 400).await;
    send(&app, post("email/start", ""), json!({"email": "bad"}), 400).await;
    let (_, _) = send(
        &app,
        post("email/start", ""),
        json!({"email": "second@example.org"}),
        200,
    )
    .await;
    // application/login empty email or code
    send(
        &app,
        post("application/login", ""),
        json!({"email": "", "accessCode": ""}),
        400,
    )
    .await;
}

#[tokio::test]
async fn codes_are_consumed_once_and_expire_after_five_failed_attempts() {
    let (sender, mut inbox) = mailbox();
    let env = MemberEnv::from_map(Default::default());
    let mail = MemberEmailService::from_env(test_pool().await, &env, Some(sender)).unwrap();
    mail.start("a@example.org", "first").await.unwrap();
    let (email, code) = inbox.try_recv().unwrap();
    assert_eq!(mail.verify("first", &code).await.unwrap(), Some(email));
    assert_eq!(mail.verify("first", &code).await.unwrap(), None);

    mail.start("b@example.org", "second").await.unwrap();
    let (_, code) = inbox.try_recv().unwrap();
    for _ in 0..5 {
        assert_eq!(mail.verify("second", "invalid").await.unwrap(), None);
    }
    assert_eq!(mail.verify("second", &code).await.unwrap(), None);
}

#[tokio::test]
async fn application_login_rotates_the_session_and_preserves_profile_edits() {
    let (app, _dir) = app().await;
    let (_, applied) = send(&app, post("apply", ""), profile(), 200).await;
    let (_, duplicate) = send(&app, post("apply", ""), profile(), 200).await;
    assert_eq!(duplicate["accessCode"], Value::Null);
    let mut login = json!({"email": "anna@example.org", "accessCode": "incorrect"});
    send(&app, post("application/login", ""), login.clone(), 401).await;
    login["accessCode"] = applied["accessCode"].clone();
    let (headers, _) = send(&app, post("application/login", ""), login.clone(), 200).await;
    let first = cookie(&headers, "session");
    assert_eq!(session(&app, &first).await["provisional"], true);
    let mut edited = profile();
    edited["name"] = json!("Anna");
    send(&app, post("profile", &first), edited, 200).await;

    let (headers, _) = send(&app, post("application/login", ""), login, 200).await;
    let next = cookie(&headers, "session");
    assert_ne!(first, next);
    assert_eq!(session(&app, &next).await["profile"]["name"], "Anna");
    send(&app, post("profile", &first), profile(), 401).await;
    send(&app, post("refresh", &next), json!({}), 401).await;
}

fn google_env() -> MemberEnv {
    MemberEnv::from_map(std::collections::HashMap::from([
        ("MEMBER_ORIGIN".into(), "https://gantclub.ee/".into()),
        ("GOOGLE_CLIENT_ID".into(), "fixture".into()),
        ("GOOGLE_CLIENT_SECRET".into(), "secret".into()),
        ("TELEGRAM_CLIENT_ID".into(), "incomplete".into()),
    ]))
}

#[tokio::test]
async fn google_does_not_redirect_when_the_flow_cannot_be_saved() {
    let pool = test_pool().await;
    let app = member_router(MemberService::new(pool.clone(), &google_env(), None));
    sqlx::query("DROP TABLE pg_temp.flows")
        .execute(&pool)
        .await
        .unwrap();
    let (headers, reply) = send(&app, post("auth/google", ""), json!({}), 503).await;
    assert!(!headers.contains_key(header::SET_COOKIE));
    assert!(reply.get("url").is_none());
}

#[tokio::test]
async fn oauth_cancellation_requires_the_matching_provider_and_state_and_consumes_the_flow() {
    let app = member_router(MemberService::new(test_pool().await, &google_env(), None));
    assert_eq!(session(&app, "").await["providers"], json!(["google"]));
    send(&app, post("auth/telegram", ""), json!({}), 503).await;
    let (headers, started) = send(&app, post("auth/google", ""), json!({}), 200).await;
    let flow = cookie(&headers, "flow");
    let url = Url::parse(started["url"].as_str().unwrap()).unwrap();
    assert_eq!(url.host_str(), Some("accounts.google.com"));
    let params: std::collections::HashMap<_, _> = url.query_pairs().collect();
    assert_eq!(
        params["redirect_uri"],
        "https://gantclub.ee/api/member/auth/google/callback"
    );
    assert_eq!(params["code_challenge_method"], "S256");
    assert!(!params["code_challenge"].is_empty());
    assert!(!params["nonce"].is_empty());
    assert!(!params.contains_key("client_secret"));

    let state = params["state"].as_ref();
    for (provider, returned_state, outcome) in [
        ("facebook", state, "failed"),
        ("google", "mismatch", "failed"),
        ("google", state, "cancel"),
        ("google", state, "failed"),
    ] {
        let callback = format!(
            "/api/member/auth/{provider}/callback?state={returned_state}&error=access_denied"
        );
        let request = Request::get(callback)
            .header(header::COOKIE, &flow)
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), 303);
        assert_eq!(
            response.headers()[header::LOCATION],
            format!("/account/?auth={outcome}")
        );
        assert!(!response.headers().contains_key(header::SET_COOKIE));
    }
}

#[tokio::test]
async fn invalid_member_requests_are_rejected_before_an_application_is_created() {
    let (app, _root) = app().await;
    send(&app, Request::post("/api/member/apply"), profile(), 403).await;
    send(&app, post("apply", ""), json!([]), 400).await;
    send(
        &app,
        post("apply", ""),
        json!({"name":"x".repeat(16 * 1024)}),
        413,
    )
    .await;
    for (field, invalid) in [
        ("name", ""),
        ("name", "a\nb"),
        ("phone", "1234"),
        ("email", "a..b@example.org"),
        ("email", "a@example..org"),
        ("telegram", "@ab"),
        ("social", "https://user@example.org"),
    ] {
        let mut bad = profile();
        bad[field] = json!(invalid);
        let (_, reply) = send(&app, post("apply", ""), bad, 400).await;
        assert!(reply["error"].is_string(), "{field}");
    }
    let (_, applied) = send(&app, post("apply", ""), profile(), 200).await;
    assert!(applied["accessCode"].is_string());

    // Unauthenticated profile, checkout (503 when billing unconfigured), email/start invalid
    send(&app, post("profile", ""), profile(), 401).await;
    send(&app, post("checkout", ""), json!({}), 503).await;
    send(&app, post("email/start", ""), json!({"email": "bad"}), 503).await;
    send(
        &app,
        post("email/start", ""),
        json!({"email": "a@example.org"}),
        503,
    )
    .await;

    // OAuth callback without cookie / without code
    let resp = app
        .clone()
        .oneshot(
            Request::get("/api/member/auth/google/callback")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), 303);
}

#[tokio::test]
async fn unavailable_email_transport_returns_retryable_status_without_session() {
    let pool = test_pool().await;
    let env = MemberEnv::from_map(Default::default());
    let sender: SendCodeFn = Arc::new(|_, _| Box::pin(async { Err("fixture unavailable".into()) }));
    let app = member_router(MemberService::new(pool.clone(), &env, Some(sender)));
    let (headers, reply) = send(
        &app,
        post("email/start", ""),
        json!({"email": "person@example.org"}),
        503,
    )
    .await;
    assert!(headers.get(header::SET_COOKIE).is_none());
    assert_eq!(
        reply["error"],
        "Не удалось отправить код. Попробуйте позже."
    );
    let hashes: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM member_email_codes WHERE code_hash IS NOT NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(hashes, 0);
    assert!(session(&app, "").await["profile"].is_null());
}

#[tokio::test]
async fn corrupted_fixture_and_closed_database_return_generic_member_errors() {
    let pool = test_pool().await;
    let env = MemberEnv::from_map(Default::default());
    let app = member_router(MemberService::new(pool.clone(), &env, None));
    let (_, applied) = send(&app, post("apply", ""), profile(), 200).await;
    let (headers, _) = send(
        &app,
        post("application/login", ""),
        json!({"email": "anna@example.org", "accessCode": applied["accessCode"]}),
        200,
    )
    .await;
    let token = cookie(&headers, "session");
    assert_eq!(session(&app, &token).await["provisional"], true);

    // Only the isolated temporary table in this test contains this malformed fixture.
    sqlx::query("UPDATE applications SET profile = $1 WHERE email = 'anna@example.org'")
        .bind(json!({"invalid": true}))
        .execute(&pool)
        .await
        .unwrap();
    let expected_error = "Сервис временно недоступен. Попробуйте позже.";
    let (_, failed) = send(
        &app,
        Request::get("/api/member/session").header(header::COOKIE, &token),
        Value::Null,
        503,
    )
    .await;
    assert_eq!(failed["error"], expected_error);
    let (_, failed) = send(&app, post("profile", &token), profile(), 503).await;
    assert_eq!(failed["error"], expected_error);

    pool.close().await;
    let (_, failed) = send(
        &app,
        Request::get("/api/member/session").header(header::COOKIE, &token),
        Value::Null,
        503,
    )
    .await;
    assert_eq!(failed["error"], expected_error);
    let (_, failed) = send(&app, post("profile", &token), profile(), 503).await;
    assert_eq!(failed["error"], expected_error);
    let (_, failed) = send(&app, post("apply", ""), profile(), 503).await;
    assert_eq!(failed["error"], expected_error);
}

#[tokio::test]
async fn invalid_member_inputs_do_not_create_records() {
    use gantclub_backend::member::email::EmailError;
    use gantclub_backend::member::store::{profile_from, MemberStore};

    assert_eq!(
        profile_from(&json!([]), None).unwrap_err().status_code(),
        400
    );
    let pool = test_pool().await;
    let (sender, inbox) = mailbox();
    let env = MemberEnv::from_map(Default::default());
    let mail = MemberEmailService::from_env(pool.clone(), &env, Some(sender)).unwrap();
    assert!(matches!(
        mail.start("person@example.org", "").await,
        Err(EmailError::InvalidRequest)
    ));
    assert!(inbox.is_empty());

    let store = MemberStore::new(pool);
    let details = profile_from(&profile(), None).unwrap();
    assert_eq!(
        store
            .update_application("not-an-existing-session", &details)
            .await
            .unwrap_err()
            .status_code(),
        401
    );
    assert_eq!(store.list(1).await.unwrap().total, 0);
}
