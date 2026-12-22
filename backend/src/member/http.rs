//! Axum HTTP router for `/api/member/*` endpoints.

use std::{collections::HashMap, sync::Arc, time::Duration};

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use dara_rate_limit::{KeyedRateLimiter, RateLimitConfig, RateLimitDecision};
use serde_json::{json, Value};
use url::Url;

use crate::{
    auth::parse_cookie,
    config::MemberEnv,
    member::{
        access::MemberAccess,
        email::{normalize_email, EmailError, MemberEmailService, SendCodeFn},
        fienta::FientaClient,
        oauth::MemberOAuth,
        store::{
            profile_from, random_token, LoginFlow, Member, MemberError, MemberProfile, MemberStore,
            SocialIdentity, FLOW_SECONDS, SESSION_SECONDS,
        },
    },
};

#[derive(Clone)]
pub struct MemberService {
    pub origin: String,
    pub secure: bool,
    pub prefix: &'static str,
    pub store: MemberStore,
    pub email: Option<MemberEmailService>,
    pub oauth: MemberOAuth,
    pub access: MemberAccess,
    pub limiter: Arc<KeyedRateLimiter>,
}

impl MemberService {
    #[must_use]
    pub fn new(pool: sqlx::PgPool, env: &MemberEnv, custom_sender: Option<SendCodeFn>) -> Self {
        let origin = env
            .get_or("MEMBER_ORIGIN", "https://gantclub.ee")
            .trim_end_matches('/')
            .to_owned();
        let parsed = Url::parse(&origin).ok();
        let secure = parsed.as_ref().is_some_and(|u| u.scheme() == "https");
        let prefix = if secure { "__Host-gant_" } else { "gant_" };
        let store = MemberStore::new(pool.clone());
        let email = MemberEmailService::from_env(pool, env, custom_sender);
        let oauth = MemberOAuth::from_env(env, &origin);
        let fienta = FientaClient::from_env(env);
        let access = MemberAccess::new(fienta);
        let rl_cfg = RateLimitConfig::try_new(30, Duration::from_secs(600))
            .expect("static valid rate limit")
            .with_max_tracked_keys(5000)
            .expect("positive max keys");

        Self {
            origin,
            secure,
            prefix,
            store,
            email,
            oauth,
            access,
            limiter: Arc::new(KeyedRateLimiter::new(rl_cfg)),
        }
    }

    pub async fn session_payload(
        &self,
        member: Option<&Member>,
        application: Option<&MemberProfile>,
        flow: Option<&LoginFlow>,
        force: bool,
    ) -> Value {
        let verified_email = member.map(|m| m.profile.email.as_str());
        let access = self.access.status(verified_email, force).await;
        let pending = match flow {
            Some(LoginFlow::Link { identity }) => Some(json!({
                "provider": identity.provider,
                "email": identity.email,
                "name": identity.name,
            })),
            Some(LoginFlow::Code {
                identity: Some(identity),
                ..
            }) => Some(json!({
                "provider": identity.provider,
                "email": identity.email,
                "name": identity.name,
            })),
            _ => None,
        };
        let code_sent_to = match flow {
            Some(LoginFlow::Code { email, .. }) => email.clone(),
            _ => String::new(),
        };
        let profile = member.map(|m| &m.profile).or(application);
        json!({
            "providers": self.oauth.providers(),
            "emailEnabled": self.email.is_some(),
            "billingEnabled": access.billing_enabled,
            "billingError": access.billing_error,
            "billingSync": access.billing_sync,
            "subscription": access.subscription,
            "profile": profile,
            "provisional": application.is_some(),
            "pending": pending,
            "codeSentTo": code_sent_to,
        })
    }

    pub async fn admin_list(&self, page: i64) -> Result<Value, MemberError> {
        let data = self.store.list(page).await?;
        let members: Vec<Value> = data
            .members
            .into_iter()
            .map(|item| {
                let sub = self.access.subscription(&item.email);
                let (status, period_end) = match sub {
                    Some(s) => (json!(s.status), json!(s.period_end)),
                    None => (Value::Null, Value::Null),
                };
                json!({
                    "name": item.name,
                    "phone": item.phone,
                    "telegram": item.telegram,
                    "email": item.email,
                    "occupation": item.occupation,
                    "social": item.social,
                    "verified": item.verified,
                    "updatedAt": item.updated_at,
                    "status": status,
                    "periodEnd": period_end,
                })
            })
            .collect();
        Ok(json!({
            "page": data.page,
            "pages": data.pages,
            "total": data.total,
            "billingSync": self.access.billing_sync(),
            "members": members,
        }))
    }
}

