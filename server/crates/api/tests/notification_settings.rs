//! Notification settings: a switch per channel and per kind and channel.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use axum::http::StatusCode;
use common::Client;
use serde_json::json;
use sqlx::PgPool;

const PATH: &str = "/v1/users/me/notification-settings";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn defaults_per_kind(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let res = client.get(PATH).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(
        res.body,
        json!({
            "channels": {"email": {"enabled": true}},
            "kinds": {
                "service_due": {"email": true},
                "part_worn": {"email": true},
                "activity_conflicts": {"email": true},
                "import_finished": {"email": false},
            },
        })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn patch_changes_only_what_it_names_and_null_resets(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let other = client.other_user("other@example.com").await;

    let res = client
        .patch(
            PATH,
            json!({"channels": {"email": {"enabled": false}},
                   "kinds": {"import_finished": {"email": true}}}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["channels"]["email"]["enabled"], false);
    assert_eq!(res.body["kinds"]["import_finished"]["email"], true);
    assert_eq!(res.body["kinds"]["service_due"]["email"], true);

    let res = client
        .patch(PATH, json!({"kinds": {"service_due": {"email": false}}}))
        .await;
    assert_eq!(res.body["channels"]["email"]["enabled"], false);
    assert_eq!(res.body["kinds"]["service_due"]["email"], false);
    assert_eq!(client.get(PATH).await.body, res.body);

    // Back to the defaults.
    let res = client
        .patch(
            PATH,
            json!({"channels": {"email": {"enabled": null}},
                   "kinds": {"service_due": {"email": null}, "import_finished": {"email": null}}}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, other.get(PATH).await.body);

    // Another user's settings stay as they were.
    client
        .patch(PATH, json!({"channels": {"email": {"enabled": false}}}))
        .await;
    assert_eq!(
        other.get(PATH).await.body["channels"]["email"]["enabled"],
        true
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rejects_unknown_channels_and_kinds(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    for body in [
        json!({"channels": {"pigeon": {"enabled": true}}}),
        json!({"kinds": {"weather": {"email": true}}}),
        json!({"kinds": {"service_due": {"pigeon": true}}}),
        json!({"kinds": {"service_due": {"email": "yes"}}}),
        json!({"theme": "dark"}),
    ] {
        let res = client.patch(PATH, body.clone()).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(res.code(), "invalid_body");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn needs_a_session(db: PgPool) {
    let client = Client::logged_in(db, "rider@example.com").await;
    let anonymous = client.anonymous();
    assert_eq!(anonymous.get(PATH).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        anonymous.patch(PATH, json!({})).await.status,
        StatusCode::UNAUTHORIZED
    );
}
