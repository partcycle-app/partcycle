//! "Checked, still fine": pushing service rules back through the HTTP API.
//!
//! Deferrals happen at the real current time, so these tests ride in the
//! past.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use axum::http::StatusCode;
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;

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

/// A bike with a chain mounted since 1 June 2025.
async fn bike_with_chain(client: &Client) -> (Value, Value) {
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let chain = client
        .create(
            "/v1/components",
            json!({
                "type": "chain", "name": "Chain A",
                "mount": {"parent_id": id(&bike), "slot": "chain", "mounted_at": "2025-06-01T00:00:00Z"}
            }),
        )
        .await;
    (bike, chain)
}

async fn notifications(db: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM notification")
        .fetch_one(db)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn pushes_the_due_point_back_for_the_cycle(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let (bike, chain) = bike_with_chain(&client).await;
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000,
                   "starts_at": "2025-06-01T00:00:00Z"}),
        )
        .await;
    assert_eq!(rule["deferral"], "allowed");
    assert_eq!(rule["measured_by"], Value::Null);
    ride(&db, &id(&bike), "2025-06-02T10:00:00Z", 520).await;
    let now = OffsetDateTime::now_utc();
    api::maintenance::reminders::queue_due(&db, client.jobs(), now)
        .await
        .unwrap();
    assert_eq!(notifications(&db).await, 1);

    // 20 km over: +50 km counts from here, so 70 km in all.
    let path = format!("/v1/service-rules/{}/deferrals", id(&rule));
    let reply = client
        .post(
            &path,
            json!({"extend_distance": 50_000, "notes": "  runs quiet  "}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    let deferral = reply.body;
    assert_eq!(deferral["component_id"], chain["id"]);
    assert_eq!(deferral["kind"], "wax");
    assert_eq!(deferral["extend_distance"], 70_000);
    assert_eq!(deferral["extend_days"], Value::Null);
    assert_eq!(deferral["interval_distance"], 500_000);
    assert_eq!(deferral["used_distance"], 520_000);
    assert_eq!(deferral["notes"], "runs quiet");
    let status = &deferral["rule"]["status"];
    assert_eq!(status["due"], false);
    assert_eq!(status["remaining_distance"], 50_000);
    assert_eq!(
        status["deferred"],
        json!({"count": 1, "distance": 70_000, "moving_time": 0, "days": 0})
    );

    let list = client.get(&path).await;
    assert_eq!(list.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(list.body["items"][0]["id"], deferral["id"]);

    // Due again later in the same cycle: reminded again.
    ride(&db, &id(&bike), "2025-06-03T10:00:00Z", 30).await;
    api::maintenance::reminders::queue_due(&db, client.jobs(), now)
        .await
        .unwrap();
    assert_eq!(notifications(&db).await, 1);
    ride(&db, &id(&bike), "2025-06-04T10:00:00Z", 30).await;
    api::maintenance::reminders::queue_due(&db, client.jobs(), now)
        .await
        .unwrap();
    assert_eq!(notifications(&db).await, 2);

    // A service after the inspection starts a new cycle without the
    // extension; the record stays. (Inspections happen now; move this one
    // before the backdated service.)
    sqlx::query("UPDATE service_rule_deferral SET inspected_at = '2025-06-04T12:00:00Z'")
        .execute(&db)
        .await
        .unwrap();
    client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": "2025-06-05T08:00:00Z"}),
        )
        .await;
    let rule = client
        .get(&format!("/v1/service-rules/{}", id(&rule)))
        .await
        .body;
    assert_eq!(rule["status"]["deferred"]["count"], 0);
    assert_eq!(rule["status"]["remaining_distance"], 500_000);
    assert_eq!(
        client.get(&path).await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn amounts_move_the_other_intervals_by_the_same_share(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, chain) = bike_with_chain(&client).await;
    let now = OffsetDateTime::now_utc();
    let starts_at = now - time::Duration::days(10);
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "clean", "interval_distance": 1_000_000,
                   "interval_days": 100,
                   "starts_at": starts_at.format(&time::format_description::well_known::Rfc3339).unwrap()}),
        )
        .await;
    let path = format!("/v1/service-rules/{}/deferrals", id(&rule));
    let reply = client
        .post(&path, json!({"extend_distance": 250_000}))
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    assert_eq!(reply.body["extend_distance"], 250_000);
    assert_eq!(reply.body["extend_days"], 25);

    for (body, code) in [
        (json!({}), "no_extension"),
        (json!({"extend_distance": -3}), "invalid_extension"),
        // Cleaning is pushed back in km only.
        (json!({"extend_days": 10}), "wrong_unit"),
        (json!({"extend_moving_time": 3600}), "wrong_unit"),
        (
            json!({"extend_distance": 1000, "extend_days": 10}),
            "wrong_unit",
        ),
        (json!({"extend_distance": 0}), "invalid_extension"),
    ] {
        let reply = client.post(&path, body.clone()).await;
        assert_eq!(
            reply.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}: {:?}",
            reply.body
        );
        assert_eq!(reply.code(), code, "{body}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn kind_of_rule_decides_whether_it_can_move(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, chain) = bike_with_chain(&client).await;

    // Chain wear is measured: no deferral.
    let replace = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "replace", "interval_distance": 3_000_000,
                   "starts_at": "2025-06-01T00:00:00Z"}),
        )
        .await;
    assert_eq!(replace["deferral"], "measure_instead");
    assert_eq!(replace["measured_by"], "chain_elongation");
    let reply = client
        .post(
            &format!("/v1/service-rules/{}/deferrals", id(&replace)),
            json!({"extend_distance": 100_000}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(reply.code(), "measure_instead");

    // Bleeding brakes: at most half the interval per cycle.
    let brake = client
        .create(
            "/v1/components",
            json!({"type": "brake", "name": "Front brake"}),
        )
        .await;
    let now = OffsetDateTime::now_utc();
    let starts_at = (now - time::Duration::days(300))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let bleed = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&brake), "kind": "brake_bleed", "interval_days": 365,
                   "starts_at": starts_at}),
        )
        .await;
    assert_eq!(bleed["deferral"], "limited");
    let path = format!("/v1/service-rules/{}/deferrals", id(&bleed));
    let first = client.post(&path, json!({"extend_days": 92})).await;
    assert_eq!(first.status, StatusCode::CREATED, "{:?}", first.body);
    assert_eq!(first.body["extend_days"], 92);
    let second = client.post(&path, json!({"extend_days": 92})).await;
    assert_eq!(second.status, StatusCode::CONFLICT);
    assert_eq!(second.code(), "deferral_limit");
    let small = client.post(&path, json!({"extend_days": 90})).await;
    assert_eq!(small.status, StatusCode::CREATED, "{:?}", small.body);
    assert_eq!(small.body["rule"]["status"]["deferred"]["days"], 182);

    // Not started yet: nothing to push back.
    let later = (now + time::Duration::days(5))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let future = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000,
                   "starts_at": later}),
        )
        .await;
    let reply = client
        .post(
            &format!("/v1/service-rules/{}/deferrals", id(&future)),
            json!({"extend_distance": 100_000}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(reply.code(), "rule_not_started");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_undoes_and_stays_private(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (bike, chain) = bike_with_chain(&client).await;
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000,
                   "starts_at": "2025-06-01T00:00:00Z"}),
        )
        .await;
    ride(&db, &id(&bike), "2025-06-02T10:00:00Z", 520).await;
    let path = format!("/v1/service-rules/{}/deferrals", id(&rule));
    let deferral = client
        .create(&path, json!({"extend_distance": 125_000}))
        .await;
    assert_eq!(deferral["rule"]["status"]["due"], false);

    let other = client.other_user("other@example.com").await;
    assert_eq!(other.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        other
            .post(&path, json!({"extend_distance": 125_000}))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let one = format!("/v1/service-rule-deferrals/{}", id(&deferral));
    assert_eq!(other.delete(&one).await.status, StatusCode::NOT_FOUND);

    assert_eq!(client.delete(&one).await.status, StatusCode::NO_CONTENT);
    let rule = client
        .get(&format!("/v1/service-rules/{}", id(&rule)))
        .await
        .body;
    assert_eq!(rule["status"]["due"], true);
    assert_eq!(rule["status"]["deferred"]["count"], 0);
    assert_eq!(client.delete(&one).await.status, StatusCode::NOT_FOUND);

    // Deleting the rule keeps the record of the inspection.
    client
        .create(&path, json!({"extend_distance": 125_000}))
        .await;
    client
        .delete(&format!("/v1/service-rules/{}", id(&rule)))
        .await;
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM service_rule_deferral")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(kept, 1);
}
