//! OAuth 2.0 / OIDC login flows for Google, Facebook, and Telegram with PKCE `S256` and JWKS verification.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine as _,
};
use dara_http_client::HttpClientConfig;
use hmac::{Hmac, KeyInit, Mac};
use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
use serde_json::Value;
use sha2::{Digest, Sha256};
use url::Url;

use crate::{config::MemberEnv, member::email::normalize_email};

type HmacSha256 = Hmac<Sha256>;

const TELEGRAM_ISSUER: &str = "https://oauth.telegram.org";

#[derive(Debug, Clone)]
pub struct OAuthIdentity {
    pub subject: String,
    pub name: String,
    pub email: String,
    pub email_verified: bool,
}

impl OAuthIdentity {
    /// Third-party addresses on Google accounts still need the club's email challenge.
    pub fn verified_gmail(&self, provider: &str) -> Option<String> {
        if provider != "google" || !self.email_verified {
            return None;
        }
        normalize_email(&self.email)
            .filter(|e| e.ends_with("@gmail.com") || e.ends_with("@googlemail.com"))
    }
}

#[derive(Clone)]
struct OAuthClientConfig {
    id: String,
    secret: String,
    redirect: String,
    token_url: String,
    jwks_url: Option<String>,
    profile_url: Option<String>,
}

#[derive(Clone)]
struct CachedJwks {
    fetched_at: i64,
    set: JwkSet,
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0)
}

#[derive(Clone)]
pub struct MemberOAuth {
    http: reqwest::Client,
    clients: HashMap<String, OAuthClientConfig>,
    jwks_cache: Arc<Mutex<HashMap<String, CachedJwks>>>,
}

