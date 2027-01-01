//! Constraints of the catalog, maintenance, measurement and wear limit tables.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

use sqlx::PgPool;
use time::macros::datetime;
use uuid::Uuid;

async fn user(db: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO app_user (email) VALUES ($1) RETURNING id")
        .bind(email)
        .fetch_one(db)
        .await
        .unwrap()
}

async fn chain(db: &PgPool, user_id: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO component (user_id, type, name) VALUES ($1, 'chain', 'Chain') RETURNING id",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
    .unwrap()
}

async fn catalog_id(db: &PgPool, brand: &str, model: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM catalog_item WHERE brand = $1 AND model = $2")
        .bind(brand)
        .bind(model)
        .fetch_one(db)
        .await
        .unwrap()
}

fn assert_constraint(err: sqlx::Error, name: &str) {
    let db_err = err.as_database_error().expect("database error");
    assert_eq!(db_err.constraint(), Some(name), "{db_err}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn seed_contains_chains_and_lubricants(db: PgPool) {
    let counts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT type, count(*) FROM catalog_item WHERE verified GROUP BY type ORDER BY type",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    let get = |t: &str| counts.iter().find(|(k, _)| k == t).map_or(0, |(_, n)| *n);
    assert!(get("chain") >= 10, "{counts:?}");
    assert!(get("lubricant") >= 5, "{counts:?}");

    let speeds: String = sqlx::query_scalar(
        "SELECT i.standard FROM catalog_item ci
         JOIN catalog_item_interface i ON i.catalog_item_id = ci.id AND i.kind = 'chain_speed'
         WHERE ci.brand = 'Shimano' AND ci.model = 'CN-M8100'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(speeds, "12");

    let form: String = sqlx::query_scalar(
        "SELECT subtype FROM catalog_item WHERE brand = 'Cyclowax' AND model = 'Race Wax'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(form, "hot_wax");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn catalog_rejects_case_insensitive_duplicates(db: PgPool) {
    let err = sqlx::query(
        "INSERT INTO catalog_item (type, brand, model) VALUES ('chain', 'shimano', 'cn-m8100')",
    )
    .execute(&db)
    .await
    .unwrap_err();
    assert_constraint(err, "catalog_item_type_brand_model_key");

    // Same brand and model as a different type is fine.
    sqlx::query(
        "INSERT INTO catalog_item (type, brand, model) VALUES ('cassette', 'Shimano', 'CN-M8100')",
    )
    .execute(&db)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn catalog_type_must_exist_and_specs_be_an_object(db: PgPool) {
    let err =
        sqlx::query("INSERT INTO catalog_item (type, brand, model) VALUES ('frame_bag', 'X', 'Y')")
            .execute(&db)
            .await
            .unwrap_err();
    assert_constraint(err, "catalog_item_type_fkey");

    let err = sqlx::query(
        "INSERT INTO catalog_item (type, brand, model, specs) VALUES ('chain', 'X', 'Y', '[1]')",
    )
    .execute(&db)
    .await
    .unwrap_err();
    assert_constraint(err, "catalog_item_specs_check");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn user_suggestion_survives_user_deletion(db: PgPool) {
    let u = user(&db, "rider@example.com").await;
    sqlx::query("INSERT INTO catalog_brand (name) VALUES ('Homebrew')")
        .execute(&db)
        .await
        .unwrap();
    let item: Uuid = sqlx::query_scalar(
        "INSERT INTO catalog_item (type, brand, model, suggested_by)
         VALUES ('lubricant', 'Homebrew', 'Paraffin + PTFE', $1) RETURNING id",
    )
    .bind(u)
    .fetch_one(&db)
    .await
    .unwrap();

    sqlx::query("DELETE FROM app_user WHERE id = $1")
        .bind(u)
        .execute(&db)
        .await
        .unwrap();

    let suggested_by: Option<Uuid> =
        sqlx::query_scalar("SELECT suggested_by FROM catalog_item WHERE id = $1")
            .bind(item)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(suggested_by, None);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn component_links_to_catalog(db: PgPool) {
    let u = user(&db, "rider@example.com").await;
    let c = chain(&db, u).await;
    let model = catalog_id(&db, "KMC", "X12").await;

    sqlx::query("UPDATE component SET catalog_item_id = $2 WHERE id = $1")
        .bind(c)
        .bind(model)
        .execute(&db)
        .await
        .unwrap();

    let speeds: String = sqlx::query_scalar(
        "SELECT i.standard
         FROM component c JOIN catalog_item_interface i ON i.catalog_item_id = c.catalog_item_id
         WHERE c.id = $1 AND i.kind = 'chain_speed'",
    )
    .bind(c)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(speeds, "12");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn subtype_and_interface_must_be_known(db: PgPool) {
    let err = sqlx::query(
        "INSERT INTO catalog_item (type, subtype, brand, model) VALUES ('chain', 'cartridge', 'X', 'Y')",
    )
    .execute(&db)
    .await
    .unwrap_err();
    assert_constraint(err, "catalog_item_subtype_fkey");

    let bearing = catalog_id(&db, "Generic", "6902 cartridge bearing").await;
    let err = sqlx::query(
        "INSERT INTO catalog_item_interface (catalog_item_id, kind, standard)
         VALUES ($1, 'bearing_size', '9999')",
    )
    .bind(bearing)
    .execute(&db)
    .await
    .unwrap_err();
    assert_constraint(err, "catalog_item_interface_kind_standard_fkey");

    // The seed already gave it its own 6902.
    let err = sqlx::query(
        "INSERT INTO catalog_item_interface (catalog_item_id, kind, standard)
         VALUES ($1, 'bearing_size', '6902')",
    )
    .bind(bearing)
    .execute(&db)
    .await
    .unwrap_err();
    assert_constraint(err, "catalog_item_interface_key");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn mpn_is_unique_per_brand(db: PgPool) {
    sqlx::query("UPDATE catalog_item SET mpn = 'ICNM8100116Q' WHERE brand = 'Shimano' AND model = 'CN-M8100'")
        .execute(&db)
        .await
        .unwrap();
    let err = sqlx::query("UPDATE catalog_item SET mpn = 'icnm8100116q' WHERE brand = 'Shimano' AND model = 'CN-M9100'")
        .execute(&db)
        .await
        .unwrap_err();
    assert_constraint(err, "catalog_item_brand_mpn_key");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn generic_parts_have_their_interfaces(db: PgPool) {
    let missing: Vec<String> = sqlx::query_scalar(
        "SELECT ci.model FROM catalog_item ci
         WHERE ci.generic AND ci.type NOT IN ('pads', 'lubricant', 'sealant')
           AND ci.subtype IS DISTINCT FROM 'cup_and_cone'
           AND NOT EXISTS (SELECT 1 FROM catalog_item_interface i WHERE i.catalog_item_id = ci.id)",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert!(missing.is_empty(), "{missing:?}");

    // Every slot's interface kinds exist.
    let unknown: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT k FROM slot, unnest(interface_kinds) k
         WHERE k NOT IN (SELECT key FROM interface_kind)",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert!(unknown.is_empty(), "{unknown:?}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn service_events_record_product_and_cascade(db: PgPool) {
    let u = user(&db, "rider@example.com").await;
    let c = chain(&db, u).await;
    let wax = catalog_id(&db, "Silca", "Secret Chain Blend").await;

    for at in [
        datetime!(2027-03-01 18:00 UTC),
        datetime!(2027-03-20 18:00 UTC),
    ] {
        sqlx::query(
            "INSERT INTO service_event (component_id, performed_at, kind, product_id)
             VALUES ($1, $2, 'wax', $3)",
        )
        .bind(c)
        .bind(at)
        .bind(wax)
        .execute(&db)
        .await
        .unwrap();
    }

    let err = sqlx::query(
        "INSERT INTO service_event (component_id, performed_at, kind) VALUES ($1, now(), 'Wax it!')",
    )
    .bind(c)
    .execute(&db)
    .await
    .unwrap_err();
    assert_constraint(err, "service_event_kind_fkey");

    sqlx::query("DELETE FROM component WHERE id = $1")
        .bind(c)
        .execute(&db)
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM service_event")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn service_rule_needs_an_interval_and_is_unique_per_kind(db: PgPool) {
    let u = user(&db, "rider@example.com").await;
    let c = chain(&db, u).await;

    let err = sqlx::query("INSERT INTO service_rule (component_id, kind) VALUES ($1, 'wax')")
        .bind(c)
        .execute(&db)
        .await
        .unwrap_err();
    assert_constraint(err, "service_rule_has_interval");

    // Rewax every 500 km or 30 days, whichever comes first.
    let insert = "INSERT INTO service_rule (component_id, kind, interval_distance, interval_days)
                  VALUES ($1, 'wax', 500000, 30)";
    sqlx::query(insert).bind(c).execute(&db).await.unwrap();
    let err = sqlx::query(insert).bind(c).execute(&db).await.unwrap_err();
    assert_constraint(err, "service_rule_component_kind_key");

    let err = sqlx::query(
        "INSERT INTO service_rule (component_id, kind, interval_days) VALUES ($1, 'clean', 0)",
    )
    .bind(c)
    .execute(&db)
    .await
    .unwrap_err();
    assert_constraint(err, "service_rule_interval_days_check");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn measurements_keep_history(db: PgPool) {
    let u = user(&db, "rider@example.com").await;
    let c = chain(&db, u).await;

    for (at, value) in [
        (datetime!(2027-03-01 18:00 UTC), "0.10"),
        (datetime!(2027-03-20 18:00 UTC), "0.25"),
    ] {
        sqlx::query(
            "INSERT INTO measurement (component_id, measured_at, kind, value, tool)
             VALUES ($1, $2, 'chain_elongation', $3::numeric, 'reference_chain')",
        )
        .bind(c)
        .bind(at)
        .bind(value)
        .execute(&db)
        .await
        .unwrap();
    }

    let latest: String = sqlx::query_scalar(
        "SELECT value::text FROM measurement
         WHERE component_id = $1 AND kind = 'chain_elongation'
         ORDER BY measured_at DESC LIMIT 1",
    )
    .bind(c)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(latest, "0.25");

    let err = sqlx::query(
        "INSERT INTO measurement (component_id, measured_at, kind, value)
         VALUES ($1, now(), 'chain_elongation', -1)",
    )
    .bind(c)
    .execute(&db)
    .await
    .unwrap_err();
    assert_constraint(err, "measurement_value_check");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn wear_limit_rules(db: PgPool) {
    let u = user(&db, "rider@example.com").await;
    let c = chain(&db, u).await;

    let insert = |kind: &'static str, threshold: &'static str| {
        sqlx::query(
            "INSERT INTO component_wear_limit (component_id, kind, source, threshold, set_at)
             VALUES ($1, $2, 'own', $3::numeric, now())",
        )
        .bind(c)
        .bind(kind)
        .bind(threshold)
    };

    insert("chain_elongation", "0.5")
        .execute(&db)
        .await
        .unwrap();

    // One own limit per measurement kind.
    let err = insert("chain_elongation", "0.75")
        .execute(&db)
        .await
        .unwrap_err();
    assert_constraint(err, "component_wear_limit_pkey");

    let err = insert("distance", "1").execute(&db).await.unwrap_err();
    assert_constraint(err, "component_wear_limit_kind_fkey");

    let err = insert("tread_depth", "0").execute(&db).await.unwrap_err();
    assert_constraint(err, "component_wear_limit_threshold_check");

    // Another source needs no value of the user's own; their own does.
    let update = |set: &'static str| {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE component_wear_limit SET {set}"
        )))
    };
    let err = update("threshold = NULL, set_at = NULL")
        .execute(&db)
        .await
        .unwrap_err();
    assert_constraint(err, "component_wear_limit_own_check");
    let err = update("source = 'dealer'").execute(&db).await.unwrap_err();
    assert_constraint(err, "component_wear_limit_source_check");
    let err = update("set_at = NULL").execute(&db).await.unwrap_err();
    assert_constraint(err, "component_wear_limit_set_at_check");
    update("source = 'partcycle', threshold = NULL, set_at = NULL")
        .execute(&db)
        .await
        .unwrap();
}

/// Enums in code whose keys a table mirrors for foreign keys.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn kind_tables_match_the_code(db: PgPool) {
    async fn keys(db: &PgPool, table: &str) -> Vec<String> {
        let mut keys: Vec<String> =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT key FROM {table}")))
                .fetch_all(db)
                .await
                .unwrap();
        keys.sort_unstable();
        keys
    }
    fn sorted(mut keys: Vec<&str>) -> Vec<&str> {
        keys.sort_unstable();
        keys
    }
    assert_eq!(
        keys(&db, "service_kind").await,
        sorted(
            domain::service::ServiceKind::ALL
                .map(domain::service::ServiceKind::as_str)
                .to_vec()
        )
    );
    assert_eq!(
        keys(&db, "measurement_kind").await,
        sorted(
            domain::measurement::MeasurementKind::ALL
                .map(domain::measurement::MeasurementKind::as_str)
                .to_vec()
        )
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn components_are_only_linked_within_one_account(db: PgPool) {
    let alice = user(&db, "alice@example.com").await;
    let bob = user(&db, "bob@example.com").await;
    let mine = chain(&db, alice).await;
    let theirs = chain(&db, bob).await;

    for (child, parent, constraint) in [
        (theirs, mine, "mount_child_fkey"),
        (mine, theirs, "mount_parent_fkey"),
    ] {
        let err = sqlx::query(
            "INSERT INTO mount (user_id, child_id, parent_id, slot, mounted_at)
             VALUES ($1, $2, $3, 'chain', now())",
        )
        .bind(alice)
        .bind(child)
        .bind(parent)
        .execute(&db)
        .await
        .unwrap_err();
        assert_constraint(err, constraint);
    }

    let err = sqlx::query("UPDATE app_user SET default_bike_id = $2 WHERE id = $1")
        .bind(alice)
        .bind(theirs)
        .execute(&db)
        .await
        .unwrap_err();
    assert_constraint(err, "app_user_default_bike_fkey");

    let err = sqlx::query(
        "INSERT INTO gear_mapping (user_id, source, gear_id, bike_id)
         VALUES ($1, 'strava', 'b1', $2)",
    )
    .bind(alice)
    .bind(theirs)
    .execute(&db)
    .await
    .unwrap_err();
    assert_constraint(err, "gear_mapping_bike_fkey");

    // Deleting an account still takes everything along.
    sqlx::query("DELETE FROM app_user WHERE id = $1")
        .bind(bob)
        .execute(&db)
        .await
        .unwrap();
}
