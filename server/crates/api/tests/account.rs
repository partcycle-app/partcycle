//! Taking all data along and deleting the account.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read},
};

use axum::http::{StatusCode, header};
use common::{Client, intervals::FakeIntervals};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

/// Where the export has the data of each table. A new table with data of
/// users belongs here, in `account/export.rs` and in [`fill`].
const EXPORTED: &[(&str, &[&str])] = &[
    ("app_user", &["account"]),
    ("component", &["bikes", "parts"]),
    ("bike_profile", &["bikes"]),
    ("mount", &["mounts"]),
    ("activity", &["rides"]),
    ("activity_conflict", &["ride_conflicts"]),
    ("service_event", &["services"]),
    ("measurement", &["measurements"]),
    ("component_wear_limit", &["wear_limits"]),
    ("service_rule", &["service_rules"]),
    ("service_rule_deferral", &["service_deferrals"]),
    ("dry_note", &["dry_notes"]),
    ("notification", &["notifications"]),
    ("notification_delivery", &["notification_deliveries"]),
    ("notification_channel_setting", &["notification_settings"]),
    ("notification_kind_setting", &["notification_settings"]),
    ("integration", &["integrations"]),
    ("gear_mapping", &["gear_mappings"]),
    ("integration_withheld", &["withheld_rides"]),
    ("integration_dismissed", &["dismissed_rides"]),
    ("session", &["sessions"]),
];

/// Tables that are not exported: they hold what is only needed for a moment.
const TEMPORARY: &[&str] = &["integration_authorization", "strava_import", "login_code"];

/// Columns that are not exported under their name.
const LEFT_OUT: &[(&str, &str)] = &[
    // Secrets.
    ("integration", "secret"),
    ("notification_delivery", "link_token_hash"),
    ("session", "token_hash"),
    // Under another name.
    ("bike_profile", "component_id"),
    ("measurement", "service_event_id"),
    ("mount", "child_id"),
];

/// The tables with data of users: all that refer to `app_user`, directly or
/// through others, and the login codes. The catalog is everybody's.
async fn user_tables(db: &PgPool) -> BTreeSet<String> {
    let tables: Vec<String> = sqlx::query_scalar(
        "WITH RECURSIVE users (tbl) AS (
             SELECT 'app_user'::regclass::oid
           UNION
             SELECT f.conrelid FROM pg_constraint f JOIN users ON users.tbl = f.confrelid
             WHERE f.contype = 'f' AND f.conrelid <> 'catalog_item'::regclass
         )
         SELECT tbl::regclass::text FROM users UNION SELECT 'login_code'",
    )
    .fetch_all(db)
    .await
    .unwrap();
    tables.into_iter().collect()
}

async fn row_counts(db: &PgPool) -> BTreeMap<String, i64> {
    let mut counts = BTreeMap::new();
    for table in user_tables(db).await {
        let sql = AssertSqlSafe(format!("SELECT count(*) FROM {table}"));
        let count = sqlx::query_scalar(sql).fetch_one(db).await.unwrap();
        counts.insert(table, count);
    }
    counts
}

