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
