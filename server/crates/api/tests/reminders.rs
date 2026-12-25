//! Email reminders for due service rules.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use std::time::Duration;

use api::{
    mail::Mailer,
    notifications::{Channel, EmailTransport, Notifier},
};
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{OffsetDateTime, macros::datetime};
use uuid::Uuid;

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}

async fn ride(db: &PgPool, bike: &str, at: &str, km: i64) {
    sqlx::query(
        "INSERT INTO activity (user_id, bike_id, type, started_at, ended_at, moving_time,
                               distance, source)
         SELECT user_id, id, 'gravel_ride', $2::timestamptz,
                $2::timestamptz + make_interval(secs => $3), $3, $4, 'manual'
         FROM component WHERE id = $1::uuid",
    )
    .bind(bike)
    .bind(at)
    .bind(i32::try_from(km * 120).unwrap())
    .bind(km * 1000)
    .execute(db)
    .await
    .unwrap();
}

/// Queues the due reminders and delivers them by email, as the jobs would.
/// Returns the number of notifications queued.
async fn send_due(client: &Client, db: &PgPool, mailer: &Mailer, now: OffsetDateTime) -> usize {
    let queued = api::maintenance::reminders::queue_due(db, client.jobs(), now)
        .await
        .unwrap();
    for id in pending(db).await {
        assert!(
            Notifier::new(db.clone(), vec![EmailTransport::new(mailer.clone()).into()])
                .deliver(id, Channel::Email)
                .await
                .unwrap()
        );
    }
    queued
}

/// Notifications not delivered by email yet.
async fn pending(db: &PgPool) -> Vec<Uuid> {
    sqlx::query_scalar(
        "SELECT notification_id FROM notification_delivery
         WHERE channel = 'email' AND delivered_at IS NULL ORDER BY notification_id",
    )
    .fetch_all(db)
    .await
    .unwrap()
}

