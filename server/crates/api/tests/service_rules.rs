//! Service rules and their state through the HTTP API.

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

/// A bike with a chain mounted since 1 March 2027.
async fn bike_with_chain(client: &Client) -> (Value, Value) {
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let chain = client
        .create(
            "/v1/components",
            json!({
                "type": "chain",
                "name": "Chain A",
                "mount": {"parent_id": id(&bike), "slot": "chain", "mounted_at": "2027-03-01T00:00:00Z"}
            }),
        )
        .await;
    (bike, chain)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn counts_rides_since_the_last_service(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (bike, chain) = bike_with_chain(&client).await;

    let rule = client
        .create(
            "/v1/service-rules",
            json!({
                "component_id": id(&chain),
                "kind": "wax",
                "interval_distance": 500_000,
                "starts_at": "2027-03-01T00:00:00Z"
            }),
        )
        .await;
    assert_eq!(rule["notify"], true);
    assert_eq!(rule["status"]["counted_from"], "2027-03-01T00:00:00Z");
    assert_eq!(rule["status"]["distance"], 0);
    assert_eq!(rule["status"]["due"], false);

    ride(&db, &id(&bike), "gravel_ride", "2027-03-02T10:00:00Z", 300).await;
    ride(&db, &id(&bike), "virtual_ride", "2027-03-03T10:00:00Z", 100).await;
    let path = format!("/v1/service-rules/{}", id(&rule));
    let state = client.get(&path).await.body;
    assert_eq!(
        state["status"]["distance"], 400_000,
        "trainer rides count for chains"
    );
    assert_eq!(state["status"]["remaining_distance"], 100_000);
    assert_eq!(state["status"]["progress"], 0.8);

    ride(&db, &id(&bike), "gravel_ride", "2027-03-04T10:00:00Z", 150).await;
    let state = client.get(&path).await.body;
    assert_eq!(state["status"]["due"], true);
    assert_eq!(state["status"]["remaining_distance"], -50_000);

    // Waxing resets the rule; only later rides count.
    let wax = client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": "2027-03-05T08:00:00Z"}),
        )
        .await;
    ride(&db, &id(&bike), "gravel_ride", "2027-03-06T10:00:00Z", 50).await;
    let state = client.get(&path).await.body;
    assert_eq!(state["status"]["counted_from"], "2027-03-05T08:00:00Z");
    assert_eq!(state["status"]["last_service_id"], wax["id"]);
    assert_eq!(state["status"]["distance"], 50_000);
    assert_eq!(state["status"]["due"], false);

    // A service of another kind does not reset it.
    client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "clean", "performed_at": "2027-03-07T08:00:00Z"}),
        )
        .await;
    assert_eq!(client.get(&path).await.body["status"]["distance"], 50_000);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn follows_the_component_between_bikes(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (gravel, chain) = bike_with_chain(&client).await;
    let mtb = client.create("/v1/bikes", json!({"name": "MTB"})).await;
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000,
                   "starts_at": "2027-03-01T00:00:00Z"}),
        )
        .await;
    ride(
        &db,
        &id(&gravel),
        "gravel_ride",
        "2027-03-02T10:00:00Z",
        100,
    )
    .await;
    let unmount = client
        .post(
            &format!("/v1/components/{}/unmount", id(&chain)),
            json!({"at": "2027-03-10T00:00:00Z"}),
        )
        .await;
    assert_eq!(unmount.status, StatusCode::OK, "{:?}", unmount.body);
    let mount = client
        .post(
            &format!("/v1/components/{}/mount", id(&chain)),
            json!({"parent_id": id(&mtb), "slot": "chain", "at": "2027-03-10T00:00:00Z"}),
        )
        .await;
    assert_eq!(mount.status, StatusCode::OK, "{:?}", mount.body);
    ride(&db, &id(&gravel), "gravel_ride", "2027-03-11T10:00:00Z", 70).await;
    ride(&db, &id(&mtb), "mtb_ride", "2027-03-12T10:00:00Z", 40).await;

    let state = client
        .get(&format!("/v1/service-rules/{}", id(&rule)))
        .await
        .body;
    assert_eq!(state["status"]["distance"], 140_000);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn lists_most_urgent_first_and_filters(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (bike, chain) = bike_with_chain(&client).await;
    let start = "2027-03-01T00:00:00Z";
    let wax = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000, "starts_at": start}),
        )
        .await;
    let check = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "clean", "interval_distance": 100_000, "starts_at": start}),
        )
        .await;
    let brake = client
        .create(
            "/v1/components",
            json!({"type": "brake", "name": "Front brake"}),
        )
        .await;
    // Days only: long overdue since it counts from 2020.
    let overhaul = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&brake), "kind": "brake_bleed", "interval_days": 365,
                   "starts_at": "2020-01-01T00:00:00Z", "notify": false}),
        )
        .await;
    assert_eq!(overhaul["status"]["due"], true);
    assert_eq!(overhaul["status"]["due_by"], "2020-12-31T00:00:00Z");
    ride(&db, &id(&bike), "gravel_ride", "2027-03-02T10:00:00Z", 200).await;

    let all = client.get("/v1/service-rules").await;
    let order: Vec<&str> = all.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["kind"].as_str().unwrap())
        .collect();
    assert_eq!(order, ["brake_bleed", "clean", "wax"]);
    assert_eq!(all.body["next_cursor"], Value::Null);

    let due = client.get("/v1/service-rules?due=true").await;
    assert_eq!(due.body["items"].as_array().unwrap().len(), 2);
    let not_due = client.get("/v1/service-rules?due=false").await;
    assert_eq!(not_due.body["items"][0]["id"], wax["id"]);
    let on_chain = client
        .get(&format!("/v1/service-rules?component_id={}", id(&chain)))
        .await;
    assert_eq!(on_chain.body["items"].as_array().unwrap().len(), 2);
    assert_eq!(on_chain.body["items"][0]["id"], check["id"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn validates_updates_and_deletes_rules(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, chain) = bike_with_chain(&client).await;
    let chain_id = id(&chain);

    for (body, status, code) in [
        (
            json!({"component_id": chain_id, "kind": "wax"}),
            StatusCode::UNPROCESSABLE_ENTITY,
            "no_interval",
        ),
        (
            json!({"component_id": chain_id, "kind": "wax", "interval_distance": 0}),
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_interval",
        ),
        (
            json!({"component_id": chain_id, "kind": "wax", "interval_days": 30}),
            StatusCode::UNPROCESSABLE_ENTITY,
            "unit_interval_missing",
        ),
        (
            json!({"component_id": chain_id, "kind": "truing", "interval_distance": 1000}),
            StatusCode::UNPROCESSABLE_ENTITY,
            "kind_not_allowed",
        ),
        (
            json!({"component_id": chain_id, "kind": "Wax!", "interval_days": 30}),
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_body",
        ),
        (
            json!({"component_id": uuid::Uuid::now_v7(), "kind": "wax", "interval_days": 30}),
            StatusCode::UNPROCESSABLE_ENTITY,
            "unknown_component",
        ),
    ] {
        let reply = client.post("/v1/service-rules", body).await;
        assert_eq!(reply.status, status, "{code}");
        assert_eq!(reply.code(), code);
    }

    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": chain_id, "kind": "wax", "interval_distance": 500_000}),
        )
        .await;
    let again = client
        .post(
            "/v1/service-rules",
            json!({"component_id": chain_id, "kind": "wax", "interval_distance": 300_000}),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.code(), "rule_exists");

    let path = format!("/v1/service-rules/{}", id(&rule));
    let patched = client
        .patch(
            &path,
            json!({"interval_distance": 400_000, "interval_moving_time": 72_000, "notify": false}),
        )
        .await;
    assert_eq!(patched.status, StatusCode::OK, "{:?}", patched.body);
    assert_eq!(patched.body["interval_distance"], 400_000);
    assert_eq!(patched.body["interval_moving_time"], 72_000);
    assert_eq!(patched.body["notify"], false);
    assert_eq!(patched.body["push_back_unit"], "distance");
    assert_eq!(patched.body["status"]["remaining_moving_time"], 72_000);

    // Waxing is pushed back in km, so the rule keeps its km interval.
    let no_km = client
        .patch(&path, json!({"interval_distance": null}))
        .await;
    assert_eq!(no_km.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(no_km.code(), "unit_interval_missing");
    let emptied = client
        .patch(
            &path,
            json!({"interval_distance": null, "interval_moving_time": null}),
        )
        .await;
    assert_eq!(emptied.code(), "no_interval");
    let unfit = client.patch(&path, json!({"kind": "brake_bleed"})).await;
    assert_eq!(unfit.code(), "kind_not_allowed");

    let other = client.other_user("other@example.com").await;
    assert_eq!(other.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(other.delete(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        other.get("/v1/service-rules").await.body["items"],
        json!([])
    );

    assert_eq!(client.delete(&path).await.status, StatusCode::NO_CONTENT);
    assert_eq!(client.get(&path).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn adopts_templates(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, chain) = bike_with_chain(&client).await;
    let tire = client
        .create("/v1/components", json!({"type": "tire", "name": "Front"}))
        .await;

    let all = client.get("/v1/service-rule-templates").await;
    let keys: Vec<&str> = all.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "brake_bleed",
            "chain_wax",
            "fork_lower_leg_service",
            "fork_damper_service",
            "freehub_service",
            "front_wheel_true",
            "front_wheel_hub_service",
            "pads_check",
            "rear_shock_air_can_service",
            "rear_shock_damper_service",
            "rear_wheel_true",
            "rear_wheel_hub_service",
            "tire_sealant"
        ]
    );
    let chains = client
        .get("/v1/service-rule-templates?component_type=chain")
        .await;
    let wax = &chains.body["items"][0];
    assert_eq!(chains.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(wax["kind"], "wax");
    assert_eq!(wax["interval_distance"], 400_000);
    assert!(wax["source_url"].as_str().unwrap().starts_with("https://"));

    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "template": "chain_wax"}),
        )
        .await;
    assert_eq!(rule["kind"], "wax");
    assert_eq!(rule["interval_distance"], 400_000);
    assert_eq!(rule["interval_days"], Value::Null);

    // Own intervals replace the template's.
    let sealant = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&tire), "template": "tire_sealant", "interval_days": 60}),
        )
        .await;
    assert_eq!(sealant["kind"], "sealant_refresh");
    assert_eq!(sealant["interval_days"], 60);
    let brake = client
        .create(
            "/v1/components",
            json!({"type": "brake", "name": "Front brake"}),
        )
        .await;
    let bleed = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&brake), "template": "brake_bleed"}),
        )
        .await;
    assert_eq!(bleed["interval_days"], 365);

    for (body, code) in [
        (
            json!({"component_id": id(&chain), "template": "tire_sealant"}),
            "template_mismatch",
        ),
        (
            json!({"component_id": id(&chain), "template": "nope"}),
            "unknown_template",
        ),
        (
            json!({"component_id": id(&chain), "interval_days": 30}),
            "no_kind",
        ),
    ] {
        let reply = client.post("/v1/service-rules", body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{code}");
        assert_eq!(reply.code(), code);
    }
}

