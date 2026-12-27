//! Services (maintenance records) and measurements through the HTTP API.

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

async fn catalog_item(db: &PgPool, brand: &str, model: &str) -> String {
    let id: uuid::Uuid =
        sqlx::query_scalar("SELECT id FROM catalog_item WHERE brand = $1 AND model = $2")
            .bind(brand)
            .bind(model)
            .fetch_one(db)
            .await
            .unwrap();
    id.to_string()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn records_a_service_with_chain_elongation(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let wax = catalog_item(&db, "Silca", "Secret Chain Blend").await;
    let chain = client
        .create(
            "/v1/components",
            json!({"type": "chain", "name": "Chain A"}),
        )
        .await;

    let service = client
        .create(
            "/v1/services",
            json!({
                "component_id": id(&chain),
                "kind": "wax",
                "performed_at": "2027-03-01T18:00:00+01:00",
                "product_id": wax,
                "notes": " hot wax, 2 dips ",
                "measurements": [
                    {"kind": "chain_elongation", "value": 0.25, "tool": "reference_chain"}
                ]
            }),
        )
        .await;
    assert_eq!(service["kind"], "wax");
    assert_eq!(service["performed_at"], "2027-03-01T17:00:00Z");
    assert_eq!(service["product_id"], wax);
    assert_eq!(service["notes"], "hot wax, 2 dips");
    let m = &service["measurements"][0];
    assert_eq!(m["kind"], "chain_elongation");
    assert_eq!(m["value"], 0.25);
    assert_eq!(m["unit"], "percent");
    assert_eq!(m["tool"], "reference_chain");
    assert_eq!(m["service_id"], service["id"]);
    assert_eq!(m["measured_at"], "2027-03-01T17:00:00Z");

    // A second measurement on its own, later.
    let alone = client
        .create(
            "/v1/measurements",
            json!({
                "component_id": id(&chain),
                "kind": "chain_elongation",
                "value": 0.3,
                "measured_at": "2027-03-10T10:00:00Z",
                "tool": "checker_tool"
            }),
        )
        .await;
    assert_eq!(alone["service_id"], Value::Null);

    let list = client
        .get(&format!("/v1/components/{}/measurements", id(&chain)))
        .await;
    assert_eq!(list.status, StatusCode::OK);
    let values: Vec<f64> = list.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["value"].as_f64().unwrap())
        .collect();
    assert_eq!(values, [0.3, 0.25], "newest first");

    let fetched = client.get(&format!("/v1/services/{}", id(&service))).await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert_eq!(fetched.body["measurements"].as_array().unwrap().len(), 1);

    // Deleting the service keeps its measurement, without the link.
    let deleted = client
        .delete(&format!("/v1/services/{}", id(&service)))
        .await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    let list = client
        .get(&format!(
            "/v1/components/{}/measurements?kind=chain_elongation",
            id(&chain)
        ))
        .await;
    let items = list.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[1]["service_id"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn validates_services_and_measurements(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let chain = client
        .create(
            "/v1/components",
            json!({"type": "chain", "name": "Chain A"}),
        )
        .await;
    let tire = client
        .create("/v1/components", json!({"type": "tire", "name": "Front"}))
        .await;
    let chain_model = catalog_item(&db, "Shimano", "CN-HG701").await;
    let at = "2027-03-01T10:00:00Z";

    let cases = [
        (
            json!({"component_id": id(&chain), "kind": "Wax", "performed_at": at}),
            "invalid_body",
        ),
        (
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": at, "product_id": chain_model}),
            "product_not_consumable",
        ),
        (
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": at, "product_id": uuid::Uuid::now_v7()}),
            "unknown_product",
        ),
        (
            json!({"component_id": uuid::Uuid::now_v7(), "kind": "wax", "performed_at": at}),
            "unknown_component",
        ),
        (
            json!({"component_id": id(&tire), "kind": "sealant_refresh", "performed_at": at,
                "measurements": [{"kind": "chain_elongation", "value": 0.3}]}),
            "measurement_kind_mismatch",
        ),
        (
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": at,
                "measurements": [{"kind": "chain_elongation", "value": 30}]}),
            "invalid_value",
        ),
        (
            json!({"component_id": id(&chain), "kind": "wax", "performed_at": at,
                "measurements": [{"kind": "chain_elongation", "value": 0.3, "tool": "my tool"}]}),
            "invalid_tool",
        ),
    ];
    for (body, code) in cases {
        let reply = client.post("/v1/services", body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{code}");
        assert_eq!(reply.code(), code);
    }
    // Nothing of the failed requests was stored.
    let list = client
        .get(&format!("/v1/components/{}/services", id(&chain)))
        .await;
    assert_eq!(list.body["items"], json!([]));

    let tread = client
        .create(
            "/v1/measurements",
            json!({"component_id": id(&tire), "kind": "tread_depth", "value": 2.5, "measured_at": at}),
        )
        .await;
    assert_eq!(tread["unit"], "mm");
    let read = client
        .get(&format!("/v1/measurements/{}", id(&tread)))
        .await;
    assert_eq!(read.status, StatusCode::OK);
    assert_eq!(read.body, tread);
    let reply = client
        .post(
            "/v1/measurements",
            json!({"component_id": id(&tire), "kind": "weight", "value": 2.5, "measured_at": at}),
        )
        .await;
    assert_eq!(reply.code(), "invalid_body");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn corrects_lists_and_hides_from_others(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let chain = client
        .create(
            "/v1/components",
            json!({"type": "chain", "name": "Chain A"}),
        )
        .await;
    // Services work on bikes too.
    for (kind, at) in [
        ("wax", "2027-03-01T10:00:00Z"),
        ("clean", "2027-03-05T10:00:00Z"),
        ("wax", "2027-03-10T10:00:00Z"),
    ] {
        client
            .create(
                "/v1/services",
                json!({"component_id": id(&chain), "kind": kind, "performed_at": at}),
            )
            .await;
    }
    let overhaul = client
        .create(
            "/v1/services",
            json!({"component_id": id(&bike), "kind": "overhaul", "performed_at": "2027-01-01T10:00:00Z"}),
        )
        .await;

    let page = client
        .get(&format!(
            "/v1/components/{}/services?kind=wax&limit=1",
            id(&chain)
        ))
        .await;
    assert_eq!(
        page.body["items"][0]["performed_at"],
        "2027-03-10T10:00:00Z"
    );
    let cursor = page.body["next_cursor"].as_str().unwrap();
    let next = client
        .get(&format!(
            "/v1/components/{}/services?kind=wax&limit=1&cursor={cursor}",
            id(&chain)
        ))
        .await;
    assert_eq!(
        next.body["items"][0]["performed_at"],
        "2027-03-01T10:00:00Z"
    );
    assert_eq!(next.body["next_cursor"], Value::Null);

    let patched = client
        .patch(
            &format!("/v1/services/{}", id(&overhaul)),
            json!({"kind": "clean", "notes": "new bearings"}),
        )
        .await;
    assert_eq!(patched.status, StatusCode::OK);
    assert_eq!(patched.body["kind"], "clean");
    assert_eq!(patched.body["notes"], "new bearings");
    let cleared = client
        .patch(
            &format!("/v1/services/{}", id(&overhaul)),
            json!({"notes": null}),
        )
        .await;
    assert_eq!(cleared.body["notes"], Value::Null);
    assert_eq!(cleared.body["kind"], "clean");
    // A kind that does not fit the bike.
    let unfit = client
        .patch(
            &format!("/v1/services/{}", id(&overhaul)),
            json!({"kind": "wax"}),
        )
        .await;
    assert_eq!(unfit.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unfit.code(), "kind_not_allowed");

    let m = client
        .create(
            "/v1/measurements",
            json!({"component_id": id(&chain), "kind": "chain_elongation", "value": 0.2,
                   "measured_at": "2027-03-10T10:00:00Z"}),
        )
        .await;
    let patched = client
        .patch(
            &format!("/v1/measurements/{}", id(&m)),
            json!({"value": 0.35, "tool": "checker_tool"}),
        )
        .await;
    assert_eq!(patched.status, StatusCode::OK);
    assert_eq!(patched.body["value"], 0.35);
    assert_eq!(patched.body["tool"], "checker_tool");

    let other = client.other_user("other@example.com").await;
    for path in [
        format!("/v1/services/{}", id(&overhaul)),
        format!("/v1/components/{}/services", id(&chain)),
        format!("/v1/components/{}/measurements", id(&chain)),
    ] {
        assert_eq!(
            other.get(&path).await.status,
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
    assert_eq!(
        other
            .delete(&format!("/v1/measurements/{}", id(&m)))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        other
            .post(
                "/v1/services",
                json!({"component_id": id(&chain), "kind": "wax", "performed_at": "2027-03-11T10:00:00Z"}),
            )
            .await
            .code(),
        "unknown_component"
    );
    assert_eq!(
        client
            .delete(&format!("/v1/measurements/{}", id(&m)))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn implausible_years_are_refused(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    for at in ["1899-12-31T23:59:59Z", "2200-01-01T00:00:00Z"] {
        let reply = client
            .post(
                "/v1/services",
                json!({"component_id": id(&bike), "kind": "clean", "performed_at": at}),
            )
            .await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{at}");
        assert_eq!(reply.code(), "invalid_body", "{at}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_corrected_service_takes_its_measurements_along(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let chain = client
        .create(
            "/v1/components",
            json!({"type": "chain", "name": "Chain A"}),
        )
        .await;
    let service = client
        .create(
            "/v1/services",
            json!({"component_id": id(&chain), "kind": "wax",
                   "performed_at": "2027-03-10T10:00:00Z",
                   "measurements": [{"kind": "chain_elongation", "value": 0.25}]}),
        )
        .await;
    let path = format!("/v1/services/{}", id(&service));
    let measured = format!("/v1/measurements/{}", id(&service["measurements"][0]));

    let moved = client
        .patch(&path, json!({"performed_at": "2027-03-01T10:00:00Z"}))
        .await;
    assert_eq!(moved.status, StatusCode::OK);
    assert_eq!(moved.body["performed_at"], "2027-03-01T10:00:00Z");
    assert_eq!(
        moved.body["measurements"][0]["measured_at"],
        "2027-03-01T10:00:00Z"
    );
    assert_eq!(client.get(&path).await.body, moved.body);

    // One with a time of its own keeps it.
    client
        .patch(&measured, json!({"measured_at": "2027-03-02T10:00:00Z"}))
        .await;
    let moved = client
        .patch(&path, json!({"performed_at": "2027-03-05T10:00:00Z"}))
        .await;
    assert_eq!(
        moved.body["measurements"][0]["measured_at"],
        "2027-03-02T10:00:00Z"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_service_and_its_swap_are_recorded_together_or_not_at_all(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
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
    let spare = client
        .create(
            "/v1/components",
            json!({"type": "chain", "name": "Chain B"}),
        )
        .await;
    let tire = client
        .create("/v1/components", json!({"type": "tire", "name": "Tire"}))
        .await;
    let waxed = |replacement: &str, at: &str| {
        json!({
            "component_id": id(&chain),
            "kind": "wax",
            "performed_at": at,
            "replacement_id": replacement
        })
    };
    let history = format!("/v1/components/{}/services", id(&chain));

    for (replacement, at, status, code) in [
        (id(&tire), "2027-03-10T10:00:00Z", 422, "type_mismatch"),
        (
            id(&chain),
            "2027-03-10T10:00:00Z",
            422,
            "unknown_replacement",
        ),
        (id(&spare), "2027-02-01T10:00:00Z", 422, "invalid_interval"),
    ] {
        let res = client.post("/v1/services", waxed(&replacement, at)).await;
        assert_eq!(res.status.as_u16(), status, "{code}");
        assert_eq!(res.body["code"], code);
        let services = client.get(&history).await.body;
        assert_eq!(services["items"], json!([]), "{code}: nothing is recorded");
    }

    let at = "2027-03-10T10:00:00Z";
    let service = client.create("/v1/services", waxed(&id(&spare), at)).await;
    assert_eq!(service["component_id"], chain["id"]);
    let off = client
        .get(&format!("/v1/components/{}", id(&chain)))
        .await
        .body;
    assert_eq!(off["mount"], Value::Null);
    let on = client
        .get(&format!("/v1/components/{}", id(&spare)))
        .await
        .body;
    assert_eq!(on["mount"]["parent_id"], bike["id"]);
    assert_eq!(on["mount"]["slot"], "chain");
    assert_eq!(on["mount"]["mounted_at"], at);

    // Sent again, e.g. because the answer got lost: the chain is off already.
    let res = client.post("/v1/services", waxed(&id(&spare), at)).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["code"], "not_mounted");
    let services = client.get(&history).await.body;
    assert_eq!(services["items"].as_array().unwrap().len(), 1);
}
