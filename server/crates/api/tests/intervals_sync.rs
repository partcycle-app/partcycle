//! Syncing rides from Intervals.icu: gear mapping, the overlap rule, updates,
//! withheld Strava rides and what the user threw away.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use std::time::Duration;

use api::integrations::sync::{self, Report};
use axum::http::StatusCode;
use common::{Client, intervals::FakeIntervals};
use domain::activity::Provider;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Setup {
    client: Client,
    fake: FakeIntervals,
    db: PgPool,
    user_id: Uuid,
}

impl Setup {
    async fn new(db: PgPool) -> Self {
        let fake = FakeIntervals::start().await;
        fake.add_athlete("i7", "Rider", "key-1");
        {
            let mut data = fake.data.lock().unwrap();
            data.gear.insert(
                "i7".into(),
                vec![
                    json!({"id": "b1", "type": "Bike", "name": "Gravel", "distance": 1234.5}),
                    json!({"id": "b2", "type": "Bike", "name": "Old MTB", "retired": "2024-01-01"}),
                    json!({"id": "c1", "type": "Chain", "name": "Chain", "component": true}),
                    json!({"id": "s1", "type": "Shoes", "name": "Shoes"}),
                ],
            );
        }
        let mut client = Client::with_integrations(db.clone(), fake.config());
        client.login("rider@example.com").await;
        client.migrate_jobs().await;
        let user_id = client.get("/v1/users/me").await.body["id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        let linked = client
            .put(
                "/v1/integrations/intervals",
                json!({ "method": "api_key", "api_key": "key-1" }),
            )
            .await;
        assert_eq!(linked.status, StatusCode::OK, "{:?}", linked.body);
        Self {
            client,
            fake,
            db,
            user_id,
        }
    }

    fn set_activities(&self, list: Vec<Value>) {
        self.fake
            .data
            .lock()
            .unwrap()
            .activities
            .insert("i7".into(), list);
    }

    async fn sync(&self, full: bool) -> Report {
        sync::sync(
            &self.db,
            self.client.jobs(),
            &self.fake.config(),
            Provider::Intervals,
            self.user_id,
            full,
        )
        .await
        .unwrap()
        .unwrap()
    }

    async fn bike(&self, name: &str) -> Uuid {
        self.client
            .create("/v1/bikes", json!({ "name": name }))
            .await["id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap()
    }

    async fn setup(&self, body: Value) -> common::Reply {
        self.client
            .post("/v1/integrations/intervals/setup", body)
            .await
    }

    async fn activities(&self) -> Vec<Value> {
        let mut items = self.client.get("/v1/activities?limit=200").await.body["items"]
            .as_array()
            .unwrap()
            .clone();
        items.reverse();
        items
    }
}

fn ride(id: &str, start: &str, kind: &str, gear: Option<&str>, km: f64) -> Value {
    let mut a = json!({
        "id": id, "start_date": start, "type": kind, "name": format!("Ride {id}"),
        "distance": km * 1000.0, "moving_time": 3600, "elapsed_time": 3700,
        "total_elevation_gain": 321.4, "total_elevation_loss": 318.6, "source": "GARMIN_CONNECT", "device_name": "Edge 1050",
    });
    if let Some(g) = gear {
        a["gear"] = json!({ "id": g, "name": "whatever", "distance": 1 });
    }
    a
}

fn strava_stub(id: &str, start_local: &str) -> Value {
    json!({
        "id": id, "icu_athlete_id": "i7", "start_date_local": start_local, "source": "STRAVA",
        "_note": "STRAVA activities are not available via the API",
    })
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn linking_reads_the_bikes_for_the_mapping(db: PgPool) {
    let s = Setup::new(db).await;
    let gravel = s.bike("gravel").await;
    let got = s.client.get("/v1/integrations/intervals").await.body;
    assert_eq!(got["status"], "setup");
    let gear = got["gear"].as_array().unwrap();
    // Only bikes: no components, no shoes.
    assert_eq!(gear.len(), 2);
    assert_eq!(gear[0]["key"], "b1");
    assert_eq!(gear[0]["distance"], 1235);
    assert_eq!(gear[0]["bike_id"], json!(null));
    assert_eq!(gear[0]["suggested_bike_id"], json!(gravel));
    assert_eq!(gear[1]["retired"], true);
    assert_eq!(gear[1]["suggested_bike_id"], json!(null));

    // Before the setup, a sync only reads the gear.
    s.set_activities(vec![ride(
        "a1",
        "2026-12-01T08:00:00Z",
        "Ride",
        Some("b1"),
        40.0,
    )]);
    assert_eq!(s.sync(true).await, Report::default());
    assert_eq!(s.activities().await, Vec::<Value>::new());
    let early = s
        .client
        .post("/v1/integrations/intervals/sync", json!({}))
        .await;
    assert_eq!(early.status, StatusCode::CONFLICT);
    assert_eq!(early.code(), "setup_required");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn sync_stores_rides_by_the_mapping(db: PgPool) {
    let s = Setup::new(db).await;
    let gravel = s.bike("Gravel").await;
    let commuter = s.bike("Commuter").await;
    s.set_activities(vec![
        ride("a1", "2026-11-01T08:00:00Z", "GravelRide", Some("b1"), 40.0),
        ride(
            "a2",
            "2026-11-02T08:00:00Z",
            "MountainBikeRide",
            Some("b2"),
            20.0,
        ),
        ride("a3", "2026-11-03T08:00:00Z", "Ride", None, 10.0),
        ride("a4", "2026-11-04T08:00:00Z", "Run", None, 10.0),
        {
            let mut r = ride("a5", "2026-11-05T08:00:00Z", "Ride", Some("b1"), 30.0);
            r["trainer"] = json!(true);
            r
        },
        strava_stub("a6", "2026-11-06T09:00:00"),
        strava_stub("a7", "2026-11-07T09:00:00"),
    ]);

    let res = s
        .setup(json!({
            "bikes": [
                { "key": "b1", "action": "assign", "bike_id": gravel },
                { "key": "b2", "action": "create", "retired": true },
            ],
            "without_gear": commuter,
        }))
        .await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{:?}", res.body);
    assert_eq!(res.body["status"], "active");
    assert_eq!(res.body["without_gear_bike_id"], json!(commuter));
    let created_bike = res.body["gear"][1]["bike_id"].clone();
    assert!(created_bike.is_string());
    assert_eq!(res.body["gear"][0]["bike_id"], json!(gravel));

    let report = s.sync(true).await;
    assert_eq!(
        report,
        Report {
            created: 4,
            withheld: 2,
            not_rides: 1,
            ..Report::default()
        }
    );
    let list = s.activities().await;
    assert_eq!(list.len(), 4);
    assert_eq!(list[0]["type"], "gravel_ride");
    assert_eq!(list[0]["bike_id"], json!(gravel));
    assert_eq!(list[0]["source"], "intervals");
    assert_eq!(list[0]["external_id"], "a1");
    assert_eq!(list[0]["distance"], 40000);
    assert_eq!(list[0]["moving_time"], 3600);
    assert_eq!(list[0]["elapsed_time"], 3700);
    assert_eq!(list[0]["elevation_gain"], 321);
    assert_eq!(list[0]["elevation_loss"], 319);
    assert_eq!(list[0]["started_at"], "2026-11-01T08:00:00Z");
    assert_eq!(list[0]["origin"], "GARMIN_CONNECT");
    assert_eq!(list[0]["device_name"], "Edge 1050");
    assert_eq!(list[1]["type"], "mtb_ride");
    assert_eq!(list[1]["bike_id"], created_bike);
    assert_eq!(list[2]["bike_id"], json!(commuter));
    assert_eq!(list[3]["type"], "virtual_ride");

    let created = s
        .client
        .get(&format!("/v1/bikes/{}", created_bike.as_str().unwrap()))
        .await
        .body;
    assert_eq!(created["name"], "Old MTB");
    assert!(created["retired_at"].is_string());

    let got = s.client.get("/v1/integrations/intervals").await.body;
    assert_eq!(got["withheld_rides"], 2);
    assert!(got["synced_at"].is_string());

    // Reading it all again changes nothing.
    let again = s.sync(true).await;
    assert_eq!(again.created, 0);
    assert_eq!(again.updated, 4);
    assert_eq!(s.activities().await.len(), 4);
    assert_eq!(
        s.client.get("/v1/integrations/intervals").await.body["withheld_rides"],
        2
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn edits_at_intervals_follow_unless_moved_by_hand(db: PgPool) {
    let s = Setup::new(db).await;
    let gravel = s.bike("Gravel").await;
    let old = s.bike("Old").await;
    let other = s.bike("Other").await;
    s.set_activities(vec![
        ride("a1", "2026-11-01T08:00:00Z", "Ride", Some("b1"), 40.0),
        ride("a2", "2026-11-02T08:00:00Z", "Ride", Some("b1"), 20.0),
    ]);
    s.setup(json!({ "bikes": [
        { "key": "b1", "action": "assign", "bike_id": gravel },
        { "key": "b2", "action": "assign", "bike_id": old },
    ]}))
    .await;
    s.sync(true).await;
    let list = s.activities().await;
    // The user moves a2 by hand.
    s.client
        .patch(
            &format!("/v1/activities/{}", list[1]["id"].as_str().unwrap()),
            json!({ "bike_id": other }),
        )
        .await;

    // At Intervals both rides change gear, a1 also its name and distance.
    let mut a1 = ride("a1", "2026-11-01T08:00:00Z", "Ride", Some("b2"), 42.0);
    a1["name"] = json!("Renamed");
    s.set_activities(vec![
        a1,
        ride("a2", "2026-11-02T08:00:00Z", "Ride", Some("b2"), 20.0),
    ]);
    let report = s.sync(true).await;
    assert_eq!(report.updated, 2);
    let list = s.activities().await;
    assert_eq!(list[0]["name"], "Renamed");
    assert_eq!(list[0]["distance"], 42000);
    assert_eq!(list[0]["bike_id"], json!(old));
    assert_eq!(list[1]["bike_id"], json!(other));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn new_gear_waits_unassigned_until_mapped(db: PgPool) {
    let s = Setup::new(db).await;
    let gravel = s.bike("Gravel").await;
    s.setup(json!({ "bikes": [{ "key": "b1", "action": "assign", "bike_id": gravel }] }))
        .await;
    {
        let mut data = s.fake.data.lock().unwrap();
        data.gear
            .get_mut("i7")
            .unwrap()
            .push(json!({"id": "b3", "type": "Bike", "name": "New Road"}));
    }
    s.set_activities(vec![ride(
        "a1",
        "2026-11-01T08:00:00Z",
        "Ride",
        Some("b3"),
        40.0,
    )]);
    s.sync(true).await;
    assert_eq!(s.activities().await[0]["bike_id"], json!(null));
    let got = s.client.get("/v1/integrations/intervals").await.body;
    let b3 = got["gear"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["key"] == "b3")
        .unwrap()
        .clone();
    assert_eq!(b3["unassigned_rides"], 1);

    let res = s
        .setup(json!({ "bikes": [{ "key": "b3", "action": "create", "bike_type": "road" }] }))
        .await;
    assert_eq!(res.status, StatusCode::ACCEPTED);
    let road = res.body["gear"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["key"] == "b3")
        .unwrap()["bike_id"]
        .clone();
    assert!(road.is_string());
    assert_eq!(s.activities().await[0]["bike_id"], road);
    let path = format!("/v1/bikes/{}", road.as_str().unwrap());
    assert_eq!(s.client.get(&path).await.body["bike_type"], "road");
    // b1 kept its mapping.
    assert_eq!(res.body["gear"][0]["bike_id"], json!(gravel));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn overlap_rule_applies_and_dismissed_rides_stay_gone(db: PgPool) {
    let s = Setup::new(db).await;
    // The same ride recorded by hand, and another one it overlaps.
    s.client
        .create(
            "/v1/activities",
            json!({ "started_at": "2026-11-01T08:00:00Z", "distance": 40100,
                    "moving_time": 3600, "elapsed_time": 3700, "type": "ride" }),
        )
        .await;
    s.client
        .create(
            "/v1/activities",
            json!({ "started_at": "2026-11-02T08:30:00Z", "distance": 5000,
                    "moving_time": 600, "type": "ride" }),
        )
        .await;
    s.set_activities(vec![
        ride("a1", "2026-11-01T08:00:00Z", "Ride", None, 40.0),
        ride("a2", "2026-11-02T08:00:00Z", "Ride", None, 30.0),
        ride("a3", "2026-11-03T08:00:00Z", "Ride", None, 30.0),
    ]);
    s.setup(json!({ "bikes": [] })).await;
    let report = s.sync(true).await;
    assert_eq!(
        (report.created, report.duplicates, report.conflicts),
        (1, 1, 1)
    );

    // The new conflict comes with a notification, once: syncing again
    // refreshes the entry without telling the user again.
    let conflicts = s.client.get("/v1/activity-conflicts").await.body;
    let conflict = conflicts["items"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(s.sync(true).await.conflicts, 1);
    let notifications: Vec<(String, Value)> =
        sqlx::query_as("SELECT kind, content FROM notification")
            .fetch_all(&s.db)
            .await
            .unwrap();
    let [(kind, content)] = notifications.as_slice() else {
        panic!("{notifications:?}");
    };
    assert_eq!(kind, "activity_conflicts");
    assert_eq!(content["source"], "intervals");
    assert_eq!(content["items"][0]["conflict_id"], json!(conflict));
    assert_eq!(content["items"][0]["name"], "Ride a2");
    assert_eq!(content["items"][0]["distance"], 30000);

    // Dropping the conflict and deleting a3 sticks across syncs.
    assert_eq!(
        s.client
            .delete(&format!("/v1/activity-conflicts/{conflict}"))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let a3 = s
        .activities()
        .await
        .into_iter()
        .find(|a| a["external_id"] == "a3")
        .unwrap();
    s.client
        .delete(&format!("/v1/activities/{}", a3["id"].as_str().unwrap()))
        .await;
    let again = s.sync(true).await;
    assert_eq!((again.created, again.conflicts), (0, 0));
    assert_eq!(s.activities().await.len(), 2);
    assert_eq!(
        s.client.get("/v1/activity-conflicts").await.body["items"],
        json!([])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn incremental_sync_reads_from_shortly_before_the_last(db: PgPool) {
    let s = Setup::new(db).await;
    s.setup(json!({ "bikes": [], "history_from": "2025-06-01" }))
        .await;
    s.sync(true).await;
    s.sync(false).await;
    let requests = s.fake.data.lock().unwrap().list_requests.clone();
    assert_eq!(requests[0].0, "2025-05-31");
    let today = time::OffsetDateTime::now_utc().date();
    assert_eq!(requests[1].0, (today - time::Duration::days(4)).to_string());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn revoked_access_stops_syncing(db: PgPool) {
    let s = Setup::new(db).await;
    s.setup(json!({ "bikes": [] })).await;
    s.fake.data.lock().unwrap().credentials.clear();
    s.client.start_jobs().await;
    assert_eq!(
        s.client
            .post("/v1/integrations/intervals/sync", json!({}))
            .await
            .status,
        StatusCode::ACCEPTED
    );
    let mut got = Value::Null;
    for _ in 0..200 {
        got = s.client.get("/v1/integrations/intervals").await.body;
        if got["sync_error"] == "unauthorized" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(got["sync_error"], "unauthorized");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn setup_validates_the_mapping(db: PgPool) {
    let s = Setup::new(db).await;
    let unknown = s
        .setup(json!({ "bikes": [{ "key": "s1", "action": "create" }] }))
        .await;
    assert_eq!(unknown.code(), "unknown_bike_key");
    let twice = s
        .setup(json!({ "bikes": [
            { "key": "b1", "action": "create" },
            { "key": "b1", "action": "unassigned" },
        ]}))
        .await;
    assert_eq!(twice.code(), "duplicate_bike_key");
    let no_bike = s
        .setup(json!({ "bikes": [{ "key": "b1", "action": "assign" }] }))
        .await;
    assert_eq!(no_bike.code(), "invalid_body");
    let foreign = s
        .setup(json!({ "bikes": [{ "key": "b1", "action": "assign", "bike_id": Uuid::now_v7() }] }))
        .await;
    assert_eq!(foreign.code(), "unknown_bike");

    // Syncing through the job queue works end to end.
    s.set_activities(vec![ride("a1", "2026-11-01T08:00:00Z", "Ride", None, 40.0)]);
    s.client.start_jobs().await;
    let ok = s.setup(json!({ "bikes": [] })).await;
    assert_eq!(ok.status, StatusCode::ACCEPTED);
    for _ in 0..200 {
        if !s.activities().await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(s.activities().await.len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn webhooks_trigger_a_sync(db: PgPool) {
    let s = Setup::new(db).await;
    s.setup(json!({ "bikes": [] })).await;
    let anonymous = s.client.anonymous();

    let wrong = anonymous
        .post(
            "/v1/webhooks/intervals",
            json!({ "secret": "nope", "events": [] }),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::FORBIDDEN);
    assert_eq!(wrong.code(), "invalid_webhook_secret");

    s.set_activities(vec![ride("a1", "2026-12-14T08:00:00Z", "Ride", None, 40.0)]);
    s.client.start_jobs().await;
    let res = anonymous
        .post(
            "/v1/webhooks/intervals",
            json!({
                "secret": common::intervals::WEBHOOK_SECRET,
                "events": [
                    { "athlete_id": "i7", "type": "ACTIVITY_UPLOADED", "timestamp": "2026-12-14T09:00:00Z" },
                    { "athlete_id": "i7", "type": "ACTIVITY_ANALYZED", "timestamp": "2026-12-14T09:01:00Z" },
                    { "athlete_id": "i999", "type": "ACTIVITY_UPLOADED", "timestamp": "2026-12-14T09:00:00Z" },
                    { "athlete_id": "i7", "type": "CALENDAR_UPDATED", "timestamp": "2026-12-14T09:00:00Z" },
                ],
            }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{:?}", res.body);
    for _ in 0..200 {
        if !s.activities().await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(s.activities().await.len(), 1);

    // Off where the server has no webhook secret.
    let mut config = s.fake.config();
    config.intervals.webhook_secret = None;
    let plain = Client::with_integrations(s.db.clone(), config);
    let off = plain
        .post(
            "/v1/webhooks/intervals",
            json!({ "secret": "x", "events": [] }),
        )
        .await;
    assert_eq!(off.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_gears_may_stand_for_one_bike(db: PgPool) {
    let s = Setup::new(db).await;
    let gravel = s.bike("Gravel").await;
    let res = s
        .setup(json!({ "bikes": [
            { "key": "b1", "action": "assign", "bike_id": gravel },
            { "key": "b2", "action": "assign", "bike_id": gravel },
        ] }))
        .await;
    for gear in res.body["gear"].as_array().unwrap() {
        assert_eq!(gear["bike_id"], json!(gravel), "{gear}");
    }
}