async fn catalog_item(client: &Client, query: &str) -> Value {
    let page = client.get(&format!("/v1/catalog/items?{query}")).await;
    assert_eq!(page.status, StatusCode::OK);
    page.body["items"][0].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn catalog_intervals_replace_template_intervals(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_bike, chain) = bike_with_chain(&client).await;
    let templates = format!("/v1/service-rule-templates?component_id={}", id(&chain));

    // Without a product the template's own interval holds.
    let plain = client.get(&templates).await.body;
    assert_eq!(plain["items"][0]["key"], "chain_wax");
    assert_eq!(plain["items"][0]["interval_distance"], 400_000);
    assert_eq!(plain["items"][0]["based_on"], Value::Null);

    // Waxed last with a drip wax that lasts 300 km.
    let drip = catalog_item(&client, "type=lubricant&q=UFO%20Drip%20All").await;
    assert_eq!(drip["subtype"], "drip_wax");
    assert_eq!(drip["service_intervals"][0]["template"], "chain_wax");
    client
        .create(
            "/v1/services",
            json!({
                "component_id": id(&chain),
                "kind": "wax",
                "performed_at": "2027-03-01T18:00:00Z",
                "product_id": drip["id"]
            }),
        )
        .await;
    let refined = client.get(&templates).await.body;
    let wax = &refined["items"][0];
    assert_eq!(wax["interval_distance"], 300_000);
    assert_eq!(wax["based_on"], drip["id"]);
    assert!(wax["source_url"].as_str().unwrap().contains("ceramicspeed"));

    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "template": "chain_wax"}),
        )
        .await;
    assert_eq!(rule["interval_distance"], 300_000);

    // A wheel gets the wheel templates; someone else's component is unknown.
    let wheel = client
        .create(
            "/v1/components",
            json!({"type": "rear_wheel", "name": "Rear"}),
        )
        .await;
    let wheel_templates = client
        .get(&format!(
            "/v1/service-rule-templates?component_id={}",
            id(&wheel)
        ))
        .await
        .body;
    let keys: Vec<&str> = wheel_templates["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["rear_wheel_true", "rear_wheel_hub_service"]);
    assert_eq!(wheel_templates["items"][0]["interval_days"], Value::Null);
    assert_eq!(wheel_templates["items"][0]["interval_distance"], 3_200_000);

    let other = client.other_user("other@example.com").await;
    let reply = other.get(&templates).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.code(), "unknown_component");
}

