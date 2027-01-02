//! What the chain was like before a waxing, and "Sounds dry" in between,
//! through the HTTP API.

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

/// A chain ridden 380 km since it was mounted, with a rule for waxing every
/// 500 km.
async fn chain_with_rule(client: &Client, db: &PgPool) -> (Value, Value) {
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
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000}),
        )
        .await;
    ride(db, &bike, "2025-06-02T10:00:00Z", 380).await;
    (chain, rule)
}

async fn ride(db: &PgPool, bike: &Value, at: &str, km: i64) {
    sqlx::query(
        "INSERT INTO activity (user_id, bike_id, type, started_at, ended_at, moving_time,
                               distance, source)
         SELECT user_id, id, 'gravel_ride', $2::timestamptz,
                $2::timestamptz + make_interval(secs => $3), $3, $4, 'manual'
         FROM component WHERE id = $1::uuid",
    )
    .bind(id(bike))
    .bind(at)
    .bind(i32::try_from(km * 120).unwrap())
    .bind(km * 1000)
    .execute(db)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_waxing_says_what_the_chain_was_like_before(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (chain, _) = chain_with_rule(&client, &db).await;
    let wax =
        json!({"component_id": id(&chain), "kind": "wax", "performed_at": "2025-07-01T10:00:00Z"});

    let service = client.create("/v1/services", wax.clone()).await;
    assert_eq!(service["condition_before"], Value::Null);
    assert_eq!(service["wet_before"], false);

    // The question comes after saving.
    let path = format!("/v1/services/{}", id(&service));
    let reply = client
        .patch(
            &path,
            json!({"condition_before": "getting_dry", "wet_before": true}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["condition_before"], "getting_dry");
    assert_eq!(reply.body["wet_before"], true);

    // Another correction leaves the answer alone, `null` takes it back.
    let reply = client.patch(&path, json!({"notes": "pot"})).await;
    assert_eq!(reply.body["condition_before"], "getting_dry");
    let reply = client.patch(&path, json!({"condition_before": null})).await;
    assert_eq!(reply.body["condition_before"], Value::Null);
    assert_eq!(reply.body["wet_before"], true);

    let reply = client
        .patch(&path, json!({"condition_before": "squeaky"}))
        .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);

    let mut at_once = wax;
    at_once["condition_before"] = json!("still_smooth");
    let service = client.create("/v1/services", at_once).await;
    assert_eq!(service["condition_before"], "still_smooth");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn only_waxing_has_a_condition(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (chain, _) = chain_with_rule(&client, &db).await;
    let mut service = json!({"component_id": id(&chain), "kind": "lube", "wet_before": true,
                             "performed_at": "2025-07-01T10:00:00Z"});
    let reply = client.post("/v1/services", service.clone()).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.body["code"], "condition_not_allowed");

    // It goes when the service turns out to be of another kind.
    service["kind"] = json!("wax");
    service["condition_before"] = json!("noisy");
    let waxed = client.create("/v1/services", service).await;
    let path = format!("/v1/services/{}", id(&waxed));
    let reply = client.patch(&path, json!({"kind": "lube"})).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["condition_before"], Value::Null);
    assert_eq!(reply.body["wet_before"], false);
    let reply = client
        .patch(&path, json!({"condition_before": "noisy"}))
        .await;
    assert_eq!(reply.body["code"], "condition_not_allowed");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_dry_chain_is_due_until_it_is_waxed(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let (chain, rule) = chain_with_rule(&client, &db).await;
    let rule_path = format!("/v1/service-rules/{}", id(&rule));
    let notes = format!("{rule_path}/dry-notes");

    let reply = client.post(&notes, json!({})).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    let status = &reply.body["status"];
    assert_eq!(status["due"], true);
    assert_eq!(status["noted_dry"]["distance"], 380_000);
    // The interval stays.
    assert_eq!(status["remaining_distance"], 120_000);
    assert_eq!(reply.body["interval_distance"], 500_000);
    let note = id(&status["noted_dry"]);

    let again = client.post(&notes, json!({})).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.body["code"], "already_noted");
    let deferral = client
        .post(
            &format!("{rule_path}/deferrals"),
            json!({"extend_distance": 50_000}),
        )
        .await;
    assert_eq!(deferral.status, StatusCode::CONFLICT);
    assert_eq!(deferral.body["code"], "noted_dry");

    // The user knows, so nobody reminds them.
    let now = OffsetDateTime::now_utc();
    let queued = api::maintenance::reminders::queue_due(&db, client.jobs(), now)
        .await
        .unwrap();
    assert_eq!(queued, 0);

    // Undo, and noted once more.
    let note_path = format!("/v1/dry-notes/{note}");
    let stranger = Client::logged_in(db.clone(), "stranger@example.com").await;
    assert_eq!(
        stranger.delete(&note_path).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        stranger.post(&notes, json!({})).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        client.delete(&note_path).await.status,
        StatusCode::NO_CONTENT
    );
    let reply = client.get(&rule_path).await;
    assert_eq!(reply.body["status"]["due"], false);
    assert_eq!(reply.body["status"]["noted_dry"], Value::Null);
    client.create(&notes, json!({})).await;

    // Waxed: a new cycle. Without that waxing the note counts again.
    let wax = client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax",
                   "performed_at": OffsetDateTime::now_utc()
                       .format(&time::format_description::well_known::Rfc3339).unwrap()}),
        )
        .await;
    let reply = client.get(&rule_path).await;
    assert_eq!(reply.body["status"]["due"], false);
    assert_eq!(reply.body["status"]["noted_dry"], Value::Null);
    client.delete(&format!("/v1/services/{}", id(&wax))).await;
    let reply = client.get(&rule_path).await;
    assert_eq!(reply.body["status"]["due"], true);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn only_a_waxing_rule_takes_a_dry_note(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (chain, _) = chain_with_rule(&client, &db).await;
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "clean", "interval_distance": 500_000}),
        )
        .await;
    let reply = client
        .post(
            &format!("/v1/service-rules/{}/dry-notes", id(&rule)),
            json!({}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.body["code"], "kind_not_allowed");
}
