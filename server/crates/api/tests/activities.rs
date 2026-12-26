//! Activities through the HTTP API: manual entry, listing, reassignment,
//! duplicates and how they feed bike usage.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use api::activities::{
    store::{self, Clash, NewActivity},
    timeline::{Placement, Timeline},
};
use axum::http::StatusCode;
use common::Client;
use domain::activity::{ActivityType, Source};
use rand::{RngExt, SeedableRng, rngs::StdRng};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, macros::datetime};

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}

fn ride(at: &str, km: i64) -> Value {
    json!({
        "type": "gravel_ride",
        "started_at": at,
        "distance": km * 1000,
        "moving_time": km * 150,
    })
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn requires_login(db: PgPool) {
    let client = Client::new(db);
    let reply = client.get("/v1/activities").await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn creates_reads_and_counts_towards_the_bike(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client
        .create("/v1/bikes", json!({ "name": "Gravel", "is_default": true }))
        .await);

    let created = client
        .create(
            "/v1/activities",
            json!({
                "type": "gravel_ride",
                "name": "  Feierabendrunde ",
                "started_at": "2027-03-01T18:00:00+01:00",
                "distance": 42_000,
                "moving_time": 6_000,
                "elevation_gain": 510,
                "elevation_loss": 480,
                "start": { "lat": 47.99, "lon": 7.85 },
            }),
        )
        .await;
    // Omitted bike_id: the default bike.
    assert_eq!(created["bike_id"], bike.as_str());
    assert_eq!(created["name"], "Feierabendrunde");
    assert_eq!(created["elevation_loss"], 480);
    assert_eq!(created["started_at"], "2027-03-01T17:00:00Z");
    assert_eq!(created["source"], "manual");
    assert_eq!(created["external_id"], Value::Null);
    assert_eq!(created["start"], json!({ "lat": 47.99, "lon": 7.85 }));
    assert_eq!(created["elapsed_time"], 6_000);

    let read = client
        .get(&format!("/v1/activities/{}", id(&created)))
        .await;
    assert_eq!(read.status, StatusCode::OK);
    assert_eq!(read.body, created);

    let bike = client.get(&format!("/v1/bikes/{bike}")).await;
    assert_eq!(
        bike.body["usage"],
        json!({ "distance": 42_000, "moving_time": 6_000 })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn without_default_bike_or_with_null_it_stays_unassigned(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let created = client
        .create("/v1/activities", ride("2027-03-01T10:00:00Z", 10))
        .await;
    assert_eq!(created["bike_id"], Value::Null);

    client
        .create("/v1/bikes", json!({ "name": "Gravel", "is_default": true }))
        .await;
    let mut body = ride("2027-03-02T10:00:00Z", 10);
    body["bike_id"] = Value::Null;
    let created = client.create("/v1/activities", body).await;
    assert_eq!(created["bike_id"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reassigns_and_unassigns(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = id(&client
        .create("/v1/bikes", json!({ "name": "Gravel" }))
        .await);
    let mtb = id(&client.create("/v1/bikes", json!({ "name": "MTB" })).await);
    let mut body = ride("2027-03-01T10:00:00Z", 20);
    body["bike_id"] = json!(gravel);
    let activity = id(&client.create("/v1/activities", body).await);
    let path = format!("/v1/activities/{activity}");

    let moved = client.patch(&path, json!({ "bike_id": mtb })).await;
    assert_eq!(moved.status, StatusCode::OK, "{:?}", moved.body);
    assert_eq!(moved.body["bike_id"], mtb.as_str());
    // Untouched fields stay.
    assert_eq!(moved.body["distance"], 20_000);
    let usage = |bike: String| {
        let client = &client;
        async move { client.get(&format!("/v1/bikes/{bike}")).await.body["usage"]["distance"].clone() }
    };
    assert_eq!(usage(gravel.clone()).await, 0);
    assert_eq!(usage(mtb.clone()).await, 20_000);

    let unassigned = client.patch(&path, json!({ "bike_id": null })).await;
    assert_eq!(unassigned.body["bike_id"], Value::Null);
    assert_eq!(usage(mtb).await, 0);

    let edited = client
        .patch(
            &path,
            json!({ "type": "mtb_ride", "name": "Trails", "elevation_gain": 300, "elevation_loss": 280, "distance": 21_000 }),
        )
        .await;
    assert_eq!(edited.status, StatusCode::OK);
    assert_eq!(edited.body["type"], "mtb_ride");
    assert_eq!(edited.body["name"], "Trails");
    assert_eq!(edited.body["elevation_gain"], 300);
    assert_eq!(edited.body["elevation_loss"], 280);
    let cleared = client
        .patch(
            &path,
            json!({ "name": null, "elevation_gain": null, "elevation_loss": null }),
        )
        .await;
    assert_eq!(cleared.body["name"], Value::Null);
    assert_eq!(cleared.body["elevation_gain"], Value::Null);
    assert_eq!(cleared.body["elevation_loss"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn activities_never_overlap(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    // 10:00 to 11:00, 20 km.
    let mut first = ride("2027-03-01T10:00:00Z", 20);
    first["moving_time"] = json!(3_300);
    first["elapsed_time"] = json!(3_600);
    let first = id(&client.create("/v1/activities", first).await);

    // Nearly the same ride (another device): a duplicate.
    let mut same = ride("2027-03-01T10:01:00Z", 20);
    same["distance"] = json!(20_400);
    same["moving_time"] = json!(3_500);
    let dup = client.post("/v1/activities", same).await;
    assert_eq!(dup.status, StatusCode::CONFLICT);
    assert_eq!(dup.code(), "duplicate_activity");
    assert_eq!(dup.body["conflicts"], json!([first]));

    // Overlapping but clearly different: a conflict.
    let mut other = ride("2027-03-01T10:45:00Z", 30);
    other["moving_time"] = json!(3_600);
    let overlap = client.post("/v1/activities", other.clone()).await;
    assert_eq!(overlap.code(), "activity_overlap");
    assert_eq!(overlap.body["conflicts"], json!([first]));

    // Back to back is fine: intervals are half-open.
    let mut next = ride("2027-03-01T11:00:00Z", 5);
    next["moving_time"] = json!(600);
    let next = id(&client.create("/v1/activities", next).await);

    // Keeping the new one replaces what it overlaps.
    other["replace_overlapping"] = json!(true);
    let kept = client.create("/v1/activities", other).await;
    let all = client.get("/v1/activities").await.body;
    let ids: Vec<_> = all["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids, [id(&kept)]);
    assert_eq!(
        client.get(&format!("/v1/activities/{next}")).await.status,
        StatusCode::NOT_FOUND
    );

    // Moving an activity onto another one is refused too.
    let later = id(&client
        .create("/v1/activities", ride("2027-03-02T10:00:00Z", 10))
        .await);
    let path = format!("/v1/activities/{later}");
    let moved = client
        .patch(&path, json!({ "started_at": "2027-03-01T11:00:00Z" }))
        .await;
    assert_eq!(moved.code(), "activity_overlap");
    let renamed = client.patch(&path, json!({ "name": "Short" })).await;
    assert_eq!(renamed.status, StatusCode::OK);
    // Growing moving time grows elapsed time along.
    let longer = client.patch(&path, json!({ "moving_time": 2_000 })).await;
    assert_eq!(longer.body["elapsed_time"], 2_000);

    // Other users are independent.
    let other = client.other_user("other@example.com").await;
    other
        .create("/v1/activities", ride("2027-03-01T10:00:00Z", 10))
        .await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn validates_fields(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let other = client.other_user("other@example.com").await;
    let foreign_bike = id(&other
        .create("/v1/bikes", json!({ "name": "Not mine" }))
        .await);
    let chain = id(&client
        .create(
            "/v1/components",
            json!({ "type": "chain", "name": "Chain" }),
        )
        .await);

    let cases = [
        (json!({ "distance": -1 }), "invalid_distance"),
        (json!({ "moving_time": -1 }), "invalid_moving_time"),
        (json!({ "elapsed_time": 10 }), "invalid_elapsed_time"),
        (json!({ "elevation_gain": -5 }), "invalid_elevation"),
        (json!({ "elevation_loss": -5 }), "invalid_elevation"),
        (
            json!({ "start": { "lat": 91.0, "lon": 0.0 } }),
            "invalid_start",
        ),
        (json!({ "bike_id": foreign_bike }), "unknown_bike"),
        (json!({ "bike_id": chain }), "unknown_bike"),
        (json!({ "type": "run" }), "invalid_body"),
        (json!({ "name": "x".repeat(201) }), "invalid_name"),
    ];
    for (patch, code) in cases {
        let mut body = ride("2027-03-01T10:00:00Z", 10);
        for (k, v) in patch.as_object().unwrap() {
            body[k] = v.clone();
        }
        let reply = client.post("/v1/activities", body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{code}");
        assert_eq!(reply.code(), code);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn lists_newest_first_with_filters_and_cursor(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let gravel = id(&client
        .create("/v1/bikes", json!({ "name": "Gravel" }))
        .await);
    for day in 1..=5 {
        let mut body = ride(&format!("2027-03-0{day}T10:00:00Z"), day);
        if day % 2 == 1 {
            body["bike_id"] = json!(gravel);
        }
        client.create("/v1/activities", body).await;
    }
    let days = |page: &Value| -> Vec<i64> {
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["distance"].as_i64().unwrap() / 1000)
            .collect()
    };

    let first = client.get("/v1/activities?limit=2").await;
    assert_eq!(days(&first.body), [5, 4]);
    let cursor = first.body["next_cursor"].as_str().unwrap();
    let second = client
        .get(&format!("/v1/activities?limit=2&cursor={cursor}"))
        .await;
    assert_eq!(days(&second.body), [3, 2]);
    let cursor = second.body["next_cursor"].as_str().unwrap();
    let last = client
        .get(&format!("/v1/activities?limit=2&cursor={cursor}"))
        .await;
    assert_eq!(days(&last.body), [1]);
    assert_eq!(last.body["next_cursor"], Value::Null);

    let on_bike = client
        .get(&format!("/v1/activities?bike_id={gravel}"))
        .await;
    assert_eq!(days(&on_bike.body), [5, 3, 1]);
    let unassigned = client.get("/v1/activities?unassigned=true").await;
    assert_eq!(days(&unassigned.body), [4, 2]);
    let range = client
        .get("/v1/activities?from=2027-03-02T10:00:00Z&to=2027-03-04T10:00:00Z")
        .await;
    assert_eq!(days(&range.body), [3, 2]);

    let both = client
        .get(&format!("/v1/activities?unassigned=true&bike_id={gravel}"))
        .await;
    assert_eq!(both.code(), "invalid_query");
    let bad = client.get("/v1/activities?cursor=00").await;
    assert_eq!(bad.code(), "invalid_cursor");

    let other = client.other_user("other@example.com").await;
    let theirs = other.get("/v1/activities").await;
    assert_eq!(days(&theirs.body), Vec::<i64>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deletes_and_hides_foreign_activities(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let activity = id(&client
        .create("/v1/activities", ride("2027-03-01T10:00:00Z", 10))
        .await);
    let path = format!("/v1/activities/{activity}");

    let other = client.other_user("other@example.com").await;
    assert_eq!(other.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        other.patch(&path, json!({ "name": "x" })).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(other.delete(&path).await.status, StatusCode::NOT_FOUND);

    assert_eq!(client.delete(&path).await.status, StatusCode::NO_CONTENT);
    assert_eq!(client.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        client.get("/v1/activities/not-a-uuid").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn e_bike_rides_count_on_tyres_but_virtual_rides_do_not(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let bike = id(&client.create("/v1/bikes", json!({ "name": "E-MTB" })).await);
    let wheel = id(&client
        .create(
            "/v1/components",
            json!({ "type": "rear_wheel", "name": "Rear",
                    "mount": { "parent_id": bike, "slot": "rear_wheel", "mounted_at": "2027-01-01T00:00:00Z" } }),
        )
        .await);
    let tire = id(&client
        .create(
            "/v1/components",
            json!({ "type": "tire", "name": "Tyre",
                    "mount": { "parent_id": wheel, "slot": "tire", "mounted_at": "2027-01-01T00:00:00Z" } }),
        )
        .await);
    for (at, kind) in [
        ("2027-03-01T10:00:00Z", "e_mtb_ride"),
        ("2027-03-02T10:00:00Z", "e_bike_ride"),
        ("2027-03-03T10:00:00Z", "virtual_ride"),
    ] {
        let mut body = ride(at, 10);
        body["type"] = json!(kind);
        body["bike_id"] = json!(bike);
        client.create("/v1/activities", body).await;
    }
    let tire = client.get(&format!("/v1/components/{tire}")).await;
    assert_eq!(tire.body["usage"]["distance"], 20_000);
}

/// Imports compare rides in memory, everything else asks the database. Both
/// must agree, also on rides that touch, have no duration or come twice.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn compares_rides_in_memory_like_in_the_database(db: PgPool) {
    Client::logged_in(db.clone(), "rider@example.com").await;
    let mut tx = db.begin().await.unwrap();
    let user = sqlx::query_scalar("SELECT id FROM app_user")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let mut rng = StdRng::seed_from_u64(1);
    let mut timeline = Timeline::load(&mut tx, user, Source::Strava).await.unwrap();
    let mut seen = [0; 3];
    for n in 0..600 {
        let minutes = |m: i64| Duration::minutes(m * 10);
        let elapsed = minutes(rng.random_range(0..7)).whole_seconds();
        let new = NewActivity {
            bike_id: None,
            r#type: ActivityType::Ride,
            name: None,
            started_at: datetime!(2027-03-01 00:00 UTC) + minutes(rng.random_range(0..1_000)),
            distance: rng.random_range(0..3) * 1_000,
            moving_time: elapsed,
            elapsed_time: elapsed,
            elevation_gain: None,
            elevation_loss: None,
            start: None,
            source: Source::Strava,
            external_id: Some(rng.random_range(0..2_000).to_string()),
            source_gear_id: None,
            origin: None,
            device_name: None,
        };
        // Loaded again now and then, it must know the same as while growing.
        if n % 100 == 0 {
            timeline = Timeline::load(&mut tx, user, Source::Strava).await.unwrap();
        }
        let clash = store::find_clash(&mut tx, user, &new, None).await.unwrap();
        let expected = match clash {
            Clash::None => Placement::Free,
            Clash::Duplicate(_) => Placement::Duplicate,
            Clash::Overlap(_) => Placement::Overlap,
        };
        assert_eq!(timeline.place(&new), expected, "ride {n}: {new:?}");
        seen[expected as usize] += 1;
        if expected == Placement::Free {
            store::insert_all(&mut tx, user, std::slice::from_ref(&new))
                .await
                .unwrap();
            timeline.add(&new);
        }
    }
    assert!(seen.iter().all(|&count| count > 20), "{seen:?}");
}