/// Bottom brackets differ too much to suggest an interval; the rider sets one.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn bottom_brackets_only_take_own_intervals(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let part = client
        .create(
            "/v1/components",
            json!({"type": "bottom_bracket", "name": "GXP"}),
        )
        .await;
    let templates = client
        .get(&format!(
            "/v1/service-rule-templates?component_id={}",
            id(&part)
        ))
        .await
        .body;
    assert_eq!(templates["items"], json!([]));
    for kind in ["check", "overhaul", "replace"] {
        let rule = client
            .create(
                "/v1/service-rules",
                json!({"component_id": id(&part), "kind": kind, "interval_distance": 6_000_000}),
            )
            .await;
        assert_eq!(rule["interval_source"], "own");
        assert_eq!(rule["interval_distance"], 6_000_000);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn suspension_counts_ride_hours(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let bike = client
        .create(
            "/v1/bikes",
            json!({"name": "Trail", "bike_type": "full_suspension"}),
        )
        .await;
    let mount = |slot: &str| json!({"parent_id": id(&bike), "slot": slot, "mounted_at": "2026-03-01T00:00:00Z"});
    let fork = client
        .create(
            "/v1/components",
            json!({"type": "fork", "name": "Pike", "mount": mount("fork")}),
        )
        .await;
    let shock = client
        .create(
            "/v1/components",
            json!({"type": "rear_shock", "name": "Float X", "mount": mount("rear_shock")}),
        )
        .await;

    // Lower legs every 50 ride hours, from the template.
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&fork), "template": "fork_lower_leg_service",
                   "starts_at": "2026-03-01T00:00:00Z"}),
        )
        .await;
    assert_eq!(rule["kind"], "lower_leg_service");
    assert_eq!(rule["interval_moving_time"], 50 * 3600);
    assert_eq!(rule["interval_distance"], Value::Null);
    assert_eq!(rule["push_back_unit"], "moving_time");

    // 1,000 km at 30 km/h is 33 h 20 min; trainer rides do not count.
    ride(&db, &id(&bike), "mtb_ride", "2026-03-02T10:00:00Z", 1000).await;
    ride(&db, &id(&bike), "virtual_ride", "2026-03-05T10:00:00Z", 100).await;
    let path = format!("/v1/service-rules/{}", id(&rule));
    let state = client.get(&path).await.body;
    assert_eq!(state["status"]["moving_time"], 120_000);
    assert_eq!(state["status"]["remaining_moving_time"], 60_000);
    assert_eq!(state["status"]["limiting"], "moving_time");
    assert_eq!(state["status"]["due"], false);

    ride(&db, &id(&bike), "mtb_ride", "2026-03-08T10:00:00Z", 600).await;
    let state = client.get(&path).await.body;
    assert_eq!(state["status"]["due"], true);
    assert_eq!(state["status"]["remaining_moving_time"], -12_000);

    // Checked and still fine: pushed back in hours only.
    let deferrals = format!("{path}/deferrals");
    let reply = client
        .post(&deferrals, json!({"extend_distance": 100_000}))
        .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.code(), "wrong_unit");
    let reply = client
        .post(&deferrals, json!({"extend_moving_time": 10 * 3600}))
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    assert_eq!(client.get(&path).await.body["status"]["due"], false);

    // A maker's "or yearly" may be added; hours stay the push-back unit.
    let yearly = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&shock), "kind": "damper_service",
                   "interval_moving_time": 125 * 3600, "interval_days": 365}),
        )
        .await;
    assert_eq!(yearly["push_back_unit"], "moving_time");

    for (body, code) in [
        (
            json!({"component_id": id(&shock), "kind": "lower_leg_service", "interval_moving_time": 3600}),
            "kind_not_allowed",
        ),
        (
            json!({"component_id": id(&fork), "kind": "air_can_service", "interval_moving_time": 3600}),
            "kind_not_allowed",
        ),
        (
            json!({"component_id": id(&shock), "kind": "air_can_service", "interval_distance": 1_000_000}),
            "unit_interval_missing",
        ),
    ] {
        let reply = client.post("/v1/service-rules", body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{code}");
        assert_eq!(reply.code(), code);
    }
}

