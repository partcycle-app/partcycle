//! Reports of errors in the web app. That they reach the log is tested in
//! `telemetry.rs`.
#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use axum::http::StatusCode;
use common::Client;
use serde_json::json;
use sqlx::PgPool;

const PATH: &str = "/v1/client-errors";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn takes_reports_without_a_session(db: PgPool) {
    let client = Client::new(db);
    let least = json!({ "name": "Error", "message": "oops", "version": "abc1234" });
    let reply = client.post(PATH, least).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{:?}", reply.body);

    let reply = client.post(PATH, json!({ "message": "oops" })).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.code(), "invalid_body");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn refuses_large_reports(db: PgPool) {
    let client = Client::new(db);
    let large = json!({ "name": "Error", "message": "x".repeat(20_000), "version": "abc1234" });
    let reply = client.post(PATH, large).await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(reply.code(), "payload_too_large");
}
