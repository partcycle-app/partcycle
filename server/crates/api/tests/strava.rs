//! Importing a Strava bulk export: upload, review the bikes, apply.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use std::{
    io::{Cursor, Write},
    time::Duration,
};

use axum::http::StatusCode;
use common::{
    Client,
    fit::{self, Ride},
    s3::FakeS3,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use zip::{ZipWriter, write::SimpleFileOptions};

const HEADER: &str = "Activity ID,Activity Date,Activity Name,Activity Type,Activity Description,Elapsed Time,Distance,Max Heart Rate,Relative Effort,Commute,Activity Private Note,Activity Gear,Filename,Athlete Weight,Bike Weight,Elapsed Time,Moving Time,Distance,Max Speed,Average Speed,Elevation Gain,Elevation Loss,Bike,Gear";

/// (id, date, type, gear, file, moving time, metres, elevation)
type Row<'a> = (u64, &'a str, &'a str, &'a str, &'a str, u32, f64, f64);

fn activities_csv(rows: &[Row<'_>]) -> String {
    let mut csv = format!("{HEADER}\n");
    for (id, date, kind, gear, file, moving, metres, elevation) in rows {
        let gear_id = match *gear {
            "Synapse" => "10734313.0",
            "Old MTB" => "4000.0",
            _ => "",
        };
        csv.push_str(&format!(
            "{id},\"{date}\",Ride {id},{kind},,{moving},{km:.2},,,false,,{gear},{file},,,{moving}.0,{moving}.0,{metres},,,{elevation},,{gear_id},\n",
            km = metres / 1000.0,
        ));
    }
    csv
}

const BIKES_CSV: &str = "Bike Name,Bike Brand,Bike Model,Bike Default Sport Types\nSynapse,Cannondale,Synapse Carbon,\nOld MTB,Cube,AMS 100,\nNever ridden,,,\n";

fn export_zip(activities: &str, extra: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default();
    // Re-zipped exports often sit in a folder.
    for (name, content) in [
        ("export_123/activities.csv", activities.as_bytes().to_vec()),
        ("export_123/bikes.csv", BIKES_CSV.as_bytes().to_vec()),
        ("export_123/profile.csv", b"x".to_vec()),
    ]
    .into_iter()
    .chain(extra.iter().map(|(n, c)| (*n, c.clone())))
    {
        zip.start_file(name, opts).unwrap();
        zip.write_all(&content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn standard_export() -> Vec<u8> {
    let fit = fit::encode(&[Ride {
        start: 1_725_177_600 + 5, // 2024-09-01T08:00:05Z, file is more precise
        ..Ride::default()
    }]);
    let rows: [Row<'_>; 5] = [
        (
            101,
            "Sep 1, 2024, 8:00:00 AM",
            "Gravel Ride",
            "Synapse",
            "activities/101.fit.gz",
            5400,
            42000.0,
            650.0,
        ),
        (
            102,
            "Sep 3, 2024, 6:00:00 PM",
            "Ride",
            "Synapse",
            "",
            3600,
            30000.0,
            300.0,
        ),
        (
            103,
            "Mar 2, 2019, 9:00:00 AM",
            "Mountain Bike Ride",
            "Old MTB",
            "",
            7200,
            25000.0,
            900.0,
        ),
        (
            104,
            "Sep 4, 2024, 7:00:00 AM",
            "Run",
            "",
            "",
            1800,
            5000.0,
            20.0,
        ),
        (
            105,
            "Sep 5, 2024, 7:00:00 AM",
            "Ride",
            "",
            "",
            1200,
            8000.0,
            50.0,
        ),
    ];
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&fit).unwrap();
    export_zip(
        &activities_csv(&rows),
        &[("export_123/activities/101.fit.gz", gz.finish().unwrap())],
    )
}

async fn upload(client: &Client, zip: &[u8]) -> Value {
    client.start_jobs().await;
    let reply = client
        .upload("/v1/strava-imports", &[("file", Some("export.zip"), zip)])
        .await;
    assert_eq!(reply.status, StatusCode::ACCEPTED, "{:?}", reply.body);
    let id = reply.body["id"].as_str().unwrap().to_owned();
    for _ in 0..400 {
        let import = client.get(&format!("/v1/strava-imports/{id}")).await.body;
        if import["status"] != "processing" {
            // The job removes the spooled file right after the final status.
            for _ in 0..40 {
                if client.spooled_files() == 0 {
                    return import;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            panic!("spooled export left behind");
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("import {id} did not finish");
}

fn bike<'a>(import: &'a Value, key: &str) -> &'a Value {
    import["summary"]["bikes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["key"] == key)
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn creates_bikes_from_the_export(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let import = upload(&client, &standard_export()).await;
    assert_eq!(import["status"], "ready", "{import}");
    // The user hears of it (stored; email only if they turned it on).
    let finished: Value =
        sqlx::query_scalar("SELECT content FROM notification WHERE kind = 'import_finished'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(
        finished,
        json!({"kind": "import_finished", "import_id": import["id"], "source": "strava_export",
               "outcome": {"status": "ready", "bikes": import["summary"]["bikes"].as_array().unwrap().len(), "rides": 4}})
    );
    let summary = &import["summary"];
    assert_eq!(summary["rides"], 4);
    assert_eq!(summary["not_rides"], 1);
    assert_eq!(summary["without_gear"], 1);
    assert_eq!(summary["already_imported"], 0);
    let synapse = bike(&import, "Synapse");
    assert_eq!(synapse["brand"], "Cannondale");
    assert_eq!(synapse["strava_gear_id"], "10734313");
    assert_eq!(synapse["rides"], 2);
    assert_eq!(synapse["distance"], 72_000);
    assert_eq!(synapse["last_ride_at"], "2024-09-03T18:00:00Z");
    assert_eq!(synapse["suggested_bike_id"], Value::Null);
    assert_eq!(bike(&import, "Never ridden")["rides"], 0);

    let id = import["id"].as_str().unwrap();
    let applied = client
        .post(
            &format!("/v1/strava-imports/{id}/apply"),
            json!({ "bikes": [
                { "key": "Synapse", "action": "create", "bike_type": "road" },
                { "key": "Old MTB", "action": "create", "retired": true },
            ]}),
        )
        .await;
    assert_eq!(applied.status, StatusCode::OK, "{:?}", applied.body);
    assert_eq!(applied.body["created"], 4);
    assert_eq!(applied.body["duplicates"], 0);

    let bikes = client.get("/v1/bikes?status=all").await.body;
    let by_name = |name: &str| {
        bikes["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["name"] == name)
            .unwrap()
            .clone()
    };
    let synapse = by_name("Synapse");
    assert_eq!(synapse["model"], "Synapse Carbon");
    assert_eq!(synapse["bike_type"], "road");
    assert_eq!(synapse["is_default"], true);
    assert_eq!(synapse["usage"]["distance"], 72_000);
    let mtb = by_name("Old MTB");
    assert_eq!(mtb["bike_type"], Value::Null);
    assert_eq!(mtb["is_default"], false);
    // Retired right after its last ride (start + elapsed time + 1 s).
    assert_eq!(mtb["retired_at"], "2019-03-02T11:00:01Z");
    assert_eq!(mtb["usage"]["distance"], 25_000);

    // The ride with an original file got its start point and exact time.
    let rides = client
        .get(&format!(
            "/v1/activities?bike_id={}",
            synapse["id"].as_str().unwrap()
        ))
        .await
        .body;
    let gravel = &rides["items"][1];
    assert_eq!(gravel["type"], "gravel_ride");
    assert_eq!(gravel["source"], "strava");
    assert_eq!(gravel["external_id"], "101");
    assert_eq!(gravel["started_at"], "2024-09-01T08:00:05Z");
    assert!(gravel["start"]["lat"].is_number());
    assert_eq!(gravel["distance"], 42_000);
    assert_eq!(rides["items"][0]["start"], Value::Null);

    let unassigned = client.get("/v1/activities?unassigned=true").await.body;
    assert_eq!(unassigned["items"].as_array().unwrap().len(), 1);

    // Applied imports are gone.
    let again = client.get(&format!("/v1/strava-imports/{id}")).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
}

/// What the web app does in the browser: reading the ZIP with the same code
/// and sending the result.
fn parsed(zip: &[u8]) -> Value {
    let export = import::strava::read_archive(
        || Ok(Cursor::new(zip.to_vec())),
        &import::strava::Progress::default(),
    )
    .unwrap();
    serde_json::to_value(export).unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn takes_exports_the_client_has_read(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let uploaded = upload(&client, &standard_export()).await;
    let reply = client
        .post("/v1/strava-imports/parsed", parsed(&standard_export()))
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    let import = reply.body;
    assert_eq!(import["status"], "ready");
    assert_eq!(import["summary"], uploaded["summary"]);
    // The user is there, so nobody has to be told. The one is the upload's.
    let notifications: i64 = sqlx::query_scalar("SELECT count(*) FROM notification")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(notifications, 1);

    let applied = client
        .post(
            &format!(
                "/v1/strava-imports/{}/apply",
                import["id"].as_str().unwrap()
            ),
            json!({ "bikes": [
                { "key": "Synapse", "action": "create" },
                { "key": "Old MTB", "action": "unassigned" },
            ]}),
        )
        .await;
    assert_eq!(applied.status, StatusCode::OK, "{:?}", applied.body);
    assert_eq!(applied.body["created"], 4);
    let rides = client.get("/v1/activities").await.body;
    let gravel = rides["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ride| ride["external_id"] == "101")
        .unwrap();
    assert_eq!(gravel["started_at"], "2024-09-01T08:00:05Z");
    assert!(gravel["start"]["lat"].is_number());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn checks_exports_the_client_has_read(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let send = |body: Value| client.post("/v1/strava-imports/parsed", body);

    let mut unknown_bike = parsed(&standard_export());
    unknown_bike["rides"][0]["gear"] = json!("Somebody's bike");
    assert_eq!(send(unknown_bike).await.code(), "unknown_bike_key");

    let bike = json!({ "key": "Synapse" });
    let twice = json!({ "bikes": [bike, bike], "rides": [] });
    assert_eq!(send(twice).await.code(), "duplicate_bike_key");

    let bikes: Vec<_> = (0..1001).map(|i| json!({ "key": i.to_string() })).collect();
    let too_many = json!({ "bikes": bikes, "rides": [] });
    assert_eq!(send(too_many).await.code(), "export_too_large");

    let nul = json!({ "bikes": [{ "key": "a\0b" }], "rides": [] });
    assert_eq!(send(nul).await.code(), "invalid_body");

    // Impossible values are counted, as in an uploaded export.
    let mut implausible = parsed(&standard_export());
    implausible["rides"][0]["distance"] = json!(1e300);
    implausible["rides"][1]["moving_time"] = json!(-5.0);
    implausible["rides"][1]["elapsed_time"] = json!(-5.0);
    let import = send(implausible).await.body;
    assert_eq!(import["summary"]["rides"], 2, "{import}");
    assert_eq!(import["summary"]["implausible"], 2);

    // One export at a time, whichever way it comes.
    sqlx::query("INSERT INTO strava_import (user_id) SELECT id FROM app_user")
        .execute(&db)
        .await
        .unwrap();
    let running = send(parsed(&standard_export())).await;
    assert_eq!(running.code(), "import_running");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn second_export_maps_known_bikes_and_skips_duplicates(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = client
        .create(
            "/v1/bikes",
            json!({ "name": "My Gravel", "is_default": true }),
        )
        .await;
    let gravel_id = gravel["id"].as_str().unwrap();
    let mtb = client
        .create("/v1/bikes", json!({ "name": "old mtb" }))
        .await;

    let import = upload(&client, &standard_export()).await;
    // Same name, case aside.
    assert_eq!(bike(&import, "Old MTB")["suggested_bike_id"], mtb["id"]);
    assert_eq!(bike(&import, "Synapse")["suggested_bike_id"], Value::Null);

    // A ride recorded by hand that Strava also has ...
    client
        .create(
            "/v1/activities",
            json!({ "type": "ride", "started_at": "2024-09-03T18:01:00Z",
                    "distance": 30_000, "moving_time": 3_600 }),
        )
        .await;
    // ... and one that overlaps ride 105 (07:00-07:20) but is something else.
    client
        .create(
            "/v1/activities",
            json!({ "type": "ride", "started_at": "2024-09-05T07:10:00Z",
                    "distance": 2_000, "moving_time": 600 }),
        )
        .await;
    let preview = client
        .get(&format!(
            "/v1/strava-imports/{}",
            import["id"].as_str().unwrap()
        ))
        .await
        .body;
    assert_eq!(preview["summary"]["already_imported"], 1);
    assert_eq!(preview["summary"]["conflicts"], 1);

    let id = import["id"].as_str().unwrap();
    let applied = client
        .post(
            &format!("/v1/strava-imports/{id}/apply"),
            json!({
                "bikes": [
                    { "key": "Synapse", "action": "assign", "bike_id": gravel_id },
                    { "key": "Old MTB", "action": "unassigned" },
                ],
                "without_gear": gravel_id,
            }),
        )
        .await;
    assert_eq!(applied.status, StatusCode::OK, "{:?}", applied.body);
    assert_eq!(applied.body["created"], 2);
    assert_eq!(applied.body["duplicates"], 1);
    assert_eq!(applied.body["conflicts"], 1);
    let to_resolve = client.get("/v1/activity-conflicts").await.body;
    assert_eq!(to_resolve["items"][0]["incoming"]["external_id"], "105");

    // Next export: everything known, the Synapse is recognised by gear id.
    let import = upload(&client, &standard_export()).await;
    assert_eq!(import["summary"]["already_imported"], 3);
    assert_eq!(import["summary"]["conflicts"], 1);
    assert_eq!(bike(&import, "Synapse")["suggested_bike_id"], gravel_id);
    let id = import["id"].as_str().unwrap();
    let applied = client
        .post(
            &format!("/v1/strava-imports/{id}/apply"),
            json!({ "bikes": [
                { "key": "Synapse", "action": "assign", "bike_id": gravel_id },
                { "key": "Old MTB", "action": "unassigned" },
            ]}),
        )
        .await;
    assert_eq!(applied.body["created"], 0);
    assert_eq!(applied.body["duplicates"], 3);
    assert_eq!(applied.body["conflicts"], 1);
    // Still one entry: re-importing refreshes it.
    let to_resolve = client.get("/v1/activity-conflicts").await.body;
    assert_eq!(to_resolve["items"].as_array().unwrap().len(), 1);
    // No bike was created, the default stays.
    let bikes = client.get("/v1/bikes").await.body;
    assert_eq!(bikes["items"].as_array().unwrap().len(), 2);
}

/// Overlaps within the export itself, and a ride listed twice.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn compares_the_rides_of_an_export_with_each_other(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let row = |id, date, moving| (id, date, "Ride", "", "", moving, 30_000.0, 100.0);
    let csv = activities_csv(&[
        row(3, "Sep 3, 2024, 9:30:00 AM", 3600),
        row(1, "Sep 3, 2024, 8:00:00 AM", 3600),
        // Starts when the first one ends.
        row(2, "Sep 3, 2024, 9:00:00 AM", 3600),
        // Overlaps the second one, listed twice, but is one conflict.
        row(3, "Sep 3, 2024, 9:30:00 AM", 3600),
        // The first one again under another id.
        row(4, "Sep 3, 2024, 8:01:00 AM", 3600),
    ]);
    let import = upload(&client, &export_zip(&csv, &[])).await;
    let path = format!(
        "/v1/strava-imports/{}/apply",
        import["id"].as_str().unwrap()
    );
    let applied = client.post(&path, json!({ "bikes": [] })).await;
    assert_eq!(applied.status, StatusCode::OK, "{:?}", applied.body);
    assert_eq!(applied.body["created"], 2);
    // Ride 4, and the second row of ride 3.
    assert_eq!(applied.body["duplicates"], 2);
    assert_eq!(applied.body["conflicts"], 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn validates_the_mapping(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let import = upload(&client, &standard_export()).await;
    let path = format!(
        "/v1/strava-imports/{}/apply",
        import["id"].as_str().unwrap()
    );
    let other = client.other_user("other@example.com").await;
    let foreign = other.create("/v1/bikes", json!({ "name": "Theirs" })).await;

    let cases = [
        (
            json!([{ "key": "Synapse", "action": "create" }]),
            "missing_bike_mapping",
        ),
        (
            json!([{ "key": "Nope", "action": "create" }, { "key": "Synapse", "action": "create" }, { "key": "Old MTB", "action": "create" }]),
            "unknown_bike_key",
        ),
        (
            json!([{ "key": "Synapse", "action": "create" }, { "key": "Synapse", "action": "unassigned" }, { "key": "Old MTB", "action": "create" }]),
            "duplicate_bike_key",
        ),
        (
            json!([{ "key": "Synapse", "action": "assign" }, { "key": "Old MTB", "action": "create" }]),
            "invalid_body",
        ),
        (
            json!([{ "key": "Synapse", "action": "assign", "bike_id": foreign["id"] }, { "key": "Old MTB", "action": "create" }]),
            "unknown_bike",
        ),
        (
            json!([{ "key": "Synapse", "action": "unassigned", "bike_type": "road" }, { "key": "Old MTB", "action": "create" }]),
            "invalid_body",
        ),
    ];
    for (bikes, code) in cases {
        let reply = client.post(&path, json!({ "bikes": bikes })).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{code}");
        assert_eq!(reply.code(), code);
    }
    // Nothing happened; the import is still there.
    assert_eq!(client.get("/v1/bikes").await.body["items"], json!([]));

    // Other users cannot see or apply it.
    let theirs = other.post(&path, json!({ "bikes": [] })).await;
    assert_eq!(theirs.status, StatusCode::NOT_FOUND);

    let id = import["id"].as_str().unwrap();
    assert_eq!(
        client
            .delete(&format!("/v1/strava-imports/{id}"))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        client.post(&path, json!({ "bikes": [] })).await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reports_unreadable_exports(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let not_zip = upload(&client, b"definitely not a zip").await;
    assert_eq!(not_zip["status"], "failed");
    assert_eq!(not_zip["error"], "not_a_zip");
    let outcome: Value = sqlx::query_scalar(
        "SELECT content->'outcome' FROM notification WHERE kind = 'import_finished'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(outcome, json!({"status": "failed", "error": "not_a_zip"}));
    assert_eq!(not_zip["summary"], Value::Null);

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("profile.csv", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"x").unwrap();
    let no_csv = upload(&client, &zip.finish().unwrap().into_inner()).await;
    assert_eq!(no_csv["error"], "no_activities_csv");

    let path = format!(
        "/v1/strava-imports/{}/apply",
        no_csv["id"].as_str().unwrap()
    );
    let reply = client.post(&path, json!({ "bikes": [] })).await;
    assert_eq!(reply.code(), "import_not_ready");

    let reply = client
        .upload("/v1/strava-imports", &[("other", None, b"x")])
        .await;
    assert_eq!(reply.code(), "no_files");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reads_one_export_per_user_at_a_time(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    // Jobs can be inserted but are not worked yet.
    client.migrate_jobs().await;
    let export = standard_export();
    let reply = client
        .upload(
            "/v1/strava-imports",
            &[("file", Some("export.zip"), &export)],
        )
        .await;
    assert_eq!(reply.status, StatusCode::ACCEPTED, "{:?}", reply.body);
    assert_eq!(reply.body["status"], "processing");
    assert_eq!(
        reply.body["progress"],
        json!({ "files_done": 0, "files_total": 0 })
    );
    assert_eq!(client.spooled_files(), 1);

    let second = client
        .upload(
            "/v1/strava-imports",
            &[("file", Some("export.zip"), &export)],
        )
        .await;
    assert_eq!(second.status, StatusCode::CONFLICT);
    assert_eq!(second.code(), "import_running");
    assert_eq!(client.spooled_files(), 1);

    let list = client.get("/v1/strava-imports").await.body;
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    assert_eq!(list["items"][0]["id"], reply.body["id"]);
    assert_eq!(list["items"][0]["status"], "processing");

    // Another user is not held up.
    let other = client.other_user("other@example.com").await;
    let list = other.get("/v1/strava-imports").await.body;
    assert_eq!(list["items"], json!([]));
    let reply = other
        .upload(
            "/v1/strava-imports",
            &[("file", Some("export.zip"), &export)],
        )
        .await;
    assert_eq!(reply.status, StatusCode::ACCEPTED);

    // Once the job ran, the export is read and its file gone.
    client.start_jobs().await;
    let id = reply.body["id"].as_str().unwrap().to_owned();
    for _ in 0..400 {
        let import = other.get(&format!("/v1/strava-imports/{id}")).await.body;
        if import["status"] == "ready" && client.spooled_files() == 0 {
            assert_eq!(import["progress"], Value::Null);
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("imports did not finish");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn refuses_exports_over_the_limit(db: PgPool) {
    let mut client = Client::with_imports(db, |c| c.max_export_bytes = 1000);
    client.login("rider@example.com").await;
    client.migrate_jobs().await;
    let limits = client.get("/v1/strava-imports/limits").await;
    assert_eq!(limits.body, json!({ "max_bytes": 1000 }));
    let reply = client
        .upload(
            "/v1/strava-imports",
            &[("file", Some("export.zip"), &vec![0u8; 5000])],
        )
        .await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(reply.code(), "payload_too_large");
    assert_eq!(client.spooled_files(), 0);
}

/// The first upload is still on its way when the second one comes.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn takes_one_upload_per_user_at_a_time(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let export = standard_export();
    let parts = [("file", Some("export.zip"), export.as_slice())];

    // A body that sends its first part and then never goes on.
    let head = "--b\r\nContent-Disposition: form-data; name=\"file\"\r\n\r\nPK";
    let stalled = axum::body::Body::new(
        http_body_util::Full::new(axum::body::Bytes::from(head))
            .with_trailers(std::future::pending()),
    );
    let mut first = Box::pin(client.upload_body("/v1/strava-imports", "b", None, stalled));
    let wait = Duration::from_millis(300);
    assert!(tokio::time::timeout(wait, &mut first).await.is_err());

    let second = client.upload("/v1/strava-imports", &parts).await;
    assert_eq!(second.code(), "import_running");
    let other = client.other_user("other@example.com").await;
    let reply = other.upload("/v1/strava-imports", &parts).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED);

    // Once the client of the first is gone, there is room again.
    drop(first);
    let third = client.upload("/v1/strava-imports", &parts).await;
    assert_eq!(third.status, StatusCode::ACCEPTED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn refuses_exports_when_the_spool_folder_is_full(db: PgPool) {
    let export = standard_export();
    // Room for one export with the form around it, not for two.
    let room = export.len() as u64 * 3 / 2;
    let mut client = Client::with_imports(db, |c| c.max_spool_bytes = room);
    client.login("rider@example.com").await;
    client.migrate_jobs().await;
    let parts = [("file", Some("export.zip"), export.as_slice())];
    let reply = client.upload("/v1/strava-imports", &parts).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED);

    let other = client.other_user("other@example.com").await;
    let reply = other.upload("/v1/strava-imports", &parts).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.code(), "import_storage_full");
    assert_eq!(client.spooled_files(), 1);
}

/// An upload that began has its room, also before its bytes arrived.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reserves_room_for_the_whole_export(db: PgPool) {
    let mut client = Client::with_imports(db, |c| {
        c.max_export_bytes = 100_000;
        c.max_spool_bytes = 100_000;
    });
    client.login("rider@example.com").await;
    client.migrate_jobs().await;
    let export = standard_export();
    let parts = [("file", Some("export.zip"), export.as_slice())];

    // Of unknown length, so it may need all there is.
    let head = "--b\r\nContent-Disposition: form-data; name=\"file\"\r\n\r\nPK";
    let stalled = axum::body::Body::new(
        http_body_util::Full::new(axum::body::Bytes::from(head))
            .with_trailers(std::future::pending()),
    );
    let mut first = Box::pin(client.upload_body("/v1/strava-imports", "b", None, stalled));
    let wait = Duration::from_millis(300);
    assert!(tokio::time::timeout(wait, &mut first).await.is_err());

    let other = client.other_user("other@example.com").await;
    let reply = other.upload("/v1/strava-imports", &parts).await;
    assert_eq!(reply.code(), "import_storage_full");

    drop(first);
    let reply = other.upload("/v1/strava-imports", &parts).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED);
}

/// Rides with values we do not store are counted before the user applies the
/// import, not lost while applying it.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn counts_rides_with_impossible_values(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let row = |id, date, metres| (id, date, "Ride", "", "", 3600, metres, 10.0);
    let zip = export_zip(
        &activities_csv(&[
            row(1, "Sep 1, 2024, 8:00:00 AM", 20_000.0),
            row(2, "Sep 2, 2024, 8:00:00 AM", 2e8),
            row(3, "Sep 3, 9999, 8:00:00 AM", 20_000.0),
            row(4, "Dec 31, -9999, 8:00:00 AM", 20_000.0),
            row(5, "Sep 5, 2024, 8:00:00 AM", 1e300),
        ]),
        &[],
    );
    let import = upload(&client, &zip).await;
    assert_eq!(import["status"], "ready", "{import}");
    assert_eq!(import["summary"]["rides"], 1);
    assert_eq!(import["summary"]["implausible"], 4);

    let path = format!(
        "/v1/strava-imports/{}/apply",
        import["id"].as_str().unwrap()
    );
    let reply = client.post(&path, json!({ "bikes": [] })).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["created"], 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn gives_up_on_exports_that_crashed_the_reader(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    let reply = client
        .upload(
            "/v1/strava-imports",
            &[("file", Some("export.zip"), &standard_export())],
        )
        .await;
    assert_eq!(reply.status, StatusCode::ACCEPTED, "{:?}", reply.body);
    let id = reply.body["id"].as_str().unwrap().to_owned();
    // As River leaves it after two attempts died with the app: the next is
    // the last, and River would discard a third crash without telling us.
    sqlx::query(
        "UPDATE river_job SET attempt = 2, metadata = '{\"river:rescue_count\": 2}'
         WHERE kind = 'read_strava_export'",
    )
    .execute(&db)
    .await
    .unwrap();

    client.start_jobs().await;
    for _ in 0..400 {
        let import = client.get(&format!("/v1/strava-imports/{id}")).await.body;
        if import["status"] != "processing" {
            assert_eq!(import["status"], "failed");
            assert_eq!(import["error"], "internal");
            for _ in 0..40 {
                if client.spooled_files() == 0 {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            panic!("spooled export left behind");
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("import {id} still processing");
}

/// Waits until the export was read, and returns the import.
async fn read(client: &Client, id: &str) -> Value {
    client.start_jobs().await;
    for _ in 0..400 {
        let import = client.get(&format!("/v1/strava-imports/{id}")).await.body;
        if import["status"] != "processing" {
            return import;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("import {id} still processing");
}

/// Big enough to be uploaded in several parts and copied in several ranges.
fn big_export() -> Vec<u8> {
    let mut zip = ZipWriter::new_append(Cursor::new(standard_export())).unwrap();
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("export_123/media/photo.jpg", opts).unwrap();
    zip.write_all(&vec![7; 20 * 1024 * 1024]).unwrap();
    zip.finish().unwrap().into_inner()
}

/// One machine takes the upload, another one reads it.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hands_exports_to_other_machines_through_a_bucket(db: PgPool) {
    let s3 = FakeS3::start().await;
    let mut old = Client::with_imports(db.clone(), |c| c.bucket = Some(s3.bucket()));
    old.login("rider@example.com").await;
    old.migrate_jobs().await;
    let export = big_export();
    let reply = old
        .upload(
            "/v1/strava-imports",
            &[("file", Some("export.zip"), &export)],
        )
        .await;
    assert_eq!(reply.status, StatusCode::ACCEPTED, "{:?}", reply.body);
    let id = reply.body["id"].as_str().unwrap();
    assert_eq!(old.spooled_files(), 0);
    let stored = s3.objects();
    assert_eq!(stored.len(), 1);
    assert!(stored[0].1 == export, "stored as uploaded");

    let mut new = Client::with_imports(db, |c| c.bucket = Some(s3.bucket()));
    new.login("rider@example.com").await;
    let import = read(&new, id).await;
    assert_eq!(import["status"], "ready", "{import}");
    for _ in 0..40 {
        if s3.objects().is_empty() && new.spooled_files() == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("export left behind");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn leaves_no_unfinished_uploads_in_the_bucket(db: PgPool) {
    let s3 = FakeS3::start().await;
    let mut client = Client::with_imports(db, |c| {
        c.bucket = Some(s3.bucket());
        c.max_export_bytes = 1000;
        c.max_spool_bytes = 1500;
    });
    client.login("rider@example.com").await;
    client.migrate_jobs().await;
    let upload = async |size: usize| {
        let zip = vec![0; size];
        let parts = [("file", Some("export.zip"), zip.as_slice())];
        client.upload("/v1/strava-imports", &parts).await
    };

    assert_eq!(upload(5000).await.code(), "payload_too_large");
    for _ in 0..40 {
        if s3.unfinished() == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!((s3.objects().len(), s3.unfinished()), (0, 0));

    // Room for one export, not for two.
    assert_eq!(upload(900).await.status, StatusCode::ACCEPTED);
    let other = client.other_user("other@example.com").await;
    let zip = [0; 900];
    let parts = [("file", Some("export.zip"), zip.as_slice())];
    let reply = other.upload("/v1/strava-imports", &parts).await;
    assert_eq!(reply.code(), "import_storage_full");
    assert_eq!((s3.objects().len(), s3.unfinished()), (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn notices_exports_missing_from_the_bucket(db: PgPool) {
    let s3 = FakeS3::start().await;
    let mut client = Client::with_imports(db, |c| c.bucket = Some(s3.bucket()));
    client.login("rider@example.com").await;
    client.migrate_jobs().await;
    let reply = client
        .upload(
            "/v1/strava-imports",
            &[("file", Some("export.zip"), &standard_export())],
        )
        .await;
    s3.clear();
    let import = read(&client, reply.body["id"].as_str().unwrap()).await;
    assert_eq!(import["error"], "upload_lost");
}