/// The options of a rule as `source: metres or days`.
fn options(rule: &Value) -> Vec<(String, i64)> {
    rule["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            let value = o["interval_distance"]
                .as_i64()
                .or(o["interval_days"].as_i64())
                .unwrap();
            (o["source"].as_str().unwrap().to_owned(), value)
        })
        .collect()
}

fn pairs(expected: &[(&str, i64)]) -> Vec<(String, i64)> {
    expected.iter().map(|&(s, v)| (s.to_owned(), v)).collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn switches_between_interval_sources(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_bike, chain) = bike_with_chain(&client).await;
    // Made up: we recommend no distance for waxing yet.
    sqlx::query(
        "INSERT INTO service_rule_template_interval (template, source, interval_distance, source_url)
         VALUES ('chain_wax', 'partcycle', 350000, 'https://example.com')",
    )
    .execute(&db)
    .await
    .unwrap();
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "template": "chain_wax"}),
        )
        .await;
    let path = format!("/v1/service-rules/{}", id(&rule));
    assert_eq!(rule["interval_source"], "manufacturer");
    assert_eq!(
        options(&rule),
        pairs(&[("manufacturer", 400_000), ("partcycle", 350_000)])
    );
    assert_eq!(rule["options"][0]["maker"], "Silca");
    assert_eq!(rule["options"][1]["maker"], Value::Null);

    // Nothing of the user's own to switch to yet.
    let reply = client.patch(&path, json!({"interval_source": "own"})).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.code(), "source_without_interval");

    // Editing the interval makes it the user's own.
    let own = client
        .patch(&path, json!({"interval_distance": 500_000}))
        .await;
    assert_eq!(own.status, StatusCode::OK, "{:?}", own.body);
    assert_eq!(own.body["interval_source"], "own");
    let all = pairs(&[
        ("manufacturer", 400_000),
        ("partcycle", 350_000),
        ("own", 500_000),
    ]);
    assert_eq!(options(&own.body), all);

    // It is kept while others are active, through several switches.
    for (source, distance) in [
        ("partcycle", 350_000),
        ("manufacturer", 400_000),
        ("own", 500_000),
    ] {
        let reply = client
            .patch(&path, json!({"interval_source": source}))
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
        assert_eq!(reply.body["interval_source"], source);
        assert_eq!(reply.body["interval_distance"], distance);
        assert_eq!(options(&reply.body), all);
    }
    let listed = client.get("/v1/service-rules").await.body;
    assert_eq!(options(&listed["items"][0]), all);

    // Values come from the source, not along with it.
    let reply = client
        .patch(
            &path,
            json!({"interval_source": "manufacturer", "interval_distance": 1_000}),
        )
        .await;
    assert_eq!(reply.code(), "intervals_not_own");

    // Other changes leave the choice alone; another kind has no guidance.
    let muted = client.patch(&path, json!({"notify": false})).await.body;
    assert_eq!(muted["interval_source"], "own");
    client
        .patch(&path, json!({"interval_source": "manufacturer"}))
        .await;
    let clean = client.patch(&path, json!({"kind": "clean"})).await.body;
    assert_eq!(clean["interval_source"], "own");
    assert_eq!(options(&clean), pairs(&[("own", 400_000)]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn new_guidance_is_offered_not_applied(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_bike, chain) = bike_with_chain(&client).await;
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "template": "chain_wax"}),
        )
        .await;
    let path = format!("/v1/service-rules/{}", id(&rule));

    // Waxed with a drip wax whose maker says 300 km.
    let drip = catalog_item(&client, "type=lubricant&q=UFO%20Drip%20All").await;
    client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": "2027-03-01T18:00:00Z",
                   "product_id": drip["id"]}),
        )
        .await;
    let state = client.get(&path).await.body;
    assert_eq!(state["interval_distance"], 400_000);
    assert_eq!(state["options"][0]["maker"], "CeramicSpeed");
    assert_eq!(state["options"][0]["interval_distance"], 300_000);
    assert_eq!(state["options"][0]["based_on"], drip["id"]);

    // Choosing the source again takes its new value.
    let taken = client
        .patch(&path, json!({"interval_source": "manufacturer"}))
        .await
        .body;
    assert_eq!(taken["interval_distance"], 300_000);
}

