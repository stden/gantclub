use super::{parse_identity, OAuthIdentity};

fn identity(email: &str, verified: bool) -> OAuthIdentity {
    OAuthIdentity {
        subject: "sub".to_string(),
        name: "Anna".to_string(),
        email: email.to_string(),
        email_verified: verified,
    }
}

#[test]
fn verified_google_gmail_is_normalized() {
    let id = identity("  Guest@Gmail.com ", true);
    assert_eq!(
        id.verified_gmail("google").as_deref(),
        Some("guest@gmail.com")
    );
    assert_eq!(
        identity("guest@googlemail.com", true)
            .verified_gmail("google")
            .as_deref(),
        Some("guest@googlemail.com")
    );
}

#[test]
fn unverified_or_non_google_addresses_stay_untrusted() {
    assert!(identity("guest@gmail.com", false)
        .verified_gmail("google")
        .is_none());
    assert!(identity("guest@gmail.com", true)
        .verified_gmail("facebook")
        .is_none());
    assert!(identity("guest@example.org", true)
        .verified_gmail("google")
        .is_none());
    assert!(identity("not-an-email", true)
        .verified_gmail("google")
        .is_none());
}

#[test]
fn parse_identity_trims_fields_and_rejects_an_empty_subject() {
    let id =
        parse_identity(Some("  sub  "), Some(" Anna "), Some(" a@b.co "), true).expect("identity");
    assert_eq!(id.subject, "sub");
    assert_eq!(id.name, "Anna");
    assert_eq!(id.email, "a@b.co");
    assert!(id.email_verified);
    assert!(parse_identity(Some("   "), None, None, false).is_err());
}

