//! Importing FIT, GPX and TCX files through `POST /v1/activities/import`.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use std::io::Write;

use axum::http::StatusCode;
use common::{
    Client,
    fit::{self, Ride},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const IMPORT: &str = "/v1/activities/import";

fn gpx(start_hour: u32, kind: &str) -> Vec<u8> {
    gpx_on(5, start_hour, kind)
}

/// Ten points on 2027-03-<day>, 5 s apart, starting at `start_hour`.
#[expect(clippy::format_collect, reason = "test data, speed does not matter")]
fn gpx_on(day: u32, start_hour: u32, kind: &str) -> Vec<u8> {
    let pts: String = (0..10)
        .map(|i| {
            format!(
                r#"<trkpt lat="{}" lon="8.0"><ele>{}</ele><time>2027-03-{day:02}T{start_hour:02}:00:{:02}Z</time></trkpt>"#,
                47.0 + 0.0005 * f64::from(i),
                400 + i * 4,
                i * 5,
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0"?><gpx version="1.1"><trk><name>Loop</name><type>{kind}</type><trkseg>{pts}</trkseg></trk></gpx>"#
    )
    .into_bytes()
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    enc.write_all(bytes).unwrap();
    enc.finish().unwrap()
}

fn outcomes(report: &Value) -> Vec<(String, String)> {
    report["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["file"].as_str().unwrap().to_owned(),
                r["code"]
                    .as_str()
                    .unwrap_or(r["outcome"].as_str().unwrap())
                    .to_owned(),
            )
        })
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn imports_fit_gpx_and_gzip_to_the_default_bike(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = client
        .create("/v1/bikes", json!({ "name": "Gravel", "is_default": true }))
        .await;

    let fit = fit::encode(&[Ride::default()]);
    let reply = client
        .upload(
            IMPORT,
            &[
                ("files", Some("ride.fit"), &fit),
                ("files", Some("loop.gpx.gz"), &gzip(&gpx(7, "cycling"))),
            ],
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["created"], 2);
    assert_eq!(
        outcomes(&reply.body),
        [
            ("ride.fit".to_owned(), "created".to_owned()),
            ("loop.gpx.gz".to_owned(), "created".to_owned()),
        ]
    );

    let fit_id = reply.body["results"][0]["activity_id"].as_str().unwrap();
    let activity = client.get(&format!("/v1/activities/{fit_id}")).await.body;
    assert_eq!(activity["bike_id"], bike["id"]);
    assert_eq!(activity["source"], "fit");
    assert_eq!(activity["type"], "gravel_ride");
    assert_eq!(activity["started_at"], "2027-03-01T10:20:00Z");
    assert_eq!(activity["distance"], 42_196);
    assert_eq!(activity["moving_time"], 5_400);
    assert_eq!(activity["elevation_gain"], 650);
    assert_eq!(activity["elevation_loss"], 640);
    assert_eq!(activity["external_id"].as_str().unwrap().len(), 64);
    let start = &activity["start"];
    assert!(
        (start["lat"].as_f64().unwrap() - 47.99).abs() < 1e-6,
        "{start}"
    );
    assert!(
        (start["lon"].as_f64().unwrap() - 7.85).abs() < 1e-6,
        "{start}"
    );

    let gpx_id = reply.body["results"][1]["activity_id"].as_str().unwrap();
    let activity = client.get(&format!("/v1/activities/{gpx_id}")).await.body;
    assert_eq!(activity["source"], "gpx");
    assert_eq!(activity["type"], "ride");
    assert_eq!(activity["name"], "Loop");
    assert_eq!(activity["elevation_gain"], 36);
    assert_eq!(activity["elevation_loss"], 0);
    assert_eq!(activity["start"], json!({ "lat": 47.0, "lon": 8.0 }));

    let bike = client
        .get(&format!("/v1/bikes/{}", bike["id"].as_str().unwrap()))
        .await;
    assert_eq!(
        bike.body["usage"]["distance"],
        42_196 + activity["distance"].as_i64().unwrap()
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reimport_and_other_source_are_duplicates(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let fit = fit::encode(&[Ride::default()]);
    let first = client
        .upload(IMPORT, &[("files", Some("a.fit"), &fit)])
        .await;
    let id = first.body["results"][0]["activity_id"].clone();

    // Same file again, gzipped: same content hash.
    let again = client
        .upload(IMPORT, &[("files", Some("a.fit.gz"), &gzip(&fit))])
        .await;
    assert_eq!(again.body["duplicates"], 1);
    assert_eq!(again.body["results"][0]["activity_id"], id);

    // The same ride from another device or export: starts 30 s later.
    let other = fit::encode(&[Ride {
        start: Ride::default().start + 30,
        distance_m: 42_000.0,
        ..Ride::default()
    }]);
    let reply = client
        .upload(IMPORT, &[("files", Some("b.fit"), &other)])
        .await;
    assert_eq!(reply.body["results"][0]["outcome"], "duplicate");
    assert_eq!(reply.body["results"][0]["activity_id"], id);

    let all = client.get("/v1/activities").await;
    assert_eq!(all.body["items"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn bike_choice_applies_to_the_whole_upload(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    client
        .create(
            "/v1/bikes",
            json!({ "name": "Default", "is_default": true }),
        )
        .await;
    let mtb = client.create("/v1/bikes", json!({ "name": "MTB" })).await;
    let mtb_id = mtb["id"].as_str().unwrap();

    let reply = client
        .upload(
            IMPORT,
            &[
                ("files", Some("1.gpx"), &gpx(7, "mountain_biking")),
                ("files", Some("2.gpx"), &gpx(9, "mountain_biking")),
                ("bike_id", None, mtb_id.as_bytes()),
            ],
        )
        .await;
    assert_eq!(reply.body["created"], 2, "{:?}", reply.body);
    let on_mtb = client
        .get(&format!("/v1/activities?bike_id={mtb_id}"))
        .await;
    assert_eq!(on_mtb.body["items"].as_array().unwrap().len(), 2);
    assert_eq!(on_mtb.body["items"][0]["type"], "mtb_ride");

    let reply = client
        .upload(
            IMPORT,
            &[
                ("files", Some("3.gpx"), &gpx(11, "cycling")),
                ("unassigned", None, b"true"),
            ],
        )
        .await;
    assert_eq!(reply.body["created"], 1);
    let unassigned = client.get("/v1/activities?unassigned=true").await;
    assert_eq!(unassigned.body["items"].as_array().unwrap().len(), 1);

    // Someone else's bike, or a bad value.
    let other = client.other_user("other@example.com").await;
    let reply = other
        .upload(
            IMPORT,
            &[
                ("files", Some("1.gpx"), &gpx(7, "cycling")),
                ("bike_id", None, mtb_id.as_bytes()),
            ],
        )
        .await;
    assert_eq!(reply.code(), "unknown_bike");
    let reply = client
        .upload(
            IMPORT,
            &[
                ("files", Some("1.gpx"), &gpx(13, "cycling")),
                ("bike_id", None, b"nope"),
            ],
        )
        .await;
    assert_eq!(reply.code(), "invalid_body");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reports_skipped_and_failed_files(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let multisport = fit::encode(&[
        Ride {
            sport: 1, // running
            sub_sport: 0,
            ..Ride::default()
        },
        Ride {
            start: Ride::default().start + 3_600 * 3,
            sub_sport: 8, // mountain
            ..Ride::default()
        },
    ]);
    let mut broken = fit::encode(&[Ride::default()]);
    broken[14] = 0x0f; // first record: data of an undefined message type
    let reply = client
        .upload(
            IMPORT,
            &[
                ("files", Some("brick.fit"), &multisport),
                ("files", Some("run.gpx"), &gpx(15, "running")),
                ("files", Some("notes.txt"), b"just text"),
                ("files", Some("broken.fit"), &broken),
                (
                    "files",
                    Some("no-time.gpx"),
                    br#"<gpx><trk><trkseg><trkpt lat="1" lon="1"/></trkseg></trk></gpx>"#,
                ),
            ],
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let s = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        outcomes(&reply.body),
        [
            s("brick.fit", "not_a_ride"),
            s("brick.fit", "created"),
            s("run.gpx", "not_a_ride"),
            s("notes.txt", "unsupported_file"),
            s("broken.fit", "invalid_file"),
            s("no-time.gpx", "no_timestamps"),
        ]
    );
    assert_eq!(
        (
            &reply.body["created"],
            &reply.body["skipped"],
            &reply.body["failed"]
        ),
        (&json!(1), &json!(2), &json!(3))
    );
    let mtb = &client.get("/v1/activities").await.body["items"][0];
    assert_eq!(mtb["type"], "mtb_ride");
    assert!(mtb["external_id"].as_str().unwrap().ends_with("#1"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rejects_bad_requests(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let reply = client.upload(IMPORT, &[("bike_id", None, b"")]).await;
    assert_eq!(reply.code(), "invalid_body");
    let reply = client.upload(IMPORT, &[("other", None, b"x")]).await;
    assert_eq!(reply.code(), "no_files");
    let too_many = vec![("files", Some("a.gpx"), b"".as_slice()); 2001];
    let reply = client.upload(IMPORT, &too_many).await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(reply.code(), "payload_too_large");
    let reply = client.post(IMPORT, json!({})).await;
    assert_eq!(reply.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(reply.code(), "unsupported_media_type");
    let anonymous = client.anonymous();
    let reply = anonymous
        .upload(IMPORT, &[("files", Some("a.gpx"), &gpx(7, "cycling"))])
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn overlapping_rides_wait_in_the_conflict_list(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    // 10:20 to 11:50 on March 1st.
    let fit = fit::encode(&[Ride::default()]);
    let first = client
        .upload(IMPORT, &[("files", Some("long.fit"), &fit)])
        .await;
    let existing = first.body["results"][0]["activity_id"].clone();

    // A short ride at 11:00 the same day: overlaps, but is not the same ride.
    let short = gpx_on(1, 11, "cycling");
    let reply = client
        .upload(IMPORT, &[("files", Some("short.gpx"), &short)])
        .await;
    assert_eq!(reply.body["conflicts"], 1, "{:?}", reply.body);
    let result = &reply.body["results"][0];
    assert_eq!(result["outcome"], "conflict");
    assert_eq!(result["activity_id"], Value::Null);
    let conflict = result["conflict_id"].as_str().unwrap().to_owned();

    // Uploading it again refreshes the same entry.
    let again = client
        .upload(IMPORT, &[("files", Some("short.gpx"), &short)])
        .await;
    assert_eq!(again.body["results"][0]["conflict_id"], conflict.as_str());

    let list = client.get("/v1/activity-conflicts").await.body;
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    let entry = &list["items"][0];
    assert_eq!(entry["id"], conflict.as_str());
    assert_eq!(entry["incoming"]["source"], "gpx");
    assert_eq!(entry["incoming"]["started_at"], "2027-03-01T11:00:00Z");
    assert_eq!(entry["incoming"]["elapsed_time"], 45);
    assert_eq!(entry["existing"][0]["id"], existing);

    // Keep the new one: it replaces the long ride.
    let path = format!("/v1/activity-conflicts/{conflict}");
    let other = client.other_user("other@example.com").await;
    assert_eq!(
        other
            .post(&format!("{path}/accept"), json!({}))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let accepted = client.post(&format!("{path}/accept"), json!({})).await;
    assert_eq!(accepted.status, StatusCode::CREATED, "{:?}", accepted.body);
    assert_eq!(accepted.body["source"], "gpx");
    let all = client.get("/v1/activities").await.body;
    assert_eq!(all["items"].as_array().unwrap().len(), 1);
    assert_eq!(client.get(&path).await.status, StatusCode::NOT_FOUND);

    // The long ride again: now it is the conflict; keep what is there.
    let reply = client
        .upload(IMPORT, &[("files", Some("long.fit"), &fit)])
        .await;
    let conflict = reply.body["results"][0]["conflict_id"].as_str().unwrap();
    let path = format!("/v1/activity-conflicts/{conflict}");
    assert_eq!(client.delete(&path).await.status, StatusCode::NO_CONTENT);
    let list = client.get("/v1/activity-conflicts").await.body;
    assert_eq!(list["items"], json!([]));
    let all = client.get("/v1/activities").await.body;
    assert_eq!(all["items"][0]["source"], "gpx");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn lists_what_every_conflict_overlaps(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let other = client.other_user("other@example.com").await;
    let user = client.get("/v1/users/me").await.body["id"].clone();
    let stranger = other.get("/v1/users/me").await.body["id"].clone();
    let insert = async |table: &str, user: &Value, name: &str, from: &str, to: &str, id: &str| {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {table} (user_id, type, name, started_at, ended_at, distance,
                                  moving_time, source, external_id)
             VALUES ($1::uuid, 'ride', $2, ('2027-03-01 ' || $3 || '+00')::timestamptz,
                     ('2027-03-01 ' || $4 || '+00')::timestamptz, 10000, 600, 'strava', $5)"
        )))
        .bind(user.as_str().unwrap())
        .bind(name)
        .bind(from)
        .bind(to)
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
    };
    insert("activity", &user, "early", "08:00", "09:00", "1").await;
    insert("activity", &user, "late", "09:30", "10:30", "2").await;
    insert("activity", &user, "evening", "18:00", "19:00", "3").await;
    insert("activity", &stranger, "stranger", "08:00", "19:00", "4").await;

    insert("activity_conflict", &user, "both", "08:30", "10:00", "11").await;
    insert(
        "activity_conflict",
        &user,
        "between",
        "09:00",
        "09:30",
        "12",
    )
    .await;
    insert("activity_conflict", &user, "moment", "18:00", "18:00", "13").await;
    // Stored meanwhile, at another time: it is the same ride all the same.
    insert("activity_conflict", &user, "same", "08:30", "10:00", "3").await;
    insert(
        "activity_conflict",
        &stranger,
        "theirs",
        "08:00",
        "09:00",
        "14",
    )
    .await;

    let list = client.get("/v1/activity-conflicts").await.body;
    let items = list["items"].as_array().unwrap();
    let mut found: Vec<(&str, Vec<&str>)> = Vec::new();
    for item in items {
        let existing = item["existing"].as_array().unwrap();
        let names = existing.iter().map(|a| a["name"].as_str().unwrap());
        found.push((item["incoming"]["name"].as_str().unwrap(), names.collect()));

        let path = format!("/v1/activity-conflicts/{}", item["id"].as_str().unwrap());
        assert_eq!(&client.get(&path).await.body, item);
    }
    assert_eq!(
        found,
        [
            ("both", vec!["early", "late"]),
            ("between", vec![]),
            ("moment", vec!["evening"]),
            ("same", vec!["evening"]),
        ]
    );

    let count = client.get("/v1/activity-conflicts/count").await.body;
    assert_eq!(count, json!({ "count": 4 }));
}
