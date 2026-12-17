//! Email reminders for due service rules.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use api::mail::Mailer;
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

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

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reminds_once_per_cycle(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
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
    assert_eq!(
        api::reminders::send_due(&db, &mailer, now).await.unwrap(),
        0
    );

    ride(&db, &id(&bike), "2027-03-03T10:00:00Z", 70).await;
    assert_eq!(
        api::reminders::send_due(&db, &mailer, now).await.unwrap(),
        1
    );
    {
        let sent = outbox.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].to, "rider@example.com");
        assert_eq!(sent[0].subject, "Maintenance due: wax (Chain A)");
        assert!(
            sent[0]
                .body
                .contains("- Chain A on Gravel: wax\n  520 of 500 km since 1 Mar 2027"),
            "{}",
            sent[0].body
        );
    }

    // Still overdue, but already reminded.
    ride(&db, &id(&bike), "2027-03-04T10:00:00Z", 100).await;
    assert_eq!(
        api::reminders::send_due(&db, &mailer, now).await.unwrap(),
        0
    );

    // Waxing (recorded late, backdated) starts a new cycle.
    client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": "2027-03-05T08:00:00Z"}),
        )
        .await;
    ride(&db, &id(&bike), "2027-03-06T10:00:00Z", 499).await;
    assert_eq!(
        api::reminders::send_due(&db, &mailer, now).await.unwrap(),
        0
    );
    ride(&db, &id(&bike), "2027-03-07T10:00:00Z", 10).await;
    assert_eq!(
        api::reminders::send_due(&db, &mailer, now).await.unwrap(),
        1
    );
    assert_eq!(outbox.lock().unwrap().len(), 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn bundles_per_user_and_skips_muted_and_retired(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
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
        .create("/v1/components", json!({"type": "chain", "name": "Muted"}))
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&muted), "kind": "wax", "interval_days": 1, "starts_at": old, "notify": false}),
        )
        .await;
    let retired = client
        .create(
            "/v1/components",
            json!({"type": "chain", "name": "Retired"}),
        )
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&retired), "kind": "wax", "interval_days": 1, "starts_at": old}),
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
    assert_eq!(
        api::reminders::send_due(&db, &mailer, now).await.unwrap(),
        2
    );
    let sent = outbox.lock().unwrap();
    let mine = sent.iter().find(|e| e.to == "rider@example.com").unwrap();
    assert_eq!(mine.subject, "2 maintenance tasks due");
    assert!(mine.body.contains("- Front tyre: sealant refresh"));
    assert!(mine.body.contains("- Rear tyre: sealant refresh"));
    assert!(!mine.body.contains("Muted") && !mine.body.contains("Retired"));
    let theirs = sent.iter().find(|e| e.to == "other@example.com").unwrap();
    assert_eq!(theirs.subject, "Maintenance due: sealant refresh (Tyre)");
}
