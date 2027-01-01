//! Bike builds in the catalog and creating a bike from one.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use std::collections::{HashMap, HashSet};

use axum::http::StatusCode;
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;

fn items(v: &Value) -> &Vec<Value> {
    v["items"].as_array().unwrap()
}

async fn build(client: &Client, bike_type: &str) -> Value {
    let reply = client
        .get(&format!("/v1/catalog/builds?bike_type={bike_type}"))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    items(&reply.body)[0].clone()
}

fn paths(build: &Value) -> Vec<&str> {
    build["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["path"].as_str().unwrap())
        .collect()
}

/// Every part of every build sits in a slot that exists on its parent's
/// type, takes its type and fits the bike type; parents come first.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn builds_fit_the_slots(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let types = client.get("/v1/component-types").await.body;
    let slots: HashMap<(String, String), &Value> = items(&types)
        .iter()
        .flat_map(|t| {
            let parent = t["key"].as_str().unwrap().to_owned();
            t["slots"]
                .as_array()
                .unwrap()
                .iter()
                .map(move |s| ((parent.clone(), s["key"].as_str().unwrap().to_owned()), s))
        })
        .collect();

    let builds = client.get("/v1/catalog/builds").await.body;
    let types_seen: HashSet<&str> = items(&builds)
        .iter()
        .map(|b| b["bike_type"].as_str().unwrap())
        .collect();
    assert_eq!(types_seen.len(), 4, "one generic build per bike type");

    for b in items(&builds) {
        let bike_type = b["bike_type"].as_str().unwrap();
        let mut seen: HashMap<&str, &str> = HashMap::new();
        for part in b["parts"].as_array().unwrap() {
            let path = part["path"].as_str().unwrap();
            let (parent_type, slot) = match path.rsplit_once('/') {
                None => ("bike", path),
                Some((parent, slot)) => (
                    *seen
                        .get(parent)
                        .unwrap_or_else(|| panic!("{path}: parent comes later or is missing")),
                    slot,
                ),
            };
            let s = slots
                .get(&(parent_type.to_owned(), slot.to_owned()))
                .unwrap_or_else(|| panic!("{path}: no slot {slot} on {parent_type}"));
            assert_eq!(s["component_type"], part["type"], "{path}");
            if let Some(allowed) = s["bike_types"].as_array() {
                assert!(allowed.contains(&json!(bike_type)), "{path} on {bike_type}");
            }
            seen.insert(path, part["type"].as_str().unwrap());
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn lists_generic_builds_per_bike_type(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = build(&client, "gravel").await;
    assert_eq!(gravel["name"], "Gravel 1×12");
    assert_eq!(gravel["generic"], true);
    let parts = gravel["parts"].as_array().unwrap();
    let fork = parts.iter().find(|p| p["path"] == "fork").unwrap();
    assert_eq!(fork["subtype"], "rigid");
    assert!(!paths(&gravel).contains(&"rear_shock"));
    let bearing = parts
        .iter()
        .find(|p| p["path"] == "rear_wheel/bearing_left")
        .unwrap();
    assert_eq!(bearing["optional"], true);
    let chain = parts.iter().find(|p| p["path"] == "chain").unwrap();
    assert!(chain["catalog_item_id"].is_string(), "{chain}");

    let fully = build(&client, "full_suspension").await;
    assert!(paths(&fully).contains(&"rear_shock"));
    let fork = &fully["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["path"] == "fork")
        .unwrap()["subtype"];
    assert_eq!(fork, "air");

    let reply = client.get("/v1/catalog/builds?bike_type=bmx").await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
}

/// Names of the mounted parts by slot path.
fn tree(nodes: &Value, prefix: &str, out: &mut HashMap<String, Value>) {
    for node in nodes.as_array().unwrap() {
        let slot = node["mount"]["slot"].as_str().unwrap();
        let path = if prefix.is_empty() {
            slot.to_owned()
        } else {
            format!("{prefix}/{slot}")
        };
        tree(&node["components"], &path, out);
        out.insert(path, node.clone());
    }
}

async fn rules_of(client: &Client) -> Vec<(String, String)> {
    let rules = client.get("/v1/service-rules").await.body;
    let mut out: Vec<(String, String)> = items(&rules)
        .iter()
        .map(|r| {
            (
                r["component_id"].as_str().unwrap().to_owned(),
                r["kind"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    out.sort();
    out
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn creates_a_bike_with_parts_but_no_rules(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = build(&client, "gravel").await;
    let bike = client
        .create(
            "/v1/bikes",
            json!({
                "name": "Grinder",
                "initial_distance": 4_200_000,
                "build": { "id": gravel["id"] }
            }),
        )
        .await;
    assert_eq!(bike["bike_type"], "gravel");
    assert_eq!(bike["initial_distance"], 4_200_000);

    let mut parts = HashMap::new();
    tree(&bike["components"], "", &mut parts);
    for part in parts.values() {
        assert_eq!(part["usage"]["distance"], 4_200_000, "ridden with the bike");
    }
    let mut mounted: Vec<&str> = parts.keys().map(String::as_str).collect();
    mounted.sort_unstable();
    assert_eq!(
        mounted,
        [
            "bottom_bracket",
            "brake_front",
            "brake_rear",
            "chain",
            "fork",
            "front_wheel",
            "front_wheel/rotor",
            "front_wheel/tire",
            "headset",
            "pads_front",
            "pads_rear",
            "rear_wheel",
            "rear_wheel/cassette",
            "rear_wheel/freehub",
            "rear_wheel/rotor",
            "rear_wheel/tire",
        ],
        "optional bearings stay out"
    );
    assert_eq!(parts["front_wheel/tire"]["name"], "Front tire");
    assert_eq!(parts["fork"]["serviceable"], false);

    // The rider picks them; none are set up unasked.
    assert_eq!(rules_of(&client).await.len(), 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaves_out_and_adds_parts_and_picks_rules(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let hardtail = build(&client, "hardtail").await;
    let bike = client
        .create(
            "/v1/bikes",
            json!({
                "name": "Trail",
                "bike_type": "hardtail",
                "build": {
                    "id": hardtail["id"],
                    "omit": ["rear_wheel", "headset"],
                    "include": ["front_wheel/bearing_left"],
                    "rules": [
                        { "part": "fork", "template": "fork_lower_leg_service" },
                        { "part": "brake_front", "template": "brake_bleed" }
                    ],
                    "mounted_at": "2026-06-01T08:00:00Z"
                }
            }),
        )
        .await;
    let mut parts = HashMap::new();
    tree(&bike["components"], "", &mut parts);
    assert!(!parts.keys().any(|p| p.starts_with("rear_wheel")));
    assert!(!parts.contains_key("headset"));
    assert!(parts.contains_key("front_wheel/bearing_left"));
    assert!(!parts.contains_key("front_wheel/bearing_right"));
    assert_eq!(parts["fork"]["mount"]["mounted_at"], "2026-06-01T08:00:00Z");

    let kinds: Vec<String> = rules_of(&client)
        .await
        .into_iter()
        .map(|(_, k)| k)
        .collect();
    assert_eq!(kinds.len(), 2);
    assert!(kinds.contains(&"lower_leg_service".to_owned()));
    assert!(kinds.contains(&"brake_bleed".to_owned()));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rules_take_the_interval_that_was_picked(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = build(&client, "gravel").await;
    client
        .create(
            "/v1/bikes",
            json!({ "name": "Grinder", "build": { "id": gravel["id"], "rules": [
                { "part": "rear_wheel", "template": "rear_wheel_hub_service" },
                { "part": "front_wheel", "template": "front_wheel_true",
                  "interval_source": "partcycle" },
                { "part": "chain", "kind": "wax", "interval_distance": 350_000,
                  "last_service_at": "2026-06-01T00:00:00Z" },
                // Nothing is suggested for it, the rider can still ask for it.
                { "part": "bottom_bracket", "kind": "replace", "interval_distance": 10_000_000 },
            ] } }),
        )
        .await;
    let rules = client.get("/v1/service-rules").await.body;
    let mut picked: Vec<_> = items(&rules)
        .iter()
        .map(|r| {
            (
                r["kind"].as_str().unwrap(),
                r["interval_source"].as_str().unwrap(),
                r["interval_distance"].as_i64(),
                r["interval_days"].as_i64(),
            )
        })
        .collect();
    picked.sort_unstable();
    assert_eq!(
        picked,
        [
            ("hub_service", "partcycle", Some(10_000_000), None),
            ("replace", "own", Some(10_000_000), None),
            ("truing", "partcycle", Some(3_200_000), None),
            ("wax", "own", Some(350_000), None),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn refuses_bad_builds_and_leaves_nothing_behind(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let road = build(&client, "road").await;
    let cases = [
        (
            json!({ "id": "0193f1c2-0000-7000-8000-000000000000" }),
            None,
            "unknown_build",
        ),
        (
            json!({ "id": road["id"] }),
            Some("gravel"),
            "build_mismatch",
        ),
        (
            json!({ "id": road["id"], "omit": ["saddle"] }),
            None,
            "unknown_part",
        ),
        (
            json!({ "id": road["id"], "omit": ["rear_wheel"],
                    "rules": [{ "part": "rear_wheel/tire", "template": "tire_sealant" }] }),
            None,
            "unknown_part",
        ),
        // A rigid fork takes no rules: the whole bike is refused.
        (
            json!({ "id": road["id"],
                    "rules": [{ "part": "fork", "template": "fork_damper_service" }] }),
            None,
            "not_serviceable",
        ),
        (
            json!({ "id": road["id"],
                    "rules": [{ "part": "chain", "template": "tire_sealant" }] }),
            None,
            "template_mismatch",
        ),
        (
            json!({ "id": road["id"], "rules": [{ "part": "chain", "interval_days": 30 }] }),
            None,
            "no_kind",
        ),
        (
            json!({ "id": road["id"],
                    "rules": [{ "part": "bottom_bracket", "kind": "replace",
                                "interval_source": "manufacturer" }] }),
            None,
            "source_without_interval",
        ),
    ];
    for (build, bike_type, code) in cases {
        let reply = client
            .post(
                "/v1/bikes",
                json!({ "name": "Road", "bike_type": bike_type, "build": build }),
            )
            .await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{code}");
        assert_eq!(reply.code(), code);
    }
    assert_eq!(items(&client.get("/v1/bikes").await.body).len(), 0);
    assert_eq!(items(&client.get("/v1/components").await.body).len(), 0);
}

/// A bike as it comes from an import: rides, but no parts and no type.
async fn imported_bike(client: &Client) -> String {
    let bike = client.create("/v1/bikes", json!({ "name": "Old" })).await;
    let id = bike["id"].as_str().unwrap().to_owned();
    for start in ["2026-03-01T08:00:00Z", "2026-08-01T08:00:00Z"] {
        client
            .create(
                "/v1/activities",
                json!({ "bike_id": id, "type": "ride", "started_at": start,
                        "moving_time": 3600, "distance": 30_000 }),
            )
            .await;
    }
    id
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn adds_the_usual_parts_to_an_imported_bike(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = build(&client, "gravel").await;
    let id = imported_bike(&client).await;
    // A rule the bike has already is no reason to refuse the parts.
    client
        .create(
            "/v1/service-rules",
            json!({ "component_id": id, "kind": "clean", "interval_distance": 500_000 }),
        )
        .await;

    let path = format!("/v1/bikes/{id}/build");
    let body = json!({ "id": gravel["id"], "omit": ["headset"], "since": "first_ride", "rules": [
        { "part": "chain", "template": "chain_wax" },
        { "part": "pads_front", "template": "pads_check" },
    ] });
    let reply = client.post(&path, body.clone()).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["bike_type"], "gravel");
    let mut parts = HashMap::new();
    tree(&reply.body["components"], "", &mut parts);
    assert_eq!(parts.len(), 15);
    for part in parts.values() {
        assert_eq!(part["usage"]["distance"], 60_000);
    }

    // Never serviced: the rides so far count for the rules, too.
    let rules = client.get("/v1/service-rules").await.body;
    assert_eq!(items(&rules).len(), 3);
    for rule in items(&rules) {
        assert_eq!(rule["status"]["distance"], 60_000, "{rule}");
    }

    let again = client.post(&path, body).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.code(), "has_parts");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn added_parts_start_at_zero_or_after_the_parts_before(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = build(&client, "gravel").await;
    let distance = |bike: &Value| {
        let mut parts = HashMap::new();
        tree(&bike["components"], "", &mut parts);
        parts["chain"]["usage"]["distance"].clone()
    };

    let fresh = imported_bike(&client).await;
    let reply = client
        .post(
            &format!("/v1/bikes/{fresh}/build"),
            json!({ "id": gravel["id"], "since": "now" }),
        )
        .await;
    assert_eq!(distance(&reply.body), 0);

    // A chain hung there until June: the new one counts from then on.
    client.delete(&format!("/v1/bikes/{fresh}")).await;
    let rides = client.get("/v1/activities").await.body;
    for ride in items(&rides) {
        let ride = ride["id"].as_str().unwrap();
        client.delete(&format!("/v1/activities/{ride}")).await;
    }
    let used = imported_bike(&client).await;
    let chain = client
        .create(
            "/v1/components",
            json!({ "name": "Old chain", "type": "chain",
                    "mount": { "parent_id": used, "slot": "chain",
                               "mounted_at": "2026-01-01T08:00:00Z" } }),
        )
        .await;
    let reply = client
        .post(
            &format!("/v1/components/{}/unmount", chain["id"].as_str().unwrap()),
            json!({ "at": "2026-06-01T08:00:00Z" }),
        )
        .await;
    assert!(reply.status.is_success(), "{:?}", reply.body);
    let reply = client
        .post(
            &format!("/v1/bikes/{used}/build"),
            json!({ "id": gravel["id"], "since": "first_ride" }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(distance(&reply.body), 30_000);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn refuses_parts_for_other_and_retired_bikes(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let road = build(&client, "road").await;
    let id = imported_bike(&client).await;
    let path = format!("/v1/bikes/{id}/build");
    let body = json!({ "id": road["id"], "since": "now" });

    let other = client.other_user("other@example.com").await;
    let reply = other.post(&path, body.clone()).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);

    let bad = json!({ "id": road["id"], "omit": ["saddle"], "since": "now" });
    assert_eq!(client.post(&path, bad).await.code(), "unknown_part");
    let bike = client.get(&format!("/v1/bikes/{id}")).await.body;
    assert_eq!(bike["bike_type"], Value::Null, "nothing changed");

    client
        .post(
            &format!("/v1/bikes/{id}/retire"),
            json!({ "at": "2026-09-01T08:00:00Z", "parts": "stock" }),
        )
        .await;
    assert_eq!(client.post(&path, body).await.code(), "component_retired");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn parts_can_be_older_or_newer_than_the_others(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = build(&client, "gravel").await;
    let id = imported_bike(&client).await;
    client
        .patch(
            &format!("/v1/bikes/{id}"),
            json!({ "initial_distance": 500_000, "initial_moving_time": 60_000 }),
        )
        .await;
    let path = format!("/v1/bikes/{id}/build");
    let june = "2026-06-01T00:00:00Z";
    let with = |starts: Value| {
        json!({ "id": gravel["id"], "since": "first_ride", "starts": starts,
                "include": ["rear_wheel/bearing_left"], "rules": [
                    { "part": "chain", "template": "chain_wax" },
                    { "part": "pads_front", "template": "pads_check" },
                    { "part": "rear_wheel", "template": "rear_wheel_true" },
                    { "part": "rear_wheel/tire", "template": "tire_sealant" },
                ] })
    };

    for (starts, code) in [
        (
            json!([{ "path": "saddle", "mounted_at": june }]),
            "unknown_part",
        ),
        (
            json!([{ "path": "chain", "initial_distance": -1 }]),
            "invalid_initial_distance",
        ),
        (
            json!([{ "path": "chain", "initial_moving_time": -1 }]),
            "invalid_initial_moving_time",
        ),
    ] {
        assert_eq!(client.post(&path, with(starts)).await.code(), code);
    }

    let reply = client
        .post(
            &path,
            with(json!([
                { "path": "chain", "mounted_at": june },
                { "path": "pads_front", "initial_distance": 700_000 },
                { "path": "rear_wheel", "mounted_at": june, "initial_distance": 90_000 },
                { "path": "rear_wheel/cassette", "mounted_at": "2025-01-01T00:00:00Z",
                  "initial_distance": 40_000, "initial_moving_time": 5000 },
            ])),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let mut parts = HashMap::new();
    tree(&reply.body["components"], "", &mut parts);
    let distance = |path: &str| parts[path]["usage"]["distance"].as_i64().unwrap();
    // As the bike: what it had ridden before and both rides.
    assert_eq!(distance("bottom_bracket"), 560_000);
    // Only the ride after June.
    assert_eq!(distance("chain"), 30_000);
    // Its own past instead of the bike's.
    assert_eq!(distance("pads_front"), 760_000);
    assert_eq!(parts["pads_front"]["initial_moving_time"], 0);
    assert_eq!(distance("rear_wheel"), 120_000);
    // Came with the wheel, but not with the wheel's past.
    assert_eq!(parts["rear_wheel/tire"]["mount"]["mounted_at"], june);
    assert_eq!(distance("rear_wheel/tire"), 30_000);
    assert_eq!(distance("rear_wheel/bearing_left"), 30_000);
    // On the bike before the wheel was: both rides count.
    assert_eq!(distance("rear_wheel/cassette"), 100_000);
    assert_eq!(parts["rear_wheel/cassette"]["initial_moving_time"], 5000);

    // Never serviced, so each reminder counts all its part has ridden.
    let of: HashMap<&str, &Value> = parts
        .values()
        .map(|part| (part["id"].as_str().unwrap(), part))
        .collect();
    let rules = client.get("/v1/service-rules").await.body;
    assert_eq!(items(&rules).len(), 4);
    for rule in items(&rules) {
        assert_eq!(rule["starts_at"], Value::Null);
        let part = of[rule["component_id"].as_str().unwrap()];
        assert_eq!(rule["status"]["distance"], part["usage"]["distance"]);
        assert_eq!(rule["status"]["counted_from"], part["mount"]["mounted_at"]);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rules_count_from_the_last_service(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = build(&client, "gravel").await;
    let id = imported_bike(&client).await;
    let june = "2026-06-01T00:00:00Z";
    let reply = client
        .post(
            &format!("/v1/bikes/{id}/build"),
            json!({ "id": gravel["id"], "since": "first_ride", "rules": [
                { "part": "chain", "template": "chain_wax", "last_service_at": june },
                { "part": "brake_front", "template": "brake_bleed", "last_service_at": june },
                { "part": "rear_wheel/tire", "template": "tire_sealant" },
            ] }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);

    let rules = client.get("/v1/service-rules").await.body;
    assert_eq!(items(&rules).len(), 3);
    for rule in items(&rules) {
        let served = rule["kind"] != "sealant_refresh";
        assert_eq!(rule["status"]["last_service_id"].is_string(), served);
        // One of the two rides came after it; without a service all counts.
        let ridden = if served { 30_000 } else { 60_000 };
        assert_eq!(rule["status"]["distance"], ridden, "{rule}");
        if served {
            assert_eq!(rule["status"]["counted_from"], june);
            let part = rule["component_id"].as_str().unwrap();
            let services = client
                .get(&format!("/v1/components/{part}/services"))
                .await
                .body;
            assert_eq!(services["items"][0]["kind"], rule["kind"]);
        }
    }
}

/// Among new parts, one that is older still counts its own past.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rules_of_an_older_part_among_new_ones(db: PgPool) {
    // None of ours is for the bike itself.
    sqlx::query(
        "INSERT INTO service_rule_template
             (key, component_type, kind, interval_distance, source_url, position)
         VALUES ('bike_clean', 'bike', 'clean', 500000, 'https://example.com', 1)",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO service_rule_template_interval
             (template, source, interval_distance, source_url)
         VALUES ('bike_clean', 'partcycle', 500000, 'https://example.com')",
    )
    .execute(&db)
    .await
    .unwrap();
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = build(&client, "gravel").await;
    let id = imported_bike(&client).await;
    let reply = client
        .post(
            &format!("/v1/bikes/{id}/build"),
            json!({ "id": gravel["id"], "since": "now",
                    "starts": [{ "path": "chain", "mounted_at": "2026-06-01T00:00:00Z",
                                 "initial_distance": 100_000 }],
                    "rules": [
                        { "part": "chain", "template": "chain_wax" },
                        { "part": "rear_wheel/tire", "template": "tire_sealant" },
                        { "part": null, "template": "bike_clean" },
                    ] }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let rules = client.get("/v1/service-rules").await.body;
    assert_eq!(items(&rules).len(), 3);
    for rule in items(&rules) {
        let ridden = if rule["kind"] == "wax" { 130_000 } else { 0 };
        assert_eq!(rule["status"]["distance"], ridden, "{rule}");
        assert_eq!(
            rule["starts_at"].is_string(),
            rule["kind"] == "clean",
            "{rule}"
        );
    }
}

/// The wheel is new, the tyre on it is not: the tyre counts from its own day
/// on, everywhere the rides of a part are looked at.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_part_older_than_the_one_it_hangs_on(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = build(&client, "gravel").await;
    let id = imported_bike(&client).await;
    let reply = client
        .post(
            &format!("/v1/bikes/{id}/build"),
            json!({ "id": gravel["id"], "since": "first_ride", "starts": [
                { "path": "front_wheel", "mounted_at": "2026-06-01T00:00:00Z" },
                { "path": "front_wheel/tire", "mounted_at": "2025-01-01T00:00:00Z" },
            ], "rules": [
                { "part": "front_wheel", "template": "front_wheel_true" },
                { "part": "front_wheel/tire", "template": "tire_sealant" },
            ] }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let mut parts = HashMap::new();
    tree(&reply.body["components"], "", &mut parts);
    let distance = |path: &str| parts[path]["usage"]["distance"].as_i64().unwrap();
    assert_eq!(distance("front_wheel"), 30_000);
    assert_eq!(distance("front_wheel/rotor"), 30_000);
    assert_eq!(distance("front_wheel/tire"), 60_000);

    // The reminders count the same.
    let of: HashMap<&str, &Value> = parts
        .values()
        .map(|part| (part["id"].as_str().unwrap(), part))
        .collect();
    let rules = client.get("/v1/service-rules").await.body;
    assert_eq!(items(&rules).len(), 2);
    for rule in items(&rules) {
        let part = of[rule["component_id"].as_str().unwrap()];
        assert_eq!(rule["status"]["distance"], part["usage"]["distance"]);
    }

    // The first ride names the tyre, not the wheel and its rotor.
    let rides = client.get("/v1/activities").await.body;
    let first = items(&rides).last().unwrap()["id"].as_str().unwrap();
    let effects = client
        .get(&format!("/v1/activities/{first}/effects"))
        .await
        .body;
    let effect = |path: &str| {
        effects["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == parts[path]["id"])
    };
    assert!(effect("front_wheel").is_none());
    assert!(effect("front_wheel/rotor").is_none());
    let tire = effect("front_wheel/tire").unwrap();
    assert_eq!(tire["parent_id"], id.as_str());
    assert_eq!(tire["slot"], Value::Null);
    assert_eq!(tire["usage_after"]["distance"], 30_000);

    // Two mounts, but nothing happened to the tyre when the wheel came.
    let june = "2026-06-01T00:00:00Z";
    let january = "2025-01-01T00:00:00Z";
    let log = client
        .get(&format!("/v1/bikes/{id}/log?limit=200"))
        .await
        .body;
    let of_tire: Vec<&Value> = items(&log)
        .iter()
        .filter(|e| e["component"]["id"] == tire["id"])
        .collect();
    assert_eq!(of_tire.len(), 1, "{of_tire:?}");
    assert_eq!(of_tire[0]["kind"], "mounted");
    assert_eq!(of_tire[0]["at"], january);
    assert_eq!(of_tire[0]["bike"]["id"], id.as_str());
    assert_eq!(of_tire[0]["slot"], Value::Null);
    let mount = &parts["front_wheel/tire"]["mount"];
    assert_eq!(mount["mounted_at"], june);
    assert_eq!(mount["on_bike_since"], january);
    assert_eq!(parts["front_wheel"]["mount"]["on_bike_since"], Value::Null);
    let path = format!("/v1/components/{}/mounts", tire["id"].as_str().unwrap());
    let history = client.get(&path).await.body;
    assert_eq!(items(&history).len(), 2);
    assert_eq!(items(&history)[1]["parent_id"], id.as_str());
    assert_eq!(items(&history)[1]["unmounted_at"], june);

    // It was on a wheel in stock instead: only the wheel's rides are left.
    let reply = client
        .patch(
            &format!("/v1/mounts/{}", mount["id"].as_str().unwrap()),
            json!({ "mounted_at": january, "on_bike_since": null }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["on_bike_since"], Value::Null);
    assert_eq!(items(&client.get(&path).await.body).len(), 1);
    let tire = client
        .get(&format!("/v1/components/{}", tire["id"].as_str().unwrap()))
        .await
        .body;
    assert_eq!(tire["usage"]["distance"], 30_000);
}

/// The first catalog entry of `type` that `fits`.
async fn catalog_item(client: &Client, r#type: &str, fits: impl Fn(&Value) -> bool) -> Value {
    let reply = client
        .get(&format!("/v1/catalog/items?type={type}&limit=200"))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    items(&reply.body).iter().find(|i| fits(i)).unwrap().clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn parts_take_their_brand_and_model(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let fully = build(&client, "full_suspension").await;
    let shock = catalog_item(&client, "rear_shock", |i| i["subtype"] == "coil").await;
    let bike = client
        .create(
            "/v1/bikes",
            json!({ "name": "Grinder", "build": {
                "id": fully["id"],
                "omit": ["headset"],
                "makes": [
                    { "path": "rear_wheel", "brand": " DT Swiss ", "model": "GRC 1400" },
                    { "path": "rear_wheel/tire", "brand": "Continental" },
                    { "path": "rear_shock", "brand": shock["brand"], "model": shock["model"],
                      "catalog_item_id": shock["id"] },
                    // Not the usual chain, but not known which one.
                    { "path": "chain", "brand": "", "model": null },
                    // Not added, so nothing happens with it.
                    { "path": "headset", "brand": "Chris King" },
                ],
                "rules": [
                    { "part": "rear_wheel", "template": "rear_wheel_hub_service",
                      "interval_source": "manufacturer" },
                    { "part": "rear_shock", "template": "rear_shock_damper_service" },
                ],
            } }),
        )
        .await;
    let page = client
        .get(&format!("/v1/bikes/{}", bike["id"].as_str().unwrap()))
        .await
        .body;
    let mut parts = HashMap::new();
    tree(&page["components"], "", &mut parts);
    assert!(!parts.contains_key("headset"));

    let wheel = &parts["rear_wheel"];
    assert_eq!(wheel["name"], "DT Swiss GRC 1400");
    assert_eq!(wheel["brand"], "DT Swiss");
    assert_eq!(wheel["model"], "GRC 1400");
    assert_eq!(parts["rear_wheel/tire"]["name"], "Continental");
    assert_eq!(parts["rear_wheel/tire"]["model"], Value::Null);
    assert_eq!(parts["front_wheel/tire"]["name"], "Front tire");
    assert_eq!(parts["rear_shock"]["catalog_item_id"], shock["id"]);
    // The build has an air shock.
    assert_eq!(parts["rear_shock"]["subtype"], "coil");
    assert_eq!(parts["chain"]["name"], "Chain");
    assert_eq!(parts["chain"]["catalog_item_id"], Value::Null);

    let rules = client.get("/v1/service-rules").await.body;
    let rule = |kind: &str| {
        items(&rules)
            .iter()
            .find(|r| r["kind"] == kind)
            .unwrap()
            .clone()
    };
    assert_eq!(rule("hub_service")["interval_source"], "manufacturer");
    assert_eq!(rule("hub_service")["interval_days"], 365);
    assert_eq!(rule("damper_service")["interval_source"], "manufacturer");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn refuses_makes_that_do_not_fit(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let road = build(&client, "road").await;
    let chain = catalog_item(&client, "chain", |_| true).await;
    let long = "x".repeat(201);
    let cases = [
        (
            json!({ "path": "saddle", "brand": "Brooks" }),
            "unknown_part",
        ),
        (json!({ "path": "chain", "brand": long }), "invalid_brand"),
        (json!({ "path": "chain", "model": long }), "invalid_model"),
        (
            json!({ "path": "chain", "brand": &long[..150], "model": &long[..150] }),
            "invalid_name",
        ),
        (
            json!({ "path": "fork", "catalog_item_id": chain["id"] }),
            "catalog_item_mismatch",
        ),
        (
            json!({ "path": "chain", "catalog_item_id": "0193f1c2-0000-7000-8000-000000000000" }),
            "unknown_catalog_item",
        ),
    ];
    for (make, code) in cases {
        let reply = client
            .post(
                "/v1/bikes",
                json!({ "name": "Road", "build": { "id": road["id"], "makes": [make] } }),
            )
            .await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{code}");
        assert_eq!(reply.code(), code);
    }
    assert_eq!(items(&client.get("/v1/bikes").await.body).len(), 0);
}
