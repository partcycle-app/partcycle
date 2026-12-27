//! Bikes, component types and the OpenAPI route through the HTTP API.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use axum::http::StatusCode;
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn id(v: &Value) -> Uuid {
    v["id"].as_str().unwrap().parse().unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn requires_login(db: PgPool) {
    let client = Client::new(db);
    for path in ["/v1/bikes", "/v1/component-types"] {
        let reply = client.get(path).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(reply.code(), "unauthenticated");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn lists_component_types(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let reply = client.get("/v1/component-types").await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.body["next_cursor"], Value::Null);
    let tire = reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "tire")
        .unwrap();
    assert!(tire.get("default_limit").is_none(), "{tire}");

    let fork = reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "fork")
        .unwrap();
    assert_eq!(
        fork["service_kinds"],
        json!(["lower_leg_service", "damper_service", "check", "replace"])
    );
    assert_eq!(
        fork["interval_units"],
        json!([
            { "service_kind": "lower_leg_service", "units": ["moving_time", "days"] },
            { "service_kind": "damper_service", "units": ["moving_time", "days"] },
            { "service_kind": "check", "units": ["distance"] },
            { "service_kind": "replace", "units": ["distance"] }
        ])
    );
    let bike = reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "bike")
        .unwrap();
    let bike_slots: Vec<_> = bike["slots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        bike_slots,
        [
            "rear_wheel",
            "front_wheel",
            "chain",
            "bottom_bracket",
            "headset",
            "brake_front",
            "brake_rear",
            "pads_front",
            "pads_rear",
            "fork",
            "rear_shock"
        ]
    );
    assert_eq!(bike["slots"][9]["bike_types"], Value::Null);
    assert_eq!(bike["slots"][10]["bike_types"], json!(["full_suspension"]));
    assert_eq!(
        bike["slots"][1],
        json!({"key": "front_wheel", "component_type": "front_wheel",
               "interface_kinds": ["axle", "wheel_size"], "bike_types": null})
    );
    assert_eq!(fork["slots"], json!([]));
    assert_eq!(tire["slots"], json!([]));

    let rear = reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "rear_wheel")
        .unwrap();
    let slots: Vec<_> = rear["slots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["key"].as_str().unwrap(),
                s["component_type"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        slots,
        [
            ("tire", "tire"),
            ("cassette", "cassette"),
            ("freehub", "freehub"),
            ("rotor", "rotor"),
            ("bearing_left", "bearing"),
            ("bearing_right", "bearing"),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn creates_and_reads_a_bike(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let created = client
        .create(
            "/v1/bikes",
            json!({
                "name": "  Gravel ",
                "brand": "Rose",
                "model": "Backroad",
                "purchased_at": "2026-03-01",
                "price": "2499.00",
                "initial_distance": 1_200_000,
                "initial_moving_time": 7200,
                "is_default": true
            }),
        )
        .await;
    assert_eq!(created["name"], "Gravel");
    assert_eq!(created["purchased_at"], "2026-03-01");
    assert_eq!(created["price"], "2499.00");
    assert_eq!(created["is_default"], true);
    assert_eq!(created["retired_at"], Value::Null);
    assert_eq!(
        created["usage"],
        json!({ "distance": 1_200_000, "moving_time": 7200 })
    );
    assert_eq!(created["components"], json!([]));

    let fetched = client.get(&format!("/v1/bikes/{}", id(&created))).await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert_eq!(fetched.body, created);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn validates_bikes(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let cases = [
        (json!({ "name": " " }), "invalid_name"),
        (json!({ "name": "B", "price": "12,50" }), "invalid_price"),
        (
            json!({ "name": "B", "initial_distance": -1 }),
            "invalid_initial_distance",
        ),
        (
            json!({ "name": "B", "initial_distance": 1_000_000_001 }),
            "invalid_initial_distance",
        ),
        (
            json!({ "name": "B", "initial_moving_time": 360_000_001 }),
            "invalid_initial_moving_time",
        ),
        (
            json!({ "name": "B", "purchased_at": "01.03.2026" }),
            "invalid_body",
        ),
        (json!({ "brand": "no name" }), "invalid_body"),
    ];
    for (body, code) in cases {
        let reply = client.post("/v1/bikes", body.clone()).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(reply.code(), code, "{body}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn bikes_of_other_users_are_not_found(db: PgPool) {
    let alice = Client::logged_in(db, "alice@example.com").await;
    let bob = alice.other_user("bob@example.com").await;
    let bike = alice.create("/v1/bikes", json!({ "name": "Gravel" })).await;
    let path = format!("/v1/bikes/{}", id(&bike));

    assert_eq!(bob.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        bob.patch(&path, json!({ "name": "Mine" })).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(bob.delete(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(bob.get("/v1/bikes").await.body["items"], json!([]));

    let garbage = alice.get("/v1/bikes/not-a-uuid").await;
    assert_eq!(garbage.status, StatusCode::NOT_FOUND);
    assert_eq!(garbage.code(), "not_found");
    assert_eq!(
        garbage.content_type.as_deref(),
        Some("application/problem+json")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn lists_bikes_page_by_page(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    for name in ["A", "B", "C"] {
        client.create("/v1/bikes", json!({ "name": name })).await;
    }

    let first = client.get("/v1/bikes?limit=2").await;
    assert_eq!(first.status, StatusCode::OK);
    let names = |r: &common::Reply| {
        r.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&first), ["A", "B"]);
    let cursor = first.body["next_cursor"].as_str().unwrap();

    let second = client
        .get(&format!("/v1/bikes?limit=2&cursor={cursor}"))
        .await;
    assert_eq!(names(&second), ["C"]);
    assert_eq!(second.body["next_cursor"], Value::Null);

    for bad in [
        "limit=0",
        "limit=201",
        "limit=x",
        "cursor=zz",
        "status=broken",
    ] {
        let reply = client.get(&format!("/v1/bikes?{bad}")).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn patches_with_merge_semantics(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = client
        .create(
            "/v1/bikes",
            json!({ "name": "Gravel", "brand": "Rose", "model": "Backroad", "notes": "x" }),
        )
        .await;
    let path = format!("/v1/bikes/{}", id(&bike));

    let patched = client
        .patch(&path, json!({ "name": "Gravel 2", "brand": null }))
        .await;
    assert_eq!(patched.status, StatusCode::OK, "{:?}", patched.body);
    assert_eq!(patched.body["name"], "Gravel 2");
    assert_eq!(patched.body["brand"], Value::Null);
    assert_eq!(patched.body["model"], "Backroad");
    assert_eq!(patched.body["notes"], "x");

    let invalid = client.patch(&path, json!({ "name": "" })).await;
    assert_eq!(invalid.code(), "invalid_name");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn only_one_default_bike(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let a = client
        .create("/v1/bikes", json!({ "name": "A", "is_default": true }))
        .await;
    let b = client
        .create("/v1/bikes", json!({ "name": "B", "is_default": true }))
        .await;

    let a_now = client.get(&format!("/v1/bikes/{}", id(&a))).await;
    assert_eq!(a_now.body["is_default"], false);
    assert_eq!(b["is_default"], true);

    client
        .patch(
            &format!("/v1/bikes/{}", id(&a)),
            json!({ "is_default": true }),
        )
        .await;
    let b_now = client.get(&format!("/v1/bikes/{}", id(&b))).await;
    assert_eq!(b_now.body["is_default"], false);
}

/// Mounts are created directly in the database here; their endpoints are
/// tested with the components.
async fn component(db: &PgPool, user_of: Uuid, kind: &str, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO component (user_id, type, name)
         SELECT user_id, $2, $3 FROM component WHERE id = $1 RETURNING id",
    )
    .bind(user_of)
    .bind(kind)
    .bind(name)
    .fetch_one(db)
    .await
    .unwrap()
}

async fn mount(
    db: &PgPool,
    child: Uuid,
    parent: Uuid,
    slot: Option<&str>,
    from: &str,
    until: Option<&str>,
) {
    sqlx::query(
        "INSERT INTO mount (user_id, child_id, parent_id, slot, mounted_at, unmounted_at)
         VALUES ((SELECT user_id FROM component WHERE id = $1), $1, $2, $3,
                 $4::timestamptz, $5::timestamptz)",
    )
    .bind(child)
    .bind(parent)
    .bind(slot)
    .bind(from)
    .bind(until)
    .execute(db)
    .await
    .unwrap();
}

async fn ride(db: &PgPool, bike: Uuid, at: &str, km: i64) {
    sqlx::query(
        "INSERT INTO activity (user_id, bike_id, type, started_at, ended_at, moving_time,
                               distance, source)
         SELECT user_id, id, 'gravel_ride', $2::timestamptz,
                $2::timestamptz + make_interval(secs => $3), $3, $4, 'manual'
         FROM component WHERE id = $1",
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
async fn bike_detail_has_mounted_tree_with_usage(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let bike = id(&client
        .create("/v1/bikes", json!({ "name": "Gravel" }))
        .await);
    let wheel = component(&db, bike, "rear_wheel", "Rear wheel").await;
    let tire = component(&db, bike, "tire", "Rear tyre").await;
    let old_chain = component(&db, bike, "chain", "Chain A").await;
    let chain = component(&db, bike, "chain", "Chain B").await;

    mount(
        &db,
        wheel,
        bike,
        Some("rear_wheel"),
        "2027-03-01T00:00:00Z",
        None,
    )
    .await;
    mount(&db, tire, wheel, Some("tire"), "2027-03-01T00:00:00Z", None).await;
    mount(
        &db,
        old_chain,
        bike,
        Some("chain"),
        "2027-03-01T00:00:00Z",
        Some("2027-04-01T00:00:00Z"),
    )
    .await;
    mount(
        &db,
        chain,
        bike,
        Some("chain"),
        "2027-04-01T00:00:00Z",
        None,
    )
    .await;
    ride(&db, bike, "2027-03-10T08:00:00Z", 50).await;
    ride(&db, bike, "2027-04-10T08:00:00Z", 30).await;

    let detail = client.get(&format!("/v1/bikes/{bike}")).await.body;
    assert_eq!(detail["usage"]["distance"], 80_000);

    let top = detail["components"].as_array().unwrap();
    let names: Vec<_> = top.iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        ["Rear wheel", "Chain B"],
        "slot order; unmounted chain A is not in the tree"
    );

    let chain_b = &top[1];
    assert_eq!(chain_b["usage"]["distance"], 30_000);
    assert_eq!(chain_b["mount"]["parent_id"], bike.to_string());
    assert_eq!(chain_b["mount"]["mounted_at"], "2027-04-01T00:00:00Z");

    let wheel = &top[0];
    let tyre = &wheel["components"][0];
    assert_eq!(tyre["name"], "Rear tyre");
    assert_eq!(tyre["mount"]["slot"], "tire");
    assert_eq!(tyre["usage"]["distance"], 80_000);
    assert_eq!(tyre["components"], json!([]));

    // The list carries usage but not the tree.
    let list = client.get("/v1/bikes").await.body;
    assert_eq!(list["items"][0]["usage"]["distance"], 80_000);
    assert!(list["items"][0].get("components").is_none());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn retiring_a_bike_unmounts_its_components(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "Old" })).await);
    let chain = component(&db, bike, "chain", "Chain").await;
    mount(
        &db,
        chain,
        bike,
        Some("chain"),
        "2027-03-01T00:00:00Z",
        None,
    )
    .await;
    let path = format!("/v1/bikes/{bike}");

    let too_early = client
        .patch(&path, json!({ "retired_at": "2027-02-01T00:00:00Z" }))
        .await;
    assert_eq!(too_early.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(too_early.code(), "invalid_interval");

    let retired = client
        .patch(&path, json!({ "retired_at": "2027-06-01T12:00:00+02:00" }))
        .await;
    assert_eq!(retired.status, StatusCode::OK, "{:?}", retired.body);
    assert_eq!(retired.body["retired_at"], "2027-06-01T10:00:00Z");
    assert_eq!(retired.body["components"], json!([]));

    let unmounted_at: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT unmounted_at FROM mount WHERE child_id = $1")
            .bind(chain)
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(unmounted_at.is_some());

    assert_eq!(client.get("/v1/bikes").await.body["items"], json!([]));
    let retired_list = client.get("/v1/bikes?status=retired").await.body;
    assert_eq!(retired_list["items"][0]["name"], "Old");
}

/// A bike with a wheel, a tyre on it and a chain, all mounted on March 1.
async fn built_bike(client: &Client) -> (String, [String; 3]) {
    let text = |v: &Value| v["id"].as_str().unwrap().to_owned();
    let bike = text(
        &client
            .create("/v1/bikes", json!({ "name": "Old", "is_default": true }))
            .await,
    );
    let mut parts = Vec::new();
    for (kind, name) in [
        ("rear_wheel", "Wheel"),
        ("tire", "Tyre"),
        ("chain", "Chain"),
    ] {
        let parent = if kind == "tire" { &parts[0] } else { &bike };
        let part = client
            .create(
                "/v1/components",
                json!({ "type": kind, "name": name,
                        "mount": { "parent_id": parent, "slot": kind,
                                   "mounted_at": "2027-03-01T00:00:00Z" } }),
            )
            .await;
        parts.push(text(&part));
    }
    (bike, parts.try_into().unwrap())
}

/// The names of the parts on a bike, depth first.
fn names(components: &Value) -> Vec<String> {
    let mut found = Vec::new();
    for part in components.as_array().unwrap() {
        found.push(part["name"].as_str().unwrap().to_owned());
        found.extend(names(&part["components"]));
    }
    found.sort();
    found
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn retires_a_bike_with_its_parts_and_brings_it_back(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let (bike, [_, tyre, chain]) = built_bike(&client).await;
    let retire = format!("/v1/bikes/{bike}/retire");
    let restore = format!("/v1/bikes/{bike}/restore");
    let at = "2027-06-01T00:00:00Z";

    let early = client
        .post(
            &retire,
            json!({ "at": "2027-02-01T00:00:00Z", "parts": "retired" }),
        )
        .await;
    assert_eq!(early.code(), "invalid_interval");
    assert_eq!(client.post(&restore, json!({})).await.code(), "not_retired");

    let retired = client
        .post(&retire, json!({ "at": at, "parts": "retired" }))
        .await;
    assert_eq!(retired.status, StatusCode::OK, "{:?}", retired.body);
    assert_eq!(retired.body["retired_at"], at);
    assert_eq!(retired.body["is_default"], false);
    assert_eq!(retired.body["components"], json!([]));
    let gone = client.get("/v1/components?status=retired").await.body;
    assert_eq!(gone["items"].as_array().unwrap().len(), 3);
    let again = client
        .post(&retire, json!({ "at": at, "parts": "stock" }))
        .await;
    assert_eq!(again.code(), "already_retired");

    let back = client.post(&restore, json!({})).await;
    assert_eq!(back.status, StatusCode::OK, "{:?}", back.body);
    assert_eq!(back.body["retired_at"], Value::Null);
    assert_eq!(back.body["is_default"], true);
    assert_eq!(names(&back.body["components"]), ["Chain", "Tyre", "Wheel"]);
    // As if they had never been off.
    for part in [&tyre, &chain] {
        let mounts = client
            .get(&format!("/v1/components/{part}/mounts"))
            .await
            .body;
        assert_eq!(mounts["items"].as_array().unwrap().len(), 1);
        assert_eq!(mounts["items"][0]["mounted_at"], "2027-03-01T00:00:00Z");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn restoring_leaves_parts_alone_that_moved_on(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let (bike, [wheel, tyre, chain]) = built_bike(&client).await;
    let retired = client
        .post(
            &format!("/v1/bikes/{bike}/retire"),
            json!({ "at": "2027-06-01T00:00:00Z", "parts": "stock" }),
        )
        .await;
    assert_eq!(retired.status, StatusCode::OK, "{:?}", retired.body);
    // In stock, the tyre still on the wheel.
    let stocked = client.get(&format!("/v1/components/{tyre}")).await.body;
    assert_eq!(stocked["mount"]["parent_id"], wheel.as_str());
    assert_eq!(stocked["retired_at"], Value::Null);

    // The chain was on another bike since, even though it is off again.
    let other = client.create("/v1/bikes", json!({ "name": "New" })).await;
    for (action, body) in [
        (
            "mount",
            json!({ "parent_id": other["id"], "slot": "chain", "at": "2027-06-02T00:00:00Z" }),
        ),
        ("unmount", json!({ "at": "2027-06-03T00:00:00Z" })),
    ] {
        let reply = client
            .post(&format!("/v1/components/{chain}/{action}"), body)
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    }

    let back = client
        .post(&format!("/v1/bikes/{bike}/restore"), json!({}))
        .await;
    assert_eq!(names(&back.body["components"]), ["Tyre", "Wheel"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn only_the_owner_retires_and_restores_a_bike(db: PgPool) {
    let owner = Client::logged_in(db.clone(), "rider@example.com").await;
    let (bike, _) = built_bike(&owner).await;
    let other = Client::logged_in(db, "other@example.com").await;
    let body = json!({ "at": "2027-06-01T00:00:00Z", "parts": "stock" });
    for action in ["retire", "restore"] {
        let reply = other
            .post(&format!("/v1/bikes/{bike}/{action}"), body.clone())
            .await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deletes_a_bike(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = client.create("/v1/bikes", json!({ "name": "Gone" })).await;
    let path = format!("/v1/bikes/{}", id(&bike));

    let deleted = client.delete(&path).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_eq!(deleted.body, Value::Null);
    assert_eq!(client.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(client.delete(&path).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn serves_openapi_description(db: PgPool) {
    let client = Client::new(db);
    let reply = client.get("/v1/openapi.json").await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.body,
        serde_json::to_value(api::openapi::spec()).unwrap()
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn sets_and_clears_the_bike_type(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let plain = client.create("/v1/bikes", json!({ "name": "Old" })).await;
    assert_eq!(plain["bike_type"], Value::Null);

    let bike = client
        .create(
            "/v1/bikes",
            json!({ "name": "Gravel", "bike_type": "gravel" }),
        )
        .await;
    assert_eq!(bike["bike_type"], "gravel");
    let path = format!("/v1/bikes/{}", id(&bike));

    let full = client
        .patch(&path, json!({ "bike_type": "full_suspension" }))
        .await;
    assert_eq!(full.status, StatusCode::OK, "{:?}", full.body);
    assert_eq!(full.body["bike_type"], "full_suspension");

    // A patch without the field keeps it.
    let renamed = client.patch(&path, json!({ "name": "Trail" })).await;
    assert_eq!(renamed.body["bike_type"], "full_suspension");

    let list = client.get("/v1/bikes").await.body;
    let types: Vec<&Value> = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| &b["bike_type"])
        .collect();
    assert_eq!(types, [&Value::Null, &json!("full_suspension")]);

    let cleared = client.patch(&path, json!({ "bike_type": null })).await;
    assert_eq!(cleared.body["bike_type"], Value::Null);

    let unknown = client
        .post("/v1/bikes", json!({ "name": "X", "bike_type": "cargo" }))
        .await;
    assert_eq!(unknown.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rear_shock_slot_only_on_full_suspension_bikes(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let shock = client
        .create(
            "/v1/components",
            json!({"type": "rear_shock", "name": "Float X"}),
        )
        .await;
    let mount_on = |bike: &Value| {
        json!({"component_id": shock["id"], "parent_id": bike["id"], "slot": "rear_shock",
               "mounted_at": "2026-03-01T00:00:00Z"})
    };

    // A hardtail, and a bike without a type, have no rear shock slot.
    let hardtail = client
        .create("/v1/bikes", json!({"name": "HT", "bike_type": "hardtail"}))
        .await;
    let untyped = client.create("/v1/bikes", json!({"name": "Old"})).await;
    for bike in [&hardtail, &untyped] {
        let reply = client.post("/v1/mounts", mount_on(bike)).await;
        assert_eq!(
            reply.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{:?}",
            reply.body
        );
        assert_eq!(reply.code(), "invalid_slot");
    }
    // The fork slot is on every bike.
    let fork = client
        .create(
            "/v1/components",
            json!({"type": "fork", "name": "SID",
                   "mount": {"parent_id": hardtail["id"], "slot": "fork",
                             "mounted_at": "2026-03-01T00:00:00Z"}}),
        )
        .await;
    assert_eq!(fork["type"], "fork");

    let full = client
        .create(
            "/v1/bikes",
            json!({"name": "Trail", "bike_type": "full_suspension"}),
        )
        .await;
    let reply = client.post("/v1/mounts", mount_on(&full)).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);

    // The type cannot drop the slot while the shock is in it.
    let path = format!("/v1/bikes/{}", id(&full));
    for bike_type in [json!("hardtail"), Value::Null] {
        let reply = client.patch(&path, json!({ "bike_type": bike_type })).await;
        assert_eq!(reply.status, StatusCode::CONFLICT);
        assert_eq!(reply.code(), "slot_in_use");
    }
    let reply = client
        .post(
            &format!("/v1/components/{}/unmount", id(&shock)),
            json!({"at": "2026-04-01T00:00:00Z"}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let reply = client
        .patch(&path, json!({ "bike_type": "hardtail" }))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn simultaneous_changes_leave_one_default_bike(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let mut paths = Vec::new();
    for name in ["A", "B", "C", "D", "E"] {
        let bike = client.create("/v1/bikes", json!({ "name": name })).await;
        paths.push(format!("/v1/bikes/{}", id(&bike)));
    }
    let make_default = |path| client.patch(path, json!({ "is_default": true }));
    let (a, b, c, d, e) = tokio::join!(
        make_default(&paths[0]),
        make_default(&paths[1]),
        make_default(&paths[2]),
        make_default(&paths[3]),
        make_default(&paths[4]),
    );
    for reply in [a, b, c, d, e] {
        assert_eq!(reply.status, StatusCode::OK);
    }
    let list = client.get("/v1/bikes").await;
    let defaults = list.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["is_default"] == true)
        .count();
    assert_eq!(defaults, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_the_default_bike_leaves_none(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let bike = client
        .create("/v1/bikes", json!({ "name": "A", "is_default": true }))
        .await;
    let reply = client.delete(&format!("/v1/bikes/{}", id(&bike))).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let default: Option<Uuid> = sqlx::query_scalar("SELECT default_bike_id FROM app_user")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(default, None);
}