/// A chain with a 500 km waxing rule, ridden 520 km: due.
async fn due_chain(client: &Client, db: &PgPool) {
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let chain = client
        .create(
            "/v1/components",
            json!({
                "type": "chain", "name": "Chain A",
                "mount": {"parent_id": id(&bike), "slot": "chain", "mounted_at": "2027-03-01T00:00:00Z"}
            }),
        )
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000,
                   "starts_at": "2027-03-01T00:00:00Z"}),
        )
        .await;
    ride(db, &id(&bike), "2027-03-02T10:00:00Z", 520).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reminds_once_per_cycle(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let chain = client
        .create(
            "/v1/components",
            json!({
                "type": "chain", "name": "Chain A",
                "mount": {"parent_id": id(&bike), "slot": "chain", "mounted_at": "2027-03-01T00:00:00Z"}
            }),
        )
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000,
                   "starts_at": "2027-03-01T00:00:00Z"}),
        )
        .await;
    let (mailer, outbox) = Mailer::memory();
    let now = datetime!(2027-03-20 08:00 UTC);

    ride(&db, &id(&bike), "2027-03-02T10:00:00Z", 450).await;
    assert_eq!(send_due(&client, &db, &mailer, now).await, 0);

    ride(&db, &id(&bike), "2027-03-03T10:00:00Z", 70).await;
    assert_eq!(send_due(&client, &db, &mailer, now).await, 1);
    {
        let sent = outbox.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].to, "rider@example.com");
        assert_eq!(sent[0].subject, "Maintenance due: wax (Chain A)");
        assert!(
            sent[0]
                .text
                .contains("- Chain A on Gravel: wax\n  520 of 500 km since 1 Mar 2027"),
            "{}",
            sent[0].text
        );
    }

    // Still overdue, but already reminded.
    ride(&db, &id(&bike), "2027-03-04T10:00:00Z", 100).await;
    assert_eq!(send_due(&client, &db, &mailer, now).await, 0);

    // Waxing (recorded late, backdated) starts a new cycle.
    client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": "2027-03-05T08:00:00Z"}),
        )
        .await;
    ride(&db, &id(&bike), "2027-03-06T10:00:00Z", 499).await;
    assert_eq!(send_due(&client, &db, &mailer, now).await, 0);
    ride(&db, &id(&bike), "2027-03-07T10:00:00Z", 10).await;
    assert_eq!(send_due(&client, &db, &mailer, now).await, 1);
    assert_eq!(outbox.lock().unwrap().len(), 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn bundles_per_user_and_skips_muted_and_retired(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let other = client.other_user("other@example.com").await;
    let old = "2020-01-01T00:00:00Z";
    for (c, name) in [
        (&client, "Front tyre"),
        (&client, "Rear tyre"),
        (&other, "Tyre"),
    ] {
        let tire = c
            .create("/v1/components", json!({"type": "tire", "name": name}))
            .await;
        c.create(
            "/v1/service-rules",
            json!({"component_id": id(&tire), "kind": "sealant_refresh", "interval_days": 90, "starts_at": old}),
        )
        .await;
    }
    let muted = client
        .create("/v1/components", json!({"type": "tire", "name": "Muted"}))
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&muted), "kind": "sealant_refresh", "interval_days": 1, "starts_at": old, "notify": false}),
        )
        .await;
    let retired = client
        .create("/v1/components", json!({"type": "tire", "name": "Retired"}))
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&retired), "kind": "sealant_refresh", "interval_days": 1, "starts_at": old}),
        )
        .await;
    client
        .patch(
            &format!("/v1/components/{}", id(&retired)),
            json!({"retired_at": "2021-01-01T00:00:00Z"}),
        )
        .await;

    let (mailer, outbox) = Mailer::memory();
    let now = datetime!(2027-03-20 08:00 UTC);
    assert_eq!(send_due(&client, &db, &mailer, now).await, 2);
    let sent = outbox.lock().unwrap();
    let mine = sent.iter().find(|e| e.to == "rider@example.com").unwrap();
    assert_eq!(mine.subject, "2 maintenance tasks due");
    assert!(mine.text.contains("- Front tyre: sealant refresh"));
    assert!(mine.text.contains("- Rear tyre: sealant refresh"));
    assert!(!mine.text.contains("Muted") && !mine.text.contains("Retired"));
    let theirs = sent.iter().find(|e| e.to == "other@example.com").unwrap();
    assert_eq!(theirs.subject, "Maintenance due: sealant refresh (Tyre)");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn delivers_each_notification_once(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    due_chain(&client, &db).await;
    let now = datetime!(2027-03-20 08:00 UTC);
    assert_eq!(
        api::maintenance::reminders::queue_due(&db, client.jobs(), now)
            .await
            .unwrap(),
        1
    );

    // Queued with the notification, in the same transaction.
    let [id] = pending(&db).await[..] else {
        panic!("expected one pending notification");
    };
    let jobs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM river_job
         WHERE kind = 'notification_deliver' AND args ->> 'notification_id' = $1",
    )
    .bind(id.to_string())
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(jobs, 1);

    // A job run again after a crash sends nothing more.
    let (mailer, outbox) = Mailer::memory();
    assert!(
        Notifier::new(db.clone(), vec![EmailTransport::new(mailer.clone()).into()])
            .deliver(id, Channel::Email)
            .await
            .unwrap()
    );
    assert!(
        !Notifier::new(db.clone(), vec![EmailTransport::new(mailer.clone()).into()])
            .deliver(id, Channel::Email)
            .await
            .unwrap()
    );
    let sent = outbox.lock().unwrap();
    assert_eq!(sent.len(), 1);
    // The Message-ID comes from the notification, the same on every try.
    assert_eq!(sent[0].id, Some(id));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn overlapping_runs_notify_once(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    due_chain(&client, &db).await;
    let now = datetime!(2027-03-20 08:00 UTC);
    let (a, b) = tokio::join!(
        api::maintenance::reminders::queue_due(&db, client.jobs(), now),
        api::maintenance::reminders::queue_due(&db, client.jobs(), now),
    );
    assert_eq!(a.unwrap() + b.unwrap(), 1);
    assert_eq!(pending(&db).await.len(), 1);
}

