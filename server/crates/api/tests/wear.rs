//! Telling users when a measurement shows a part is worn out.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use api::{notifications::snooze::Resurface, resurface::resurface};
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}

async fn notifications(db: &PgPool) -> Vec<Value> {
    sqlx::query_scalar("SELECT content FROM notification WHERE kind = 'part_worn' ORDER BY id")
        .fetch_all(db)
        .await
        .unwrap()
}

async fn part(client: &Client, r#type: &str, name: &str) -> Value {
    if r#type == "tire" {
        // In stock: tyres hang on wheels, which these tests leave out.
        return client
            .create("/v1/components", json!({"type": r#type, "name": name}))
            .await;
    }
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let slot = "pads_front";
    client
        .create(
            "/v1/components",
            json!({
                "type": r#type, "name": name,
                "mount": {"parent_id": id(&bike), "slot": slot, "mounted_at": "2025-06-01T00:00:00Z"}
            }),
        )
        .await
}

async fn measure(client: &Client, part: &Value, kind: &str, value: f64, at: &str) {
    client
        .create(
            "/v1/measurements",
            json!({"component_id": id(part), "kind": kind, "value": value, "measured_at": at}),
        )
        .await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn first_measurement_at_the_limit_notifies_once(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let pads = part(&client, "pads", "Front pads").await;

    measure(&client, &pads, "pad_thickness", 1.2, "2025-07-01T00:00:00Z").await;
    assert_eq!(notifications(&db).await, Vec::<Value>::new());

    // Recorded with the monthly check: at Shimano's 0.5 mm.
    client
        .create(
            "/v1/services",
            json!({"component_id": id(&pads), "kind": "pad_check", "performed_at": "2025-08-01T00:00:00Z",
                   "measurements": [{"kind": "pad_thickness", "value": 0.5, "tool": "caliper"}]}),
        )
        .await;
    let sent = notifications(&db).await;
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0]["items"][0],
        json!({"component_id": pads["id"], "component": "Front pads", "bike": "Gravel",
               "measurement": "pad_thickness", "value": 0.5, "limit": 0.5, "unit": "mm"})
    );

    // Still worn: nothing new. A backdated fine value is not the latest.
    measure(&client, &pads, "pad_thickness", 0.4, "2025-08-10T00:00:00Z").await;
    measure(&client, &pads, "pad_thickness", 1.0, "2025-07-15T00:00:00Z").await;
    assert_eq!(notifications(&db).await.len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn own_limits_and_kinds_without_a_default(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    // Tyres: no maker limit, so nothing without the user's own.
    let tire = part(&client, "tire", "Front tyre").await;
    measure(&client, &tire, "tread_depth", 0.2, "2025-07-01T00:00:00Z").await;
    assert_eq!(notifications(&db).await, Vec::<Value>::new());

    let other = part(&client, "tire", "Rear tyre").await;
    sqlx::query(
        "INSERT INTO component_wear_limit (component_id, kind, threshold)
         VALUES ($1::uuid, 'tread_depth', 1.0)",
    )
    .bind(id(&other))
    .execute(&db)
    .await
    .unwrap();
    measure(&client, &other, "tread_depth", 1.4, "2025-07-01T00:00:00Z").await;
    assert_eq!(notifications(&db).await, Vec::<Value>::new());
    measure(&client, &other, "tread_depth", 0.9, "2025-08-01T00:00:00Z").await;
    let sent = notifications(&db).await;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["items"][0]["limit"], 1.0);

    // Chains wear by growing.
    let bike = client.create("/v1/bikes", json!({"name": "Road"})).await;
    let chain = client
        .create(
            "/v1/components",
            json!({"type": "chain", "name": "Chain",
                   "mount": {"parent_id": id(&bike), "slot": "chain", "mounted_at": "2025-06-01T00:00:00Z"}}),
        )
        .await;
    measure(
        &client,
        &chain,
        "chain_elongation",
        0.25,
        "2025-07-01T00:00:00Z",
    )
    .await;
    measure(
        &client,
        &chain,
        "chain_elongation",
        0.55,
        "2025-08-01T00:00:00Z",
    )
    .await;
    assert_eq!(notifications(&db).await.len(), 2);

    // Up to 10 speeds, chains may grow to 0.75 %.
    let hg54: Uuid = sqlx::query_scalar(
        "SELECT id FROM catalog_item WHERE brand = 'Shimano' AND model = 'CN-HG54'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let ten = client
        .create(
            "/v1/components",
            json!({"type": "chain", "name": "10-speed", "catalog_item_id": hg54}),
        )
        .await;
    measure(
        &client,
        &ten,
        "chain_elongation",
        0.6,
        "2025-08-01T00:00:00Z",
    )
    .await;
    assert_eq!(notifications(&db).await.len(), 2);
    measure(
        &client,
        &ten,
        "chain_elongation",
        0.75,
        "2025-09-01T00:00:00Z",
    )
    .await;
    let sent = notifications(&db).await;
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[2]["items"][0]["limit"], 0.75);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_makers_limit_beats_the_general_one(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let model: Uuid = sqlx::query_scalar(
        "SELECT id FROM catalog_item WHERE brand = 'SRAM' AND model = 'GX Eagle'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let chain = client
        .create(
            "/v1/components",
            json!({"type": "chain", "name": "Chain", "catalog_item_id": model}),
        )
        .await;
    let path = format!("/v1/components/{}", id(&chain));

    let (kind, july, august) = (
        "chain_elongation",
        "2025-07-01T00:00:00Z",
        "2025-08-01T00:00:00Z",
    );
    measure(&client, &chain, kind, 0.75, july).await;
    let wear = &client.get(&path).await.body["wear"][0];
    assert_eq!(wear["limit"], 0.8);
    assert_eq!(wear["worn"], false);
    assert_eq!(notifications(&db).await, Vec::<Value>::new());

    measure(&client, &chain, kind, 0.8, august).await;
    let sent = notifications(&db).await;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["items"][0]["limit"], 0.8);

    // The rider's own still comes first.
    sqlx::query(
        "INSERT INTO component_wear_limit (component_id, kind, threshold)
         VALUES ($1::uuid, 'chain_elongation', 0.5)",
    )
    .bind(id(&chain))
    .execute(&db)
    .await
    .unwrap();
    let wear = &client.get(&path).await.body["wear"][0];
    assert_eq!(wear["limit"], 0.5);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn snoozed_comes_back_only_while_still_worn(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let pads = part(&client, "pads", "Front pads").await;
    measure(&client, &pads, "pad_thickness", 0.3, "2025-08-01T00:00:00Z").await;
    let notification: Uuid =
        sqlx::query_scalar("SELECT id FROM notification WHERE kind = 'part_worn'")
            .fetch_one(&db)
            .await
            .unwrap();
    let now = OffsetDateTime::now_utc();
    let until = (now + Duration::days(1)).replace_nanosecond(0).unwrap();
    let reply = client
        .post(
            &format!("/v1/notifications/{notification}/snooze"),
            json!({"until": until.format(&time::format_description::well_known::Rfc3339).unwrap(),
                   "items": [pads["id"]]}),
        )
        .await;
    assert_eq!(reply.status, axum::http::StatusCode::OK, "{:?}", reply.body);
    let args = Resurface {
        notification_id: notification,
        until,
    };
    // Still worn: back. Snoozed again and retired meanwhile: not.
    assert!(
        resurface(&db, client.jobs(), &args, until)
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(notifications(&db).await.len(), 2);

    let fresh: Uuid = sqlx::query_scalar("SELECT id FROM notification WHERE snoozed_from = $1")
        .bind(notification)
        .fetch_one(&db)
        .await
        .unwrap();
    client
        .post(
            &format!("/v1/notifications/{fresh}/snooze"),
            json!({"until": until.format(&time::format_description::well_known::Rfc3339).unwrap()}),
        )
        .await;
    sqlx::query("UPDATE component SET retired_at = now() WHERE id = $1::uuid")
        .bind(id(&pads))
        .execute(&db)
        .await
        .unwrap();
    let args = Resurface {
        notification_id: fresh,
        until,
    };
    assert_eq!(
        resurface(&db, client.jobs(), &args, until).await.unwrap(),
        None
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn component_shows_its_wear(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let chain = client
        .create("/v1/components", json!({"type": "chain", "name": "Chain"}))
        .await;
    let path = format!("/v1/components/{}", id(&chain));

    // A chain has a maker limit, so it shows before the first measurement.
    let fresh = client.get(&path).await.body;
    assert_eq!(
        fresh["wear"],
        json!([{
            "kind": "chain_elongation", "unit": "percent", "direction": "grows",
            "new_value": 0.0, "limit": 0.5, "first": null, "latest": null, "worn": false
        }])
    );

    measure(
        &client,
        &chain,
        "chain_elongation",
        0.1,
        "2025-07-01T00:00:00Z",
    )
    .await;
    measure(
        &client,
        &chain,
        "chain_elongation",
        0.55,
        "2025-09-01T00:00:00Z",
    )
    .await;
    measure(
        &client,
        &chain,
        "chain_elongation",
        0.3,
        "2025-08-01T00:00:00Z",
    )
    .await;
    let wear = &client.get(&path).await.body["wear"][0];
    assert_eq!(wear["first"]["value"], 0.1);
    assert_eq!(wear["latest"]["value"], 0.55);
    assert_eq!(wear["latest"]["measured_at"], "2025-09-01T00:00:00Z");
    assert_eq!(wear["worn"], true);

    // Tyres: nothing until measured or given an own limit.
    let tire = part(&client, "tire", "Tyre").await;
    let tire_path = format!("/v1/components/{}", id(&tire));
    assert_eq!(client.get(&tire_path).await.body["wear"], json!([]));
    measure(&client, &tire, "tread_depth", 2.0, "2025-07-01T00:00:00Z").await;
    let wear = &client.get(&tire_path).await.body["wear"][0];
    assert_eq!(wear["direction"], "shrinks");
    assert_eq!(wear["new_value"], Value::Null);
    assert_eq!(wear["limit"], Value::Null);
    assert_eq!(wear["first"]["value"], 2.0);
    assert_eq!(wear["worn"], false);

    // Types without measurements have an empty list.
    let cassette = client
        .create(
            "/v1/components",
            json!({"type": "cassette", "name": "Cassette"}),
        )
        .await;
    let reply = client
        .get(&format!("/v1/components/{}", id(&cassette)))
        .await;
    assert_eq!(reply.body["wear"], json!([]));
}