/// Puts at least one row of the user into every table.
async fn fill(db: &PgPool, client: &Client) -> Uuid {
    let me = client.get("/v1/users/me").await.body;
    let user: Uuid = me["id"].as_str().unwrap().parse().unwrap();
    let bike = client
        .create(
            "/v1/bikes",
            json!({ "name": "Größe, \"L\"", "bike_type": "gravel", "is_default": true,
                    "initial_distance": 1000 }),
        )
        .await;
    let chain = client
        .create(
            "/v1/components",
            json!({ "name": "Chain", "type": "chain", "mount":
                { "parent_id": bike["id"], "slot": "chain", "mounted_at": "2026-12-01T00:00:00Z" } }),
        )
        .await;
    let (bike, chain) = (bike["id"].as_str().unwrap(), chain["id"].as_str().unwrap());
    let ride = "'2026-12-02 10:00Z', '2026-12-02 11:00Z', 3000, 25000";
    for insert in [
        format!(
            "activity (user_id, bike_id, type, started_at, ended_at, moving_time, distance, source)
             SELECT '{user}', '{bike}', counted_activity_types[1], {ride}, 'manual'
             FROM component_type WHERE key = 'chain'"
        ),
        format!(
            "activity_conflict (user_id, bike_id, type, started_at, ended_at, moving_time,
                                distance, source, external_id)
             SELECT '{user}', '{bike}', counted_activity_types[1], {ride}, 'intervals', 'c1'
             FROM component_type WHERE key = 'chain'"
        ),
        format!(
            "service_event (component_id, kind, performed_at)
             VALUES ('{chain}', 'wax', '2026-12-03Z')"
        ),
        format!(
            "measurement (component_id, kind, value, measured_at)
             VALUES ('{chain}', 'chain_elongation', 0.25, '2026-12-03Z')"
        ),
        format!(
            "component_wear_limit (component_id, kind, source, threshold, set_at)
             VALUES ('{chain}', 'chain_elongation', 'own', 0.5, '2026-12-03Z')"
        ),
        format!(
            "service_rule (component_id, kind, interval_distance, own_interval_distance,
                           interval_source, starts_at)
             VALUES ('{chain}', 'wax', 300000, 300000, 'own', '2026-12-01Z')"
        ),
        format!(
            "service_rule_deferral (component_id, kind, inspected_at, extend_distance,
                                    interval_distance, used_distance, used_moving_time)
             VALUES ('{chain}', 'wax', '2026-12-04Z', 50000, 300000, 310000, 40000)"
        ),
        format!(
            "dry_note (component_id, kind, noted_at, used_distance, used_moving_time)
             VALUES ('{chain}', 'wax', '2026-12-04Z', 310000, 40000)"
        ),
        format!(
            "notification (id, user_id, kind, content)
             VALUES ('{chain}', '{user}', 'part_worn', '{{\"kind\": \"part_worn\", \"items\": []}}')"
        ),
        format!(
            "notification_delivery (notification_id, channel, link_token_hash)
             VALUES ('{chain}', 'email', sha256('{chain}'))"
        ),
        format!("notification_channel_setting VALUES ('{user}', 'email', true)"),
        format!("notification_kind_setting VALUES ('{user}', 'part_worn', 'email', false)"),
        format!(
            "integration (user_id, provider, account_id, method, secret)
             VALUES ('{user}', 'intervals', '{user}', 'api_key', 'secret-key')"
        ),
        format!("gear_mapping VALUES ('{user}', 'intervals', 'b1', '{bike}')"),
        format!(
            "integration_withheld (user_id, provider, external_id)
             VALUES ('{user}', 'intervals', 'w1')"
        ),
        format!(
            "integration_dismissed (user_id, provider, external_id)
             VALUES ('{user}', 'intervals', 'd1')"
        ),
        format!(
            "integration_authorization (state, user_id, provider, code_verifier)
             VALUES ('{user}', '{user}', 'intervals', 'v')"
        ),
        format!("strava_import (user_id) VALUES ('{user}')"),
    ] {
        sqlx::query(AssertSqlSafe(format!("INSERT INTO {insert}")))
            .execute(db)
            .await
            .unwrap_or_else(|err| panic!("{insert}: {err}"));
    }
    user
}

/// The files in an export.
async fn export(client: &Client) -> BTreeMap<String, String> {
    let (headers, zip) = client.download("/v1/users/me/export").await;
    assert_eq!(headers[header::CONTENT_TYPE], "application/zip");
    let disposition = headers[header::CONTENT_DISPOSITION].to_str().unwrap();
    assert!(
        disposition.starts_with("attachment; filename=\"partcycle-export-20"),
        "{disposition}"
    );
    let mut zip = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut file = zip.by_index(i).unwrap();
            let mut text = String::new();
            file.read_to_string(&mut text).unwrap();
            (file.name().unwrap().into_owned(), text)
        })
        .collect()
}