/// A drip wax lasts shorter than a hot wax; the latest waxing tells which.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hot_and_drip_wax_have_their_own_intervals(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let (_bike, chain) = bike_with_chain(&client).await;
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "template": "chain_wax"}),
        )
        .await;
    let path = format!("/v1/service-rules/{}", id(&rule));
    assert_eq!(rule["options"][0]["product_subtype"], Value::Null);

    for (day, wax, maker, subtype, distance) in [
        (1, "q=Generic%20Drip%20wax", "Silca", "drip_wax", 160_000),
        (2, "q=Generic%20Hot%20wax", "Silca", "hot_wax", 480_000),
        // The maker of the very wax wins.
        (3, "q=UFO%20Wax%20Ultra", "CeramicSpeed", "hot_wax", 500_000),
    ] {
        let product = catalog_item(&client, &format!("type=lubricant&{wax}")).await;
        client
            .create(
                "/v1/services",
                json!({"component_id": id(&chain), "kind": "wax", "product_id": product["id"],
                       "performed_at": format!("2027-03-0{day}T18:00:00Z")}),
            )
            .await;
        let state = client.get(&path).await.body;
        let option = &state["options"][0];
        assert_eq!(option["interval_distance"], distance, "{wax}");
        assert_eq!(option["maker"], maker, "{wax}");
        assert_eq!(option["product_subtype"], subtype, "{wax}");
        assert_eq!(state["interval_distance"], 400_000);
    }

    // A wax whose maker gives no figure does not get another maker's.
    let product = catalog_item(&client, "type=lubricant&q=Graphene%20Chain%20Wax").await;
    client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax", "product_id": product["id"],
                   "performed_at": "2027-03-04T18:00:00Z"}),
        )
        .await;
    let state = client.get(&path).await.body;
    let options = state["options"].as_array().unwrap();
    assert!(options.iter().all(|o| o["source"] != "manufacturer"));
    assert_eq!(state["interval_source"], "manufacturer");
    assert_eq!(state["interval_distance"], 400_000);

    // A new rule still has something to start with.
    client.delete(&path).await;
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "template": "chain_wax"}),
        )
        .await;
    assert_eq!(rule["interval_distance"], 160_000);
}

