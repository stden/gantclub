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

fn event_fixture(id: &str) -> gantclub_backend::models::EventRecord {
    serde_json::from_value(json!({
        "id": id, "slug": id, "startDate": "2027-03-01T18:00:00+02:00",
        "category": "Дискуссия", "title": {"ru": "Встреча"},
        "description": {"ru": "Описание"}
    }))
    .unwrap()
}

fn article_fixture(id: &str) -> gantclub_backend::models::ArticleRecord {
    serde_json::from_value(json!({
        "id": id, "slug": id, "publishedAt": "2027-03-01T10:00:00Z",
        "kind": "news", "status": "draft", "title": {"ru": "Новости"},
        "summary": {"ru": "Кратко"}, "body": {"ru": "Текст"}
    }))
    .unwrap()
}

#[tokio::test]
async fn stale_and_invalid_content_mutations_leave_catalogs_and_backups_unchanged() {
    use gantclub_backend::store::StoreError;

    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let store = ContentStore::new(
        pool.clone(),
        root.path().into(),
        root.path().join("uploads"),
    )
    .with_build_runner(|_| async { Ok("test build".into()) });
    let event = event_fixture("original-event");
    let article = article_fixture("original-article");
    let events = store
        .mutate_events(None, |_| Ok((vec![event.clone()], None)))
        .await
        .unwrap();
    let (articles, published_changed) = store
        .mutate_articles(None, |_| Ok(vec![article.clone()]))
        .await
        .unwrap();
    assert!(!published_changed);

    // Rejected mutations must not call their closures, overwrite data, or create backups.
    let err = store
        .mutate_events(Some("stale-version"), |_| {
            panic!("unexpected event mutation")
        })
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 409);
    let err = store
        .mutate_articles(Some("stale-version"), |_| {
            panic!("unexpected article mutation")
        })
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 409);
    let err = store
        .mutate_events(Some(&events.version), |_| {
            Err(StoreError::bad_request("editor rejected event"))
        })
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 400);
    let err = store
        .mutate_articles(Some(&articles.version), |_| {
            Err(StoreError::bad_request("editor rejected article"))
        })
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 400);

    let mut invalid_event = event.clone();
    invalid_event.id.clear();
    let err = store
        .mutate_events(Some(&events.version), |_| Ok((vec![invalid_event], None)))
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 400);
    let err = store
        .mutate_events(Some(&events.version), |_| {
            Ok((vec![event.clone(), event.clone()], None))
        })
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 400);
    let mut invalid_article = article.clone();
    invalid_article.slug.clear();
    let err = store
        .mutate_articles(Some(&articles.version), |_| Ok(vec![invalid_article]))
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 400);
    let err = store
        .mutate_articles(Some(&articles.version), |_| {
            Ok(vec![article.clone(), article.clone()])
        })
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 400);

    let actual_events = store.read_events().await.unwrap();
    let actual_articles = store.read_articles().await.unwrap();
    assert_eq!(actual_events.version, events.version);
    assert_eq!(actual_events.events, vec![event]);
    assert_eq!(actual_articles.version, articles.version);
    assert_eq!(actual_articles.articles, vec![article]);
    assert_eq!(store.list_backups().await.unwrap().len(), 1);
    let article_backups: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM article_backups")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(article_backups, 1);
}

