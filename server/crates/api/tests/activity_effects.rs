//! What a ride did to the parts of its bike, through the HTTP API.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use axum::http::StatusCode;
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}

/// A ride at 30 km/h.
async fn ride(client: &Client, bike: &Value, kind: &str, at: &str, km: i64) -> Value {
    client
        .create(
            "/v1/activities",
            json!({"bike_id": bike["id"], "type": kind, "started_at": at,
                   "distance": km * 1000, "moving_time": km * 120}),
        )
        .await
}

async fn part(client: &Client, kind: &str, name: &str, parent: &Value, slot: &str) -> Value {
    client
        .create(
            "/v1/components",
            json!({"type": kind, "name": name, "initial_distance": 1_000_000,
                   "mount": {"parent_id": parent["id"], "slot": slot,
                             "mounted_at": "2027-03-01T00:00:00Z"}}),
        )
        .await
}

async fn rule(client: &Client, part: &Value, mut body: Value) -> Value {
    body["component_id"] = part["id"].clone();
    if body.get("starts_at").is_none() {
        body["starts_at"] = json!("2027-03-01T00:00:00Z");
    }
    client.create("/v1/service-rules", body).await
}

async fn service(client: &Client, part: &Value, kind: &str, at: &str) -> Value {
    client
        .create(
            "/v1/services",
            json!({"component_id": part["id"], "kind": kind, "performed_at": at}),
        )
        .await
}

async fn effects(client: &Client, ride: &Value) -> Vec<Value> {
    let reply = client
        .get(&format!("/v1/activities/{}/effects", id(ride)))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    reply.body["parts"].as_array().unwrap().clone()
}

fn find<'a>(parts: &'a [Value], part: &Value) -> &'a Value {
    parts.iter().find(|p| p["id"] == part["id"]).unwrap()
}

struct Setup {
    client: Client,
    bike: Value,
    chain: Value,
    wheel: Value,
    tire: Value,
}

