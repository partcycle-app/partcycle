//! The bike log through the HTTP API.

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

/// `(kind, component name)` of each entry, plus the parent name for mount
/// changes and the old part for swaps.
fn summary(entries: &[Value]) -> Vec<String> {
    entries
        .iter()
        .map(|e| {
            let mut s = format!(
                "{} {}",
                e["kind"].as_str().unwrap(),
                e["component"]["name"].as_str().unwrap()
            );
            if let Some(parent) = e["parent"]["name"].as_str() {
                s.push_str(&format!(" on {parent}"));
            }
            if let Some(old) = e["replaced"]["name"].as_str() {
                s.push_str(&format!(" for {old}"));
            }
            s
        })
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn logs_what_happened_on_the_bike(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = id(&client
        .create("/v1/bikes", json!({ "name": "Gravel" }))
        .await);
    let mtb = id(&client.create("/v1/bikes", json!({ "name": "MTB" })).await);
    let mar1 = "2027-03-01T00:00:00Z";
    let mounted = |kind: &str, name: &str, parent: &str, slot: &str| {
        json!({ "type": kind, "name": name,
                "mount": { "parent_id": parent, "slot": slot, "mounted_at": mar1 } })
    };
    let wheel = id(&client
        .create(
            "/v1/components",
            mounted("rear_wheel", "Wheel", &gravel, "rear_wheel"),
        )
        .await);
    let tyre = id(&client
        .create("/v1/components", mounted("tire", "Tyre", &wheel, "tire"))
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

    let service = |component: &str, kind: &str, at: &str| json!({ "component_id": component, "kind": kind, "performed_at": at });
    client
        .create(
            "/v1/services",
            service(&gravel, "clean", "2027-03-04T00:00:00Z"),
        )
        .await;
    let mut wax = service(&chain_a, "wax", "2027-03-05T00:00:00Z");
    wax["measurements"] = json!([{ "kind": "chain_elongation", "value": 0.1 }]);
    client.create("/v1/services", wax).await;
    client
        .create(
            "/v1/measurements",
            json!({ "component_id": chain_a, "kind": "chain_elongation", "value": 0.2,
                    "measured_at": "2027-03-06T00:00:00Z" }),
        )
        .await;

    // Chain B takes chain A's place; chain A goes to the MTB.
    let swap = client
        .post(
            &format!("/v1/components/{chain_a}/replace"),
            json!({ "replacement_id": chain_b, "at": "2027-04-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(swap.status, StatusCode::OK, "{:?}", swap.body);
    client
        .post(
            &format!("/v1/components/{chain_a}/mount"),
            json!({ "parent_id": mtb, "slot": "chain", "at": "2027-04-02T00:00:00Z" }),
        )
        .await;
    client
        .create(
            "/v1/services",
            service(&chain_a, "wax", "2027-04-03T00:00:00Z"),
        )
        .await;

    // The wheel comes off with its tyre.
    client
        .post(
            &format!("/v1/components/{wheel}/unmount"),
            json!({ "at": "2027-04-10T00:00:00Z" }),
        )
        .await;
    client
        .create(
            "/v1/services",
            service(&tyre, "sealant_refresh", "2027-04-11T00:00:00Z"),
        )
        .await;

    // The wheel goes to the MTB a day after its tyre got fresh sealant in
    // stock, and brings its history and the tyre's along.
    client
        .post(
            &format!("/v1/components/{wheel}/mount"),
            json!({ "parent_id": mtb, "slot": "rear_wheel", "at": "2027-04-12T00:00:00Z" }),
        )
        .await;

    // Only the bike's own entries and those of parts on it now remain:
    // chain A, the wheel and the tyre took theirs along.
    let log = client.get(&format!("/v1/bikes/{gravel}/log")).await;
    assert_eq!(log.status, StatusCode::OK, "{:?}", log.body);
    let entries = log.body["items"].as_array().unwrap();
    assert_eq!(
        summary(entries),
        ["replaced Chain B on Gravel for Chain A", "service Gravel"]
    );
    assert_eq!(log.body["next_cursor"], Value::Null);
    assert_eq!(entries[0]["at"], "2027-04-01T00:00:00Z");
    assert_eq!(entries[0]["slot"], "chain");
    assert_eq!(entries[0]["component"]["type"], "chain");
    assert_eq!(entries[0]["replaced"]["id"], chain_a.as_str());
    assert!(entries[0]["replaced_mount_id"].is_string());
    assert_eq!(entries[0]["bike"]["name"], "Gravel");
    assert_eq!(entries[1]["component"]["type"], "bike");
    assert_eq!(entries[1]["service"]["kind"], "clean");

    let mtb_log = client.get(&format!("/v1/bikes/{mtb}/log")).await.body;
    let entries = mtb_log["items"].as_array().unwrap();
    assert_eq!(
        summary(entries),
        [
            "mounted Wheel on MTB",
            "service Tyre",
            "unmounted Wheel on Gravel",
            "service Chain A",
            "mounted Chain A on MTB",
            "unmounted Chain A on Gravel",
            "measurement Chain A",
            // Same time: newest record first.
            "measurement Chain A",
            "service Chain A",
            "mounted Chain A on Gravel",
            "mounted Tyre on Wheel",
            "mounted Wheel on Gravel",
        ]
    );
    let bikes: Vec<&Value> = entries.iter().map(|e| &e["bike"]["name"]).collect();
    assert_eq!(
        bikes,
        [
            "MTB", "", "Gravel", "MTB", "MTB", "Gravel", "Gravel", "Gravel", "Gravel", "Gravel",
            "Gravel", "Gravel"
        ]
        .map(|b| if b.is_empty() { Value::Null } else { json!(b) })
        .iter()
        .collect::<Vec<_>>()
    );
    assert_eq!(entries[1]["bike"], Value::Null, "the tyre was in stock");
    assert_eq!(entries[6]["measurement"]["value"], 0.2);
    let (taken, wax) = (&entries[7]["measurement"], &entries[8]["service"]);
    assert_eq!(taken["value"], 0.1, "taken at the service");
    assert_eq!(taken["service_id"], wax["id"]);
    assert_eq!(wax["measurements"][0]["id"], taken["id"]);

    // Paging through gives the same entries.
    let mut paged = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let path = match &cursor {
            Some(c) => format!("/v1/bikes/{mtb}/log?limit=3&cursor={c}"),
            None => format!("/v1/bikes/{mtb}/log?limit=3"),
        };
        let page = client.get(&path).await.body;
        paged.extend(page["items"].as_array().unwrap().iter().cloned());
        match page["next_cursor"].as_str() {
            Some(c) => cursor = Some(c.to_owned()),
            None => break,
        }
    }
    assert_eq!(&paged, entries);

    let other = client.other_user("other@example.com").await;
    let hidden = other.get(&format!("/v1/bikes/{gravel}/log")).await;
    assert_eq!(hidden.status, StatusCode::NOT_FOUND);
    let not_a_bike = client.get(&format!("/v1/bikes/{chain_a}/log")).await;
    assert_eq!(not_a_bike.status, StatusCode::NOT_FOUND);
    let bad_cursor = client
        .get(&format!("/v1/bikes/{gravel}/log?cursor=zz"))
        .await;
    assert_eq!(bad_cursor.status, StatusCode::UNPROCESSABLE_ENTITY);
}
