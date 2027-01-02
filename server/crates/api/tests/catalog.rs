//! The parts catalog through the HTTP API.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use axum::http::StatusCode;
use common::Client;
use domain::{
    measurement::MeasurementKind,
    part::{ComponentType, InterfaceKind},
};
use serde_json::{Value, json};
use sqlx::PgPool;

fn models(page: &Value) -> Vec<String> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            format!(
                "{} {}",
                i["brand"].as_str().unwrap(),
                i["model"].as_str().unwrap()
            )
        })
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn finds_generic_bearing_by_size(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;

    let page = client.get("/v1/catalog/items?type=bearing&q=6902").await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(models(&page.body), ["Generic 6902 cartridge bearing"]);
    let bearing = &page.body["items"][0];
    assert_eq!(bearing["generic"], true);
    assert_eq!(bearing["verified"], true);
    assert_eq!(bearing["subtype"], "cartridge");
    assert_eq!(
        bearing["specs"],
        json!({"bore_mm": 15, "outer_mm": 28, "width_mm": 7})
    );
    assert_eq!(
        bearing["interfaces"],
        json!([{"slot": null, "kind": "bearing_size", "standard": "6902"}])
    );

    // The same through the interface filter and by id.
    let by_interface = client
        .get("/v1/catalog/items?interface=bearing_size:6902")
        .await;
    assert_eq!(
        models(&by_interface.body),
        ["Generic 6902 cartridge bearing"]
    );
    let one = client
        .get(&format!(
            "/v1/catalog/items/{}",
            bearing["id"].as_str().unwrap()
        ))
        .await;
    assert_eq!(one.status, StatusCode::OK);
    assert_eq!(&one.body, bearing);

    let cup_and_cone = client
        .get("/v1/catalog/items?type=bearing&subtype=cup_and_cone")
        .await;
    assert_eq!(cup_and_cone.body["items"].as_array().unwrap().len(), 2);
    let unknown = client.get("/v1/catalog/items?subtype=square").await;
    assert_eq!(unknown.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unknown.code(), "invalid_query");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn search_is_literal_and_case_insensitive(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let page = client.get("/v1/catalog/items?q=kmc%20x1").await;
    assert_eq!(
        models(&page.body),
        ["KMC X10", "KMC X11", "KMC X11EL", "KMC X11SL", "KMC X12"]
    );
    // A wildcard is just a character.
    let none = client.get("/v1/catalog/items?q=%25").await;
    assert_eq!(models(&none.body), Vec::<String>::new());
    let chain = &page.body["items"][4];
    assert_eq!(
        chain["interfaces"],
        json!([{"slot": null, "kind": "chain_speed", "standard": "12"}])
    );
    assert_eq!(chain["specs"], json!({}));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn chains_carry_speeds_and_the_makers_wear_limit(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let page = client
        .get("/v1/catalog/items?type=chain&interface=chain_speed:13")
        .await;
    assert_eq!(
        models(&page.body),
        [
            "Campagnolo Ekar C13",
            "Campagnolo Record 13",
            "Generic 13-speed chain",
            "KMC XFLAT",
            "SRAM Force E1 Flattop",
            "SRAM Red E1 Flattop",
            "SRAM Rival E1 Flattop",
        ]
    );
    let items = page.body["items"].as_array().unwrap();
    assert_eq!(items[0]["wear_limits"], json!([]));
    assert_eq!(items[5]["wear_limits"][0]["kind"], "chain_elongation");
    assert_eq!(items[5]["wear_limits"][0]["threshold"], 0.8);

    // SRAM gives its value for Eagle and Flattop, not for 11-speed.
    let without: Vec<String> = sqlx::query_scalar(
        "SELECT ci.model FROM catalog_item ci
         WHERE ci.type = 'chain' AND ci.brand = 'SRAM' AND NOT EXISTS (
            SELECT 1 FROM catalog_item_wear_limit l WHERE l.catalog_item_id = ci.id)
         ORDER BY ci.model",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(without, ["PC-1110", "PC-1130", "PC-1170", "PC-X1"]);

    // Every chain names its speed, every limit fits its entry's type.
    let without_speed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM catalog_item ci
         WHERE ci.type = 'chain' AND NOT EXISTS (
            SELECT 1 FROM catalog_item_interface i
            WHERE i.catalog_item_id = ci.id AND i.slot IS NULL AND i.kind = 'chain_speed')",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(without_speed, 0);
    let limits: Vec<(MeasurementKind, ComponentType)> = sqlx::query_as(
        "SELECT DISTINCT l.kind, t.component_type
         FROM catalog_item_wear_limit l
         JOIN catalog_item ci ON ci.id = l.catalog_item_id
         JOIN catalog_type t ON t.key = ci.type",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    for (kind, component_type) in limits {
        assert_eq!(kind.component_type(), component_type);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn sealants_have_their_makers_interval(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let page = client
        .get("/v1/catalog/items?type=sealant&limit=200")
        .await
        .body;
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.iter().filter(|i| i["generic"] == true).count(), 1);

    let days = |name: &str| {
        let at = models(&page).iter().position(|m| m == name).unwrap();
        let intervals = items[at]["service_intervals"].as_array().unwrap();
        assert!(intervals.iter().all(|i| i["template"] == "tire_sealant"));
        intervals.first().map(|i| i["interval_days"].clone())
    };
    assert_eq!(days("Silca Ultimate Tubeless Sealant"), Some(json!(180)));
    assert_eq!(days("Orange Seal Regular"), Some(json!(30)));
    assert_eq!(days("Vittoria Universal Tubeless Tire Sealant"), None);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn tires_have_a_category(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let page = client
        .get("/v1/catalog/items?type=tire&category=gravel&q=g-one")
        .await;
    assert_eq!(
        models(&page.body),
        [
            "Schwalbe G-One Allround",
            "Schwalbe G-One Comp",
            "Schwalbe G-One Comp Plus",
            "Schwalbe G-One Overland",
            "Schwalbe G-One Overland 365",
            "Schwalbe G-One R",
            "Schwalbe G-One RS",
            "Schwalbe G-One RX",
            "Schwalbe G-One Speed",
        ]
    );
    assert_eq!(page.body["items"][0]["category"], "gravel");
    assert_eq!(page.body["items"][0]["subtype"], "tubeless");
    assert_eq!(page.body["items"][1]["subtype"], "clincher");

    // Those of a maker all have one and say whether they work without a tube.
    // So do brakes; other parts and generic entries have no category.
    let wrong: Vec<String> = sqlx::query_scalar(
        "SELECT type || ' ' || model FROM catalog_item
         WHERE (type IN ('tire', 'brake') AND NOT generic) <> (category IS NOT NULL)
            OR (type = 'tire' AND category IS NOT NULL AND subtype IS NULL)",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(wrong, Vec::<String>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn brakes_rotors_and_freehubs_have_their_makers_values(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    for (query, field, value, expected) in [
        (
            "type=brake&category=road&q=SRAM%20Force",
            "service_intervals",
            "interval_days",
            Some(json!(365)),
        ),
        (
            "type=brake&q=Magura%20MT7",
            "service_intervals",
            "interval_days",
            None,
        ),
        (
            "type=rotor&interface=rotor_mount:center_lock&q=HS2",
            "wear_limits",
            "threshold",
            Some(json!(1.7)),
        ),
        (
            "type=brake&category=mtb&q=Level%20Bronze",
            "service_intervals",
            "interval_days",
            Some(json!(365)),
        ),
        (
            "type=rotor&subtype=two_piece&interface=rotor_mount:center_lock&q=Shark%20Road",
            "wear_limits",
            "threshold",
            Some(json!(1.3)),
        ),
        ("type=rotor&q=RT-CL900", "wear_limits", "threshold", None),
        (
            "type=freehub&subtype=ratchet&interface=freehub_body:xdr&q=EXP",
            "service_intervals",
            "interval_days",
            Some(json!(365)),
        ),
        // Found by the part number, too.
        (
            "type=pads&subtype=organic&q=BP-L05A-RF",
            "wear_limits",
            "threshold",
            None,
        ),
    ] {
        let page = client.get(&format!("/v1/catalog/items?{query}")).await.body;
        let items = page["items"].as_array().unwrap();
        assert_eq!(items.len(), 1, "{query}");
        let found = items[0][field].as_array().unwrap();
        assert_eq!(found.first().map(|v| v[value].clone()), expected, "{query}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn pages_through_entries_in_order(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let mut seen = Vec::new();
    let mut path = "/v1/catalog/items?generic=true&type=rotor&limit=3".to_owned();
    loop {
        let page = client.get(&path).await;
        assert_eq!(page.status, StatusCode::OK);
        seen.extend(models(&page.body));
        match page.body["next_cursor"].as_str() {
            Some(c) => {
                path = format!("/v1/catalog/items?generic=true&type=rotor&limit=3&cursor={c}");
            }
            None => break,
        }
    }
    assert_eq!(seen.len(), 8);
    let mut sorted = seen.clone();
    sorted.sort_by_key(|m| m.to_lowercase());
    assert_eq!(seen, sorted);

    for query in [
        "interface=nocolon",
        "interface=nope:1",
        "cursor=zz",
        "generic=maybe",
        "category=gravity",
    ] {
        let reply = client.get(&format!("/v1/catalog/items?{query}")).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hides_other_users_suggestions(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let other = client.other_user("other@example.com").await;
    sqlx::query("INSERT INTO catalog_brand (name) VALUES ('Homebrew')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO catalog_item (type, brand, model, suggested_by)
         SELECT 'lubricant', 'Homebrew', 'Paraffin', id FROM app_user WHERE email = 'rider@example.com'",
    )
    .execute(&db)
    .await
    .unwrap();

    let mine = client.get("/v1/catalog/items?q=homebrew").await;
    assert_eq!(models(&mine.body), ["Homebrew Paraffin"]);
    assert_eq!(mine.body["items"][0]["verified"], false);
    let id = mine.body["items"][0]["id"].as_str().unwrap().to_owned();
    let theirs = other.get("/v1/catalog/items?q=homebrew").await;
    assert_eq!(models(&theirs.body), Vec::<String>::new());
    let reply = other.get(&format!("/v1/catalog/items/{id}")).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn lists_types_and_interface_kinds(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let types = client.get("/v1/catalog/types").await.body;
    let bearing = types["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "bearing")
        .unwrap();
    assert_eq!(bearing["component_type"], "bearing");
    assert_eq!(
        bearing["subtypes"],
        json!(["cartridge", "angular_contact", "cup_and_cone"])
    );

    let kinds = client.get("/v1/catalog/interface-kinds").await.body;
    assert_eq!(kinds["items"][0]["key"], "bearing_size");
    let axle = kinds["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["key"] == "axle")
        .unwrap();
    assert!(
        axle["standards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["key"] == "12x142" && s["label"] == "12 × 142 mm thru axle")
    );

    let component_types = client.get("/v1/component-types").await.body;
    let rear = component_types["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "rear_wheel")
        .unwrap();
    let cassette = rear["slots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "cassette")
        .unwrap();
    assert_eq!(cassette["interface_kinds"], json!(["freehub_body"]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn interface_kinds_in_code_match_the_database(db: PgPool) {
    let in_db: Vec<String> = sqlx::query_scalar("SELECT key FROM interface_kind ORDER BY position")
        .fetch_all(&db)
        .await
        .unwrap();
    let in_code: Vec<&str> = InterfaceKind::ALL.iter().map(|k| k.as_str()).collect();
    assert_eq!(in_db, in_code);
}
