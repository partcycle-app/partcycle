//! Components, mounts and the move/unmount/replace actions through the HTTP API.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use axum::http::StatusCode;
use common::Client;
use domain::part::{ComponentType, Subtype};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}

async fn catalog_item(db: &PgPool, brand: &str, model: &str) -> String {
    let id: Uuid =
        sqlx::query_scalar("SELECT id FROM catalog_item WHERE brand = $1 AND model = $2")
            .bind(brand)
            .bind(model)
            .fetch_one(db)
            .await
            .unwrap();
    id.to_string()
}

async fn ride(db: &PgPool, bike: &str, kind: &str, at: &str, km: i64) {
    sqlx::query(
        "INSERT INTO activity (user_id, bike_id, type, started_at, ended_at, moving_time,
                               distance, source)
         SELECT user_id, id, $2, $3::timestamptz, $3::timestamptz + make_interval(secs => $4),
                $4, $5, 'manual'
         FROM component WHERE id = $1::uuid",
    )
    .bind(bike)
    .bind(kind)
    .bind(at)
    .bind(i32::try_from(km * 120).unwrap())
    .bind(km * 1000)
    .execute(db)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn creates_reads_and_lists_components(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let hg701 = catalog_item(&db, "Shimano", "CN-HG701").await;
    let chain = client
        .create(
            "/v1/components",
            json!({
                "type": "chain",
                "name": "Chain A",
                "catalog_item_id": hg701,
                "initial_distance": 500_000
            }),
        )
        .await;
    assert_eq!(chain["type"], "chain");
    assert_eq!(chain["catalog_item_id"], hg701);
    assert_eq!(chain["mount"], Value::Null);
    assert_eq!(chain["usage"]["distance"], 500_000);

    client
        .create("/v1/components", json!({ "type": "tire", "name": "Tyre" }))
        .await;
    client.create("/v1/bikes", json!({ "name": "Bike" })).await;

    let all = client.get("/v1/components").await.body;
    assert_eq!(
        all["items"].as_array().unwrap().len(),
        2,
        "bikes are not listed"
    );
    let chains = client.get("/v1/components?type=chain").await.body;
    assert_eq!(chains["items"].as_array().unwrap().len(), 1);
    assert_eq!(chains["items"][0]["name"], "Chain A");

    let path = format!("/v1/components/{}", id(&chain));
    let mut detail = client.get(&path).await.body;
    // The single-component read adds the wear summary.
    assert_eq!(detail["wear"][0]["kind"], "chain_elongation");
    detail.as_object_mut().unwrap().remove("wear");
    assert_eq!(detail, chain);

    let patched = client
        .patch(&path, json!({ "catalog_item_id": null, "name": "Chain 1" }))
        .await;
    assert_eq!(patched.status, StatusCode::OK, "{:?}", patched.body);
    assert_eq!(patched.body["catalog_item_id"], Value::Null);
    assert_eq!(patched.body["name"], "Chain 1");

    assert_eq!(client.delete(&path).await.status, StatusCode::NO_CONTENT);
    assert_eq!(client.get(&path).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn validates_components(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let hg701 = catalog_item(&db, "Shimano", "CN-HG701").await;
    let cases = [
        (json!({ "type": "bike", "name": "B" }), "unknown_type"),
        (json!({ "type": "rocket", "name": "R" }), "unknown_type"),
        (
            json!({ "type": "tire", "name": "T", "catalog_item_id": hg701 }),
            "catalog_item_mismatch",
        ),
        (
            json!({ "type": "chain", "name": "C", "catalog_item_id": Uuid::now_v7() }),
            "unknown_catalog_item",
        ),
        (json!({ "type": "chain", "name": "" }), "invalid_name"),
    ];
    for (body, code) in cases {
        let reply = client.post("/v1/components", body.clone()).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(reply.code(), code, "{body}");
    }
    // Type filters only take known types.
    for path in [
        "/v1/components?type=rocket",
        "/v1/service-rule-templates?component_type=rocket",
    ] {
        let reply = client.get(path).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        assert_eq!(reply.code(), "invalid_query", "{path}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn components_are_private(db: PgPool) {
    let alice = Client::logged_in(db, "alice@example.com").await;
    let bob = alice.other_user("bob@example.com").await;
    let chain = alice
        .create("/v1/components", json!({ "type": "chain", "name": "A" }))
        .await;
    let bike = alice.create("/v1/bikes", json!({ "name": "Bike" })).await;
    let path = format!("/v1/components/{}", id(&chain));

    assert_eq!(bob.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(bob.delete(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        bob.get(&format!("{path}/mounts")).await.status,
        StatusCode::NOT_FOUND
    );
    let moved = bob
        .post(
            &format!("{path}/mount"),
            json!({ "parent_id": id(&bike), "slot": "chain", "at": "2027-03-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(moved.status, StatusCode::NOT_FOUND);

    // Bob's own chain cannot be mounted on Alice's bike.
    let own = bob
        .create("/v1/components", json!({ "type": "chain", "name": "B" }))
        .await;
    let reply = bob
        .post(
            "/v1/mounts",
            json!({ "component_id": id(&own), "parent_id": id(&bike), "slot": "chain", "mounted_at": "2027-03-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(reply.code(), "unknown_parent");

    // Bikes live under /v1/bikes only.
    let as_component = alice.get(&format!("/v1/components/{}", id(&bike))).await;
    assert_eq!(as_component.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn checks_slots(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Bike" })).await);
    let at = "2027-03-01T00:00:00Z";
    let on = |kind: &str, parent: &str, slot: Value| json!({ "type": kind, "name": kind, "mount": { "parent_id": parent, "slot": slot, "mounted_at": at } });

    let missing = client
        .post("/v1/components", on("rear_wheel", &bike, Value::Null))
        .await;
    assert_eq!(missing.code(), "invalid_body", "the slot is required");
    let unknown = client
        .post("/v1/components", on("rear_wheel", &bike, json!("rear")))
        .await;
    assert_eq!(unknown.code(), "invalid_slot");
    let wrong_type = client
        .post(
            "/v1/components",
            on("front_wheel", &bike, json!("rear_wheel")),
        )
        .await;
    assert_eq!(wrong_type.code(), "slot_type_mismatch");

    let wheel = client
        .create(
            "/v1/components",
            on("rear_wheel", &bike, json!("rear_wheel")),
        )
        .await;
    assert_eq!(wheel["mount"]["parent_id"], bike.as_str());
    assert_eq!(wheel["mount"]["slot"], "rear_wheel");
    let wheel = id(&wheel);

    // Two bearing slots on a wheel, one component each.
    for slot in ["bearing_left", "bearing_right"] {
        client
            .create("/v1/components", on("bearing", &wheel, json!(slot)))
            .await;
    }
    let third = client
        .post(
            "/v1/components",
            on("bearing", &wheel, json!("bearing_left")),
        )
        .await;
    assert_eq!(third.status, StatusCode::CONFLICT);
    assert_eq!(third.code(), "slot_occupied");
    // Nothing is left behind by the failed create.
    let bearings = client.get("/v1/components?type=bearing").await.body;
    assert_eq!(bearings["items"].as_array().unwrap().len(), 2);

    // A tyre has no slots, so nothing hangs on it, not even its own wheel.
    let tyre = id(&client
        .create("/v1/components", on("tire", &wheel, json!("tire")))
        .await);
    client
        .post(
            &format!("/v1/components/{wheel}/unmount"),
            json!({ "at": "2027-04-01T00:00:00Z" }),
        )
        .await;
    let on_tyre = client
        .post(
            &format!("/v1/components/{wheel}/mount"),
            json!({ "parent_id": tyre, "slot": "tire", "at": "2027-04-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(on_tyre.code(), "invalid_slot");

    let still_mounted = client
        .post(
            &format!("/v1/components/{tyre}/mount"),
            json!({ "parent_id": wheel, "slot": "tire", "at": "2027-04-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(still_mounted.status, StatusCode::CONFLICT);
    assert_eq!(still_mounted.code(), "already_mounted");

    let bike_on_wheel = client
        .post(
            "/v1/mounts",
            json!({ "component_id": bike, "parent_id": wheel, "slot": "tire", "mounted_at": at }),
        )
        .await;
    assert_eq!(bike_on_wheel.code(), "bike_not_mountable");
}

/// The example from the data model: the rear wheel moves with its cassette from
/// the gravel bike to the MTB, two chains rotate on the gravel bike.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rotation_and_nesting(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let gravel = id(&client
        .create("/v1/bikes", json!({ "name": "Gravel" }))
        .await);
    let mtb = id(&client.create("/v1/bikes", json!({ "name": "MTB" })).await);
    let mar1 = "2027-03-01T00:00:00Z";
    let mounted = |kind: &str, name: &str, parent: &str, slot: &str| json!({ "type": kind, "name": name, "mount": { "parent_id": parent, "slot": slot, "mounted_at": mar1 } });
    let wheels = id(&client
        .create(
            "/v1/components",
            mounted("rear_wheel", "Wheel", &gravel, "rear_wheel"),
        )
        .await);
    let cassette = id(&client
        .create(
            "/v1/components",
            mounted("cassette", "Cassette", &wheels, "cassette"),
        )
        .await);
    let chain_a = id(&client
        .create(
            "/v1/components",
            mounted("chain", "Chain A", &gravel, "chain"),
        )
        .await);
    let chain_b = id(&client
        .create(
            "/v1/components",
            json!({ "type": "chain", "name": "Chain B" }),
        )
        .await);

    ride(&db, &gravel, "gravel_ride", "2027-03-10T08:00:00Z", 50).await;

    // Chain swap at noon on a day with a morning ride.
    ride(&db, &gravel, "gravel_ride", "2027-04-15T08:00:00Z", 20).await;
    let swap = client
        .post(
            &format!("/v1/components/{chain_a}/replace"),
            json!({ "replacement_id": chain_b, "at": "2027-04-15T12:00:00Z" }),
        )
        .await;
    assert_eq!(swap.status, StatusCode::OK, "{:?}", swap.body);
    assert_eq!(swap.body["replaced"]["mount"], Value::Null);
    assert_eq!(
        swap.body["replacement"]["mount"]["parent_id"],
        gravel.as_str()
    );
    ride(&db, &gravel, "gravel_ride", "2027-05-01T08:00:00Z", 30).await;

    // The wheel goes to stock and on to the MTB at the same instant, with a
    // ride starting exactly then: it counts once, on the MTB.
    let june1 = "2027-06-01T00:00:00Z";
    let off = client
        .post(
            &format!("/v1/components/{wheels}/unmount"),
            json!({ "at": june1 }),
        )
        .await;
    assert_eq!(off.status, StatusCode::OK, "{:?}", off.body);
    assert_eq!(off.body["mount"], Value::Null);
    let in_stock = client.get(&format!("/v1/components/{cassette}")).await.body;
    assert_eq!(
        in_stock["mount"]["parent_id"],
        wheels.as_str(),
        "cassette comes along"
    );
    let moved = client
        .post(
            &format!("/v1/components/{wheels}/mount"),
            json!({ "parent_id": mtb, "slot": "rear_wheel", "at": june1 }),
        )
        .await;
    assert_eq!(moved.status, StatusCode::OK, "{:?}", moved.body);
    assert_eq!(moved.body["mount"]["parent_id"], mtb.as_str());
    ride(&db, &mtb, "mtb_ride", june1, 5).await;
    let back = client
        .post(
            &format!("/v1/components/{chain_b}/replace"),
            json!({ "replacement_id": chain_a, "at": "2027-06-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(back.status, StatusCode::OK, "{:?}", back.body);
    ride(&db, &mtb, "mtb_ride", "2027-06-10T08:00:00Z", 40).await;
    ride(&db, &gravel, "gravel_ride", "2027-06-11T08:00:00Z", 10).await;

    let usage = |cid: String| {
        let client = &client;
        async move {
            client.get(&format!("/v1/components/{cid}")).await.body["usage"]["distance"]
                .as_i64()
                .unwrap()
        }
    };
    assert_eq!(usage(chain_a.clone()).await, 50_000 + 20_000 + 10_000);
    assert_eq!(usage(chain_b.clone()).await, 30_000);
    assert_eq!(
        usage(wheels.clone()).await,
        50_000 + 20_000 + 30_000 + 5_000 + 40_000
    );
    assert_eq!(
        usage(cassette.clone()).await,
        50_000 + 20_000 + 30_000 + 5_000 + 40_000
    );

    // The MTB shows the wheel with the cassette still on it.
    let mtb_detail = client.get(&format!("/v1/bikes/{mtb}")).await.body;
    assert_eq!(mtb_detail["components"][0]["name"], "Wheel");
    assert_eq!(
        mtb_detail["components"][0]["components"][0]["name"],
        "Cassette"
    );

    // Chain A's history: two mounts, newest first.
    let history = client
        .get(&format!("/v1/components/{chain_a}/mounts"))
        .await
        .body;
    let starts: Vec<_> = history["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["mounted_at"].as_str().unwrap())
        .collect();
    assert_eq!(starts, ["2027-06-01T00:00:00Z", "2027-03-01T00:00:00Z"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn replace_can_retire_and_checks_types(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Bike" })).await);
    let old = id(&client
        .create(
            "/v1/components",
            json!({ "type": "chain", "name": "Old", "mount": { "parent_id": bike, "slot": "chain", "mounted_at": "2027-03-01T00:00:00Z" } }),
        )
        .await);
    let tyre = id(&client
        .create("/v1/components", json!({ "type": "tire", "name": "Tyre" }))
        .await);
    let new = id(&client
        .create("/v1/components", json!({ "type": "chain", "name": "New" }))
        .await);
    let path = format!("/v1/components/{old}/replace");

    let mismatch = client
        .post(
            &path,
            json!({ "replacement_id": tyre, "at": "2027-05-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(mismatch.code(), "type_mismatch");
    let itself = client
        .post(
            &path,
            json!({ "replacement_id": old, "at": "2027-05-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(itself.code(), "unknown_replacement");
    let too_early = client
        .post(
            &path,
            json!({ "replacement_id": new, "at": "2027-02-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(too_early.code(), "invalid_interval");

    let done = client
        .post(
            &path,
            json!({ "replacement_id": new, "at": "2027-05-01T00:00:00Z", "retire": true }),
        )
        .await;
    assert_eq!(done.status, StatusCode::OK, "{:?}", done.body);
    assert_eq!(done.body["replaced"]["retired_at"], "2027-05-01T00:00:00Z");

    // A retired chain cannot go back on.
    let again = client
        .post(
            &format!("/v1/components/{new}/replace"),
            json!({ "replacement_id": old, "at": "2027-06-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.code(), "component_retired");

    let not_mounted = client
        .post(
            &format!("/v1/components/{old}/replace"),
            json!({ "replacement_id": new, "at": "2027-06-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(not_mounted.code(), "not_mounted");

    let active = client.get("/v1/components?type=chain").await.body;
    assert_eq!(active["items"].as_array().unwrap().len(), 1);
    let retired = client.get("/v1/components?status=retired").await.body;
    assert_eq!(retired["items"][0]["name"], "Old");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unmounts(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Bike" })).await);
    let chain = id(&client
        .create(
            "/v1/components",
            json!({ "type": "chain", "name": "C", "mount": { "parent_id": bike, "slot": "chain", "mounted_at": "2027-03-01T00:00:00Z" } }),
        )
        .await);
    let path = format!("/v1/components/{chain}/unmount");

    let too_early = client
        .post(&path, json!({ "at": "2027-03-01T00:00:00Z" }))
        .await;
    assert_eq!(too_early.code(), "invalid_interval");
    let done = client
        .post(&path, json!({ "at": "2027-04-01T00:00:00Z" }))
        .await;
    assert_eq!(done.status, StatusCode::OK, "{:?}", done.body);
    assert_eq!(done.body["mount"], Value::Null);
    let again = client
        .post(&path, json!({ "at": "2027-05-01T00:00:00Z" }))
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.code(), "not_mounted");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn records_and_corrects_mount_history(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Bike" })).await);
    let chain = id(&client
        .create("/v1/components", json!({ "type": "chain", "name": "C" }))
        .await);
    let record = |from: &str, until: Value| json!({ "component_id": chain, "parent_id": bike, "slot": "chain", "mounted_at": from, "unmounted_at": until });

    let first = client
        .create(
            "/v1/mounts",
            record("2027-01-01T00:00:00Z", json!("2027-02-01T00:00:00Z")),
        )
        .await;
    assert_eq!(first["component_id"], chain.as_str());
    let read = client
        .get(&format!("/v1/mounts/{}", first["id"].as_str().unwrap()))
        .await;
    assert_eq!(read.status, StatusCode::OK);
    assert_eq!(read.body, first);
    assert_eq!(
        client
            .get(&format!("/v1/mounts/{}", Uuid::now_v7()))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    client
        .create(
            "/v1/mounts",
            record("2027-03-01T00:00:00Z", json!("2027-04-01T00:00:00Z")),
        )
        .await;
    let third = client
        .create("/v1/mounts", record("2027-05-01T00:00:00Z", Value::Null))
        .await;

    let overlap = client
        .post(
            "/v1/mounts",
            record("2027-01-15T00:00:00Z", json!("2027-01-20T00:00:00Z")),
        )
        .await;
    assert_eq!(overlap.status, StatusCode::CONFLICT);
    assert_eq!(overlap.code(), "mount_overlap");
    let backwards = client
        .post(
            "/v1/mounts",
            record("2027-08-01T00:00:00Z", json!("2027-07-01T00:00:00Z")),
        )
        .await;
    assert_eq!(backwards.code(), "invalid_interval");
    let unknown = client
        .post(
            "/v1/mounts",
            json!({ "component_id": Uuid::now_v7(), "parent_id": bike, "slot": "chain", "mounted_at": "2027-09-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(unknown.code(), "unknown_component");

    // Page through the history, newest first.
    let page1 = client
        .get(&format!("/v1/components/{chain}/mounts?limit=2"))
        .await
        .body;
    assert_eq!(page1["items"][0]["id"], third["id"]);
    let cursor = page1["next_cursor"].as_str().unwrap();
    let page2 = client
        .get(&format!(
            "/v1/components/{chain}/mounts?limit=2&cursor={cursor}"
        ))
        .await
        .body;
    assert_eq!(page2["items"].as_array().unwrap().len(), 1);
    assert_eq!(page2["items"][0]["id"], first["id"]);
    assert_eq!(page2["next_cursor"], Value::Null);

    // Correct the first mount, then delete it.
    let mount_path = format!("/v1/mounts/{}", id(&first));
    let corrected = client
        .patch(
            &mount_path,
            json!({ "unmounted_at": "2027-02-15T00:00:00Z" }),
        )
        .await;
    assert_eq!(corrected.status, StatusCode::OK, "{:?}", corrected.body);
    assert_eq!(corrected.body["unmounted_at"], "2027-02-15T00:00:00Z");
    assert_eq!(corrected.body["mounted_at"], "2027-01-01T00:00:00Z");
    let clash = client
        .patch(
            &mount_path,
            json!({ "unmounted_at": "2027-03-15T00:00:00Z" }),
        )
        .await;
    assert_eq!(clash.code(), "mount_overlap");

    assert_eq!(
        client.delete(&mount_path).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        client.delete(&mount_path).await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn retiring_a_wheel_takes_its_tyre_off(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Bike" })).await);
    let at = "2027-03-01T00:00:00Z";
    let wheel = id(&client
        .create(
            "/v1/components",
            json!({ "type": "front_wheel", "name": "W", "mount": { "parent_id": bike, "slot": "front_wheel", "mounted_at": at } }),
        )
        .await);
    let tyre = id(&client
        .create(
            "/v1/components",
            json!({ "type": "tire", "name": "T", "mount": { "parent_id": wheel, "slot": "tire", "mounted_at": at } }),
        )
        .await);

    let retired = client
        .patch(
            &format!("/v1/components/{wheel}"),
            json!({ "retired_at": "2027-06-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(retired.status, StatusCode::OK, "{:?}", retired.body);
    assert_eq!(retired.body["mount"], Value::Null);
    let tyre_now = client.get(&format!("/v1/components/{tyre}")).await.body;
    assert_eq!(tyre_now["mount"], Value::Null);
    assert_eq!(tyre_now["retired_at"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn replacement_must_come_from_stock(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let a = id(&client.create("/v1/bikes", json!({ "name": "A" })).await);
    let b = id(&client.create("/v1/bikes", json!({ "name": "B" })).await);
    let at = "2027-03-01T00:00:00Z";
    let chain = |name: &str, bike: &str| json!({ "type": "chain", "name": name, "mount": { "parent_id": bike, "slot": "chain", "mounted_at": at } });
    let on_a = id(&client.create("/v1/components", chain("On A", &a)).await);
    let on_b = id(&client.create("/v1/components", chain("On B", &b)).await);

    let reply = client
        .post(
            &format!("/v1/components/{on_a}/replace"),
            json!({ "replacement_id": on_b, "at": "2027-04-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(reply.code(), "already_mounted");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn disassembles_into_parts(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Bike" })).await);
    let at = "2027-03-01T00:00:00Z";
    let on = |kind: &str, name: &str, parent: &str, slot: &str| json!({ "type": kind, "name": name, "mount": { "parent_id": parent, "slot": slot, "mounted_at": at } });
    let wheel = id(&client
        .create(
            "/v1/components",
            on("rear_wheel", "Wheel", &bike, "rear_wheel"),
        )
        .await);
    for (kind, name, slot) in [
        ("tire", "Tyre", "tire"),
        ("cassette", "Cassette", "cassette"),
        ("bearing", "Bearing L", "bearing_left"),
        ("bearing", "Bearing R", "bearing_right"),
    ] {
        client
            .create("/v1/components", on(kind, name, &wheel, slot))
            .await;
    }
    client
        .create("/v1/components", on("chain", "Chain", &bike, "chain"))
        .await;

    let path = format!("/v1/components/{wheel}/disassemble");
    let too_early = client
        .post(&path, json!({ "at": "2027-02-01T00:00:00Z" }))
        .await;
    assert_eq!(too_early.code(), "invalid_interval");

    let parts = client
        .post(&path, json!({ "at": "2027-06-01T00:00:00Z" }))
        .await;
    assert_eq!(parts.status, StatusCode::OK, "{:?}", parts.body);
    let mut names: Vec<_> = parts.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .inspect(|p| assert_eq!(p["mount"], Value::Null))
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Bearing L", "Bearing R", "Cassette", "Tyre"]);

    // The wheel itself stays on the bike, the chain is untouched.
    let detail = client.get(&format!("/v1/bikes/{bike}")).await.body;
    let top: Vec<_> = detail["components"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["name"].as_str().unwrap(),
                c["components"].as_array().unwrap().len(),
            )
        })
        .collect();
    assert_eq!(top, [("Wheel", 0), ("Chain", 0)]);

    // Stripping the whole bike takes off the rest.
    let rest = client
        .post(
            &format!("/v1/components/{bike}/disassemble"),
            json!({ "at": "2027-07-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(rest.body["items"].as_array().unwrap().len(), 2);
    let empty = client
        .post(
            &format!("/v1/components/{bike}/disassemble"),
            json!({ "at": "2027-08-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(empty.body["items"], json!([]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn front_wheel_stays_when_the_fork_is_swapped(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Bike" })).await);
    let at = "2027-03-01T00:00:00Z";
    let on = |kind: &str, parent: &str| json!({ "type": kind, "name": kind, "mount": { "parent_id": parent, "slot": kind, "mounted_at": at } });

    let fork = id(&client.create("/v1/components", on("fork", &bike)).await);
    let reply = client
        .post("/v1/components", on("front_wheel", &fork))
        .await;
    assert_eq!(reply.code(), "invalid_slot");
    let wheel = id(&client
        .create("/v1/components", on("front_wheel", &bike))
        .await);

    let new = client
        .create("/v1/components", json!({ "type": "fork", "name": "New" }))
        .await;
    let reply = client
        .post(
            &format!("/v1/components/{fork}/replace"),
            json!({ "replacement_id": new["id"], "at": "2027-06-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let wheel = client.get(&format!("/v1/components/{wheel}")).await.body;
    assert_eq!(wheel["mount"]["parent_id"], bike.as_str());
    assert_eq!(wheel["mount"]["mounted_at"], at);
}

/// The front wheel came out of the fork: each time it was on a bike with one
/// is a mount on that bike now.
#[sqlx::test(migrations = false)]
async fn migrates_front_wheels_from_the_fork_to_the_bike(db: PgPool) {
    const FRONT_WHEEL: i64 = 20_261_226_000_031;
    for m in api::MIGRATOR.iter().filter(|m| m.version < FRONT_WHEEL) {
        sqlx::raw_sql(m.sql.clone()).execute(&db).await.unwrap();
    }
    sqlx::raw_sql(
        "INSERT INTO app_user (email) VALUES ('rider@example.com');
         -- By the time they were added; the setup guide adds all parts at once.
         INSERT INTO component (user_id, type, name, created_at)
         SELECT u.id, v.type, v.name, v.created_at::timestamptz FROM app_user u, (VALUES
             ('bike', 'A', '2026-01-01'), ('bike', 'B', '2026-01-01'),
             ('fork', 'old', '2026-01-02'), ('fork', 'new', '2026-01-03'),
             ('fork', 'spare', '2026-01-04'),
             ('front_wheel', 'moved', '2026-01-05'), ('front_wheel', 'older', '2026-01-03'),
             ('front_wheel', 'stock', '2026-01-06'),
             ('tire', 'later', '2026-01-07'), ('tire', 'with', '2026-01-03')) AS v (type, name, created_at);
         INSERT INTO mount (user_id, child_id, parent_id, slot, mounted_at, unmounted_at)
         SELECT c.user_id, c.id, p.id, c.type, v.since, v.until FROM (VALUES
             ('old',   'A',     '2026-01-01'::timestamptz, '2026-03-01'::timestamptz),
             ('old',   'B',     '2026-04-01', NULL),
             ('new',   'A',     '2026-05-01', NULL),
             -- With the old fork from one bike to the other, in stock between.
             ('moved', 'old',   '2026-02-01', NULL),
             -- Older than the new fork, but the old one had its own wheel.
             ('older', 'new',   '2025-01-01', NULL),
             ('stock', 'spare', '2026-01-01', NULL),
             -- Was on the wheel before that was on a bike.
             ('later', 'moved', '2026-01-15', NULL),
             -- Set up with an earlier day than its wheel.
             ('with',  'older', '2025-06-01', NULL)) AS v (child, parent, since, until)
         JOIN component c ON c.name = v.child JOIN component p ON p.name = v.parent;",
    )
    .execute(&db)
    .await
    .unwrap();
    let open: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT m.id FROM mount m JOIN component c ON c.id = m.child_id WHERE c.name = 'moved'",
    )
    .fetch_all(&db)
    .await
    .unwrap();

    let migration = api::MIGRATOR
        .iter()
        .find(|m| m.version == FRONT_WHEEL)
        .unwrap();
    sqlx::raw_sql(migration.sql.clone())
        .execute(&db)
        .await
        .unwrap();

    let mounts: Vec<(String, String, String, Option<String>, bool)> = sqlx::query_as(
        "SELECT c.name, p.name, m.mounted_at::date::text, m.unmounted_at::date::text,
                m.id = $1
         FROM mount m JOIN component c ON c.id = m.child_id JOIN component p ON p.id = m.parent_id
         WHERE c.type IN ('front_wheel', 'tire') ORDER BY c.name, m.mounted_at",
    )
    .bind(open[0].0)
    .fetch_all(&db)
    .await
    .unwrap();
    let row = |part: &str, on: &str, since: &str, until: Option<&str>, same: bool| {
        (
            part.to_owned(),
            on.to_owned(),
            since.to_owned(),
            until.map(str::to_owned),
            same,
        )
    };
    assert_eq!(
        mounts,
        [
            row("later", "moved", "2026-01-15", None, false),
            row("moved", "A", "2026-02-01", Some("2026-03-01"), false),
            row("moved", "B", "2026-04-01", None, true),
            row("older", "A", "2026-03-01", None, false),
            row("with", "A", "2025-06-01", Some("2026-03-01"), false),
            row("with", "older", "2026-03-01", None, false),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rigid_forks_are_not_serviceable(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let rigid = client
        .create(
            "/v1/components",
            json!({ "type": "fork", "name": "Carbon", "subtype": "rigid" }),
        )
        .await;
    assert_eq!(rigid["subtype"], "rigid");
    assert_eq!(rigid["serviceable"], false);
    let rigid_id = id(&rigid);

    let reply = client
        .post(
            "/v1/components",
            json!({ "type": "fork", "name": "X", "subtype": "hardtail" }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.code(), "unknown_subtype");
    let reply = client
        .post(
            "/v1/components",
            json!({ "type": "chain", "name": "X", "subtype": "rigid" }),
        )
        .await;
    assert_eq!(reply.code(), "unknown_subtype");

    // No rules, no templates, no services but replacing it.
    let reply = client
        .post(
            "/v1/service-rules",
            json!({ "component_id": rigid_id, "kind": "check", "interval_distance": 1_000_000 }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.code(), "not_serviceable");
    let templates = client
        .get(&format!(
            "/v1/service-rule-templates?component_id={rigid_id}"
        ))
        .await;
    assert_eq!(templates.body["items"], json!([]));
    let reply = client
        .post(
            "/v1/services",
            json!({ "component_id": rigid_id, "kind": "lower_leg_service", "performed_at": "2027-03-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(reply.code(), "kind_not_allowed");
    let reply = client
        .post(
            "/v1/services",
            json!({ "component_id": rigid_id, "kind": "check", "performed_at": "2027-03-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(reply.code(), "kind_not_allowed");
    let reply = client
        .post(
            "/v1/services",
            json!({ "component_id": rigid_id, "kind": "replace", "performed_at": "2027-03-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED);

    // A suspension fork with rules cannot turn rigid until they are gone.
    let air = client
        .create(
            "/v1/components",
            json!({ "type": "fork", "name": "Pike", "subtype": "air" }),
        )
        .await;
    let rule = client
        .create(
            "/v1/service-rules",
            json!({ "component_id": air["id"], "template": "fork_lower_leg_service" }),
        )
        .await;
    let path = format!("/v1/components/{}", id(&air));
    let reply = client.patch(&path, json!({ "subtype": "rigid" })).await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(reply.code(), "rules_exist");
    client
        .delete(&format!("/v1/service-rules/{}", id(&rule)))
        .await;
    let reply = client.patch(&path, json!({ "subtype": "rigid" })).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["subtype"], "rigid");
    let reply = client.patch(&path, json!({ "subtype": null })).await;
    assert_eq!(reply.body["subtype"], Value::Null);
    assert_eq!(reply.body["serviceable"], true);

    let types = client.get("/v1/component-types").await.body;
    let fork = types["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "fork")
        .unwrap();
    assert_eq!(fork["serviceable"], true);
    assert_eq!(
        fork["subtype_overrides"],
        json!([{"subtype": "rigid", "serviceable": false, "service_kinds": ["replace"]}])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn component_types_in_code_match_the_database(db: PgPool) {
    let mut in_db: Vec<String> = sqlx::query_scalar("SELECT key FROM component_type")
        .fetch_all(&db)
        .await
        .unwrap();
    in_db.sort_unstable();
    let mut in_code: Vec<&str> = ComponentType::ALL.iter().map(|t| t.as_str()).collect();
    in_code.sort_unstable();
    assert_eq!(in_db, in_code);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn subtypes_in_code_match_the_database(db: PgPool) {
    let mut in_code: Vec<&str> = Subtype::ALL.iter().map(|s| s.as_str()).collect();
    in_code.sort_unstable();
    let mut in_db: Vec<String> = sqlx::query_scalar("SELECT DISTINCT key FROM catalog_subtype")
        .fetch_all(&db)
        .await
        .unwrap();
    in_db.sort_unstable();
    assert_eq!(in_db, in_code);

    // Guidance names the product's form without a foreign key.
    let of_guidance: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT product_subtype FROM service_rule_template_interval WHERE product_subtype IS NOT NULL",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert!(of_guidance.iter().all(|s| Subtype::parse(s).is_some()));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn correcting_a_swap_moves_the_replaced_part_along(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Bike" })).await);
    let mounted = |name: &str, kind: &str, parent: &str, slot: &str| {
        json!({ "type": kind, "name": name, "mount": { "parent_id": parent, "slot": slot,
                "mounted_at": "2027-03-01T00:00:00Z" } })
    };
    let old = id(&client
        .create(
            "/v1/components",
            mounted("Old", "rear_wheel", &bike, "rear_wheel"),
        )
        .await);
    let tire = id(&client
        .create("/v1/components", mounted("Tire", "tire", &old, "tire"))
        .await);
    let new = id(&client
        .create(
            "/v1/components",
            json!({ "type": "rear_wheel", "name": "New" }),
        )
        .await);
    let done = client
        .post(
            &format!("/v1/components/{old}/replace"),
            json!({ "replacement_id": new, "at": "2027-05-01T00:00:00Z", "retire": true }),
        )
        .await;
    assert_eq!(done.status, StatusCode::OK, "{:?}", done.body);
    let mount = format!(
        "/v1/mounts/{}",
        done.body["replacement"]["mount"]["id"].as_str().unwrap()
    );

    // On its own it would overlap with the old wheel.
    let alone = client
        .patch(&mount, json!({ "mounted_at": "2027-04-01T00:00:00Z" }))
        .await;
    assert_eq!(alone.code(), "slot_occupied");
    // Not before the old wheel went on.
    let too_early = client
        .patch(
            &mount,
            json!({ "mounted_at": "2027-02-01T00:00:00Z", "move_replaced": true }),
        )
        .await;
    assert_eq!(too_early.code(), "invalid_interval");

    for at in ["2027-04-01T00:00:00Z", "2027-06-01T00:00:00Z"] {
        let moved = client
            .patch(&mount, json!({ "mounted_at": at, "move_replaced": true }))
            .await;
        assert_eq!(moved.status, StatusCode::OK, "{:?}", moved.body);
        assert_eq!(moved.body["mounted_at"], at);
        for part in [&old, &tire] {
            let mounts = client
                .get(&format!("/v1/components/{part}/mounts"))
                .await
                .body;
            assert_eq!(mounts["items"][0]["unmounted_at"], at);
        }
        let old = client.get(&format!("/v1/components/{old}")).await.body;
        assert_eq!(old["retired_at"], at);
    }

    // Retired earlier on its own: it cannot have hung there longer.
    sqlx::query("UPDATE component SET retired_at = '2027-06-02T00:00:00Z' WHERE name = 'Old'")
        .execute(&db)
        .await
        .unwrap();
    let after = client
        .patch(
            &mount,
            json!({ "mounted_at": "2027-07-01T00:00:00Z", "move_replaced": true }),
        )
        .await;
    assert_eq!(after.code(), "component_retired");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn correcting_a_wheel_moves_what_came_with_it(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let march = "2027-03-01T00:00:00Z";
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Bike" })).await);
    let add = async |kind: &str, parent: &str, slot: &str, at: &str| {
        let part = client
            .create(
                "/v1/components",
                json!({ "type": kind, "name": slot, "mount": { "parent_id": parent, "slot": slot,
                        "mounted_at": at } }),
            )
            .await;
        id(&part)
    };
    let wheel = add("front_wheel", &bike, "front_wheel", march).await;
    let tire = add("tire", &wheel, "tire", march).await;
    // Newer than the wheel, so it has a day of its own.
    let rotor = add("rotor", &wheel, "rotor", "2027-04-01T00:00:00Z").await;
    // On another wheel until it came to this one.
    let spare = id(&client
        .create(
            "/v1/components",
            json!({ "type": "front_wheel", "name": "Spare" }),
        )
        .await);
    let bearing = add("bearing", &spare, "bearing_left", "2027-01-01T00:00:00Z").await;
    for (action, body) in [
        ("unmount", json!({ "at": march })),
        (
            "mount",
            json!({ "parent_id": wheel, "slot": "bearing_left", "at": march }),
        ),
    ] {
        let reply = client
            .post(&format!("/v1/components/{bearing}/{action}"), body)
            .await;
        assert!(reply.status.is_success(), "{:?}", reply.body);
    }

    let mounted = async |part: &str| {
        client.get(&format!("/v1/components/{part}")).await.body["mount"].clone()
    };
    let path = format!(
        "/v1/mounts/{}",
        mounted(&wheel).await["id"].as_str().unwrap()
    );
    let february = "2027-02-01T00:00:00Z";
    let correct = async |body: Value| {
        let reply = client.patch(&path, body).await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    };

    // Only on request.
    correct(json!({ "mounted_at": february })).await;
    assert_eq!(mounted(&tire).await["mounted_at"], march);
    correct(json!({ "mounted_at": march })).await;

    correct(json!({ "mounted_at": february, "move_parts": true })).await;
    for part in [&wheel, &tire] {
        assert_eq!(mounted(part).await["mounted_at"], february);
    }
    assert_eq!(mounted(&bearing).await["mounted_at"], march);
    assert_eq!(mounted(&rotor).await["mounted_at"], "2027-04-01T00:00:00Z");

    // Later works the same way.
    let may = "2027-05-01T00:00:00Z";
    correct(json!({ "mounted_at": may, "move_parts": true })).await;
    for part in [&wheel, &tire] {
        assert_eq!(mounted(part).await["mounted_at"], may);
    }
}

/// A cassette that was on the bike before its wheel has two mounts that meet
/// where the wheel came. That moment is stored twice, so it moves in both.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_part_on_the_bike_before_its_wheel(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let day = |month: u8| format!("2027-{month:02}-01T00:00:00Z");
    let a = id(&client.create("/v1/bikes", json!({ "name": "A" })).await);
    let b = id(&client.create("/v1/bikes", json!({ "name": "B" })).await);
    let add = async |kind: &str, name: &str, parent: &str, at: String| {
        let mount = json!({ "parent_id": parent, "slot": kind, "mounted_at": at });
        let body = json!({ "type": kind, "name": name, "mount": mount });
        id(&client.create("/v1/components", body).await)
    };
    let act = async |part: &str, action: &str, body: Value| {
        let path = format!("/v1/components/{part}/{action}");
        let reply = client.post(&path, body).await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    };
    let mount_of = async |part: &str| {
        client.get(&format!("/v1/components/{part}")).await.body["mount"].clone()
    };
    let correct = async |part: &str, body: Value| {
        let mount = mount_of(part).await;
        let path = format!("/v1/mounts/{}", mount["id"].as_str().unwrap());
        client.patch(&path, body).await
    };
    // Parent, slot, from and until of each mount, newest first.
    let mounts = async |part: &str| -> Vec<(Value, Value, Value, Value)> {
        let reply = client.get(&format!("/v1/components/{part}/mounts")).await;
        reply.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                (
                    m["parent_id"].clone(),
                    m["slot"].clone(),
                    m["mounted_at"].clone(),
                    m["unmounted_at"].clone(),
                )
            })
            .collect()
    };

    // The wheel comes from B in May, with a cassette that gives way.
    let wheel = add("rear_wheel", "Wheel", &b, day(1)).await;
    let other = add("cassette", "Other", &wheel, day(1)).await;
    act(&wheel, "unmount", json!({ "at": day(5) })).await;
    act(
        &wheel,
        "mount",
        json!({ "parent_id": a, "slot": "rear_wheel", "at": day(5) }),
    )
    .await;
    act(&other, "unmount", json!({ "at": day(5) })).await;
    let cassette = add("cassette", "Cassette", &wheel, day(5)).await;

    let reply = correct(&cassette, json!({ "on_bike_since": day(2) })).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["on_bike_since"], day(2));
    let two = |since: u8, seam: u8| {
        vec![
            (
                json!(wheel),
                json!("cassette"),
                json!(day(seam)),
                json!(null),
            ),
            (json!(a), json!(null), json!(day(since)), json!(day(seam))),
        ]
    };
    assert_eq!(mounts(&cassette).await, two(2, 5));

    // It took the place of the other one, but did not come off itself.
    let log = client.get(&format!("/v1/bikes/{a}/log")).await.body;
    let kinds: Vec<(&Value, &Value)> = log["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["component"]["id"] == cassette.as_str())
        .map(|e| (&e["kind"], &e["at"]))
        .collect();
    assert_eq!(
        kinds,
        [
            (&json!("replaced"), &json!(day(5))),
            (&json!("mounted"), &json!(day(2)))
        ]
    );

    // The wheel came later, then earlier: the cassette was on A all the time.
    for month in [6, 5] {
        let body = json!({ "mounted_at": day(month), "move_parts": true });
        let reply = correct(&wheel, body).await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
        assert_eq!(mounts(&cassette).await, two(2, month));
    }
    // The shared moment of the cassette alone, with the one it replaced.
    for month in [6, 5] {
        let body = json!({ "mounted_at": day(month), "move_replaced": true });
        let reply = correct(&cassette, body).await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
        assert_eq!(mounts(&cassette).await, two(2, month));
        assert_eq!(mounts(&other).await[0].3, day(month));
    }
    // Its own day.
    let reply = correct(&cassette, json!({ "on_bike_since": day(3) })).await;
    assert_eq!(reply.body["on_bike_since"], day(3));
    assert_eq!(mounts(&cassette).await, two(3, 5));
    let reply = correct(&cassette, json!({ "on_bike_since": day(5) })).await;
    assert_eq!(reply.code(), "invalid_interval");
    assert_eq!(mounts(&cassette).await, two(3, 5));

    // The wheel was there first after all: one mount, from its own day on.
    let tire = add("tire", "Tire", &wheel, day(5)).await;
    correct(&tire, json!({ "on_bike_since": day(4) })).await;
    act(&wheel, "unmount", json!({ "at": day(9) })).await;
    let front = add("front_wheel", "Front", &a, day(5)).await;
    let front_tire = add("tire", "Front tire", &front, day(5)).await;
    correct(&front_tire, json!({ "on_bike_since": day(4) })).await;
    let body = json!({ "mounted_at": day(3), "move_parts": true });
    assert_eq!(correct(&front, body).await.status, StatusCode::OK);
    assert_eq!(
        mounts(&front_tire).await,
        [(json!(front), json!("tire"), json!(day(4)), json!(null))]
    );

    // On which bike, if the wheel is on none?
    let spare = id(&client
        .create(
            "/v1/components",
            json!({ "type": "front_wheel", "name": "Spare" }),
        )
        .await);
    let bald = add("tire", "Bald", &spare, day(5)).await;
    let reply = correct(&bald, json!({ "on_bike_since": day(4) })).await;
    assert_eq!(reply.code(), "not_on_bike");

    // The place may only be unknown of a time that is over, on a bike.
    let chain = id(&client
        .create(
            "/v1/components",
            json!({ "type": "chain", "name": "Chain" }),
        )
        .await);
    for (parent, until, status) in [
        (&a, None, StatusCode::UNPROCESSABLE_ENTITY),
        (&wheel, Some(day(3)), StatusCode::UNPROCESSABLE_ENTITY),
        (&a, Some(day(3)), StatusCode::CREATED),
    ] {
        let body = json!({ "component_id": chain, "parent_id": parent, "mounted_at": day(2),
                           "unmounted_at": until });
        let reply = client.post("/v1/mounts", body).await;
        assert_eq!(reply.status, status, "{:?}", reply.body);
        if status != StatusCode::CREATED {
            assert_eq!(reply.code(), "invalid_slot");
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn usage_history_is_only_for_the_owner(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({"name": "Gravel"})).await);
    let chain = client
        .create(
            "/v1/components",
            json!({
                "type": "chain", "name": "Chain",
                "mount": {"parent_id": bike, "slot": "chain", "mounted_at": "2026-01-01T00:00:00Z"}
            }),
        )
        .await;
    ride(&db, &bike, "gravel_ride", "2026-01-02T10:00:00Z", 42).await;
    client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": "2026-01-03T00:00:00Z"}),
        )
        .await;

    let path = format!("/v1/components/{}/usage-history", id(&chain));
    let reply = client.get(&path).await;
    assert_eq!(reply.status, StatusCode::OK);
    let points = reply.body["points"].as_array().unwrap();
    assert_eq!(points.len(), 2);
    assert_eq!(points[0]["usage"]["distance"], 0);
    assert_eq!(points[1]["at"], "2026-01-03T00:00:00Z");
    assert_eq!(points[1]["usage"]["distance"], 42_000);
    assert_eq!(
        reply.body["bikes"],
        json!([{"bike_id": bike, "from": "2026-01-01T00:00:00Z", "until": null}])
    );

    let other = client.other_user("other@example.com").await;
    assert_eq!(other.get(&path).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_new_part_comes_with_its_rules_and_place_or_not_at_all(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client
        .create("/v1/bikes", json!({ "name": "Gravel" }))
        .await);
    let mount = json!({ "parent_id": bike, "slot": "chain", "mounted_at": "2027-03-01T00:00:00Z" });
    let old = id(&client
        .create(
            "/v1/components",
            json!({ "type": "chain", "name": "Old", "mount": mount }),
        )
        .await);
    let tire = id(&client
        .create("/v1/components", json!({ "type": "tire", "name": "Tire" }))
        .await);
    let new = |replaces: Value, rules: Value| json!({ "type": "chain", "name": "New", "replaces": replaces, "rules": rules });
    let at = "2027-04-01T00:00:00Z";
    let swap = json!({ "component_id": old, "at": at, "retire": true });
    let wax = json!({ "template": "chain_wax" });

    let mut both = new(swap.clone(), json!([]));
    both["mount"] = mount;
    for (body, status, code) in [
        (both, 422, "mount_and_replaces"),
        (
            new(
                json!({ "component_id": Uuid::now_v7(), "at": at }),
                json!([]),
            ),
            422,
            "unknown_component",
        ),
        (
            new(json!({ "component_id": tire, "at": at }), json!([])),
            422,
            "type_mismatch",
        ),
        (
            new(
                json!({ "component_id": old, "at": "2027-02-01T00:00:00Z" }),
                json!([wax]),
            ),
            422,
            "invalid_interval",
        ),
        (new(swap.clone(), json!([wax, wax])), 409, "rule_exists"),
        (
            new(
                swap.clone(),
                json!([{ "kind": "truing", "interval_days": 9 }]),
            ),
            422,
            "kind_not_allowed",
        ),
        (
            new(swap.clone(), json!(vec![&wax; 51])),
            422,
            "invalid_rules",
        ),
    ] {
        let reply = client.post("/v1/components", body).await;
        assert_eq!(reply.status.as_u16(), status, "{code}");
        assert_eq!(reply.code(), code);
        let parts = client.get("/v1/components?type=chain").await.body;
        assert_eq!(parts["items"].as_array().unwrap().len(), 1, "{code}");
        assert_eq!(parts["items"][0]["mount"]["parent_id"], bike, "{code}");
    }

    let created = client
        .create("/v1/components", new(swap, json!([wax])))
        .await;
    assert_eq!(created["mount"]["parent_id"], bike);
    assert_eq!(created["mount"]["mounted_at"], at);
    let replaced = client.get(&format!("/v1/components/{old}")).await.body;
    assert_eq!(replaced["mount"], Value::Null);
    assert_eq!(replaced["retired_at"], at);
    let rules = client.get("/v1/service-rules").await.body;
    assert_eq!(rules["items"].as_array().unwrap().len(), 1);
    assert_eq!(rules["items"][0]["component_id"], created["id"]);
    assert_eq!(rules["items"][0]["kind"], "wax");
}

/// Brand and model typed as one become two, where the catalog has the brand.
#[sqlx::test(migrations = false)]
async fn migrates_brands_out_of_the_model(db: PgPool) {
    const SPLIT: i64 = 20_270_101_000_040;
    for m in api::MIGRATOR.iter().filter(|m| m.version < SPLIT) {
        sqlx::raw_sql(m.sql.clone()).execute(&db).await.unwrap();
    }
    sqlx::raw_sql(
        "INSERT INTO app_user (email) VALUES ('a@example.com');
         INSERT INTO component (user_id, type, name, brand, model)
         SELECT u.id, v.type, v.name, v.brand, v.model FROM app_user u, (VALUES
             ('rear_wheel', 'dt-swiss ARC 1400', NULL, 'dt-swiss ARC 1400'),
             ('rear_wheel', 'Race wheel', NULL, 'DTSwiss, ARC 1100'),
             ('fork', 'FOX', NULL, 'Fox'),
             ('fork', 'Foxy 34', NULL, 'Foxy 34'),
             ('chain', 'Homemade 12', NULL, 'Homemade 12'),
             ('chain', 'KMC Z1', 'KMC', 'Z1'),
             ('chain', 'Chain', NULL, NULL),
             ('bike', 'Gravel', NULL, 'SRAM bike')) v (type, name, brand, model);",
    )
    .execute(&db)
    .await
    .unwrap();
    let migration = api::MIGRATOR.iter().find(|m| m.version == SPLIT).unwrap();
    sqlx::raw_sql(migration.sql.clone())
        .execute(&db)
        .await
        .unwrap();
    let parts: Vec<String> = sqlx::query_scalar(
        "SELECT concat_ws(' | ', name, coalesce(brand, '-'), coalesce(model, '-'))
         FROM component ORDER BY name COLLATE \"C\"",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        parts,
        [
            "Chain | - | -",
            "DT Swiss ARC 1400 | DT Swiss | ARC 1400",
            "FOX | FOX | -",
            "Foxy 34 | - | Foxy 34",
            "Gravel | - | SRAM bike",
            "Homemade 12 | - | Homemade 12",
            "KMC Z1 | KMC | Z1",
            "Race wheel | DT Swiss | ARC 1100",
        ]
    );
}