#[tokio::test]
async fn invalid_backup_contents_do_not_replace_the_current_catalog() {
    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let store = ContentStore::new(
        pool.clone(),
        root.path().into(),
        root.path().join("uploads"),
    )
    .with_build_runner(|_| async { Ok("test build".into()) });
    let event = event_fixture("original-event");
    let article = article_fixture("original-article");
    let original_events = store
        .mutate_events(None, |_| Ok((vec![event.clone()], None)))
        .await
        .unwrap();
    let (original_articles, _) = store
        .mutate_articles(None, |_| Ok(vec![article.clone()]))
        .await
        .unwrap();

    let duplicate_events = json!({"venues": [], "events": [event.clone(), event]});
    let duplicate_articles = json!({"articles": [article.clone(), article]});
    for (name, payload) in [
        (
            "events-2020-01-01T00-00-00-000Z.json",
            json!({"broken": true}),
        ),
        ("events-2020-01-01T00-00-01-000Z.json", duplicate_events),
    ] {
        sqlx::query(
            "INSERT INTO event_backups (filename, created_at, payload, size_bytes)
             VALUES ($1, now(), $2, 1)",
        )
        .bind(name)
        .bind(payload)
        .execute(&pool)
        .await
        .unwrap();
    }
    for (name, payload) in [
        (
            "articles-2020-01-01T00-00-00-000Z.json",
            json!({"broken": true}),
        ),
        ("articles-2020-01-01T00-00-01-000Z.json", duplicate_articles),
    ] {
        sqlx::query(
            "INSERT INTO article_backups (filename, created_at, payload, size_bytes)
             VALUES ($1, now(), $2, 1)",
        )
        .bind(name)
        .bind(payload)
        .execute(&pool)
        .await
        .unwrap();
    }

    assert_eq!(
        store
            .restore_backup("events-2020-01-01T00-00-00-000Z.json")
            .await
            .unwrap_err()
            .status_code(),
        500
    );
    assert_eq!(
        store
            .restore_backup("events-2020-01-01T00-00-01-000Z.json")
            .await
            .unwrap_err()
            .status_code(),
        400
    );
    assert_eq!(
        store
            .restore_article_backup("articles-2020-01-01T00-00-00-000Z.json")
            .await
            .unwrap_err()
            .status_code(),
        500
    );
    assert_eq!(
        store
            .restore_article_backup("articles-2020-01-01T00-00-01-000Z.json")
            .await
            .unwrap_err()
            .status_code(),
        400
    );
    assert_eq!(
        store.read_events().await.unwrap().version,
        original_events.version
    );
    assert_eq!(
        store.read_articles().await.unwrap().version,
        original_articles.version
    );
}

#[tokio::test]
async fn failed_event_transaction_preserves_both_events_and_venues() {
    use gantclub_backend::models::EventVenue;
    use gantclub_backend::store::StoreError;

    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let store = ContentStore::new(
        pool.clone(),
        root.path().into(),
        root.path().join("uploads"),
    )
    .with_build_runner(|_| async { Ok("test build".into()) });
    let venue: EventVenue = serde_json::from_value(json!({"name": "Original Hall"})).unwrap();
    let original = store
        .mutate_events(None, |_| {
            Ok((vec![event_fixture("original")], Some(vec![venue])))
        })
        .await
        .unwrap();

    // Inject a write failure on the isolated temporary table, after the store deletes
    // old rows and inserts replacement venues. The database transaction must roll back.
    sqlx::query("ALTER TABLE events ADD CONSTRAINT fixture_reject_event CHECK (id <> 'rejected')")
        .execute(&pool)
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let replacement: EventVenue =
        serde_json::from_value(json!({"name": "Replacement Hall"})).unwrap();
    let err = store
        .mutate_events(Some(&original.version), |_| {
            Ok((vec![event_fixture("rejected")], Some(vec![replacement])))
        })
        .await
        .unwrap_err();
    match err {
        StoreError::Db(sqlx::Error::Database(ref database)) => {
            assert_eq!(database.constraint(), Some("fixture_reject_event"));
        }
        other => panic!("expected fixture constraint violation, got {other:?}"),
    }
    let snapshot = store.read_events().await.unwrap();
    assert_eq!(snapshot.version, original.version);
    assert_eq!(snapshot.events, original.events);
    assert_eq!(snapshot.venues, original.venues);
}

