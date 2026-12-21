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
