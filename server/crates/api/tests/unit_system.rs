//! The user's unit system: set at sign-up, changed with PATCH /v1/users/me,
//! used in emails.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use api::{
    mail::Mailer,
    notifications::{self, EmailTransport, Notifier},
};
use axum::http::{Method, StatusCode};
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

/// Logs in a new user the way an app does, passing the unit system.
async fn sign_up(client: &Client, email: &str, unit_system: Value) -> Value {
    let started = client
        .request(
            Method::POST,
            "/v1/login-codes",
            Some(json!({"email": email})),
        )
        .await;
    let code = client
        .sent()
        .last()
        .unwrap()
        .text
        .split_whitespace()
        .find(|w| w.len() == 6 && w.chars().all(|c| c.is_ascii_digit()))
        .unwrap()
        .to_owned();
    let session = client
        .request(
            Method::POST,
            "/v1/sessions",
            Some(json!({"login_code_id": started.body["id"], "code": code,
                        "unit_system": unit_system})),
        )
        .await;
    assert_eq!(session.status, StatusCode::CREATED, "{:?}", session.body);
    session.body
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn metric_by_default_and_changeable(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    assert_eq!(
        client.get("/v1/users/me").await.body["unit_system"],
        "metric"
    );

    let res = client
        .patch("/v1/users/me", json!({"unit_system": "imperial"}))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["unit_system"], "imperial");
    assert_eq!(res.body["email"], "rider@example.com");
    assert_eq!(
        client.get("/v1/users/me").await.body["unit_system"],
        "imperial"
    );

    // Leaving it out changes nothing.
    let res = client.patch("/v1/users/me", json!({})).await;
    assert_eq!(res.body["unit_system"], "imperial");

    for body in [
        json!({"unit_system": "nautical"}),
        json!({"email": "other@example.com"}),
        json!({"theme": "dark"}),
    ] {
        let res = client.patch("/v1/users/me", body.clone()).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(res.code(), "invalid_body");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn sign_up_takes_the_unit_system_once(db: PgPool) {
    let client = Client::new(db);
    let session = sign_up(&client, "rider@example.com", json!("imperial")).await;
    assert_eq!(session["user"]["unit_system"], "imperial");

    // An existing account keeps its setting.
    let session = sign_up(&client, "rider@example.com", json!("metric")).await;
    assert_eq!(session["user"]["unit_system"], "imperial");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reminders_use_the_unit_system(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    client.migrate_jobs().await;
    client
        .patch("/v1/users/me", json!({"unit_system": "imperial"}))
        .await;
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let bike_id = bike["id"].as_str().unwrap();
    let chain = client
        .create(
            "/v1/components",
            json!({
                "type": "chain", "name": "Chain A",
                "mount": {"parent_id": bike_id, "slot": "chain", "mounted_at": "2027-03-01T00:00:00Z"}
            }),
        )
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": chain["id"], "kind": "wax", "interval_distance": 500_000,
                   "starts_at": "2027-03-01T00:00:00Z"}),
        )
        .await;
    sqlx::query(
        "INSERT INTO activity (user_id, bike_id, type, started_at, ended_at, moving_time,
                               distance, source)
         SELECT user_id, id, 'gravel_ride', '2027-03-02T10:00:00Z',
                '2027-03-02T20:00:00Z', 36000, 520000, 'manual'
         FROM component WHERE id = $1::uuid",
    )
    .bind(bike_id)
    .execute(&db)
    .await
    .unwrap();

    let now = datetime!(2027-03-20 08:00 UTC);
    assert_eq!(
        api::maintenance::reminders::queue_due(&db, client.jobs(), now)
            .await
            .unwrap(),
        1
    );
    let id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM notification")
        .fetch_one(&db)
        .await
        .unwrap();
    let (mailer, outbox) = Mailer::memory();
    Notifier::new(db.clone(), vec![EmailTransport::new(mailer.clone()).into()])
        .deliver(id, notifications::Channel::Email)
        .await
        .unwrap();
    let sent = outbox.lock().unwrap();
    assert!(
        sent[0].text.contains("323 of 311 mi since 1 Mar 2027"),
        "{}",
        sent[0].text
    );
}
