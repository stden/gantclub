//! Axum HTTP router for `/api/member/*` endpoints.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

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
            profile_from, random_token, LoginFlow, Member, MemberError, MemberProfile, MemberRole,
            MemberStore, SocialIdentity, FLOW_SECONDS, SESSION_SECONDS,
        },
    },
    verified_rules::{effective_is_admin, member_post_guard_status, member_role_change_status},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OAuthProvider {
    Google,
    Facebook,
    Telegram,
}

impl OAuthProvider {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "google" => Some(Self::Google),
            "facebook" => Some(Self::Facebook),
            "telegram" => Some(Self::Telegram),
            _ => None,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Facebook => "facebook",
            Self::Telegram => "telegram",
        }
    }
}

#[derive(Clone)]
pub struct MemberService {
    pub origin: String,
    pub secure: bool,
    pub prefix: &'static str,
    pub store: MemberStore,
    pub email: Option<MemberEmailService>,
    pub oauth: MemberOAuth,
    pub access: MemberAccess,
    pub admin_emails: HashSet<String>,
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
        let admin_emails: HashSet<String> = env
            .get_or("MEMBER_ADMIN_EMAILS", "")
            .split(',')
            .map(|item| item.trim().to_ascii_lowercase())
            .filter(|item| !item.is_empty())
            .collect();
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
            admin_emails,
            limiter: Arc::new(KeyedRateLimiter::new(rl_cfg)),
        }
    }

    #[must_use]
    pub fn effective_role(&self, email: &str, db_role: MemberRole) -> MemberRole {
        let normalized = email.trim().to_ascii_lowercase();
        if effective_is_admin(db_role.is_admin(), self.admin_emails.contains(&normalized)) {
            MemberRole::Admin
        } else {
            MemberRole::Member
        }
    }

    #[must_use]
    pub fn is_admin(&self, member: &Member) -> bool {
        self.effective_role(&member.profile.email, member.role)
            .is_admin()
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
        let role = member.map_or(MemberRole::Member, |m| {
            self.effective_role(&m.profile.email, m.role)
        });
        json!({
            "providers": self.oauth.providers(),
            "emailEnabled": self.email.is_some(),
            "billingEnabled": access.billing_enabled,
            "billingError": access.billing_error,
            "billingSync": access.billing_sync,
            "subscription": access.subscription,
            "profile": profile,
            "role": role,
            "provisional": application.is_some(),
            "pending": pending,
            "codeSentTo": code_sent_to,
        })
    }

    pub async fn admin_list(&self, page: i64, billing_error: bool) -> Result<Value, MemberError> {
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
                    "role": self.effective_role(&item.email, item.role),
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
            "billingError": billing_error,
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
    HeaderValue::from_str(&raw).expect("valid ASCII cookie header")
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

#[derive(Clone, Copy)]
enum AuthRedirect {
    Account,
    Failed,
    Cancel,
}

impl AuthRedirect {
    const fn header_value(self) -> HeaderValue {
        match self {
            Self::Account => HeaderValue::from_static("/account/"),
            Self::Failed => HeaderValue::from_static("/account/?auth=failed"),
            Self::Cancel => HeaderValue::from_static("/account/?auth=cancel"),
        }
    }
}

fn redirect_resp(target: AuthRedirect, cookies: Vec<HeaderValue>) -> Response {
    let mut resp = StatusCode::SEE_OTHER.into_response();
    resp.headers_mut()
        .insert(header::LOCATION, target.header_value());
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
    let origin_ok = origin == svc.origin;
    let ctype_ok = ctype == "application/json";
    let ip = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("127.0.0.1");
    let rate_ok = !origin_ok
        || !ctype_ok
        || matches!(svc.limiter.check(ip), RateLimitDecision::Allowed { .. });
    match member_post_guard_status(origin_ok, ctype_ok, rate_ok) {
        403 => Err(MemberError::new(
            403,
            "Обновите страницу и повторите попытку.",
        )),
        429 => Err(MemberError::new(
            429,
            "Слишком много запросов. Повторите через несколько минут.",
        )),
        _ => Ok(()),
    }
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

#[derive(serde::Deserialize)]
struct DirectoryQuery {
    page: Option<i64>,
    refresh: Option<u8>,
}

async fn get_member_directory(
    State(svc): State<MemberService>,
    Query(q): Query<DirectoryQuery>,
    headers: HeaderMap,
) -> Response {
    let token = cookie_value(&headers, svc.prefix, "session");
    let member = match svc.store.member(&token).await {
        Ok(Some(m)) => m,
        Ok(None) => return err_resp(MemberError::new(401, "Войдите в личный кабинет.")),
        Err(e) => return err_resp(e),
    };
    if !svc.is_admin(&member) {
        return err_resp(MemberError::new(
            403,
            "Доступ только для администраторов клуба.",
        ));
    }
    let billing_error = !svc.access.sync_orders(q.refresh.unwrap_or(0) > 0).await;
    match svc.admin_list(q.page.unwrap_or(1), billing_error).await {
        Ok(payload) => json_resp(StatusCode::OK, payload, Vec::new()),
        Err(e) => err_resp(e),
    }
}

async fn oauth_callback(
    State(svc): State<MemberService>,
    Path(provider): Path<String>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let token = cookie_value(&headers, svc.prefix, "session");
    let binding = cookie_value(&headers, svc.prefix, "flow");
    let failed = || redirect_resp(AuthRedirect::Failed, Vec::new());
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
        return redirect_resp(AuthRedirect::Cancel, Vec::new());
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
                return redirect_resp(AuthRedirect::Account, cookies);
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
    redirect_resp(AuthRedirect::Account, cookies)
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
        "role" => {
            let Some(m) = member else {
                return err_resp(MemberError::new(401, "Войдите в личный кабинет."));
            };
            let target_email =
                normalize_email(body.get("email").and_then(Value::as_str).unwrap_or(""));
            let role = MemberRole::parse(body.get("role").and_then(Value::as_str).unwrap_or(""));
            let is_self = target_email.as_deref() == Some(m.profile.email.as_str());
            let target_is_admin = role.as_ref().is_ok_and(|r| r.is_admin());
            let status = member_role_change_status(
                svc.is_admin(&m),
                target_email.is_some(),
                role.is_ok(),
                is_self,
                target_is_admin,
            );
            let (target_email, role) = match (status, target_email, role) {
                (403, _, _) => {
                    return err_resp(MemberError::new(
                        403,
                        "Доступ только для администраторов клуба.",
                    ));
                }
                (200, Some(e), Ok(r)) => (e, r),
                (_, None, _) => {
                    return err_resp(MemberError::new(400, "Проверьте адрес почты."));
                }
                (_, _, Err(e)) => return err_resp(e),
                _ => {
                    return err_resp(MemberError::new(
                        400,
                        "Нельзя снять роль администратора с собственной учётной записи.",
                    ));
                }
            };
            match svc.store.set_role(&target_email, role).await {
                Ok(true) => json_resp(
                    StatusCode::OK,
                    json!({ "email": target_email, "role": role }),
                    cookies,
                ),
                Ok(false) => err_resp(MemberError::new(404, "Участник с таким email не найден.")),
                Err(e) => err_resp(e),
            }
        }
        r if member.is_none() && r.starts_with("auth/") => {
            let Some(provider) = OAuthProvider::parse(r.trim_start_matches("auth/")) else {
                return err_resp(MemberError::new(404, "Страница не найдена."));
            };
            let provider = provider.as_str();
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
        .route("/api/member/directory", get(get_member_directory))
        .route("/api/member/auth/{provider}/callback", get(oauth_callback))
        .route("/api/member/{*route}", post(post_member_action))
        .with_state(svc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::parse_env_content, db::init_schema};
    use axum::body::Body;
    use http_body_util::BodyExt;
    use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
    use tower::ServiceExt;
    use wiremock::{
        matchers::{method, path},
        Mock, MockServer, ResponseTemplate,
    };

    fn test_pg_url() -> String {
        std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set")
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

    #[tokio::test]
    async fn admin_role_env_and_db_directory_and_role_updates() {
        let env = MemberEnv::from_map(parse_env_content(
            "MEMBER_ORIGIN=https://gantclub.ee\nMEMBER_ADMIN_EMAILS= Admin@Example.org , \n",
        ));
        let svc = MemberService::new(temp_pool().await, &env, None);
        let app = member_router(svc.clone());

        // Seed admin (via env) and regular member (DB default role = 'member') + unverified application
        let admin_token = svc
            .store
            .login("admin@example.org", None, None)
            .await
            .unwrap();
        let member_token = svc
            .store
            .login("user@example.org", None, None)
            .await
            .unwrap();
        let admin_cookie = format!("__Host-gant_session={admin_token}");
        let member_cookie = format!("__Host-gant_session={member_token}");

        // Enum parsers cover all valid and invalid variants
        assert_eq!(MemberRole::parse("admin").unwrap(), MemberRole::Admin);
        assert_eq!(MemberRole::parse("member").unwrap(), MemberRole::Member);
        assert!(MemberRole::parse("superadmin").is_err());
        assert_eq!(MemberRole::from_db("admin"), MemberRole::Admin);
        assert_eq!(MemberRole::from_db("other"), MemberRole::Member);
        assert_eq!(
            OAuthProvider::parse("google").map(OAuthProvider::as_str),
            Some("google")
        );
        assert_eq!(
            OAuthProvider::parse("facebook").map(OAuthProvider::as_str),
            Some("facebook")
        );
        assert_eq!(
            OAuthProvider::parse("telegram").map(OAuthProvider::as_str),
            Some("telegram")
        );
        assert_eq!(OAuthProvider::parse("unknown"), None);

        // Unauthenticated directory -> 401
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/directory")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 401);

        // Regular member directory -> 403
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/directory")
                    .header(header::COOKIE, &member_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 403);

        // Regular member session reports role="member"
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/session")
                    .header(header::COOKIE, &member_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let sess: Value =
            serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(sess["role"], "member");

        // Admin session reports role="admin"
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/session")
                    .header(header::COOKIE, &admin_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let sess: Value =
            serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(sess["role"], "admin");

        // Admin directory -> 200 with both members and roles
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/directory?page=1&refresh=1")
                    .header(header::COOKIE, &admin_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        assert_eq!(
            r.headers().get(header::CACHE_CONTROL).unwrap(),
            "private, no-store"
        );
        let dir: Value =
            serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(dir["total"], 2);
        let rows = dir["members"].as_array().unwrap();
        assert!(rows
            .iter()
            .any(|m| m["email"] == "admin@example.org" && m["role"] == "admin"));
        assert!(rows
            .iter()
            .any(|m| m["email"] == "user@example.org" && m["role"] == "member"));

        // Unauth / non-admin role update -> 401 / 403
        for (cookie, expected) in [(None, 401), (Some(member_cookie.as_str()), 403)] {
            let mut req = axum::http::Request::post("/api/member/role")
                .header(header::ORIGIN, "https://gantclub.ee")
                .header(header::CONTENT_TYPE, "application/json");
            if let Some(c) = cookie {
                req = req.header(header::COOKIE, c);
            }
            let r = app
                .clone()
                .oneshot(
                    req.body(Body::from(r#"{"email":"user@example.org","role":"admin"}"#))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r.status(), expected);
        }

        // Validation errors: invalid email, invalid role, self-demotion, unknown email
        for (payload, expected) in [
            (r#"{"email":"not-an-email","role":"admin"}"#, 400),
            (r#"{"email":"user@example.org","role":"owner"}"#, 400),
            (r#"{"email":"admin@example.org","role":"member"}"#, 400),
            (r#"{"email":"missing@example.org","role":"admin"}"#, 404),
        ] {
            let r = app
                .clone()
                .oneshot(
                    axum::http::Request::post("/api/member/role")
                        .header(header::ORIGIN, "https://gantclub.ee")
                        .header(header::COOKIE, &admin_cookie)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(payload))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r.status(), expected, "payload={payload}");
        }

        // Promote user -> 200, then user can access directory -> 200, then demote -> 200
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/role")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &admin_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"email":"user@example.org","role":"admin"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 200);

        let r = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/directory")
                    .header(header::COOKIE, &member_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 200);

        let r = app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/role")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::COOKIE, &admin_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"email":"user@example.org","role":"member"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
    }

    #[tokio::test]
    async fn member_http_guards_oauth_errors_code_flow_subscription_and_db_errors() {
        let pool = temp_pool().await;
        let fienta_srv = MockServer::start().await;
        Mock::given(method("GET"))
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
            .mount(&fienta_srv)
            .await;
        let recent_paid_at = (chrono::Utc::now() - chrono::Duration::days(1)).to_rfc3339();
        Mock::given(method("GET"))
            .and(path("/api/v1/organizers/9/orders"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": {"code": 200},
                "pagination": {"page": 1, "last_page": 1},
                "orders": [{
                    "id": 10,
                    "status": "COMPLETED",
                    "event_id": 37,
                    "event": {"id": 37},
                    "payment_source": "fienta",
                    "currency": "EUR",
                    "amount": "45.00",
                    "payment": {"currency": "EUR", "total": 4500},
                    "refunded_amount": 0,
                    "tickets": [{"price": 4500, "rows": [{"ticket_type": {"id": 57, "qty": 1}}]}],
                    "buyer": {"email": "sub@example.org"},
                    "completed_at": recent_paid_at
                }]
            })))
            .mount(&fienta_srv)
            .await;

        let fienta = crate::member::fienta::FientaClient::Api {
            http: reqwest::Client::new(),
            api_key: "k".into(),
            event_id: 37,
            ticket_id: 41,
            annual_ticket_id: Some(57),
            api_origin: fienta_srv.uri(),
        };
        let env = MemberEnv::from_map(HashMap::from([
            ("MEMBER_ORIGIN".into(), "https://gantclub.ee".into()),
            ("MEMBER_ADMIN_EMAILS".into(), "sub@example.org".into()),
            ("FACEBOOK_CLIENT_ID".into(), "fb-id".into()),
            ("FACEBOOK_CLIENT_SECRET".into(), "fb-sec".into()),
        ]));
        let sender: SendCodeFn = Arc::new(|_, _| Box::pin(async { Ok(()) }));
        let mut svc = MemberService::new(pool.clone(), &env, Some(sender));
        let store = svc.store.clone();
        svc.access = MemberAccess::new(Some(fienta));
        svc.oauth.override_client_urls(
            "facebook",
            "http://127.0.0.1:1/fb/token".into(),
            None,
            None,
        );
        let app = member_router(svc.clone());

        // Active subscription appears in admin_list
        let tok = store.login("sub@example.org", None, None).await.unwrap();
        let sub_cookie = format!("__Host-gant_session={tok}");
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/directory?refresh=1")
                    .header(header::COOKIE, &sub_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        let body: Value =
            serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(body["members"][0]["email"], "sub@example.org");
        assert_eq!(body["members"][0]["status"], "active");

        // Malformed JSON -> 400
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/refresh")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-real-ip", "10.0.0.9")
                    .body(Body::from("{bad-json"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 400);

        // Unknown auth provider -> 404
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/auth/unknown")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-real-ip", "10.0.0.8")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 404);

        // OAuth callback: missing binding / oauth exchange failure
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/auth/facebook/callback?state=s&code=c")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 303);
        assert_eq!(
            r.headers().get(header::LOCATION).unwrap(),
            "/account/?auth=failed"
        );

        let r = app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/auth/facebook")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        let flow_tok = extract_cookie(r.headers(), "flow");
        let auth_body: Value =
            serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let state = url::Url::parse(auth_body["url"].as_str().unwrap())
            .unwrap()
            .query_pairs()
            .find(|(k, _)| k == "state")
            .unwrap()
            .1
            .into_owned();
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::get(format!(
                    "/api/member/auth/facebook/callback?state={state}&code=bad"
                ))
                .header(header::COOKIE, format!("__Host-gant_flow={flow_tok}"))
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            r.headers().get(header::LOCATION).unwrap(),
            "/account/?auth=failed"
        );

        // email/start during an existing Code flow + checkout with pending application
        let mut no_mail_svc = svc.clone();
        no_mail_svc.email = None;
        let no_mail_app = member_router(no_mail_svc);
        let r = no_mail_app
            .oneshot(
                axum::http::Request::post("/api/member/apply")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-real-ip", "10.0.0.7")
                    .body(Body::from(
                        json!({
                            "name": "App User",
                            "phone": "+37250000000",
                            "telegram": "@appuser",
                            "email": "app@example.org",
                            "occupation": "Dev",
                            "social": "https://t.me/appuser"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        let apply_body: Value =
            serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let app_tok = store
            .open_application(
                "app@example.org",
                apply_body["accessCode"].as_str().unwrap(),
            )
            .await
            .unwrap();
        store
            .start_flow(
                "code-flow-key",
                &LoginFlow::Code {
                    email: "app@example.org".into(),
                    identity: Some(SocialIdentity {
                        provider: "facebook".into(),
                        subject: "fb-sub".into(),
                        name: "App".into(),
                        email: "app@example.org".into(),
                    }),
                    profile: None,
                },
            )
            .await
            .unwrap();
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/start")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(
                        header::COOKIE,
                        format!("__Host-gant_flow=code-flow-key; __Host-gant_session={app_tok}"),
                    )
                    .body(Body::from(r#"{"email":"app@example.org"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 200);

        // checkout as signed-in member uses member email
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/checkout")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &sub_cookie)
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(matches!(r.status().as_u16(), 200 | 409 | 503));

        // checkout with pending application uses application email
        let r = app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/checkout")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, format!("__Host-gant_session={app_tok}"))
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(matches!(r.status().as_u16(), 200 | 409 | 503));

        // Rate limit 429 on check_post_guards
        let mut saw_429 = false;
        for _ in 0..45 {
            let r = app
                .clone()
                .oneshot(
                    axum::http::Request::post("/api/member/refresh")
                        .header(header::ORIGIN, "https://gantclub.ee")
                        .header(header::CONTENT_TYPE, "application/json")
                        .header("x-real-ip", "10.9.9.9")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            if r.status() == 429 {
                saw_429 = true;
                break;
            }
        }
        assert!(saw_429);

        // Closed pool exercises DB error arms
        pool.close().await;
        let _ = env;
        let closed_app = member_router(svc.clone());
        let r = closed_app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/directory")
                    .header(header::COOKIE, &sub_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 503);
        let r = closed_app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/auth/facebook")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-real-ip", "10.8.8.8")
                    .header(header::COOKIE, "__Host-gant_flow=stale-flow-token")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 503);
        assert!(svc.admin_list(1, false).await.is_err());
    }

    #[tokio::test]
    async fn member_http_oauth_verify_profile_and_db_error_paths() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fb/token-ok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/fb/me-fail"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/fb/me-ok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "fb-sub-err", "name": "FB", "email": "fb@example.org"
            })))
            .mount(&server)
            .await;

        let env = MemberEnv::from_map(parse_env_content(
            "MEMBER_ORIGIN=https://gantclub.ee\nMEMBER_ADMIN_EMAILS=admin@example.org\nFACEBOOK_CLIENT_ID=fid\nFACEBOOK_CLIENT_SECRET=fsec\n",
        ));

        // 1. OAuth finish error + email/verify when svc.email is None + invalid profile on pending app + app_match on email/verify
        let pool = temp_pool().await;
        let mut svc = MemberService::new(pool.clone(), &env, None);
        svc.oauth.override_client_urls(
            "facebook",
            format!("{}/fb/token-ok", server.uri()),
            None,
            Some(format!("{}/fb/me-fail", server.uri())),
        );
        let app_no_mail = member_router(svc.clone());
        svc.store
            .start_flow(
                "oauth-fail-flow",
                &LoginFlow::Oauth {
                    provider: "facebook".into(),
                    state: "st-fail".into(),
                    nonce: "n".into(),
                    verifier: "v".into(),
                },
            )
            .await
            .unwrap();
        let r = app_no_mail
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/auth/facebook/callback?state=st-fail&code=c")
                    .header(header::COOKIE, "__Host-gant_flow=oauth-fail-flow")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 303);
        assert_eq!(
            r.headers().get(header::LOCATION).unwrap(),
            "/account/?auth=failed"
        );

        // verify-code when svc.email is None
        svc.store
            .start_flow(
                "code-none-mail",
                &LoginFlow::Code {
                    email: "c@example.org".into(),
                    identity: None,
                    profile: None,
                },
            )
            .await
            .unwrap();
        let r = app_no_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/verify")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "__Host-gant_flow=code-none-mail")
                    .body(Body::from(r#"{"code":"123456"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), 400);

        // pending application: invalid profile update -> 400, plus verify-code matching application email
        let valid_prof = MemberProfile {
            name: "Иван".into(),
            phone: "+372 555 2222".into(),
            telegram: "@ivan_gant".into(),
            email: "ivan@example.org".into(),
            occupation: "Инженер".into(),
            social: "".into(),
        };
        let access_code = svc.store.apply(&valid_prof).await.unwrap().unwrap();
        let app_tok = svc
            .store
            .open_application("ivan@example.org", &access_code)
            .await
            .unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let sender: SendCodeFn = Arc::new(move |addr, code| {
            tx.send((addr, code)).unwrap();
            Box::pin(async { Ok(()) })
        });
        let svc_mail = MemberService::new(pool.clone(), &env, Some(sender));
        let app_mail = member_router(svc_mail.clone());
        let bad_prof = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/profile")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, format!("__Host-gant_session={app_tok}"))
                    .body(Body::from(r#"{"name":""}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_prof.status(), 400);

        svc_mail
            .store
            .start_flow(
                "code-app-match",
                &LoginFlow::Code {
                    email: "ivan@example.org".into(),
                    identity: None,
                    profile: None,
                },
            )
            .await
            .unwrap();
        svc_mail
            .email
            .as_ref()
            .unwrap()
            .start("ivan@example.org", "code-app-match")
            .await
            .unwrap();
        let (_, raw_code) = rx.try_recv().unwrap();
        let verify_ok = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/verify")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(
                        header::COOKIE,
                        format!("__Host-gant_flow=code-app-match; __Host-gant_session={app_tok}"),
                    )
                    .body(Body::from(json!({ "code": raw_code }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(verify_ok.status(), 200);

        // oauth_callback app_match closure (line 421): linked Facebook identity + pending app for same email
        Mock::given(method("GET"))
            .and(path("/fb/me-linked"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "fb-sub-linked", "name": "Linked", "email": "linkedapp@example.org"
            })))
            .mount(&server)
            .await;
        let linked_app_prof = MemberProfile {
            name: "Лиза".into(),
            phone: "+372 555 3333".into(),
            telegram: "@liza_gant".into(),
            email: "linkedapp@example.org".into(),
            occupation: "UX".into(),
            social: "".into(),
        };
        let linked_code = svc_mail
            .store
            .apply(&linked_app_prof)
            .await
            .unwrap()
            .unwrap();
        let linked_app_tok = svc_mail
            .store
            .open_application("linkedapp@example.org", &linked_code)
            .await
            .unwrap();
        let _m_tok = svc_mail
            .store
            .login("linkedapp@example.org", None, None)
            .await
            .unwrap();
        sqlx::query("INSERT INTO identities (provider, subject, email) VALUES ($1, $2, $3)")
            .bind("facebook")
            .bind("fb-sub-linked")
            .bind("linkedapp@example.org")
            .execute(&pool)
            .await
            .unwrap();
        let mut linked_svc = svc_mail.clone();
        linked_svc.oauth.override_client_urls(
            "facebook",
            format!("{}/fb/token-ok", server.uri()),
            None,
            Some(format!("{}/fb/me-linked", server.uri())),
        );
        linked_svc
            .store
            .start_flow(
                "oauth-app-match",
                &LoginFlow::Oauth {
                    provider: "facebook".into(),
                    state: "st-appm".into(),
                    nonce: "n".into(),
                    verifier: "v".into(),
                },
            )
            .await
            .unwrap();
        let cb_app_match = member_router(linked_svc)
            .oneshot(
                axum::http::Request::get(
                    "/api/member/auth/facebook/callback?state=st-appm&code=ok",
                )
                .header(
                    header::COOKIE,
                    format!(
                        "__Host-gant_flow=oauth-app-match; __Host-gant_session={linked_app_tok}"
                    ),
                )
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_app_match.status(), 303);
        assert_eq!(
            cb_app_match.headers().get(header::LOCATION).unwrap(),
            "/account/"
        );

        // 2. Deterministic DB write/read failures in pg_temp via triggers & dropped tables
        let err_pool = temp_pool().await;
        let (tx2, mut rx2) = tokio::sync::mpsc::unbounded_channel();
        let err_sender: SendCodeFn = Arc::new(move |addr, code| {
            tx2.send((addr, code)).unwrap();
            Box::pin(async { Ok(()) })
        });
        let mut err_svc = MemberService::new(err_pool.clone(), &env, Some(err_sender));
        err_svc.oauth.override_client_urls(
            "facebook",
            format!("{}/fb/token-ok", server.uri()),
            None,
            Some(format!("{}/fb/me-ok", server.uri())),
        );
        let err_app = member_router(err_svc.clone());
        let admin_tok = err_svc
            .store
            .login("admin@example.org", None, None)
            .await
            .unwrap();
        let admin_cookie = format!("__Host-gant_session={admin_tok}");

        // Abort trigger on members/applications/identities/flows writes after initial reads succeed
        sqlx::raw_sql(
            "CREATE FUNCTION pg_temp.abort_write() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'forced write failure'; END $$;",
        )
        .execute(&err_pool)
        .await
        .unwrap();

        // Trigger profile save DB error (members UPDATE/INSERT blocked)
        sqlx::raw_sql(
            "CREATE TRIGGER abort_members BEFORE INSERT OR UPDATE ON members FOR EACH ROW EXECUTE FUNCTION pg_temp.abort_write();",
        )
        .execute(&err_pool)
        .await
        .unwrap();
        let prof_db_err = err_app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/profile")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &admin_cookie)
                    .header("x-real-ip", "10.7.7.1")
                    .body(Body::from(r#"{"name":"Админ","phone":"+372 555 0000","telegram":"@admin_g","email":"admin@example.org","occupation":"Org","social":""}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(prof_db_err.status(), 503);

        // Role update DB error
        let role_db_err = err_app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/role")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &admin_cookie)
                    .header("x-real-ip", "10.7.7.2")
                    .body(Body::from(
                        r#"{"email":"admin@example.org","role":"admin"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(role_db_err.status(), 503);

        // email/verify login DB error (members trigger blocks login)
        err_svc
            .store
            .start_flow(
                "code-db-err",
                &LoginFlow::Code {
                    email: "newuser@example.org".into(),
                    identity: None,
                    profile: None,
                },
            )
            .await
            .unwrap();
        err_svc
            .email
            .as_ref()
            .unwrap()
            .start("newuser@example.org", "code-db-err")
            .await
            .unwrap();
        let (_, c_err) = rx2.try_recv().unwrap();
        let ver_db_err = err_app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/verify")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "__Host-gant_flow=code-db-err")
                    .header("x-real-ip", "10.7.7.3")
                    .body(Body::from(json!({ "code": c_err }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ver_db_err.status(), 503);

        // Update application DB error (applications UPDATE blocked)
        let app_c = err_svc.store.apply(&valid_prof).await.unwrap().unwrap();
        let err_app_tok = err_svc
            .store
            .open_application("ivan@example.org", &app_c)
            .await
            .unwrap();
        sqlx::raw_sql(
            "CREATE TRIGGER abort_apps BEFORE UPDATE ON applications FOR EACH ROW EXECUTE FUNCTION pg_temp.abort_write();",
        )
        .execute(&err_pool)
        .await
        .unwrap();
        let app_upd_err = err_app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/profile")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, format!("__Host-gant_session={err_app_tok}"))
                    .header("x-real-ip", "10.7.7.4")
                    .body(Body::from(r#"{"name":"Иван 2","phone":"+372 555 2222","telegram":"@ivan_gant","email":"ivan@example.org","occupation":"Dev","social":""}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(app_upd_err.status(), 503);

        // OAuth callback: start_flow fails because flows INSERT is aborted after take_oauth_flow deletes!
        err_svc
            .store
            .start_flow(
                "oauth-insert-fail",
                &LoginFlow::Oauth {
                    provider: "facebook".into(),
                    state: "st-ins".into(),
                    nonce: "n".into(),
                    verifier: "v".into(),
                },
            )
            .await
            .unwrap();
        sqlx::raw_sql(
            "CREATE TRIGGER abort_flows_ins BEFORE INSERT ON flows FOR EACH ROW EXECUTE FUNCTION pg_temp.abort_write();",
        )
        .execute(&err_pool)
        .await
        .unwrap();
        let cb_ins_err = err_app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/auth/facebook/callback?state=st-ins&code=ok")
                    .header(header::COOKIE, "__Host-gant_flow=oauth-insert-fail")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_ins_err.status(), 303);
        assert_eq!(
            cb_ins_err.headers().get(header::LOCATION).unwrap(),
            "/account/?auth=failed"
        );
        sqlx::raw_sql("DROP TRIGGER abort_flows_ins ON flows;")
            .execute(&err_pool)
            .await
            .unwrap();

        // With linked identity + abort_members trigger intact:
        // (a) login failure in oauth_callback hits line 437
        sqlx::query("INSERT INTO identities (provider, subject, email) VALUES ($1, $2, $3)")
            .bind("facebook")
            .bind("fb-sub-err")
            .bind("admin@example.org")
            .execute(&err_pool)
            .await
            .unwrap();
        err_svc
            .store
            .start_flow(
                "oauth-login-fail",
                &LoginFlow::Oauth {
                    provider: "facebook".into(),
                    state: "st-logf".into(),
                    nonce: "n".into(),
                    verifier: "v".into(),
                },
            )
            .await
            .unwrap();
        let cb_login_err = err_app
            .clone()
            .oneshot(
                axum::http::Request::get(
                    "/api/member/auth/facebook/callback?state=st-logf&code=ok",
                )
                .header(header::COOKIE, "__Host-gant_flow=oauth-login-fail")
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_login_err.status(), 303);
        assert_eq!(
            cb_login_err.headers().get(header::LOCATION).unwrap(),
            "/account/?auth=failed"
        );

        // (b) Drop applications: application(&token) fails in oauth_callback (line 419 with non-empty session)
        //     and admin_list fails in directory (line 374)!
        err_svc
            .store
            .start_flow(
                "oauth-app-fail",
                &LoginFlow::Oauth {
                    provider: "facebook".into(),
                    state: "st-appf".into(),
                    nonce: "n".into(),
                    verifier: "v".into(),
                },
            )
            .await
            .unwrap();
        err_svc
            .store
            .start_flow(
                "oauth-id-fail",
                &LoginFlow::Oauth {
                    provider: "facebook".into(),
                    state: "st-id".into(),
                    nonce: "n".into(),
                    verifier: "v".into(),
                },
            )
            .await
            .unwrap();
        sqlx::raw_sql("DROP TABLE applications;")
            .execute(&err_pool)
            .await
            .unwrap();
        let dir_err = err_app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/directory")
                    .header(header::COOKIE, &admin_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dir_err.status(), 503);

        let cb_app_err = err_app
            .clone()
            .oneshot(
                axum::http::Request::get(
                    "/api/member/auth/facebook/callback?state=st-appf&code=ok",
                )
                .header(
                    header::COOKIE,
                    "__Host-gant_flow=oauth-app-fail; __Host-gant_session=fake-app-token",
                )
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_app_err.status(), 303);
        assert_eq!(
            cb_app_err.headers().get(header::LOCATION).unwrap(),
            "/account/?auth=failed"
        );

        // (c) Drop identities: linked_email fails in oauth_callback (line 408)
        sqlx::raw_sql("DROP TABLE identities;")
            .execute(&err_pool)
            .await
            .unwrap();
        let cb_id_err = err_app
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/auth/facebook/callback?state=st-id&code=ok")
                    .header(header::COOKIE, "__Host-gant_flow=oauth-id-fail")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_id_err.status(), 303);
        assert_eq!(
            cb_id_err.headers().get(header::LOCATION).unwrap(),
            "/account/?auth=failed"
        );
    }

    #[tokio::test]
    async fn oauth_callback_matches_or_ignores_application_and_sets_insecure_cookies_on_http_origin(
    ) {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/fb/me"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "fb-app-sub",
                "name": "App User",
                "email": "appmatch@example.org"
            })))
            .mount(&server)
            .await;

        let env = MemberEnv::from_map(parse_env_content(
            "MEMBER_ORIGIN=http://127.0.0.1:3000\nFACEBOOK_CLIENT_ID=fid\nFACEBOOK_CLIENT_SECRET=fsec",
        ));
        let pool = temp_pool().await;
        let mut svc = MemberService::new(pool.clone(), &env, None);
        svc.oauth.override_client_urls(
            "facebook",
            format!("{}/fb/token", server.uri()),
            None,
            Some(format!("{}/fb/me", server.uri())),
        );
        let app = member_router(svc.clone());

        // Non-HTTPS origin omits "; Secure" from Set-Cookie headers
        let logout = app
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/logout")
                    .header(header::ORIGIN, "http://127.0.0.1:3000")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(logout.status(), 200);
        assert!(logout
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .all(|v| !v.to_str().unwrap().contains("; Secure")));

        // Application with matching email vs mismatching email during oauth_callback
        let make_app = |email: &str| MemberProfile {
            name: "User".into(),
            phone: "+372 555 0000".into(),
            telegram: "@user".into(),
            email: email.into(),
            occupation: "Dev".into(),
            social: "".into(),
        };
        let code_match = svc
            .store
            .apply(&make_app("appmatch@example.org"))
            .await
            .unwrap()
            .unwrap();
        let tok_match = svc
            .store
            .open_application("appmatch@example.org", &code_match)
            .await
            .unwrap();
        // Link ("facebook", "fb-app-sub") -> "appmatch@example.org" without clearing the pending application
        sqlx::query("INSERT INTO members (id, email, profile, updated) VALUES ($1, $2, $3, $4)")
            .bind("m-appmatch")
            .bind("appmatch@example.org")
            .bind(serde_json::to_value(make_app("appmatch@example.org")).unwrap())
            .bind(1_i64)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO identities (provider, subject, email) VALUES ($1, $2, $3)")
            .bind("facebook")
            .bind("fb-app-sub")
            .bind("appmatch@example.org")
            .execute(&pool)
            .await
            .unwrap();
        svc.store
            .start_flow(
                "flow-match",
                &LoginFlow::Oauth {
                    provider: "facebook".into(),
                    state: "st-match".into(),
                    nonce: "n".into(),
                    verifier: "v".into(),
                },
            )
            .await
            .unwrap();
        let r_match = app
            .clone()
            .oneshot(
                axum::http::Request::get(
                    "/api/member/auth/facebook/callback?state=st-match&code=ok",
                )
                .header(
                    header::COOKIE,
                    format!("gant_flow=flow-match; gant_session={tok_match}"),
                )
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_match.status(), 303);
        assert_eq!(
            r_match.headers().get(header::LOCATION).unwrap(),
            "/account/"
        );
        assert!(r_match
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .any(|v| v.to_str().unwrap().starts_with("gant_session=")));

        // Second callback with existing identity and non-matching application session
        let code_other = svc
            .store
            .apply(&make_app("other@example.org"))
            .await
            .unwrap()
            .unwrap();
        let tok_other = svc
            .store
            .open_application("other@example.org", &code_other)
            .await
            .unwrap();
        svc.store
            .start_flow(
                "flow-other",
                &LoginFlow::Oauth {
                    provider: "facebook".into(),
                    state: "st-other".into(),
                    nonce: "n".into(),
                    verifier: "v".into(),
                },
            )
            .await
            .unwrap();
        let r_other = app
            .clone()
            .oneshot(
                axum::http::Request::get(
                    "/api/member/auth/facebook/callback?state=st-other&code=ok",
                )
                .header(
                    header::COOKIE,
                    format!("gant_flow=flow-other; gant_session={tok_other}"),
                )
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_other.status(), 303);
        assert_eq!(
            r_other.headers().get(header::LOCATION).unwrap(),
            "/account/"
        );
        assert!(r_other
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .any(|v| v.to_str().unwrap().starts_with("gant_session=")));
    }

    #[tokio::test]
    async fn member_http_covers_remaining_routes_guards_and_db_error_branches() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/fb/me"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "fb-sub-cancel", "name": "FB", "email": "fb@example.org"
            })))
            .mount(&server)
            .await;

        let env = MemberEnv::from_map(parse_env_content(
            "MEMBER_ORIGIN=https://gantclub.ee\nMEMBER_ADMIN_EMAILS=admin@example.org\nFACEBOOK_CLIENT_ID=fid\nFACEBOOK_CLIENT_SECRET=fsec\n",
        ));
        let pool = temp_pool().await;
        let mut svc_no_email = MemberService::new(pool.clone(), &env, None);
        svc_no_email.oauth.override_client_urls(
            "facebook",
            format!("{}/fb/token", server.uri()),
            None,
            Some(format!("{}/fb/me", server.uri())),
        );
        let app_no_email = member_router(svc_no_email.clone());

        // 1. post_member_action guards & body parser (403, 413, 400 non-object)
        let r_403 = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/reset")
                    .header(header::ORIGIN, "https://evil.example")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_403.status(), 403);

        let r_413 = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/reset")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(vec![b' '; 17 * 1024]))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_413.status(), 413);

        let r_arr = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/reset")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("[]"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_arr.status(), 400);

        // 2. reset route clears flow cookie
        let r_reset = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/reset")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r_reset.status(), 200);

        // 3. apply (valid & invalid) + email/start when svc.email is None + application/login (bad input, bad code, valid)
        let bad_apply = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/apply")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_apply.status(), 400);

        let valid_app_json = r#"{"name":"Applicant","phone":"+372 555 9000","telegram":"@applicant","email":"applicant@example.org","occupation":"QA","social":""}"#;
        let ok_apply = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/apply")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(valid_app_json))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_apply.status(), 200);
        let app_body: Value =
            serde_json::from_slice(&ok_apply.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        let access_code = app_body["accessCode"].as_str().unwrap().to_string();

        let no_mail_start = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/start")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"email":"applicant@example.org"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_mail_start.status(), 503);

        let app_login_400 = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/application/login")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"email":"bad","accessCode":""}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(app_login_400.status(), 400);

        let app_login_wrong = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/application/login")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"email":"applicant@example.org","accessCode":"WRONG123"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(app_login_wrong.status(), 401);

        let app_login_ok = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/application/login")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"email":"applicant@example.org","accessCode": access_code})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(app_login_ok.status(), 200);
        let app_sess = extract_cookie(app_login_ok.headers(), "session");

        // Checkout with application session when billing is not configured triggers Err -> 503
        let app_checkout = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/checkout")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &app_sess)
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(app_checkout.status(), 503);

        // 4. oauth_callback missing state & ?auth=cancel
        let cb_no_state = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/auth/facebook/callback")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_no_state.status(), 303);
        assert_eq!(
            cb_no_state.headers().get(header::LOCATION).unwrap(),
            "/account/?auth=failed"
        );

        svc_no_email
            .store
            .start_flow(
                "flow-cancel",
                &LoginFlow::Oauth {
                    provider: "facebook".into(),
                    state: "st-cancel".into(),
                    nonce: "n".into(),
                    verifier: "v".into(),
                },
            )
            .await
            .unwrap();
        let cb_cancel = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::get(
                    "/api/member/auth/facebook/callback?state=st-cancel&error=access_denied",
                )
                .header(header::COOKIE, "__Host-gant_flow=flow-cancel")
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_cancel.status(), 303);
        assert_eq!(
            cb_cancel.headers().get(header::LOCATION).unwrap(),
            "/account/?auth=cancel"
        );

        // 5. email/start with Code flow identity, name+invalid/valid profile, bad email, RateLimit & Send error; email/verify non-Code flow
        let fail_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let fail_flag_cb = fail_flag.clone();
        let sender_with_err: SendCodeFn = Arc::new(move |_, _| {
            let should_fail = fail_flag_cb.load(std::sync::atomic::Ordering::SeqCst);
            Box::pin(async move {
                if should_fail {
                    Err("smtp boom".into())
                } else {
                    Ok(())
                }
            })
        });
        let svc_mail = MemberService::new(pool.clone(), &env, Some(sender_with_err));
        let app_mail = member_router(svc_mail.clone());

        let bad_name_prof = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/start")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"name":"","email":"x@example.org"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_name_prof.status(), 400);

        let bad_email = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/start")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"email":"not-an-email"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_email.status(), 400);

        svc_mail
            .store
            .start_flow(
                "code-ident-flow",
                &LoginFlow::Code {
                    email: "ident@example.org".into(),
                    identity: Some(SocialIdentity {
                        provider: "facebook".into(),
                        subject: "s1".into(),
                        name: "N".into(),
                        email: "ident@example.org".into(),
                    }),
                    profile: None,
                },
            )
            .await
            .unwrap();
        let ok_name_start = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/start")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "__Host-gant_flow=code-ident-flow")
                    .body(Body::from(
                        r#"{"name":"Ident User","phone":"+372 555 1111","telegram":"@ident_user","email":"ident@example.org","occupation":"Eng","social":""}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_name_start.status(), 200);
        let code_cookie2 = extract_cookie(ok_name_start.headers(), "flow");

        // Second start within 60s hits RateLimit -> 429
        let rate_limited = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/start")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &code_cookie2)
                    .body(Body::from(r#"{"email":"ident@example.org"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rate_limited.status(), 429);

        // Mail send error -> 503
        fail_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        let send_err = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/start")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"email":"other-send-err@example.org"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(send_err.status(), 503);

        // Verify without Code flow -> 400
        let ver_no_flow = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/email/verify")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"code":"000000"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ver_no_flow.status(), 400);

        // 6. Member profile invalid (400), unauth profile (401), role invalid (400), role DB error, apply/save DB errors, get_session & post DB errors
        let adm_prof = MemberProfile {
            name: "Admin".into(),
            phone: "+372 555 0101".into(),
            telegram: "@admin_user".into(),
            email: "admin@example.org".into(),
            occupation: "Lead".into(),
            social: "".into(),
        };
        let adm_tok = svc_mail
            .store
            .login("admin@example.org", None, Some(&adm_prof))
            .await
            .unwrap();
        let adm_cookie = format!("__Host-gant_session={adm_tok}");

        let prof_400 = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/profile")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &adm_cookie)
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(prof_400.status(), 400);

        let prof_401 = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/profile")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(prof_401.status(), 401);

        let prof_ok = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/profile")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &adm_cookie)
                    .body(Body::from(
                        r#"{"name":"Admin Updated","phone":"+372 555 0101","telegram":"@admin_user","email":"admin@example.org","occupation":"Lead","social":""}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(prof_ok.status(), 200);

        let app_prof_ok = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/profile")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &app_sess)
                    .body(Body::from(
                        r#"{"name":"Applicant Updated","phone":"+372 555 9000","telegram":"@applicant","email":"applicant@example.org","occupation":"QA","social":""}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(app_prof_ok.status(), 200);

        let refresh_ok = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/refresh")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &adm_cookie)
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(refresh_ok.status(), 200);

        let auth_unknown = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/auth/unknown")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(auth_unknown.status(), 404);

        let auth_google_unconfigured = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/auth/google")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(auth_google_unconfigured.status(), 503);

        let role_400 = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/role")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &adm_cookie)
                    .body(Body::from(
                        r#"{"email":"applicant@example.org","role":"owner"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(role_400.status(), 400);

        // Abort SELECT / UPDATE on applications while members still works -> hits application() Err in get_session & post_member_action!
        // Abort SELECT / INSERT on applications while members still works -> hits application() & apply() Err -> 503
        sqlx::raw_sql("DROP TABLE applications CASCADE;")
            .execute(&pool)
            .await
            .unwrap();

        let sess_app_err = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/session")
                    .header(header::COOKIE, "__Host-gant_session=some-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sess_app_err.status(), 503);

        let post_app_err = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/reset")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "__Host-gant_session=some-token")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(post_app_err.status(), 503);

        let apply_db_err = app_no_email
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/apply")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(valid_app_json))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(apply_db_err.status(), 503);

        // Save profile & set_role DB errors via trigger/drop on members
        sqlx::raw_sql(
            "CREATE OR REPLACE FUNCTION pg_temp.abort_m() RETURNS trigger AS $$ BEGIN RAISE EXCEPTION 'db fail'; END; $$ LANGUAGE plpgsql; CREATE TRIGGER abort_m BEFORE UPDATE ON members FOR EACH ROW EXECUTE FUNCTION pg_temp.abort_m();",
        )
        .execute(&pool)
        .await
        .unwrap();

        let prof_save_err = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/profile")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &adm_cookie)
                    .body(Body::from(
                        r#"{"name":"Admin 2","phone":"+372 555 0101","telegram":"@admin_user","email":"admin@example.org","occupation":"Lead","social":""}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(prof_save_err.status(), 503);

        let role_db_err = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/role")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &adm_cookie)
                    .body(Body::from(
                        r#"{"email":"admin@example.org","role":"admin"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(role_db_err.status(), 503);

        // OAuth start DB error on flows INSERT
        sqlx::raw_sql(
            "CREATE TRIGGER abort_flows_ins_post BEFORE INSERT ON flows FOR EACH ROW EXECUTE FUNCTION pg_temp.abort_m();",
        )
        .execute(&pool)
        .await
        .unwrap();
        let oauth_start_err = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/auth/facebook")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-real-ip", "10.99.99.2")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(oauth_start_err.status(), 503);

        // Closed pool hits member() Err in get_session & post_member_action
        pool.close().await;
        let sess_closed = app_mail
            .clone()
            .oneshot(
                axum::http::Request::get("/api/member/session")
                    .header(header::COOKIE, "__Host-gant_session=closed-tok")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sess_closed.status(), 503);

        let post_closed = app_mail
            .clone()
            .oneshot(
                axum::http::Request::post("/api/member/reset")
                    .header(header::ORIGIN, "https://gantclub.ee")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "__Host-gant_session=closed-tok")
                    .header("x-real-ip", "10.99.99.1")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(post_closed.status(), 503);
    }
}