#[tokio::test]
async fn pruning_preserves_event_backup_images_recent_uploads_and_non_webp_files() {
    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let uploads = root.path().join("uploads");
    fs::create_dir(&uploads).unwrap();
    for filename in ["event.webp", "obsolete.webp", "notes.txt"] {
        let file = fs::File::create(uploads.join(filename)).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    }
    fs::File::create(uploads.join("recent.webp")).unwrap();

    let store = ContentStore::new(pool.clone(), root.path().into(), uploads.clone())
        .with_build_runner(|_| async { Ok("test build".into()) });
    let mut event = event_fixture("image-event");
    event.image = Some(
        serde_json::from_value(json!({
            "url": "/images/events/event.webp", "width": 800, "height": 600, "alt": "Фото"
        }))
        .unwrap(),
    );
    let original = store
        .mutate_events(None, |_| Ok((vec![event], None)))
        .await
        .unwrap();

    assert!(!uploads.join("obsolete.webp").exists());
    for name in ["event.webp", "recent.webp", "notes.txt"] {
        assert!(uploads.join(name).exists(), "unexpectedly removed {name}");
    }

    // Removing the event leaves its image referenced by a backup.
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let empty = store
        .mutate_events(Some(&original.version), |_| Ok((vec![], None)))
        .await
        .unwrap();
    assert!(empty.events.is_empty());
    assert!(uploads.join("event.webp").exists());
    let filename: String = sqlx::query_scalar(
        "SELECT filename FROM event_backups WHERE jsonb_array_length(payload->'events') = 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let restored = store.restore_backup(&filename).await.unwrap();
    assert_eq!(restored.events, original.events);
    assert_eq!(restored.version, original.version);
    assert!(uploads.join("event.webp").exists());
}

#[tokio::test]
async fn failed_article_transaction_keeps_published_content_and_existing_backup() {
    use gantclub_backend::store::StoreError;

    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let store = ContentStore::new(
        pool.clone(),
        root.path().into(),
        root.path().join("uploads"),
    )
    .with_build_runner(|_| async { Ok("test build".into()) });
    let mut article = article_fixture("original");
    article.status = "published".to_string();
    let (original, rebuilt) = store
        .mutate_articles(None, |_| Ok(vec![article]))
        .await
        .unwrap();
    assert!(rebuilt);

    sqlx::query(
        "ALTER TABLE articles ADD CONSTRAINT fixture_reject_article CHECK (id <> 'rejected')",
    )
    .execute(&pool)
    .await
    .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let err = store
        .mutate_articles(Some(&original.version), |_| {
            Ok(vec![article_fixture("rejected")])
        })
        .await
        .unwrap_err();
    match err {
        StoreError::Db(sqlx::Error::Database(ref database)) => {
            assert_eq!(database.constraint(), Some("fixture_reject_article"));
        }
        other => panic!("expected fixture constraint violation, got {other:?}"),
    }
    let snapshot = store.read_articles().await.unwrap();
    assert_eq!(snapshot.version, original.version);
    assert_eq!(snapshot.articles, original.articles);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM article_backups")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 2);
}

#[tokio::test]
async fn invalid_backup_names_and_absent_snapshots_are_distinct_errors() {
    let root = tempfile::tempdir().unwrap();
    let store = ContentStore::new(
        test_pool().await,
        root.path().into(),
        root.path().join("uploads"),
    );
    for name in ["wrong.json", "articles-2027-01-01T00-00-00-000Z.json"] {
        assert_eq!(
            store.restore_backup(name).await.unwrap_err().status_code(),
            400
        );
    }
    for name in ["wrong.json", "events-2027-01-01T00-00-00-000Z.json"] {
        assert_eq!(
            store
                .restore_article_backup(name)
                .await
                .unwrap_err()
                .status_code(),
            400
        );
    }
    assert_eq!(
        store
            .restore_backup("events-2027-01-01T00-00-00-000Z.json")
            .await
            .unwrap_err()
            .status_code(),
        404
    );
    assert_eq!(
        store
            .restore_article_backup("articles-2027-01-01T00-00-00-000Z.json")
            .await
            .unwrap_err()
            .status_code(),
        404
    );
    assert!(store.read_events().await.unwrap().events.is_empty());
    assert!(store.read_articles().await.unwrap().articles.is_empty());
}

#[tokio::test]
async fn oversized_upload_and_unwritable_upload_directory_create_no_content() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    let root = tempfile::tempdir().unwrap();
    let uploads = root.path().join("uploads");
    let store = ContentStore::new(test_pool().await, root.path().into(), uploads.clone());
    let bytes = vec![0_u8; 8 * 1024 * 1024 + 1];
    let oversized = format!("data:image/png;base64,{}", STANDARD.encode(bytes));
    let err = store
        .save_uploaded_image(&oversized, None)
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 400);
    assert!(err.to_string().contains("8 MB"));
    assert!(!uploads.exists());

    // A regular file in place of the upload directory simulates filesystem failure.
    fs::write(&uploads, b"keep original").unwrap();
    let bytes = STANDARD.encode(b"local fixture");
    let err = store
        .save_uploaded_image(&format!("data:image/png;base64,{bytes}"), None)
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 500);
    assert_eq!(fs::read(&uploads).unwrap(), b"keep original");
}