/// Our value for the very wax wins over the one for hot waxes; a drip wax
/// ZFC says nothing about has none.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn waxing_recommendations_credit_zfc(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let (_bike, chain) = bike_with_chain(&client).await;
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "template": "chain_wax"}),
        )
        .await;
    let path = format!("/v1/service-rules/{}", id(&rule));
    assert_eq!(options(&rule), pairs(&[("manufacturer", 400_000)]));

    for (day, wax, ours, own_value, maker_says) in [
        (1, "Generic%20Hot%20wax", Some(300_000), false, true),
        (2, "Cyclowax%20Performance", Some(300_000), false, true),
        (3, "UFO%20Wax%20Ultra", Some(650_000), true, true),
        (4, "Black%20Diamond", Some(650_000), true, false),
        (5, "Cyclowax%20Race", Some(650_000), true, true),
        (6, "Squirt%20Performance", Some(300_000), true, false),
        (7, "UFO%20Drip%20All", Some(300_000), true, true),
        (8, "Generic%20Drip%20wax", None, false, true),
    ] {
        let product = catalog_item(&client, &format!("type=lubricant&q={wax}")).await;
        client
            .create(
                "/v1/services",
                json!({"component_id": id(&chain), "kind": "wax", "product_id": product["id"],
                       "performed_at": format!("2027-03-0{day}T18:00:00Z")}),
            )
            .await;
        let state = client.get(&path).await.body;
        let all = state["options"].as_array().unwrap();
        let of = |source: &str| all.iter().find(|o| o["source"] == source);
        // Rex and Squirt give no interval themselves.
        let maker = of("manufacturer");
        assert_eq!(maker.is_some(), maker_says, "{wax}");
        assert!(maker.is_none_or(|o| o["credit"].is_null()), "{wax}");
        let option = of("partcycle");
        assert_eq!(
            option.map(|o| o["interval_distance"].as_i64().unwrap()),
            ours,
            "{wax}"
        );
        if let Some(option) = option {
            assert_eq!(option["credit"], "ZFC", "{wax}");
            assert_eq!(option["maker"], Value::Null, "{wax}");
            let based_on = if own_value {
                &product["id"]
            } else {
                &Value::Null
            };
            assert_eq!(&option["based_on"], based_on, "{wax}");
        }
        // Offered, never applied by itself.
        assert_eq!(state["interval_source"], "manufacturer");
        assert_eq!(state["interval_distance"], 400_000);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn wheels_start_with_our_distance_and_offer_the_makers_time(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let wheel = client
        .create(
            "/v1/components",
            json!({"type": "rear_wheel", "name": "Rear"}),
        )
        .await;
    let create = |body: Value| {
        let mut full = json!({"component_id": id(&wheel)});
        full.as_object_mut()
            .unwrap()
            .extend(body.as_object().unwrap().clone());
        client.post("/v1/service-rules", full)
    };
    let hub = create(json!({"template": "rear_wheel_hub_service"})).await;
    assert_eq!(hub.body["interval_source"], "partcycle");
    assert_eq!(hub.body["interval_distance"], 10_000_000);
    assert_eq!(
        options(&hub.body),
        pairs(&[("manufacturer", 365), ("partcycle", 10_000_000)])
    );
    let path = format!("/v1/service-rules/{}", id(&hub.body));
    let yearly = client
        .patch(&path, json!({"interval_source": "manufacturer"}))
        .await
        .body;
    assert_eq!(yearly["interval_distance"], Value::Null);
    assert_eq!(yearly["interval_days"], 365);
    assert_eq!(yearly["push_back_unit"], "days");

    // A source can be named at once, without a template.
    let truing = create(json!({"kind": "truing", "interval_source": "manufacturer"})).await;
    assert_eq!(truing.status, StatusCode::CREATED, "{:?}", truing.body);
    assert_eq!(truing.body["interval_distance"], 3_200_000);
    for (body, code) in [
        (
            json!({"kind": "check", "interval_source": "partcycle"}),
            "source_without_interval",
        ),
        (
            json!({"kind": "check", "interval_source": "partcycle", "interval_distance": 1_000}),
            "intervals_not_own",
        ),
        (
            json!({"kind": "check", "interval_source": "own"}),
            "no_interval",
        ),
    ] {
        let reply = create(body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{code}");
        assert_eq!(reply.code(), code);
    }
}

/// Rules from before the sources: their intervals tell where they came from.
#[sqlx::test(migrations = false)]
async fn migration_finds_the_source_of_old_rules(db: PgPool) {
    const SOURCES: i64 = 20_261_225_000_025;
    let mut conn = db.acquire().await.unwrap();
    for m in api::MIGRATOR.iter().filter(|m| m.version < SOURCES) {
        sqlx::raw_sql(m.sql.clone())
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    sqlx::raw_sql(
        "INSERT INTO app_user (id, email) VALUES ('00000000-0000-0000-0000-000000000001', 'a@example.com');
         INSERT INTO component (id, user_id, type, name)
         SELECT ('00000000-0000-0000-0001-00000000000' || n)::uuid,
                '00000000-0000-0000-0000-000000000001', t, t
         FROM (VALUES (1, 'chain'), (2, 'chain'), (3, 'rear_wheel'), (4, 'chain')) AS v (n, t);
         INSERT INTO service_rule (component_id, kind, interval_distance, interval_days) VALUES
             ('00000000-0000-0000-0001-000000000001', 'wax', 400000, NULL),
             ('00000000-0000-0000-0001-000000000002', 'wax', 400000, 30),
             ('00000000-0000-0000-0001-000000000003', 'hub_service', 10000000, NULL),
             ('00000000-0000-0000-0001-000000000004', 'wax', 300000, NULL);
         INSERT INTO service_event (component_id, kind, performed_at, product_id)
         SELECT '00000000-0000-0000-0001-000000000004', 'wax', now(), catalog_item_id
         FROM catalog_item_interval WHERE template = 'chain_wax';",
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    let migration = api::MIGRATOR.iter().find(|m| m.version == SOURCES).unwrap();
    sqlx::raw_sql(migration.sql.clone())
        .execute(&mut *conn)
        .await
        .unwrap();
    let sources: Vec<String> =
        sqlx::query_scalar("SELECT interval_source FROM service_rule ORDER BY component_id")
            .fetch_all(&mut *conn)
            .await
            .unwrap();
    assert_eq!(
        sources,
        ["manufacturer", "own", "partcycle", "manufacturer"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn counts_the_whole_life_before_the_first_service(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (bike, chain) = bike_with_chain(&client).await;
    ride(&db, &id(&bike), "gravel_ride", "2027-02-15T10:00:00Z", 70).await;
    ride(&db, &id(&bike), "gravel_ride", "2027-03-02T10:00:00Z", 100).await;
    client
        .patch(
            &format!("/v1/components/{}", id(&chain)),
            json!({"initial_distance": 450_000, "initial_moving_time": 7200}),
        )
        .await;

    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000}),
        )
        .await;
    assert_eq!(rule["starts_at"], serde_json::Value::Null);
    assert_eq!(rule["status"]["counted_from"], "2027-03-01T00:00:00Z");
    assert_eq!(rule["status"]["distance"], 550_000);
    assert_eq!(rule["status"]["due"], true);
    let path = format!("/v1/service-rules/{}", id(&rule));

    // Correcting the mounting day moves the start along.
    client
        .patch(
            &format!("/v1/mounts/{}", chain["mount"]["id"].as_str().unwrap()),
            json!({"mounted_at": "2027-02-01T00:00:00Z"}),
        )
        .await;
    let state = client.get(&path).await.body;
    assert_eq!(state["status"]["counted_from"], "2027-02-01T00:00:00Z");
    assert_eq!(state["status"]["distance"], 620_000);

    // A date of the user's own replaces it, `null` goes back.
    let march = json!({"starts_at": "2027-03-01T00:00:00Z"});
    let state = client.patch(&path, march).await.body;
    assert_eq!(state["status"]["distance"], 100_000);
    let state = client.patch(&path, json!({"notify": true})).await.body;
    assert_eq!(state["status"]["distance"], 100_000);
    let state = client.patch(&path, json!({"starts_at": null})).await.body;
    assert_eq!(state["status"]["distance"], 620_000);

    // From the first service on only later rides count.
    client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": "2027-03-01T08:00:00Z"}),
        )
        .await;
    let state = client.get(&path).await.body;
    assert_eq!(state["status"]["distance"], 100_000);

    // A bike starts with its first ride or part.
    let rule = client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&bike), "kind": "clean", "interval_distance": 500_000}),
        )
        .await;
    let created = bike["created_at"].as_str().unwrap();
    let first = if created < "2027-02-01T00:00:00Z" {
        created
    } else {
        "2027-02-01T00:00:00Z"
    };
    assert_eq!(rule["status"]["counted_from"], first);
}