async fn setup(db: PgPool) -> Setup {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let chain = part(&client, "chain", "Chain B", &bike, "chain").await;
    let wheel = part(&client, "rear_wheel", "DT 1800", &bike, "rear_wheel").await;
    let tire = part(&client, "tire", "Race King 45", &wheel, "tire").await;
    Setup {
        client,
        bike,
        chain,
        wheel,
        tire,
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn shows_rules_before_and_after(db: PgPool) {
    let s = setup(db).await;
    let wax = rule(
        &s.client,
        &s.chain,
        json!({"kind": "wax", "interval_distance": 400_000}),
    )
    .await;
    let earlier = ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-02T10:00:00Z",
        326,
    )
    .await;
    let loop_ = ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-14T07:00:00Z",
        84,
    )
    .await;
    ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-20T07:00:00Z",
        50,
    )
    .await;

    let parts = effects(&s.client, &loop_).await;
    // The bike first, parents before their parts.
    let ids: Vec<&Value> = parts.iter().map(|p| &p["id"]).collect();
    assert_eq!(ids.len(), 4);
    assert_eq!(ids[0], &s.bike["id"]);
    assert_eq!(ids[3], &s.tire["id"]);
    let tire = find(&parts, &s.tire);
    assert_eq!(tire["parent_id"], s.wheel["id"]);
    assert_eq!(tire["slot"], "tire");
    assert_eq!(tire["rules"], json!([]));

    let chain = find(&parts, &s.chain);
    assert_eq!(
        chain["counted"],
        json!({"distance": 84_000, "moving_time": 84 * 120})
    );
    // The initial 1,000 km count, the later ride does not.
    assert_eq!(chain["usage_after"]["distance"], 1_410_000);
    let effect = &chain["rules"][0];
    assert_eq!(effect["id"], wax["id"]);
    assert_eq!(effect["kind"], "wax");
    assert_eq!(effect["before"]["distance"], 326_000);
    assert_eq!(effect["before"]["progress"], 0.815);
    assert_eq!(effect["before"]["due"], false);
    assert_eq!(effect["after"]["distance"], 410_000);
    assert_eq!(effect["after"]["moving_time"], 410 * 120);
    assert_eq!(effect["after"]["remaining_distance"], -10_000);
    assert_eq!(effect["after"]["due"], true);
    assert_eq!(effect["reset_by"], Value::Null);

    let first = effects(&s.client, &earlier).await;
    let effect = &find(&first, &s.chain)["rules"][0];
    assert_eq!(effect["before"]["distance"], 0);
    assert_eq!(effect["after"]["distance"], 326_000);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn uses_the_cycle_the_ride_was_in(db: PgPool) {
    let s = setup(db).await;
    rule(
        &s.client,
        &s.chain,
        json!({"kind": "wax", "interval_distance": 400_000}),
    )
    .await;
    ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-02T10:00:00Z",
        300,
    )
    .await;
    // Waxed at the very moment the next ride starts: the ride counts after it.
    let first = service(&s.client, &s.chain, "wax", "2027-03-05T08:00:00Z").await;
    let a = ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-05T08:00:00Z",
        100,
    )
    .await;
    // Another kind does not end the cycle.
    service(&s.client, &s.chain, "clean", "2027-03-06T08:00:00Z").await;
    let b = ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-07T08:00:00Z",
        60,
    )
    .await;
    let second = service(&s.client, &s.chain, "wax", "2027-03-08T08:00:00Z").await;
    service(&s.client, &s.chain, "wax", "2027-03-20T08:00:00Z").await;

    let parts = effects(&s.client, &a).await;
    let effect = &find(&parts, &s.chain)["rules"][0];
    assert_eq!(effect["before"]["distance"], 0);
    assert_eq!(effect["before"]["last_service_id"], first["id"]);
    assert_eq!(effect["after"]["distance"], 100_000);

    let parts = effects(&s.client, &b).await;
    let effect = &find(&parts, &s.chain)["rules"][0];
    assert_eq!(effect["before"]["distance"], 100_000);
    assert_eq!(effect["after"]["distance"], 160_000);
    assert_eq!(effect["reset_by"]["service_id"], second["id"]);
    assert_eq!(effect["reset_by"]["performed_at"], "2027-03-08T08:00:00Z");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn indoor_rides_skip_wheels_and_tires(db: PgPool) {
    let s = setup(db).await;
    rule(
        &s.client,
        &s.tire,
        json!({"kind": "replace", "interval_distance": 5_000_000}),
    )
    .await;
    ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-02T10:00:00Z",
        40,
    )
    .await;
    let indoor = ride(
        &s.client,
        &s.bike,
        "virtual_ride",
        "2027-03-03T18:00:00Z",
        34,
    )
    .await;

    let parts = effects(&s.client, &indoor).await;
    assert_eq!(find(&parts, &s.chain)["counted"]["distance"], 34_000);
    let tire = find(&parts, &s.tire);
    assert_eq!(tire["counted"], Value::Null);
    assert_eq!(tire["usage_after"]["distance"], 1_040_000);
    assert_eq!(tire["rules"], json!([]));
    assert_eq!(find(&parts, &s.wheel)["counted"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn follows_the_parts_mounted_at_the_time(db: PgPool) {
    let s = setup(db).await;
    let mtb = s.client.create("/v1/bikes", json!({"name": "MTB"})).await;
    let on_gravel = ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-02T10:00:00Z",
        40,
    )
    .await;
    let path = format!("/v1/components/{}", id(&s.wheel));
    let at = "2027-03-10T00:00:00Z";
    let reply = s
        .client
        .post(&format!("{path}/unmount"), json!({"at": at}))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let reply = s
        .client
        .post(
            &format!("{path}/mount"),
            json!({"parent_id": mtb["id"], "slot": "rear_wheel", "at": at}),
        )
        .await;
    assert!(reply.status.is_success(), "{:?}", reply.body);
    let on_mtb = ride(&s.client, &mtb, "mtb_ride", "2027-03-12T10:00:00Z", 25).await;
    let later = ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-13T10:00:00Z",
        10,
    )
    .await;

    // The wheel hangs on the MTB today, but was on the gravel bike then.
    let parts = effects(&s.client, &on_gravel).await;
    assert_eq!(parts.len(), 4);
    assert_eq!(find(&parts, &s.tire)["usage_after"]["distance"], 1_040_000);

    // Its usage comes along to the MTB.
    let parts = effects(&s.client, &on_mtb).await;
    assert_eq!(parts.len(), 3);
    assert_eq!(find(&parts, &s.tire)["usage_after"]["distance"], 1_065_000);

    // Bike and chain are left on the gravel bike.
    assert_eq!(effects(&s.client, &later).await.len(), 2);

    // Assigned to the other bike, the ride counts for that one's parts.
    let reply = s
        .client
        .patch(
            &format!("/v1/activities/{}", id(&later)),
            json!({"bike_id": mtb["id"]}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let parts = effects(&s.client, &later).await;
    assert_eq!(find(&parts, &s.tire)["usage_after"]["distance"], 1_075_000);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaves_out_rules_the_ride_did_not_move(db: PgPool) {
    let s = setup(db).await;
    rule(
        &s.client,
        &s.tire,
        json!({"kind": "sealant_refresh", "interval_days": 90}),
    )
    .await;
    rule(
        &s.client,
        &s.chain,
        json!({"kind": "clean", "interval_distance": 100_000, "starts_at": "2027-03-20T00:00:00Z"}),
    )
    .await;
    // Days run out before the ride: due before and after, not by the ride.
    let hub = rule(
        &s.client,
        &s.wheel,
        json!({"kind": "hub_service", "interval_distance": 5_000_000, "interval_days": 7}),
    )
    .await;
    let ride = ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-14T07:00:00Z",
        84,
    )
    .await;

    let parts = effects(&s.client, &ride).await;
    assert_eq!(find(&parts, &s.tire)["rules"], json!([]));
    assert_eq!(find(&parts, &s.chain)["rules"], json!([]));
    let effect = &find(&parts, &s.wheel)["rules"][0];
    assert_eq!(effect["id"], hub["id"]);
    assert_eq!(effect["before"]["due"], true);
    assert_eq!(effect["before"]["progress"], effect["after"]["progress"]);
    assert_eq!(effect["after"]["distance"], 84_000);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn counts_only_deferrals_made_by_then(db: PgPool) {
    let s = setup(db.clone()).await;
    rule(
        &s.client,
        &s.chain,
        json!({"kind": "wax", "interval_distance": 400_000}),
    )
    .await;
    let first = ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-02T10:00:00Z",
        410,
    )
    .await;
    sqlx::query(
        "INSERT INTO service_rule_deferral (component_id, kind, inspected_at, extend_distance,
                                            used_distance, used_moving_time)
         VALUES ($1::uuid, 'wax', '2027-03-04T00:00:00Z', 100000, 410000, 0)",
    )
    .bind(id(&s.chain))
    .execute(&db)
    .await
    .unwrap();
    let second = ride(
        &s.client,
        &s.bike,
        "gravel_ride",
        "2027-03-05T10:00:00Z",
        50,
    )
    .await;

    let parts = effects(&s.client, &first).await;
    let after = &find(&parts, &s.chain)["rules"][0]["after"];
    assert_eq!(after["deferred"]["count"], 0);
    assert_eq!(after["due"], true);

    let parts = effects(&s.client, &second).await;
    let after = &find(&parts, &s.chain)["rules"][0]["after"];
    assert_eq!(after["deferred"]["distance"], 100_000);
    assert_eq!(after["remaining_distance"], 40_000);
    assert_eq!(after["due"], false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn latest_ride_matches_the_current_state(db: PgPool) {
    let s = setup(db).await;
    rule(
        &s.client,
        &s.chain,
        json!({"kind": "wax", "interval_distance": 400_000}),
    )
    .await;
    service(&s.client, &s.chain, "wax", "2027-03-03T08:00:00Z").await;
    for (day, km) in [("02", 30), ("04", 45), ("06", 70)] {
        ride(
            &s.client,
            &s.bike,
            "ride",
            &format!("2027-03-{day}T10:00:00Z"),
            km,
        )
        .await;
    }
    let last = ride(&s.client, &s.bike, "ride", "2027-03-08T10:00:00Z", 20).await;

    let parts = effects(&s.client, &last).await;
    for p in [&s.chain, &s.wheel, &s.tire] {
        let now = s
            .client
            .get(&format!("/v1/components/{}", id(p)))
            .await
            .body;
        assert_eq!(find(&parts, p)["usage_after"], now["usage"]);
    }
    let rules = s
        .client
        .get(&format!("/v1/service-rules?component_id={}", id(&s.chain)))
        .await
        .body;
    let after = &find(&parts, &s.chain)["rules"][0]["after"];
    assert_eq!(after, &rules["items"][0]["status"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rides_without_a_bike_and_of_others(db: PgPool) {
    let s = setup(db).await;
    let ride = s
        .client
        .create(
            "/v1/activities",
            json!({"bike_id": null, "type": "ride", "started_at": "2027-03-02T10:00:00Z",
                   "distance": 1000, "moving_time": 120}),
        )
        .await;
    assert_eq!(effects(&s.client, &ride).await, Vec::<Value>::new());

    let path = format!("/v1/activities/{}/effects", id(&ride));
    let other = s.client.other_user("other@example.com").await;
    assert_eq!(other.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        s.client.anonymous().get(&path).await.status,
        StatusCode::UNAUTHORIZED
    );
}

/// A rule without a service and a date counts what the part had ridden before.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn counts_the_whole_life_before_the_first_service(db: PgPool) {
    let s = setup(db).await;
    s.client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&s.chain), "kind": "replace", "interval_distance": 5_000_000}),
        )
        .await;
    let ride = s
        .client
        .create(
            "/v1/activities",
            json!({"bike_id": id(&s.bike), "type": "ride", "started_at": "2027-03-02T10:00:00Z",
                   "distance": 30_000, "moving_time": 3600}),
        )
        .await;
    let parts = effects(&s.client, &ride).await;
    let rules = find(&parts, &s.chain)["rules"].as_array().unwrap();
    let rule = rules.iter().find(|r| r["kind"] == "replace").unwrap();
    assert_eq!(rule["after"]["distance"], 1_030_000);
}