#[tokio::test]
async fn malformed_image_encoding_is_rejected_before_creating_upload_directory() {
    let root = tempfile::tempdir().unwrap();
    let uploads = root.path().join("uploads");
    let store = ContentStore::new(test_pool().await, root.path().into(), uploads.clone());
    let err = store
        .save_uploaded_image("data:image/png;base64,A", None)
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 400);
    assert!(err.to_string().contains("Invalid base64 image payload"));
    assert!(!uploads.exists());
}

#[tokio::test]
async fn silent_failed_build_reports_exit_code_and_can_be_retried() {
    let root = tempfile::tempdir().unwrap();
    let scripts = root.path().join("scripts");
    fs::create_dir(&scripts).unwrap();
    let script = scripts.join("atomic-build.mjs");
    fs::write(&script, "process.exit(3);\n").unwrap();
    let store = ContentStore::new(
        test_pool().await,
        root.path().into(),
        root.path().join("uploads"),
    );
    let _ = store.trigger_rebuild();
    for _ in 0..50 {
        if store.publish_state().status == "error" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(store.publish_state().status, "error");
    assert_eq!(
        store.publish_state().error.as_deref(),
        Some("Build failed with exit code Some(3)")
    );
    fs::write(script, "console.log('retry succeeded');\n").unwrap();
    let _ = store.trigger_rebuild();
    for _ in 0..50 {
        if store.publish_state().status == "success" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(store.publish_state().status, "success");
    assert_eq!(
        store.publish_state().last_log.as_deref(),
        Some("retry succeeded")
    );
}

#[tokio::test]
async fn pruning_retains_local_article_images_but_not_unrelated_remote_names() {
    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let uploads = root.path().join("uploads");
    let store = ContentStore::new(pool.clone(), root.path().into(), uploads.clone())
        .with_build_runner(|_| async { Ok("test build".into()) });
    let image = |url: &str| {
        serde_json::from_value(json!({
            "url": url, "width": 800, "height": 600, "alt": "Фото"
        }))
        .unwrap()
    };
    let mut local = article_fixture("local-image");
    local.image = Some(image("/images/events/article.webp"));
    let mut remote = article_fixture("remote-image");
    remote.image = Some(image("https://example.invalid/remote-article.webp"));
    let mut event = event_fixture("remote-event");
    event.image = Some(image("https://example.invalid/remote-event.webp"));

    let (original, _) = store
        .mutate_articles(None, |_| Ok(vec![local, remote]))
        .await
        .unwrap();
    store
        .mutate_events(None, |_| Ok((vec![event], None)))
        .await
        .unwrap();

    fs::create_dir(&uploads).unwrap();
    for name in ["article.webp", "remote-article.webp", "remote-event.webp"] {
        let file = fs::File::create(uploads.join(name)).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    }
    // Historical malformed snapshots are skipped; they must not prevent
    // valid article references being retained during normal cleanup.
    for (statement, name) in [
        (
            "INSERT INTO event_backups (filename, created_at, payload, size_bytes)
             VALUES ($1, now(), $2, 1)",
            "events-2020-01-01T00-00-00-000Z.json",
        ),
        (
            "INSERT INTO article_backups (filename, created_at, payload, size_bytes)
             VALUES ($1, now(), $2, 1)",
            "articles-2020-01-01T00-00-00-000Z.json",
        ),
    ] {
        sqlx::query(statement)
            .bind(name)
            .bind(json!({"broken": true}))
            .execute(&pool)
            .await
            .unwrap();
    }

    // An event edit must honor the currently referenced article image.
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    store
        .mutate_events(None, |current| Ok((current.events.clone(), None)))
        .await
        .unwrap();
    assert!(uploads.join("article.webp").exists());
    assert!(!uploads.join("remote-article.webp").exists());
    assert!(!uploads.join("remote-event.webp").exists());

    // Removing the article now preserves the image via its historical backup.
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let (empty, _) = store
        .mutate_articles(Some(&original.version), |_| Ok(vec![]))
        .await
        .unwrap();
    assert!(empty.articles.is_empty());
    assert!(uploads.join("article.webp").exists());
}

#[tokio::test]
async fn missing_build_root_is_reported_as_spawn_failure() {
    let root = tempfile::tempdir().unwrap();
    let absent = root.path().join("missing-root");
    let store = ContentStore::new(test_pool().await, absent.clone(), absent.join("uploads"));
    let _ = store.trigger_rebuild();
    for _ in 0..50 {
        if store.publish_state().status == "error" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let state = store.publish_state();
    assert_eq!(state.status, "error");
    assert!(state
        .error
        .unwrap()
        .contains("Failed to spawn build script"));
    assert!(!absent.exists());
}

#[tokio::test]
async fn store_image_formats_event_backup_pruning_and_site_text_updates() {
    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let uploads = root.path().join("uploads");
    let store = ContentStore::new(pool.clone(), root.path().into(), uploads.clone())
        .with_build_runner(|_| async { Ok("ok".into()) });

    // Unsupported, webp, and avif raw upload extensions
    assert!(store
        .save_image_bytes(b"gifdata", "gif", Some("anim"))
        .await
        .is_err());
    assert!(store
        .save_image_bytes(b"not-a-webp", "webp", Some("pic"))
        .await
        .is_err());
    assert!(store
        .save_image_bytes(b"not-an-avif", "avif", Some("pic"))
        .await
        .is_err());

    // Invalid article rejected by sanitize_article_record
    let mut bad_art = article_fixture("bad-art");
    bad_art.id.clear();
    let err = store
        .mutate_articles(None, |_| Ok(vec![bad_art]))
        .await
        .unwrap_err();
    assert_eq!(err.status_code(), 400);

    // Event backup image retention + non-webp / fresh orphan files
    fs::create_dir_all(&uploads).unwrap();
    let ev_img = fs::File::create(uploads.join("ev-keep.webp")).unwrap();
    ev_img.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    let _ = fs::File::create(uploads.join("notes.txt")).unwrap();
    let _ = fs::File::create(uploads.join("fresh-orphan.webp")).unwrap();
    let mut ev = event_fixture("ev-with-img");
    ev.image = Some(
        serde_json::from_value(json!({
            "url": "/images/events/ev-keep.webp",
            "width": 100,
            "height": 100,
            "alt": "cover"
        }))
        .unwrap(),
    );
    let mut ev_gallery = event_fixture("ev-with-gallery-img");
    ev_gallery.slug = "ev-with-gallery-img".to_string();
    ev_gallery.image = Some(
        serde_json::from_value(json!({
            "url": "/images/gallery/other.webp",
            "width": 100,
            "height": 100,
            "alt": "gallery"
        }))
        .unwrap(),
    );
    let mut ev_no_img = event_fixture("ev-no-img");
    ev_no_img.slug = "ev-no-img".to_string();
    let snap = store
        .mutate_events(None, |_| Ok((vec![ev, ev_gallery, ev_no_img], None)))
        .await
        .unwrap();
    store
        .mutate_events(Some(&snap.version), |_| Ok((vec![], None)))
        .await
        .unwrap();
    assert!(uploads.join("ev-keep.webp").exists());
    assert!(uploads.join("notes.txt").exists());
    assert!(uploads.join("fresh-orphan.webp").exists());

    // Article backup image retention
    let art_img = fs::File::create(uploads.join("art-keep.webp")).unwrap();
    art_img.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    let mut art_ev = article_fixture("art-with-img");
    art_ev.image = Some(
        serde_json::from_value(json!({
            "url": "/images/events/art-keep.webp",
            "width": 100,
            "height": 100,
            "alt": "cover"
        }))
        .unwrap(),
    );
    let art_snap = store
        .mutate_articles(None, |_| Ok(vec![art_ev]))
        .await
        .unwrap()
        .0;
    store
        .mutate_articles(Some(&art_snap.version), |_| Ok(vec![]))
        .await
        .unwrap();
    assert!(uploads.join("art-keep.webp").exists());

    // upsert_site_text with all 4 locales set
    let saved = store
        .upsert_site_text(
            "hero.eyebrow",
            Some("RU текст"),
            Some("EN text"),
            Some("ET tekst"),
            Some("UK текст"),
        )
        .await
        .unwrap();
    assert!(saved.overridden);
    assert_eq!(saved.ru, "RU текст");
    assert_eq!(saved.en, "EN text");
    assert_eq!(saved.et, "ET tekst");
    assert_eq!(saved.uk, "UK текст");
}

#[tokio::test]
async fn tracing_log_fallback_covers_build_loop_and_fienta_sync_events() {
    use std::{collections::HashMap, time::Duration};
    use wiremock::{
        matchers::{method, path, query_param},
        Mock, MockServer, ResponseTemplate,
    };

    struct NoopLog;
    impl tracing::log::Log for NoopLog {
        fn enabled(&self, _metadata: &tracing::log::Metadata<'_>) -> bool {
            true
        }
        fn log(&self, record: &tracing::log::Record<'_>) {
            let _ = record.args().to_string();
        }
        fn flush(&self) {}
    }
    static NOOP_LOG: NoopLog = NoopLog;
    let _ = tracing::log::set_logger(&NOOP_LOG);
    tracing::log::set_max_level(tracing::log::LevelFilter::Trace);

    let pool = test_pool().await;
    let root = tempfile::tempdir().unwrap();
    let uploads = root.path().join("uploads");
    fs::create_dir_all(&uploads).unwrap();

    // 1. ContentStore build loop success & failure under tracing-log fallback
    let ok_store = ContentStore::new(pool.clone(), root.path().into(), uploads.clone())
        .with_build_runner(|_| async { Ok("ok".into()) });
    ok_store
        .mutate_events(None, |_| Ok((vec![event_fixture("t-ok")], None)))
        .await
        .unwrap();
    for _ in 0..80 {
        if ok_store.publish_state().status == "success" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(ok_store.publish_state().status, "success");

    let fail_store = ContentStore::new(pool.clone(), root.path().into(), uploads.clone())
        .with_build_runner(|_| async { Err("boom".into()) });
    fail_store
        .mutate_events(None, |_| Ok((vec![event_fixture("t-err")], None)))
        .await
        .unwrap();
    for _ in 0..80 {
        if fail_store.publish_state().status == "error" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(fail_store.publish_state().status, "error");

    // 2. FientaSyncService ET/EN skip + disallowed/404/corrupt covers + background loop ok/err
    let ok_mock = MockServer::start().await;
    let mock_uri = ok_mock.uri();
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("locale", "ru"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "events": [
                {
                    "id": 9201,
                    "title": "Evil Cover",
                    "url": "https://fienta.com/evil-cover",
                    "starts_at": "2028-06-01 18:00:00",
                    "sale_status": "onSale",
                    "image_url": "https://evil.example/a.png"
                },
                {
                    "id": 9202,
                    "title": "Missing Cover",
                    "url": "https://fienta.com/missing-cover",
                    "starts_at": "2028-06-02 18:00:00",
                    "sale_status": "onSale",
                    "image_url": format!("{mock_uri}/missing.png")
                },
                {
                    "id": 9203,
                    "title": "Corrupt Cover",
                    "url": "https://fienta.com/corrupt-cover",
                    "starts_at": "2028-06-03 18:00:00",
                    "sale_status": "onSale",
                    "image_url": format!("{mock_uri}/corrupt.png")
                },
                {
                    "id": 9204,
                    "title": "Empty Cover",
                    "url": "https://fienta.com/empty-cover",
                    "starts_at": "2028-06-04 18:00:00",
                    "sale_status": "onSale",
                    "image_url": format!("{mock_uri}/empty.png")
                }
            ]
        })))
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("locale", "et"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .and(query_param("locale", "en"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/missing.png"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/corrupt.png"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw(b"not-a-real-png".to_vec(), "image/png"),
        )
        .mount(&ok_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/empty.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(Vec::<u8>::new()))
        .mount(&ok_mock)
        .await;

    let err_mock = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/public/events"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&err_mock)
        .await;

    let ok_env = gantclub_backend::config::MemberEnv::from_map(HashMap::from([
        ("FIENTA_ORGANIZER_ID".into(), "25435".into()),
        ("FIENTA_SYNC_INTERVAL_SECS".into(), "60".into()),
        ("FIENTA_SYNC_ORIGIN".into(), ok_mock.uri()),
    ]));
    let err_env = gantclub_backend::config::MemberEnv::from_map(HashMap::from([
        ("FIENTA_ORGANIZER_ID".into(), "25435".into()),
        ("FIENTA_SYNC_INTERVAL_SECS".into(), "60".into()),
        ("FIENTA_SYNC_ORIGIN".into(), err_mock.uri()),
    ]));
    let ok_svc = gantclub_backend::fienta_sync::FientaSyncService::from_env(&ok_env, ok_store);
    let err_svc = gantclub_backend::fienta_sync::FientaSyncService::from_env(&err_env, fail_store);

    let h1 = ok_svc
        .spawn_background_with_delay(Duration::from_millis(5))
        .unwrap();
    let h2 = err_svc
        .spawn_background_with_delay(Duration::from_millis(5))
        .unwrap();
    for _ in 0..100 {
        if ok_svc.status().last_success_at.is_some() && err_svc.status().last_error.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(ok_svc.status().last_success_at.is_some());
    assert!(err_svc.status().last_error.is_some());
    h1.abort();
    h2.abort();
    let _ = h1.await;
    let _ = h2.await;

    // Cover download_cover_image network error warn! under tracing-log fallback
    let drop_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let drop_addr = drop_listener.local_addr().unwrap();
    let drop_origin = format!("http://{drop_addr}");
    let drop_origin_bg = drop_origin.clone();
    let drop_srv = tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for _ in 0..4 {
            let (mut sock, _) = drop_listener.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.starts_with("GET /drop.png") {
                drop(sock);
                break;
            }
            let body = if req.contains("locale=ru") {
                format!(
                    r#"{{"events":[{{"id":9205,"title":"Drop Cover","url":"https://fienta.com/drop-cover","starts_at":"2028-06-05 18:00:00","sale_status":"onSale","image_url":"{drop_origin_bg}/drop.png"}}]}}"#
                )
            } else {
                r#"{"events":[]}"#.to_string()
            };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = sock.write_all(resp.as_bytes()).await;
        }
    });
    let drop_env = gantclub_backend::config::MemberEnv::from_map(HashMap::from([
        ("FIENTA_ORGANIZER_ID".into(), "25435".into()),
        ("FIENTA_SYNC_INTERVAL_SECS".into(), "60".into()),
        ("FIENTA_SYNC_ORIGIN".into(), drop_origin),
    ]));
    let drop_store = ContentStore::new(pool.clone(), root.path().into(), uploads)
        .with_build_runner(|_| async { Ok("ok".into()) });
    let drop_svc =
        gantclub_backend::fienta_sync::FientaSyncService::from_env(&drop_env, drop_store);
    drop_svc.sync_now().await.unwrap();
    let _ = drop_srv.await;
}