#[tokio::test]
async fn google_exchanges_the_code_and_validates_signed_identity_tokens() {
    use super::{now_secs, MemberEnv, MemberOAuth};
    use jsonwebtoken::{encode, jwk::Jwk, Algorithm, EncodingKey, Header};
    use rsa::{pkcs1::EncodeRsaPrivateKey, PrivateKey};
    use serde_json::{json, Value};
    use std::collections::HashMap;
    use wiremock::{
        matchers::{body_string_contains, method, path},
        Mock, MockServer, ResponseTemplate,
    };

    let server = MockServer::start().await;
    let env = MemberEnv::from_map(HashMap::from([
        ("GOOGLE_CLIENT_ID".into(), "test-client".into()),
        ("GOOGLE_CLIENT_SECRET".into(), "fixture".into()),
    ]));
    let mut oauth = MemberOAuth::from_env(&env, "https://gantclub.ee");
    let cfg = oauth.clients.get_mut("google").unwrap();
    cfg.token_url = format!("{}/token", server.uri());
    cfg.jwks_url = Some(format!("{}/keys", server.uri()));

    let pair = PrivateKey::new(&mut rand::rng(), 2048).unwrap();
    let der = pair.to_pkcs1_der().unwrap();
    let signing = EncodingKey::from_rsa_der(der.as_bytes());
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some("test-key".into());
    let mut key = Jwk::from_encoding_key(&signing, header.alg).unwrap();
    key.common.key_id.clone_from(&header.kid);
    Mock::given(method("GET"))
        .and(path("/keys"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"keys": [key]})))
        .expect(1)
        .mount(&server)
        .await;

    let now = now_secs();
    let valid = json!({
        "iss": "https://accounts.google.com", "aud": "test-client", "sub": "google-user",
        "iat": now, "exp": now + 300, "nonce": "nonce", "email": "Guest@Gmail.com",
        "name": "Guest", "email_verified": true
    });
    for (field, value) in [
        ("email_verified", json!(true)),
        ("email_verified", json!(false)),
        ("email_verified", Value::Null),
        ("iss", json!("https://example.org")),
        ("aud", json!("another-client")),
        ("nonce", json!("another-login")),
        ("sub", json!("")),
        ("iat", Value::Null),
        ("iat", json!(now + 600)),
        ("exp", json!(now - 600)),
    ] {
        let mut claims = valid.clone();
        claims[field] = value.clone();
        let token = encode(&header, &claims, &signing).unwrap();
        let _response = Mock::given(method("POST"))
            .and(path("/token"))
            .and(body_string_contains("code_verifier=verifier"))
            .and(body_string_contains("client_secret=fixture"))
            .and(body_string_contains("code=auth-code"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id_token": token})))
            .expect(1)
            .mount_as_scoped(&server)
            .await;
        let result = oauth
            .finish("google", "auth-code", "nonce", "verifier")
            .await;
        if field == "email_verified" {
            let identity = result.unwrap();
            assert_eq!(identity.subject, "google-user");
            assert_eq!(identity.name, "Guest");
            assert_eq!(
                identity.verified_gmail("google").as_deref(),
                (value == true).then_some("guest@gmail.com")
            );
        } else {
            assert!(result.is_err(), "accepted invalid {field}");
        }
    }
}

#[tokio::test]
async fn authorize_url_facebook_telegram_and_error_paths_are_covered() {
    use super::{now_secs, MemberEnv, MemberOAuth};
    use jsonwebtoken::{encode, jwk::Jwk, Algorithm, EncodingKey, Header};
    use rsa::{pkcs1::EncodeRsaPrivateKey, PrivateKey};
    use serde_json::json;
    use std::collections::HashMap;
    use wiremock::{
        matchers::{method, path},
        Mock, MockServer, ResponseTemplate,
    };

    let server = MockServer::start().await;
    let env = MemberEnv::from_map(HashMap::from([
        ("GOOGLE_CLIENT_ID".into(), "g-id".into()),
        ("GOOGLE_CLIENT_SECRET".into(), "g-sec".into()),
        ("FACEBOOK_CLIENT_ID".into(), "fb-id".into()),
        ("FACEBOOK_CLIENT_SECRET".into(), "fb-sec".into()),
        ("TELEGRAM_CLIENT_ID".into(), "tg-id".into()),
        ("TELEGRAM_CLIENT_SECRET".into(), "tg-sec".into()),
    ]));
    let mut oauth = MemberOAuth::from_env(&env, "https://gantclub.ee");

    // start URL for all 3 providers + unknown
    assert!(oauth
        .start("google", "st", "nn", "vf")
        .unwrap()
        .contains("nonce=nn"));
    let fb_url = oauth.start("facebook", "st", "nn", "vf").unwrap();
    assert!(fb_url.contains("facebook.com") && !fb_url.contains("nonce="));
    assert!(oauth
        .start("telegram", "st", "nn", "vf")
        .unwrap()
        .contains("oauth.telegram.org"));
    assert!(oauth.start("github", "st", "nn", "vf").is_err());

    // Facebook flow: success, profile error, missing access_token, token error
    {
        let fb = oauth.clients.get_mut("facebook").unwrap();
        fb.token_url = format!("{}/fb/token", server.uri());
        fb.profile_url = Some(format!("{}/fb/me", server.uri()));
    }
    {
        let _t = Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})))
            .mount_as_scoped(&server)
            .await;
        let _m =
            Mock::given(method("GET"))
                .and(path("/fb/me"))
                .respond_with(ResponseTemplate::new(200).set_body_json(
                    json!({"id": "fb-1", "name": "FB User", "email": "fb@example.org"}),
                ))
                .mount_as_scoped(&server)
                .await;
        let id = oauth.finish("facebook", "c", "n", "v").await.unwrap();
        assert_eq!(id.subject, "fb-1");
        assert_eq!(id.verified_gmail("facebook"), None);
    }
    {
        let _t = Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})))
            .mount_as_scoped(&server)
            .await;
        let _m = Mock::given(method("GET"))
            .and(path("/fb/me"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"error": "bad"})))
            .mount_as_scoped(&server)
            .await;
        assert!(oauth.finish("facebook", "c", "n", "v").await.is_err());
    }
    {
        let _t = Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .mount_as_scoped(&server)
            .await;
        assert!(oauth.finish("facebook", "c", "n", "v").await.is_err());
    }
    {
        let _t = Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"error": "denied"})))
            .mount_as_scoped(&server)
            .await;
        assert!(oauth.finish("facebook", "c", "n", "v").await.is_err());
    }

    // Telegram flow (Basic auth + RS256 without kid) + disallowed alg + missing id_token
    let pair = PrivateKey::new(&mut rand::rng(), 2048).unwrap();
    let der = pair.to_pkcs1_der().unwrap();
    let signing = EncodingKey::from_rsa_der(der.as_bytes());
    let jwk = Jwk::from_encoding_key(&signing, Algorithm::RS256).unwrap();
    {
        let tg = oauth.clients.get_mut("telegram").unwrap();
        tg.token_url = format!("{}/tg/token", server.uri());
        tg.jwks_url = Some(format!("{}/tg/keys", server.uri()));
    }
    Mock::given(method("GET"))
        .and(path("/tg/keys"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"keys": [jwk]})))
        .mount(&server)
        .await;
    let now = now_secs();
    let claims = json!({
        "iss": "https://oauth.telegram.org", "aud": "tg-id", "sub": "tg-42",
        "iat": now, "exp": now + 300, "nonce": "tg-nonce", "name": "TG User"
    });
    let tg_token = encode(&Header::new(Algorithm::RS256), &claims, &signing).unwrap();
    {
        let _t = Mock::given(method("POST"))
            .and(path("/tg/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id_token": tg_token})))
            .mount_as_scoped(&server)
            .await;
        let id = oauth
            .finish("telegram", "c", "tg-nonce", "v")
            .await
            .unwrap();
        assert_eq!(id.subject, "tg-42");
    }
    // Disallowed algorithm HS256
    let hs_token = encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(b"secret").unwrap(),
    )
    .unwrap();
    {
        let _t = Mock::given(method("POST"))
            .and(path("/tg/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id_token": hs_token})))
            .mount_as_scoped(&server)
            .await;
        assert!(oauth
            .finish("telegram", "c", "tg-nonce", "v")
            .await
            .is_err());
    }
    // Missing id_token & unconfigured provider
    {
        let _t = Mock::given(method("POST"))
            .and(path("/tg/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .mount_as_scoped(&server)
            .await;
        assert!(oauth
            .finish("telegram", "c", "tg-nonce", "v")
            .await
            .is_err());
    }
    assert!(oauth.finish("github", "c", "n", "v").await.is_err());

    // Token HTTP error & JWKS HTTP error
    let g = oauth.clients.get_mut("google").unwrap();
    g.token_url = format!("{}/g/token", server.uri());
    g.jwks_url = Some(format!("{}/g/keys-500", server.uri()));
    {
        let _t = Mock::given(method("POST"))
            .and(path("/g/token"))
            .respond_with(ResponseTemplate::new(500))
            .mount_as_scoped(&server)
            .await;
        assert!(oauth.finish("google", "c", "n", "v").await.is_err());
    }
    let bad_kid_token = encode(&Header::new(Algorithm::RS256), &claims, &signing).unwrap();
    {
        let _t = Mock::given(method("POST"))
            .and(path("/g/token"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"id_token": bad_kid_token})),
            )
            .mount_as_scoped(&server)
            .await;
        let _k = Mock::given(method("GET"))
            .and(path("/g/keys-500"))
            .respond_with(ResponseTemplate::new(500))
            .mount_as_scoped(&server)
            .await;
        assert!(oauth.finish("google", "c", "n", "v").await.is_err());
    }
    // Unknown kid in valid JWKS
    let mut header_missing_kid = Header::new(Algorithm::RS256);
    header_missing_kid.kid = Some("missing-kid".into());
    let miss_token = encode(&header_missing_kid, &claims, &signing).unwrap();
    oauth.clients.get_mut("google").unwrap().jwks_url = Some(format!("{}/tg/keys", server.uri()));
    {
        let _t = Mock::given(method("POST"))
            .and(path("/g/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id_token": miss_token})))
            .mount_as_scoped(&server)
            .await;
        assert!(oauth.finish("google", "c", "n", "v").await.is_err());
    }

    // Invalid endpoints, bad JWT header, invalid JWK, and unknown provider
    assert!(oauth.start("unknown", "s", "n", "v").is_err());
    let mut bad_token = oauth.clone();
    bad_token.clients.get_mut("google").unwrap().token_url = "http://127.0.0.1:1/token".into();
    assert!(bad_token.finish("google", "c", "n", "v").await.is_err());
    bad_token.clients.get_mut("google").unwrap().token_url = format!("{}/g/token", server.uri());
    bad_token.clients.get_mut("google").unwrap().jwks_url = Some("http://127.0.0.1:1/jwks".into());
    {
        let _t = Mock::given(method("POST"))
            .and(path("/g/token"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{not-json"))
            .mount_as_scoped(&server)
            .await;
        assert!(bad_token.finish("google", "c", "n", "v").await.is_err());
    }
    {
        let _t = Mock::given(method("POST"))
            .and(path("/g/token"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"id_token": "not-a-jwt"})),
            )
            .mount_as_scoped(&server)
            .await;
        assert!(bad_token.finish("google", "c", "n", "v").await.is_err());
    }
    {
        let _t = Mock::given(method("POST"))
            .and(path("/g/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id_token": miss_token})))
            .mount_as_scoped(&server)
            .await;
        assert!(bad_token.finish("google", "c", "n", "v").await.is_err());
    }
    {
        let _t = Mock::given(method("POST"))
            .and(path("/g/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id_token": miss_token})))
            .mount_as_scoped(&server)
            .await;
        let _k = Mock::given(method("GET"))
            .and(path("/g/bad-jwks"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{not-jwks"))
            .mount_as_scoped(&server)
            .await;
        bad_token.clients.get_mut("google").unwrap().jwks_url =
            Some(format!("{}/g/bad-jwks", server.uri()));
        assert!(bad_token.finish("google", "c", "n", "v").await.is_err());
    }
    {
        let _t = Mock::given(method("POST"))
            .and(path("/g/token"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"id_token": bad_kid_token})),
            )
            .mount_as_scoped(&server)
            .await;
        let _k = Mock::given(method("GET"))
            .and(path("/g/invalid-jwk"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "keys": [{"kty": "RSA", "n": "!!!", "e": "AQAB"}]
            })))
            .mount_as_scoped(&server)
            .await;
        bad_token.clients.get_mut("google").unwrap().jwks_url =
            Some(format!("{}/g/invalid-jwk", server.uri()));
        assert!(bad_token.finish("google", "c", "n", "v").await.is_err());
    }
    // Facebook profile network and JSON errors
    let mut fb_oauth = oauth.clone();
    fb_oauth.override_client_urls(
        "facebook",
        format!("{}/fb/token", server.uri()),
        None,
        Some("http://127.0.0.1:1/me".into()),
    );
    {
        let _t = Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})))
            .mount_as_scoped(&server)
            .await;
        assert!(fb_oauth.finish("facebook", "c", "n", "v").await.is_err());
    }
    fb_oauth.override_client_urls(
        "facebook",
        format!("{}/fb/token", server.uri()),
        None,
        Some(format!("{}/fb/bad-me", server.uri())),
    );
    {
        let _t = Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})))
            .mount_as_scoped(&server)
            .await;
        let _m = Mock::given(method("GET"))
            .and(path("/fb/bad-me"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{not-json"))
            .mount_as_scoped(&server)
            .await;
        assert!(fb_oauth.finish("facebook", "c", "n", "v").await.is_err());
    }
    {
        let _t = Mock::given(method("POST"))
            .and(path("/fb/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "tok"})))
            .mount_as_scoped(&server)
            .await;
        let _m = Mock::given(method("GET"))
            .and(path("/fb/bad-me"))
            .respond_with(ResponseTemplate::new(500))
            .mount_as_scoped(&server)
            .await;
        assert!(fb_oauth.finish("facebook", "c", "n", "v").await.is_err());
    }
    // Unknown provider registered in map exercises finish() fallback arm
    let mut weird = oauth.clone();
    weird.clients.insert(
        "custom".to_string(),
        super::OAuthClientConfig {
            id: "id".into(),
            secret: "sec".into(),
            redirect: "https://example.org/cb".into(),
            token_url: format!("{}/g/token", server.uri()),
            jwks_url: Some(format!("{}/tg/keys", server.uri())),
            profile_url: None,
        },
    );
    assert!(weird.start("custom", "s", "n", "v").is_err());
    {
        let _t = Mock::given(method("POST"))
            .and(path("/g/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id_token": miss_token})))
            .mount_as_scoped(&server)
            .await;
        assert!(weird.finish("custom", "c", "n", "v").await.is_err());
    }
}

#[tokio::test]
async fn jwks_cache_refetches_after_expiry_and_override_ignores_missing_provider() {
    use super::{CachedJwks, MemberEnv, MemberOAuth};
    use jsonwebtoken::jwk::JwkSet;
    use serde_json::json;
    use std::collections::HashMap;
    use wiremock::{
        matchers::{method, path},
        Mock, MockServer, ResponseTemplate,
    };

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/jwks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "keys": [] })))
        .expect(1)
        .mount(&server)
        .await;

    let env = MemberEnv::from_map(HashMap::new());
    let mut oauth = MemberOAuth::from_env(&env, "https://gantclub.ee");
    oauth.override_client_urls("unconfigured", "http://127.0.0.1/tok".into(), None, None);

    let url = format!("{}/jwks", server.uri());
    {
        let mut guard = oauth.jwks_cache.lock().unwrap();
        guard.insert(
            url.clone(),
            CachedJwks {
                fetched_at: 0,
                set: JwkSet { keys: Vec::new() },
            },
        );
    }
    let fresh = oauth.fetch_jwks(&url).await.unwrap();
    assert!(fresh.keys.is_empty());

    // Missing OIDC jwks_url returns an error when finishing OIDC exchange
    let google_env = MemberEnv::from_map(HashMap::from([
        ("GOOGLE_CLIENT_ID".into(), "gid".into()),
        ("GOOGLE_CLIENT_SECRET".into(), "gsec".into()),
    ]));
    let mut oauth_no_jwks = MemberOAuth::from_env(&google_env, "https://gantclub.ee");
    oauth_no_jwks.clients.get_mut("google").unwrap().token_url =
        format!("{}/no-jwks/token", server.uri());
    oauth_no_jwks.clients.get_mut("google").unwrap().jwks_url = None;
    Mock::given(method("POST"))
        .and(path("/no-jwks/token"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "id_token": "hdr.pay.sig" })),
        )
        .mount(&server)
        .await;
    let err = oauth_no_jwks
        .finish("google", "code", "nonce", "ver")
        .await
        .unwrap_err();
    assert!(err.contains("Missing OIDC key endpoint"));
}