/// Users are checked in blocks; one in the second block is reached too.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reminds_users_of_every_block(db: PgPool) {
    sqlx::raw_sql(
        "WITH u AS (
             INSERT INTO app_user (email)
             SELECT 'user' || n || '@example.com' FROM generate_series(1, 1000) n
             RETURNING id
         ), c AS (
             INSERT INTO component (user_id, type, name) SELECT id, 'chain', 'Chain' FROM u
             RETURNING id
         )
         INSERT INTO service_rule (component_id, kind, interval_distance, starts_at)
         SELECT id, 'wax', 500000, '2027-03-01' FROM c",
    )
    .execute(&db)
    .await
    .unwrap();
    // User ids ascend, so this one comes after the first 1000.
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    due_chain(&client, &db).await;
    let now = datetime!(2027-03-20 08:00 UTC);
    let queued = api::maintenance::reminders::queue_due(&db, client.jobs(), now).await;
    assert_eq!(queued.unwrap(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn jobs_send_the_email(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.start_jobs().await;
    due_chain(&client, &db).await;
    let before = client.sent().len();
    api::maintenance::reminders::queue_due(&db, client.jobs(), OffsetDateTime::now_utc())
        .await
        .unwrap();
    // The job hands the email over before it marks the delivery done, so
    // wait for both.
    for _ in 0..400 {
        if client.sent().len() > before && pending(&db).await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let sent = client.sent();
    assert_eq!(sent.len(), before + 1);
    assert_eq!(sent[before].subject, "Maintenance due: wax (Chain A)");
    assert_eq!(pending(&db).await, Vec::<uuid::Uuid>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_email_when_the_user_turned_it_off(db: PgPool) {
    const SETTINGS: &str = "/v1/users/me/notification-settings";
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    due_chain(&client, &db).await;
    let (mailer, outbox) = Mailer::memory();
    let now = datetime!(2027-03-20 08:00 UTC);

    // Email as a whole off: the notification is kept, but not sent, and the
    // rule counts as reminded.
    client
        .patch(SETTINGS, json!({"channels": {"email": {"enabled": false}}}))
        .await;
    assert_eq!(send_due(&client, &db, &mailer, now).await, 1);
    assert!(outbox.lock().unwrap().is_empty());
    let deliveries: i64 = sqlx::query_scalar("SELECT count(*) FROM notification_delivery")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(deliveries, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn turning_a_kind_off_drops_queued_emails(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    due_chain(&client, &db).await;
    let (mailer, outbox) = Mailer::memory();
    let now = datetime!(2027-03-20 08:00 UTC);

    assert_eq!(
        api::maintenance::reminders::queue_due(&db, client.jobs(), now)
            .await
            .unwrap(),
        1
    );
    let queued = pending(&db).await;
    assert_eq!(queued.len(), 1);
    client
        .patch(
            "/v1/users/me/notification-settings",
            json!({"kinds": {"service_due": {"email": false}}}),
        )
        .await;
    assert!(
        !Notifier::new(db.clone(), vec![EmailTransport::new(mailer.clone()).into()])
            .deliver(queued[0], Channel::Email)
            .await
            .unwrap()
    );
    assert!(outbox.lock().unwrap().is_empty());
    assert_eq!(pending(&db).await, Vec::<uuid::Uuid>::new());
}

/// A corrected past takes the reminder back: the rule is reminded again when
/// it is really due.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reminds_again_after_a_correction(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let chain = client
        .create(
            "/v1/components",
            json!({
                "type": "chain", "name": "Chain A", "initial_distance": 5_000_000,
                "mount": {"parent_id": id(&bike), "slot": "chain", "mounted_at": "2027-03-01T00:00:00Z"}
            }),
        )
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000}),
        )
        .await;
    let (mailer, outbox) = Mailer::memory();
    let now = datetime!(2027-03-20 08:00 UTC);
    assert_eq!(send_due(&client, &db, &mailer, now).await, 1);
    assert!(
        outbox.lock().unwrap()[0]
            .text
            .contains("5000 of 500 km, no service logged yet"),
        "{}",
        outbox.lock().unwrap()[0].text
    );

    client
        .patch(
            &format!("/v1/components/{}", id(&chain)),
            json!({"initial_distance": 100_000}),
        )
        .await;
    assert_eq!(send_due(&client, &db, &mailer, now).await, 0);
    ride(&db, &id(&bike), "2027-03-02T10:00:00Z", 420).await;
    assert_eq!(send_due(&client, &db, &mailer, now).await, 1);
    assert_eq!(send_due(&client, &db, &mailer, now).await, 0);
}