impl MemberOAuth {
    #[must_use]
    pub fn from_env(env: &MemberEnv, origin: &str) -> Self {
        let http = HttpClientConfig::new()
            .with_timeout(Duration::from_secs(10))
            .with_user_agent("gantclub-backend/0.1")
            .build_client()
            .expect("static HTTP client config");
        let mut clients = HashMap::new();
        for (provider, token_url, jwks_url, profile_url) in [
            (
                "google",
                "https://oauth2.googleapis.com/token",
                Some("https://www.googleapis.com/oauth2/v3/certs"),
                None,
            ),
            (
                "facebook",
                "https://graph.facebook.com/v27.0/oauth/access_token",
                None,
                Some("https://graph.facebook.com/v27.0/me"),
            ),
            (
                "telegram",
                "https://oauth.telegram.org/token",
                Some("https://oauth.telegram.org/.well-known/jwks.json"),
                None,
            ),
        ] {
            let prefix = provider.to_uppercase();
            let id = env.get(&format!("{prefix}_CLIENT_ID"));
            let secret = env.get(&format!("{prefix}_CLIENT_SECRET"));
            if let (Some(id), Some(secret)) = (id, secret) {
                let redirect = format!("{origin}/api/member/auth/{provider}/callback");
                clients.insert(
                    provider.to_string(),
                    OAuthClientConfig {
                        id,
                        secret,
                        redirect,
                        token_url: token_url.into(),
                        jwks_url: jwks_url.map(String::from),
                        profile_url: profile_url.map(String::from),
                    },
                );
            }
        }
        Self {
            http,
            clients,
            jwks_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    #[must_use]
    pub fn providers(&self) -> Vec<String> {
        ["google", "facebook", "telegram"]
            .into_iter()
            .filter(|p| self.clients.contains_key(*p))
            .map(ToOwned::to_owned)
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn override_client_urls(
        &mut self,
        provider: &str,
        token_url: String,
        jwks_url: Option<String>,
        profile_url: Option<String>,
    ) {
        if let Some(cfg) = self.clients.get_mut(provider) {
            cfg.token_url = token_url;
            cfg.jwks_url = jwks_url;
            cfg.profile_url = profile_url;
        }
    }

    pub fn start(
        &self,
        provider: &str,
        state: &str,
        nonce: &str,
        verifier: &str,
    ) -> Result<String, String> {
        let cfg = self
            .clients
            .get(provider)
            .ok_or_else(|| "OAuth provider not configured".to_string())?;
        let (auth_url, scope) = match provider {
            "google" => (
                "https://accounts.google.com/o/oauth2/v2/auth",
                "openid email profile",
            ),
            "facebook" => (
                "https://www.facebook.com/v27.0/dialog/oauth",
                "public_profile,email",
            ),
            "telegram" => ("https://oauth.telegram.org/auth", "openid profile"),
            _ => return Err("Unknown OAuth provider".to_string()),
        };
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = Url::parse(auth_url).expect("static oauth auth_url");
        {
            let mut qp = url.query_pairs_mut();
            qp.append_pair("client_id", &cfg.id)
                .append_pair("redirect_uri", &cfg.redirect)
                .append_pair("response_type", "code")
                .append_pair("scope", scope)
                .append_pair("state", state)
                .append_pair("code_challenge_method", "S256")
                .append_pair("code_challenge", &challenge);
            if provider != "facebook" {
                qp.append_pair("nonce", nonce);
            }
        }
        Ok(url.to_string())
    }

    async fn fetch_jwks(&self, url: &str) -> Result<JwkSet, String> {
        {
            let guard = self
                .jwks_cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(entry) = guard.get(url) {
                if now_secs() - entry.fetched_at < 3600 {
                    return Ok(entry.set.clone());
                }
            }
        }
        let set: JwkSet = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let mut guard = self
            .jwks_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.insert(
            url.to_string(),
            CachedJwks {
                fetched_at: now_secs(),
                set: set.clone(),
            },
        );
        Ok(set)
    }

    pub async fn finish(
        &self,
        provider: &str,
        code: &str,
        nonce: &str,
        verifier: &str,
    ) -> Result<OAuthIdentity, String> {
        let cfg = self
            .clients
            .get(provider)
            .ok_or_else(|| "OAuth provider not configured".to_string())?;
        let mut form = vec![
            ("grant_type", "authorization_code".to_string()),
            ("client_id", cfg.id.clone()),
            ("redirect_uri", cfg.redirect.clone()),
            ("code", code.to_string()),
            ("code_verifier", verifier.to_string()),
        ];
        let mut req = self
            .http
            .post(&cfg.token_url)
            .header("accept", "application/json");
        if provider == "telegram" {
            let basic = STANDARD.encode(format!("{}:{}", cfg.id, cfg.secret));
            req = req.header("authorization", format!("Basic {basic}"));
        } else {
            form.push(("client_secret", cfg.secret.clone()));
        }
        let tokens: Value = req
            .form(&form)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        if tokens.get("error").is_some() {
            return Err("Invalid OAuth response".to_string());
        }

        if provider == "facebook" {
            let access_token = tokens
                .get("access_token")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Missing Facebook access token".to_string())?;
            let mut mac =
                HmacSha256::new_from_slice(cfg.secret.as_bytes()).expect("HMAC accepts any key");
            mac.update(access_token.as_bytes());
            let proof = hex::encode(mac.finalize().into_bytes());
            let me_url = cfg
                .profile_url
                .as_deref()
                .unwrap_or("https://graph.facebook.com/v27.0/me");
            let profile: Value = self
                .http
                .get(format!(
                    "{me_url}?fields=id,name,email&appsecret_proof={proof}"
                ))
                .bearer_auth(access_token)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .error_for_status()
                .map_err(|e| e.to_string())?
                .json()
                .await
                .map_err(|e| e.to_string())?;
            if profile.get("error").is_some() {
                return Err("Invalid Facebook profile".to_string());
            }
            return parse_identity(
                profile.get("id").and_then(|v| v.as_str()),
                profile.get("name").and_then(|v| v.as_str()),
                profile.get("email").and_then(|v| v.as_str()),
                false,
            );
        }

        let id_token = tokens
            .get("id_token")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Missing ID token".to_string())?;
        let jwks_url = cfg.jwks_url.as_deref().ok_or("Missing OIDC key endpoint")?;
        let (issuers, algs): (&[&str], &[Algorithm]) = match provider {
            "google" => (
                &["https://accounts.google.com", "accounts.google.com"],
                &[Algorithm::RS256],
            ),
            "telegram" => (&[TELEGRAM_ISSUER], &[Algorithm::RS256, Algorithm::ES256]),
            _ => return Err("Unknown provider".to_string()),
        };

        let header = decode_header(id_token).map_err(|e| e.to_string())?;
        if !algs.contains(&header.alg) {
            return Err("Disallowed JWT algorithm".to_string());
        }
        let jwks = self.fetch_jwks(jwks_url).await?;
        let jwk = if let Some(kid) = &header.kid {
            jwks.find(kid)
        } else {
            jwks.keys.first()
        }
        .ok_or_else(|| "Signing key not found".to_string())?;
        let key = DecodingKey::from_jwk(jwk).map_err(|e| e.to_string())?;
        let mut validation = Validation::new(header.alg);
        validation.set_audience(&[cfg.id.as_str()]);
        validation.set_issuer(issuers);
        validation.set_required_spec_claims(&["sub", "exp", "aud", "iss"]);

        let claims = decode::<Value>(id_token, &key, &validation)
            .map_err(|e| e.to_string())?
            .claims;
        // jsonwebtoken does not enforce iat via required_spec_claims.
        if claims["iat"]
            .as_i64()
            .is_none_or(|iat| iat > now_secs() + 60)
        {
            return Err("Invalid ID token issue time".to_string());
        }
        if claims.get("nonce").and_then(|v| v.as_str()) != Some(nonce) {
            return Err("Invalid OAuth nonce".to_string());
        }
        parse_identity(
            claims.get("sub").and_then(|v| v.as_str()),
            claims.get("name").and_then(|v| v.as_str()),
            claims.get("email").and_then(|v| v.as_str()),
            claims["email_verified"] == true || claims["email_verified"] == "true",
        )
    }
}

fn parse_identity(
    subject: Option<&str>,
    name: Option<&str>,
    email: Option<&str>,
    email_verified: bool,
) -> Result<OAuthIdentity, String> {
    let sub = subject
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 255)
        .ok_or_else(|| "Invalid OAuth subject".to_string())?;
    Ok(OAuthIdentity {
        subject: sub.to_string(),
        name: name.unwrap_or("").trim().to_string(),
        email: email.unwrap_or("").trim().to_string(),
        email_verified,
    })
}

#[cfg(test)]
mod tests;