fn cookie_value(headers: &HeaderMap, prefix: &str, key: &str) -> String {
    let raw = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let full = format!("{prefix}{key}");
    parse_cookie(raw, &full).unwrap_or_default()
}

fn build_cookie_header(
    prefix: &str,
    key: &str,
    value: &str,
    age: i64,
    secure: bool,
) -> HeaderValue {
    let sec = if secure { "; Secure" } else { "" };
    let raw = format!("{prefix}{key}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={age}{sec}");
    HeaderValue::from_str(&raw).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn apply_privacy_headers(headers: &mut HeaderMap) {
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    headers.insert(
        header::HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
}

fn json_resp(status: StatusCode, body: Value, cookies: Vec<HeaderValue>) -> Response {
    let mut resp = (status, Json(body)).into_response();
    apply_privacy_headers(resp.headers_mut());
    for c in cookies {
        resp.headers_mut().append(header::SET_COOKIE, c);
    }
    resp
}

fn err_resp(err: MemberError) -> Response {
    let status = StatusCode::from_u16(err.status_code()).unwrap_or(StatusCode::SERVICE_UNAVAILABLE);
    json_resp(status, json!({ "error": err.public_message() }), Vec::new())
}

fn redirect_resp(suffix: &str, cookies: Vec<HeaderValue>) -> Response {
    let loc = format!("/account/{suffix}");
    let mut resp = StatusCode::SEE_OTHER.into_response();
    if let Ok(val) = HeaderValue::from_str(&loc) {
        resp.headers_mut().insert(header::LOCATION, val);
    }
    apply_privacy_headers(resp.headers_mut());
    for c in cookies {
        resp.headers_mut().append(header::SET_COOKIE, c);
    }
    resp
}

fn check_post_guards(svc: &MemberService, headers: &HeaderMap) -> Result<(), MemberError> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let ctype = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim();
    if origin != svc.origin || ctype != "application/json" {
        return Err(MemberError::new(
            403,
            "Обновите страницу и повторите попытку.",
        ));
    }
    let ip = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("127.0.0.1");
    if !matches!(svc.limiter.check(ip), RateLimitDecision::Allowed { .. }) {
        return Err(MemberError::new(
            429,
            "Слишком много запросов. Повторите через несколько минут.",
        ));
    }
    Ok(())
}

fn parse_body(bytes: &Bytes) -> Result<Value, MemberError> {
    if bytes.len() > 16 * 1024 {
        return Err(MemberError::new(413, "Превышен размер запроса."));
    }
    let val: Value = serde_json::from_slice(bytes)
        .map_err(|_| MemberError::new(400, "Проверьте данные формы."))?;
    if !val.is_object() {
        return Err(MemberError::new(400, "Проверьте данные формы."));
    }
    Ok(val)
}

async fn get_session(State(svc): State<MemberService>, headers: HeaderMap) -> Response {
    let token = cookie_value(&headers, svc.prefix, "session");
    let binding = cookie_value(&headers, svc.prefix, "flow");
    let member = match svc.store.member(&token).await {
        Ok(m) => m,
        Err(e) => return err_resp(e),
    };
    let application = if member.is_none() {
        match svc.store.application(&token).await {
            Ok(a) => a,
            Err(e) => return err_resp(e),
        }
    } else {
        None
    };
    let flow = svc.store.flow(&binding).await.ok().flatten();
    let payload = svc
        .session_payload(member.as_ref(), application.as_ref(), flow.as_ref(), false)
        .await;
    json_resp(StatusCode::OK, payload, Vec::new())
}

async fn oauth_callback(
    State(svc): State<MemberService>,
    Path(provider): Path<String>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let token = cookie_value(&headers, svc.prefix, "session");
    let binding = cookie_value(&headers, svc.prefix, "flow");
    let failed = || redirect_resp("?auth=failed", Vec::new());
    let Some(state) = params.get("state") else {
        return failed();
    };
    if binding.is_empty() || !matches!(svc.store.member(&token).await, Ok(None)) {
        return failed();
    }
    let Ok(Some(LoginFlow::Oauth {
        nonce, verifier, ..
    })) = svc.store.take_oauth_flow(&binding, &provider, state).await
    else {
        return failed();
    };
    let code = params.get("code").map(String::as_str).unwrap_or("");
    if code.is_empty() || params.contains_key("error") {
        return redirect_resp("?auth=cancel", Vec::new());
    }

    let Ok(id_info) = svc.oauth.finish(&provider, code, &nonce, &verifier).await else {
        return failed();
    };
    let Ok(linked) = svc.store.linked_email(&provider, &id_info.subject).await else {
        return failed();
    };
    let account_email = linked.or_else(|| id_info.verified_gmail(&provider));
    let identity = SocialIdentity {
        provider,
        subject: id_info.subject,
        name: id_info.name,
        email: id_info.email,
    };
    if let Some(email) = account_email {
        let Ok(application) = svc.store.application(&token).await else {
            return failed();
        };
        let app_match = application.as_ref().filter(|a| a.email == email);
        match svc.store.login(&email, Some(&identity), app_match).await {
            Ok(new_token) => {
                let _ = svc.store.logout(&token).await;
                let cookies = vec![
                    build_cookie_header(svc.prefix, "flow", "", 0, svc.secure),
                    build_cookie_header(
                        svc.prefix,
                        "session",
                        &new_token,
                        SESSION_SECONDS,
                        svc.secure,
                    ),
                ];
                return redirect_resp("", cookies);
            }
            Err(_) => return failed(),
        }
    }

    let new_key = random_token();
    if svc
        .store
        .start_flow(&new_key, &LoginFlow::Link { identity })
        .await
        .is_err()
    {
        return failed();
    }
    let cookies = vec![build_cookie_header(
        svc.prefix,
        "flow",
        &new_key,
        FLOW_SECONDS,
        svc.secure,
    )];
    redirect_resp("", cookies)
}

async fn post_member_action(
    State(svc): State<MemberService>,
    Path(route): Path<String>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Response {
    if let Err(e) = check_post_guards(&svc, &headers) {
        return err_resp(e);
    }
    let body = match parse_body(&bytes) {
        Ok(b) => b,
        Err(e) => return err_resp(e),
    };
    let token = cookie_value(&headers, svc.prefix, "session");
    let binding = cookie_value(&headers, svc.prefix, "flow");
    let member = match svc.store.member(&token).await {
        Ok(m) => m,
        Err(e) => return err_resp(e),
    };
    let application = if member.is_none() {
        match svc.store.application(&token).await {
            Ok(a) => a,
            Err(e) => return err_resp(e),
        }
    } else {
        None
    };
    let flow = svc.store.flow(&binding).await.ok().flatten();

    let mut cookies = Vec::new();
    match route.as_str() {
        "logout" => {
            let _ = svc.store.logout(&token).await;
            let _ = svc.store.clear_flow(&binding).await;
            cookies.push(build_cookie_header(svc.prefix, "flow", "", 0, svc.secure));
            cookies.push(build_cookie_header(
                svc.prefix, "session", "", 0, svc.secure,
            ));
            json_resp(StatusCode::OK, json!({ "ok": true }), cookies)
        }
        "reset" => {
            let _ = svc.store.clear_flow(&binding).await;
            cookies.push(build_cookie_header(svc.prefix, "flow", "", 0, svc.secure));
            json_resp(StatusCode::OK, json!({ "ok": true }), cookies)
        }
        "apply" if member.is_none() && svc.email.is_none() => {
            let profile = match profile_from(&body, None) {
                Ok(p) => p,
                Err(e) => return err_resp(e),
            };
            match svc.store.apply(&profile).await {
                Ok(code) => json_resp(StatusCode::OK, json!({ "accessCode": code }), cookies),
                Err(e) => err_resp(e),
            }
        }
        "application/login" if member.is_none() => {
            let email = body
                .get("email")
                .and_then(|v| v.as_str())
                .and_then(normalize_email)
                .unwrap_or_default();
            let code = body
                .get("accessCode")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if email.is_empty() || code.is_empty() {
                return err_resp(MemberError::new(
                    400,
                    "Проверьте email и личный код анкеты.",
                ));
            }
            match svc.store.open_application(&email, code).await {
                Ok(session_tok) => {
                    let _ = svc.store.logout(&token).await;
                    let _ = svc.store.clear_flow(&binding).await;
                    cookies.push(build_cookie_header(svc.prefix, "flow", "", 0, svc.secure));
                    cookies.push(build_cookie_header(
                        svc.prefix,
                        "session",
                        &session_tok,
                        SESSION_SECONDS,
                        svc.secure,
                    ));
                    json_resp(StatusCode::OK, json!({ "ok": true }), cookies)
                }
                Err(e) => err_resp(e),
            }
        }
        "email/start" if member.is_none() => {
            let Some(mail) = &svc.email else {
                return err_resp(MemberError::new(503, "Вход по почте пока не подключён."));
            };
            let identity = match &flow {
                Some(LoginFlow::Link { identity }) => Some(identity.clone()),
                Some(LoginFlow::Code { identity, .. }) => identity.clone(),
                _ => None,
            };
            let profile = if body.get("name").is_some() {
                match profile_from(&body, None) {
                    Ok(p) => Some(p),
                    Err(e) => return err_resp(e),
                }
            } else {
                None
            };
            let raw_email = profile
                .as_ref()
                .map(|p| p.email.as_str())
                .or_else(|| body.get("email").and_then(|v| v.as_str()))
                .unwrap_or("");
            let Some(email) = normalize_email(raw_email) else {
                return err_resp(MemberError::new(400, "Проверьте адрес электронной почты."));
            };
            let key = random_token();
            match mail.start(&email, &key).await {
                Ok(()) => {
                    let _ = svc.store.clear_flow(&binding).await;
                    let _ = svc
                        .store
                        .start_flow(
                            &key,
                            &LoginFlow::Code {
                                email,
                                identity,
                                profile,
                            },
                        )
                        .await;
                    cookies.push(build_cookie_header(
                        svc.prefix,
                        "flow",
                        &key,
                        FLOW_SECONDS,
                        svc.secure,
                    ));
                    json_resp(StatusCode::OK, json!({ "ok": true }), cookies)
                }
                Err(EmailError::RateLimit) => err_resp(MemberError::new(
                    429,
                    "Код уже отправлен. Подождите перед повторной отправкой.",
                )),
                Err(_) => err_resp(MemberError::new(
                    503,
                    "Не удалось отправить код. Попробуйте позже.",
                )),
            }
        }
        "email/verify" if member.is_none() => {
            let Some(LoginFlow::Code {
                email,
                identity,
                profile,
            }) = flow
            else {
                return err_resp(MemberError::new(
                    400,
                    "Код неверный или устарел. Проверьте письмо или запросите новый код.",
                ));
            };
            let code = body.get("code").and_then(|v| v.as_str()).unwrap_or("");
            let verified = match &svc.email {
                Some(mail) => mail.verify(&binding, code).await.ok().flatten(),
                None => None,
            };
            if verified.as_deref() != Some(email.as_str()) {
                return err_resp(MemberError::new(
                    400,
                    "Код неверный или устарел. Проверьте письмо или запросите новый код.",
                ));
            }
            let effective_profile = profile
                .as_ref()
                .or_else(|| application.as_ref().filter(|a| a.email == email));
            match svc
                .store
                .login(&email, identity.as_ref(), effective_profile)
                .await
            {
                Ok(new_tok) => {
                    let _ = svc.store.logout(&token).await;
                    let _ = svc.store.clear_flow(&binding).await;
                    cookies.push(build_cookie_header(svc.prefix, "flow", "", 0, svc.secure));
                    cookies.push(build_cookie_header(
                        svc.prefix,
                        "session",
                        &new_tok,
                        SESSION_SECONDS,
                        svc.secure,
                    ));
                    json_resp(StatusCode::OK, json!({ "ok": true }), cookies)
                }
                Err(e) => err_resp(e),
            }
        }
        "checkout" => {
            let email = member
                .as_ref()
                .map(|m| m.profile.email.as_str())
                .or_else(|| application.as_ref().map(|a| a.email.as_str()))
                .unwrap_or("");
            match svc.access.checkout(email, member.is_some()).await {
                Ok(url) => json_resp(StatusCode::OK, json!({ "url": url }), cookies),
                Err(e) => err_resp(e),
            }
        }
        "profile" => {
            if let Some(m) = member {
                let profile = match profile_from(&body, Some(&m.profile.email)) {
                    Ok(p) => p,
                    Err(e) => return err_resp(e),
                };
                match svc.store.save(&profile).await {
                    Ok(()) => json_resp(StatusCode::OK, json!({ "profile": profile }), cookies),
                    Err(e) => err_resp(e),
                }
            } else if let Some(app) = application {
                let profile = match profile_from(&body, Some(&app.email)) {
                    Ok(p) => p,
                    Err(e) => return err_resp(e),
                };
                match svc.store.update_application(&token, &profile).await {
                    Ok(()) => json_resp(StatusCode::OK, json!({ "profile": profile }), cookies),
                    Err(e) => err_resp(e),
                }
            } else {
                err_resp(MemberError::new(401, "Войдите в личный кабинет."))
            }
        }
        "refresh" => {
            let Some(m) = member else {
                return err_resp(MemberError::new(401, "Войдите в личный кабинет."));
            };
            let payload = svc
                .session_payload(Some(&m), None, flow.as_ref(), true)
                .await;
            json_resp(StatusCode::OK, payload, cookies)
        }
        r if member.is_none() && r.starts_with("auth/") => {
            let provider = r.trim_start_matches("auth/");
            if !matches!(provider, "google" | "facebook" | "telegram") {
                return err_resp(MemberError::new(404, "Страница не найдена."));
            }
            let state = random_token();
            let nonce = random_token();
            let verifier = random_token();
            let Ok(url) = svc.oauth.start(provider, &state, &nonce, &verifier) else {
                return err_resp(MemberError::new(503, "Этот способ входа пока недоступен."));
            };
            let key = random_token();
            if let Err(e) = svc.store.clear_flow(&binding).await {
                return err_resp(e);
            }
            let flow = LoginFlow::Oauth {
                provider: provider.to_string(),
                state,
                nonce,
                verifier,
            };
            if let Err(e) = svc.store.start_flow(&key, &flow).await {
                return err_resp(e);
            }
            cookies.push(build_cookie_header(
                svc.prefix,
                "flow",
                &key,
                FLOW_SECONDS,
                svc.secure,
            ));
            json_resp(StatusCode::OK, json!({ "url": url }), cookies)
        }
        _ => err_resp(MemberError::new(404, "Страница не найдена.")),
    }
}

pub fn member_router(svc: MemberService) -> Router {
    Router::new()
        .route("/api/member/session", get(get_session))
        .route("/api/member/auth/{provider}/callback", get(oauth_callback))
        .route("/api/member/{*route}", post(post_member_action))
        .with_state(svc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{load_admin_config_from, parse_env_content},
        db::init_schema,
    };
    use axum::body::Body;
    use http_body_util::BodyExt;
    use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
    use tower::ServiceExt;
    use wiremock::{
        matchers::{method, path},
        Mock, MockServer, ResponseTemplate,
    };

    fn test_pg_url() -> String {
        if let Ok(url) = std::env::var("TEST_DATABASE_URL") {
            let trimmed = url.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let cfg = load_admin_config_from(&root, &HashMap::new()).unwrap();
        let re = regex::Regex::new(r"/gantclub(\?.*)?$").unwrap();
        re.replace(&cfg.database_url, "/gantclub_test$1")
            .to_string()
    }

    async fn temp_pool() -> sqlx::PgPool {
        let options = test_pg_url()
            .parse::<PgConnectOptions>()
            .unwrap()
            .options([("search_path", "pg_temp")]);
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        init_schema(&pool).await.unwrap();
        pool
    }

    fn extract_cookie(headers: &HeaderMap, key: &str) -> String {
        let prefix = format!("__Host-gant_{key}=");
        headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|v| v.starts_with(&prefix))
            .expect("expected cookie")
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    #[tokio::test]
    async fn oauth_link_email_verify_relogin_checkout_and_not_found() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/fb/me"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "fb-link-1", "name": "FB Guest", "email": "fb@example.org"
            })))
            .mount(&server)
            .await;
        let ticket_html = r#"<form id="cart"><div id="ticket-list"><div class="ticket" data-id="57" data-price="45.00" data-currency="€" data-price-qty="1" data-not-on-sale="0" data-requires-approval="0"><select name="qty[57]"><option value="1">1</option></select></div></div></form>"#;
        Mock::given(method("GET"))
            .and(path("/club"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(ticket_html, "text/html"))
            .mount(&server)
            .await;

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let sender: SendCodeFn = Arc::new(move |addr, code| {
            tx.send((addr, code)).unwrap();
            Box::pin(async { Ok(()) })
        });
        let env = MemberEnv::from_map(parse_env_content(
            "MEMBER_ORIGIN=https://gantclub.ee\nFACEBOOK_CLIENT_ID=fid\nFACEBOOK_CLIENT_SECRET=fsec",
        ));
        let mut svc = MemberService::new(temp_pool().await, &env, Some(sender));
        svc.oauth.override_client_urls(
            "facebook",
            format!("{}/fb/token", server.uri()),
            None,
            Some(format!("{}/fb/me", server.uri())),
        );
        svc.access = MemberAccess::new(Some(FientaClient::Public {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            event_url: format!("{}/club", server.uri()),
            ticket_id: 56,
            annual_ticket_id: Some(57),
        }));
        let app = member_router(svc);

        // 1. Start Facebook OAuth -> callback yields LoginFlow::Link
        let req = axum::http::Request::post("/api/member/auth/facebook")
            .header(header::ORIGIN, "https://gantclub.ee")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let resp = app.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), 200);
        let flow1 = extract_cookie(resp.headers(), "flow");
        let body: Value =
            serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let state1 = Url::parse(body["url"].as_str().unwrap())
            .unwrap()
            .query_pairs()
            .find(|(k, _)| k == "state")
            .unwrap()
            .1
            .into_owned();
        let cb1 = axum::http::Request::get(format!(
            "/api/member/auth/facebook/callback?state={state1}&code=ok"
        ))
        .header(header::COOKIE, &flow1)
        .body(Body::empty())
        .unwrap();
        let resp = app.clone().oneshot(cb1).await.unwrap();
        assert_eq!(resp.status(), 303);
        let link_cookie = extract_cookie(resp.headers(), "flow");

        // 2. Session exposes pending Link identity
        let s1 = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/session")
                    .header(header::COOKIE, &link_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let s1_json: Value =
            serde_json::from_slice(&s1.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(s1_json["pending"]["provider"], "facebook");

        // 3. email/start with Link flow -> Code { identity: Some(...) }
        let start_req = axum::http::Request::post("/api/member/email/start")
            .header(header::ORIGIN, "https://gantclub.ee")
            .header(header::COOKIE, &link_cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"email":"fb@example.org"}"#))
            .unwrap();
        let start_resp = app.clone().oneshot(start_req).await.unwrap();
        assert_eq!(start_resp.status(), 200);
        let code_cookie = extract_cookie(start_resp.headers(), "flow");
        let (_, code) = rx.try_recv().unwrap();

        // 4. Session exposes pending Code identity
        let s2 = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/session")
                    .header(header::COOKIE, &code_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let s2_json: Value =
            serde_json::from_slice(&s2.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(s2_json["pending"]["provider"], "facebook");
        assert_eq!(s2_json["codeSentTo"], "fb@example.org");

        // 5. Verify code -> creates account & links Facebook identity
        let ver_req = axum::http::Request::post("/api/member/email/verify")
            .header(header::ORIGIN, "https://gantclub.ee")
            .header(header::COOKIE, &code_cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({"code": code}).to_string()))
            .unwrap();
        let ver_resp = app.clone().oneshot(ver_req).await.unwrap();
        assert_eq!(ver_resp.status(), 200);
        let sess1 = extract_cookie(ver_resp.headers(), "session");

        // 6. Second Facebook OAuth login resolves linked_email -> direct session cookie
        let req2 = axum::http::Request::post("/api/member/auth/facebook")
            .header(header::ORIGIN, "https://gantclub.ee")
            .header(header::COOKIE, &sess1)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let resp2 = app.clone().oneshot(req2).await.unwrap();
        // While already signed in, auth/facebook returns 404; logout first
        assert_eq!(resp2.status(), 404);
        let req3 = axum::http::Request::post("/api/member/auth/facebook")
            .header(header::ORIGIN, "https://gantclub.ee")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let resp3 = app.clone().oneshot(req3).await.unwrap();
        assert_eq!(resp3.status(), 200);
        let flow2 = extract_cookie(resp3.headers(), "flow");
        let body3: Value =
            serde_json::from_slice(&resp3.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let state2 = Url::parse(body3["url"].as_str().unwrap())
            .unwrap()
            .query_pairs()
            .find(|(k, _)| k == "state")
            .unwrap()
            .1
            .into_owned();
        let cb2 = axum::http::Request::get(format!(
            "/api/member/auth/facebook/callback?state={state2}&code=ok"
        ))
        .header(header::COOKIE, &flow2)
        .body(Body::empty())
        .unwrap();
        let cb2_resp = app.clone().oneshot(cb2).await.unwrap();
        assert_eq!(cb2_resp.status(), 303);
        let _sess2 = extract_cookie(cb2_resp.headers(), "session");

        // 7. Checkout returns Fienta URL when plan is available
        let co_req = axum::http::Request::post("/api/member/checkout")
            .header(header::ORIGIN, "https://gantclub.ee")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let co_resp = app.clone().oneshot(co_req).await.unwrap();
        assert_eq!(co_resp.status(), 200);
        let co_json: Value =
            serde_json::from_slice(&co_resp.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert!(co_json["url"].as_str().unwrap().contains("ticket=57"));
    }
}
