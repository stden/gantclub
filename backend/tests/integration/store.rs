use super::{test_pool, ContentStore};
use gantclub_backend::member::store::{MemberStore, SocialIdentity};
use serde_json::json;
use std::{fs, time::SystemTime};

#[tokio::test]
async fn conflicting_social_identity_rolls_back_the_new_account() {
    let store = MemberStore::new(test_pool().await);
    let identity = SocialIdentity {
        provider: "google".into(),
        subject: "subject-1".into(),
        name: "Anna".into(),
        email: "anna@example.org".into(),
    };
    let session = store
        .login(&identity.email, Some(&identity), None)
        .await
        .unwrap();
    let conflict = store
        .login("other@example.org", Some(&identity), None)
        .await
        .unwrap_err();
    assert_eq!(conflict.status_code(), 409);
    assert_eq!(store.list(1).await.unwrap().total, 1);
    assert_eq!(
        store.linked_email("google", "subject-1").await.unwrap(),
        Some(identity.email)
    );
    assert_eq!(
        store.member(&session).await.unwrap().unwrap().profile.name,
        "Anna"
    );
}

#[tokio::test]
async fn pruning_retains_backed_up_images_and_restores_the_original_article() {
    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let uploads = root.path().join("uploads");
    fs::create_dir(&uploads).unwrap();
    for name in ["cover.webp", "unused.webp"] {
        let file = fs::File::create(uploads.join(name)).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    }
    let store = ContentStore::new(pool.clone(), root.path().into(), uploads.clone())
        .with_build_runner(|_| async { Ok("test build".into()) });
    let article = serde_json::from_value(json!({
        "id": "report", "slug": "report", "publishedAt": "2026-03-01T10:00:00Z",
        "kind": "news", "status": "published", "title": {"ru": "Отчёт"},
        "summary": {"ru": "Итоги"}, "body": {"ru": "Что обсуждали"},
        "image": {"url": "/images/events/cover.webp", "width": 800, "height": 600, "alt": "Фото"}
    }))
    .unwrap();
    let (original, _) = store
        .mutate_articles(None, |_| Ok(vec![article]))
        .await
        .unwrap();
    assert!(!uploads.join("unused.webp").exists());
    assert!(uploads.join("cover.webp").exists());
    store
        .mutate_articles(Some(&original.version), |_| Ok(vec![]))
        .await
        .unwrap();
    assert!(uploads.join("cover.webp").exists());
    let backup: String = sqlx::query_scalar(
        "SELECT filename FROM article_backups WHERE jsonb_array_length(payload->'articles') = 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let restored = store.restore_article_backup(&backup).await.unwrap();
    assert_eq!(restored.version, original.version);
    assert_eq!(
        store.read_articles().await.unwrap().articles,
        original.articles
    );
}

#[tokio::test]
async fn image_upload_validation_and_build_runner_queueing_are_covered() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use std::time::Duration;

    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let uploads = root.path().join("uploads");
    let store = ContentStore::new(pool.clone(), root.path().into(), uploads.clone());

    // Invalid upload formats
    assert!(store
        .save_uploaded_image("not-a-data-url", None)
        .await
        .is_err());
    assert!(store
        .save_uploaded_image("data:image/png;base64,!!!invalid!!!", None)
        .await
        .is_err());
    assert!(store
        .save_uploaded_image("data:image/png;base64,", None)
        .await
        .is_err());
    assert!(store
        .save_uploaded_image(
            &format!(
                "data:image/jpg;base64,{}",
                STANDARD.encode(b"not-a-real-image")
            ),
            Some("!!!.jpg"),
        )
        .await
        .is_err());

    // Valid 1x1 PNG upload
    let tiny_png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    let uploaded = store
        .save_uploaded_image(
            &format!("data:image/png;base64,{tiny_png_b64}"),
            Some("My Cover.png"),
        )
        .await
        .unwrap();
    assert_eq!(uploaded.width, 1);
    assert_eq!(uploaded.height, 1);

    // Default build runner success & error via temporary script
    let scripts_dir = root.path().join("scripts");
    fs::create_dir(&scripts_dir).unwrap();
    fs::write(
        scripts_dir.join("atomic-build.mjs"),
        "console.log('built-ok');\n",
    )
    .unwrap();
    let s1 = store.trigger_rebuild();
    assert_eq!(s1.status, "building");
    // Coalesce second rebuild while first runs
    let _ = store.trigger_rebuild();
    for _ in 0..50 {
        if store.publish_state().status == "success" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(store.publish_state().status, "success");

    fs::write(
        scripts_dir.join("atomic-build.mjs"),
        "console.error('boom'); process.exit(2);\n",
    )
    .unwrap();
    let _ = store.trigger_rebuild();
    for _ in 0..50 {
        if store.publish_state().status == "error" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(store.publish_state().status, "error");

    // Persist & read events with full venue fields
    let ev: gantclub_backend::models::EventRecord = serde_json::from_value(serde_json::json!({
        "id": "v1", "slug": "v1", "startDate": "2027-03-01T18:00:00+02:00",
        "category": "Дискуссия", "title": {"ru": "Зал"}, "description": {"ru": "О"},
        "venue": {"name": "H", "streetAddress": "Tondi 27", "postalCode": "11316",
                  "district": "Kristiine", "lat": 59.4, "lon": 24.7}
    }))
    .unwrap();
    let v = ev.venue.clone().unwrap();
    store
        .mutate_events(None, |_| Ok((vec![ev], Some(vec![v]))))
        .await
        .unwrap();
    let snap = store.read_events().await.unwrap();
    assert_eq!(snap.venues.len(), 1);
    assert_eq!(snap.venues[0].postal_code.as_deref(), Some("11316"));
}
