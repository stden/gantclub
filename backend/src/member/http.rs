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
            .unwrap_or_else(|_| unreachable!("static valid rate limit"))
            .with_max_tracked_keys(5000)
            .unwrap_or_else(|_| unreachable!("positive max keys"));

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