/// Rules from before that nobody gave a date count the whole life now.
#[sqlx::test(migrations = false)]
async fn migrates_rules_without_a_date(db: PgPool) {
    const FROM_START: i64 = 20_261_225_000_027;
    for m in api::MIGRATOR.iter().filter(|m| m.version < FROM_START) {
        sqlx::raw_sql(m.sql.clone()).execute(&db).await.unwrap();
    }
    sqlx::raw_sql(
        "WITH u AS (INSERT INTO app_user (email) VALUES ('a@example.com') RETURNING id),
              b AS (INSERT INTO component (user_id, type, name)
                    SELECT id, 'bike', 'Gravel' FROM u RETURNING id),
              c AS (INSERT INTO component (user_id, type, name)
                    SELECT id, 'chain', 'Chain' FROM u RETURNING id),
              m AS (INSERT INTO mount (user_id, child_id, parent_id, slot, mounted_at)
                    SELECT u.id, c.id, b.id, 'chain', '2026-03-01' FROM u, c, b)
         INSERT INTO service_rule (component_id, kind, interval_distance, starts_at)
         SELECT c.id, v.kind, 100, v.at FROM c, (VALUES
             ('wax', now()),
             ('lube', '2026-03-01'::timestamptz),
             ('clean', '2026-06-01'::timestamptz)) v (kind, at);",
    )
    .execute(&db)
    .await
    .unwrap();
    let migration = api::MIGRATOR
        .iter()
        .find(|m| m.version == FROM_START)
        .unwrap();
    sqlx::raw_sql(migration.sql.clone())
        .execute(&db)
        .await
        .unwrap();
    let rules: Vec<(String, bool)> =
        sqlx::query_as("SELECT kind, from_start FROM service_rule ORDER BY kind")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(
        rules,
        [
            ("clean".to_owned(), false),
            ("lube".to_owned(), true),
            ("wax".to_owned(), true)
        ]
    );
}