fn json_of(files: &BTreeMap<String, String>) -> Value {
    serde_json::from_str(&files["partcycle.json"]).unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn exports_every_table(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    fill(&db, &client).await;
    let files = export(&client).await;
    let data = json_of(&files);

    let known: BTreeSet<String> = EXPORTED
        .iter()
        .map(|(table, _)| *table)
        .chain(TEMPORARY.iter().copied())
        .map(str::to_owned)
        .collect();
    assert_eq!(user_tables(&db).await, known);

    for (table, names) in EXPORTED {
        let columns: Vec<String> = sqlx::query_scalar(
            "SELECT attname::text FROM pg_attribute
             WHERE attrelid = $1::text::regclass AND attnum > 0 AND NOT attisdropped",
        )
        .bind(table)
        .fetch_all(&db)
        .await
        .unwrap();
        for name in *names {
            let rows = data[name].as_array().unwrap();
            assert!(!rows.is_empty(), "{name}");
            let csv = files[&format!("csv/{name}.csv")]
                .strip_prefix('\u{feff}')
                .unwrap();
            let header: Vec<&str> = csv.lines().next().unwrap().split(',').collect();
            for column in &columns {
                let expected = column != "user_id"
                    // A bike and a part: told apart by the file.
                    && !(*name == "bikes" && column == "type")
                    && !LEFT_OUT.contains(&(*table, column.as_str()));
                assert_eq!(
                    header.contains(&column.as_str()),
                    expected,
                    "{name}.{column}"
                );
                assert_eq!(rows[0].get(column).is_some(), expected, "{name}.{column}");
            }
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn exports_only_the_users_own_data_without_secrets(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    fill(&db, &client).await;
    let other = client.other_user("other@example.com").await;

    let data = json_of(&export(&other).await);
    for (name, rows) in data.as_object().unwrap() {
        let own = usize::from(matches!(name.as_str(), "account" | "sessions"));
        if let Some(rows) = rows.as_array() {
            assert_eq!(rows.len(), own, "{name}");
        }
    }

    let files = export(&client).await;
    let data = json_of(&files);
    assert_eq!(data["format"], 1);
    assert_eq!(data["account"][0]["email"], "rider@example.com");
    // What the bike and the chain have ridden, as in the app.
    assert_eq!(data["bikes"][0]["name"], "Größe, \"L\"");
    assert_eq!(data["bikes"][0]["distance"], 26_000);
    assert_eq!(data["parts"][0]["distance"], 25_000);
    assert_eq!(data["rides"][0]["started_at"], "2026-12-02T10:00:00+00:00");
    assert_eq!(data["measurements"][0]["value"], 0.25);
    assert!(files["csv/bikes.csv"].contains("\"Größe, \"\"L\"\"\""));

    for (name, text) in &files {
        assert!(!text.contains("secret-key"), "{name}");
        assert!(!text.contains(&hex::encode("secret-key")), "{name}");
        assert!(!text.contains("other@example.com"), "{name}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deletes_everything_of_the_user_and_nothing_else(db: PgPool) {
    let other = Client::logged_in(db.clone(), "other@example.com").await;
    fill(&db, &other).await;
    let before = row_counts(&db).await;

    let client = other.other_user("rider@example.com").await;
    let old_id = fill(&db, &client).await;
    for (table, count) in row_counts(&db).await {
        assert!(count > before[&table], "fill() leaves out {table}");
    }

    let reply = client.delete("/v1/users/me").await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(row_counts(&db).await, before);

    // Signed out everywhere; the others stay.
    for path in ["/v1/users/me", "/v1/users/me/export"] {
        assert_eq!(client.get(path).await.status, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(other.get("/v1/users/me").await.status, StatusCode::OK);

    // The address can sign up again and starts from nothing.
    let again = client.other_user("rider@example.com").await;
    let me = again.get("/v1/users/me").await.body;
    assert_ne!(me["id"], old_id.to_string());
    assert_eq!(again.get("/v1/bikes").await.body["items"], json!([]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_removes_an_export_that_waits(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    // Nobody works the jobs, so the file stays where it was put.
    client.migrate_jobs().await;
    let parts = [("file", Some("export.zip"), b"PK".as_slice())];
    let reply = client.upload("/v1/strava-imports", &parts).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED, "{:?}", reply.body);
    assert_eq!(client.spooled_files(), 1);

    let reply = client.delete("/v1/users/me").await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(client.spooled_files(), 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_gives_back_the_access_to_linked_accounts(db: PgPool) {
    let fake = FakeIntervals::start().await;
    fake.add_athlete("i100", "Markus", "unused");
    let mut client = Client::with_integrations(db, fake.config());
    client.login("rider@example.com").await;
    let started = client
        .create("/v1/integrations/intervals/authorizations", json!({}))
        .await;
    fake.grant(
        started["authorize_url"].as_str().unwrap(),
        "code",
        "i100",
        "tok-1",
    );
    let link = json!({ "method": "oauth", "state": started["state"], "code": "code" });
    let linked = client.put("/v1/integrations/intervals", link).await;
    assert_eq!(linked.status, StatusCode::OK, "{:?}", linked.body);

    let reply = client.delete("/v1/users/me").await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(fake.data.lock().unwrap().disconnected, ["tok-1"]);
}