/// Bleeding moves from the bike to both of its brakes, with what is due when.
#[sqlx::test(migrations = false)]
async fn migrates_bleeding_from_the_bike_to_its_brakes(db: PgPool) {
    const BRAKES: i64 = 20_261_226_000_032;
    for m in api::MIGRATOR.iter().filter(|m| m.version < BRAKES) {
        sqlx::raw_sql(m.sql.clone()).execute(&db).await.unwrap();
    }
    sqlx::raw_sql(
        "INSERT INTO app_user (email) VALUES ('a@example.com');
         INSERT INTO component (user_id, type, name, initial_distance, retired_at)
         SELECT u.id, 'bike', v.name, 7000, v.retired_at FROM app_user u, (VALUES
             ('Imported', NULL), ('Set up', NULL), ('Untouched', NULL),
             ('Sold', '2026-05-01'::timestamptz)) v (name, retired_at);
         INSERT INTO activity (user_id, bike_id, type, started_at, ended_at, moving_time, distance, source)
         SELECT user_id, id, 'ride', v.at, v.at + interval '1 hour', 3600, 1000, 'manual'
         FROM component, LATERAL (SELECT '2024-01-01'::timestamptz + length(name) * interval '1 hour') v (at)
         WHERE name <> 'Untouched';
         INSERT INTO service_rule
             (component_id, kind, interval_days, starts_at, from_start, reminded_from)
         SELECT c.id, 'brake_bleed', 365, v.starts_at, v.from_start, v.reminded_from
         FROM component c JOIN (VALUES
             ('Imported', now(), true, '2024-01-01 08:00'::timestamptz),
             ('Set up', '2026-06-01'::timestamptz, false, NULL)) v (name, starts_at, from_start, reminded_from)
             USING (name);
         INSERT INTO service_rule_deferral
             (component_id, kind, inspected_at, extend_days, used_distance, used_moving_time)
         SELECT id, 'brake_bleed', '2026-12-01', 14, 0, 0 FROM component WHERE name = 'Imported';
         INSERT INTO service_event (component_id, performed_at, kind, notes)
         SELECT id, '2025-04-01', 'brake_bleed', 'DOT 5.1' FROM component WHERE name = 'Sold';",
    )
    .execute(&db)
    .await
    .unwrap();
    let migration = api::MIGRATOR.iter().find(|m| m.version == BRAKES).unwrap();
    sqlx::raw_sql(migration.sql.clone())
        .execute(&db)
        .await
        .unwrap();

    // Each brake: since when, ridden before, retired, its rule, what was done.
    let brakes: Vec<(String, String, String, i64, bool, String)> = sqlx::query_as(
        "SELECT b.name, m.slot, to_char(m.mounted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD'),
                c.initial_distance, c.retired_at IS NOT NULL AND m.unmounted_at = c.retired_at,
                concat_ws(' ',
                    (SELECT concat(r.interval_days, CASE WHEN r.from_start THEN ' from start' END,
                                   CASE WHEN r.reminded_from = m.mounted_at THEN ' reminded' END)
                     FROM service_rule r WHERE r.component_id = c.id AND r.kind = 'brake_bleed'),
                    (SELECT '+' || d.extend_days FROM service_rule_deferral d WHERE d.component_id = c.id),
                    (SELECT e.notes FROM service_event e WHERE e.component_id = c.id))
         FROM component c
         JOIN mount m ON m.child_id = c.id JOIN component b ON b.id = m.parent_id
         WHERE c.type = 'brake' ORDER BY b.name, m.slot",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    let mut expected = Vec::new();
    for (bike, since, before, retired, rest) in [
        (
            "Imported",
            "2024-01-01",
            7000,
            false,
            "365 from start reminded +14",
        ),
        ("Set up", "2026-06-01", 0, false, "365 from start"),
        ("Sold", "2024-01-01", 7000, true, "DOT 5.1"),
    ] {
        for slot in ["brake_front", "brake_rear"] {
            expected.push((
                bike.to_owned(),
                slot.to_owned(),
                since.to_owned(),
                before,
                retired,
                rest.to_owned(),
            ));
        }
    }
    assert_eq!(brakes, expected);
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM component c WHERE c.type = 'bike'
           AND (EXISTS (SELECT 1 FROM service_rule r WHERE r.component_id = c.id)
                OR EXISTS (SELECT 1 FROM service_event e WHERE e.component_id = c.id))",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(left, 0, "nothing stays on the bikes");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn creates_several_rules_or_none(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let (bike, chain) = bike_with_chain(&client).await;
    let stranger = client.other_user("other@example.com").await;
    let theirs = stranger
        .create("/v1/bikes", json!({"name": "Theirs"}))
        .await;
    let path = "/v1/service-rules/batch";
    let wax = json!({"component_id": id(&chain), "template": "chain_wax"});
    let clean = json!({"component_id": id(&bike), "kind": "clean", "interval_distance": 300_000});

    for (rules, status, code) in [
        (json!([]), 422, "invalid_rules"),
        (json!(vec![&wax; 51]), 422, "invalid_rules"),
        (json!([wax, wax]), 409, "rule_exists"),
        (
            json!([wax, {"component_id": id(&chain), "kind": "lube"}]),
            422,
            "no_interval",
        ),
        (
            json!([wax, {"component_id": id(&theirs), "kind": "clean", "interval_distance": 1000}]),
            422,
            "unknown_component",
        ),
    ] {
        let res = client.post(path, json!({ "rules": rules })).await;
        assert_eq!(res.status.as_u16(), status, "{code}");
        assert_eq!(res.code(), code);
        let all = client.get("/v1/service-rules").await.body;
        assert_eq!(all["items"], json!([]), "{code}: none is created");
    }

    let created = client.create(path, json!({"rules": [wax, clean]})).await;
    let kinds: Vec<&str> = created["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["wax", "clean"], "in the order sent");
    assert_eq!(created["items"][1]["component_id"], bike["id"]);
}
