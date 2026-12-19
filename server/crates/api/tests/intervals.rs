//! Linking an Intervals.icu account: OAuth with PKCE, or a personal API key.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use axum::http::StatusCode;
use common::{
    Client,
    intervals::{CLIENT_ID, FakeIntervals, REDIRECT_URI},
};
use serde_json::json;
use sqlx::PgPool;

async fn linked_client(db: PgPool, fake: &FakeIntervals, email: &str) -> Client {
    let mut client = Client::with_integrations(db, fake.config());
    client.login(email).await;
    client
}

/// Runs the OAuth flow for the client's user as `athlete` with `token`.
async fn link_oauth(
    client: &Client,
    fake: &FakeIntervals,
    athlete: &str,
    token: &str,
) -> common::Reply {
    let started = client
        .create("/v1/integrations/intervals/authorizations", json!({}))
        .await;
    let url = started["authorize_url"].as_str().unwrap();
    fake.grant(url, "the-code", athlete, token);
    client
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "oauth", "state": started["state"], "code": "the-code" }),
        )
        .await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn oauth_flow_links_the_account(db: PgPool) {
    let fake = FakeIntervals::start().await;
    fake.add_athlete("i100", "Markus", "unused");
    let client = linked_client(db.clone(), &fake, "rider@example.com").await;

    assert_eq!(
        client.get("/v1/integrations/intervals").await.status,
        StatusCode::NOT_FOUND
    );

    let started = client
        .create("/v1/integrations/intervals/authorizations", json!({}))
        .await;
    let url: reqwest::Url = started["authorize_url"].as_str().unwrap().parse().unwrap();
    assert!(
        url.as_str()
            .starts_with(&format!("{}/oauth/authorize?", fake.base))
    );
    let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(query["client_id"], CLIENT_ID);
    assert_eq!(query["redirect_uri"], REDIRECT_URI);
    assert_eq!(query["scope"], "ACTIVITY:READ");
    assert_eq!(query["state"], started["state"].as_str().unwrap());
    assert_eq!(query["code_challenge_method"], "S256");
    assert_eq!(query["code_challenge"].len(), 43);

    fake.grant(url.as_str(), "c1", "i100", "tok-1");
    let linked = client
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "oauth", "state": started["state"], "code": "c1" }),
        )
        .await;
    assert_eq!(linked.status, StatusCode::OK, "{:?}", linked.body);
    assert_eq!(linked.body["account_id"], "i100");
    assert_eq!(linked.body["account_name"], "Markus");
    assert_eq!(linked.body["method"], "oauth");
    assert_eq!(linked.body["scope"], "ACTIVITY:READ");

    let got = client.get("/v1/integrations/intervals").await;
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(got.body["account_id"], "i100");

    // The token is stored sealed, not as is.
    let secret: Vec<u8> = sqlx::query_scalar("SELECT secret FROM integration")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(!secret.windows(5).any(|w| w == b"tok-1"));

    // The state is used up.
    let again = client
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "oauth", "state": started["state"], "code": "c1" }),
        )
        .await;
    assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(again.code(), "invalid_state");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn oauth_rejects_foreign_state_and_bad_codes(db: PgPool) {
    let fake = FakeIntervals::start().await;
    let client = linked_client(db, &fake, "rider@example.com").await;
    let other = client.other_user("other@example.com").await;

    // Someone else's state does not work.
    let started = client
        .create("/v1/integrations/intervals/authorizations", json!({}))
        .await;
    fake.grant(
        started["authorize_url"].as_str().unwrap(),
        "c1",
        "i100",
        "tok-1",
    );
    let stolen = other
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "oauth", "state": started["state"], "code": "c1" }),
        )
        .await;
    assert_eq!(stolen.code(), "invalid_state");

    // A code Intervals does not know.
    let wrong = client
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "oauth", "state": started["state"], "code": "nope" }),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(wrong.code(), "provider_rejected");

    // A code granted for another challenge (PKCE) fails as well.
    let first = client
        .create("/v1/integrations/intervals/authorizations", json!({}))
        .await;
    let second = client
        .create("/v1/integrations/intervals/authorizations", json!({}))
        .await;
    fake.grant(
        second["authorize_url"].as_str().unwrap(),
        "c2",
        "i100",
        "tok-1",
    );
    let mixed = client
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "oauth", "state": first["state"], "code": "c2" }),
        )
        .await;
    assert_eq!(mixed.code(), "provider_rejected");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_athlete_links_to_one_user(db: PgPool) {
    let fake = FakeIntervals::start().await;
    fake.add_athlete("i100", "Markus", "unused");
    let client = linked_client(db, &fake, "rider@example.com").await;
    let other = client.other_user("other@example.com").await;

    assert_eq!(
        link_oauth(&client, &fake, "i100", "tok-1").await.status,
        StatusCode::OK
    );
    let taken = link_oauth(&other, &fake, "i100", "tok-1").await;
    assert_eq!(taken.status, StatusCode::CONFLICT);
    assert_eq!(taken.code(), "account_already_linked");

    // Linking again (e.g. a new token) replaces the connection.
    let relinked = link_oauth(&client, &fake, "i100", "tok-1").await;
    assert_eq!(relinked.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn api_key_links_where_allowed(db: PgPool) {
    let fake = FakeIntervals::start().await;
    fake.add_athlete("i7", "Self Hoster", "key-123");
    let client = linked_client(db.clone(), &fake, "rider@example.com").await;

    let wrong = client
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "api_key", "api_key": "bad" }),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(wrong.code(), "provider_rejected");

    let linked = client
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "api_key", "api_key": " key-123 " }),
        )
        .await;
    assert_eq!(linked.status, StatusCode::OK, "{:?}", linked.body);
    assert_eq!(linked.body["account_id"], "i7");
    assert_eq!(linked.body["method"], "api_key");
    assert_eq!(linked.body["scope"], json!(null));

    // A shared server does not take API keys.
    let mut config = fake.config();
    config.intervals.allow_api_key = false;
    let mut strict = Client::with_integrations(db, config);
    strict.login("strict@example.com").await;
    let refused = strict
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "api_key", "api_key": "key-123" }),
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(refused.code(), "api_key_not_allowed");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unconfigured_server_refuses_linking(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let started = client
        .post("/v1/integrations/intervals/authorizations", json!({}))
        .await;
    assert_eq!(started.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(started.code(), "integrations_not_configured");

    let fake = FakeIntervals::start().await;
    let mut config = fake.config();
    config.intervals.oauth = None;
    let mut keyless = Client::with_integrations(db, config);
    keyless.login("k@example.com").await;
    let started = keyless
        .post("/v1/integrations/intervals/authorizations", json!({}))
        .await;
    assert_eq!(started.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(started.code(), "oauth_not_configured");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unlinking_revokes_the_token(db: PgPool) {
    let fake = FakeIntervals::start().await;
    fake.add_athlete("i100", "Markus", "unused");
    let client = linked_client(db, &fake, "rider@example.com").await;
    link_oauth(&client, &fake, "i100", "tok-1").await;

    assert_eq!(
        client.delete("/v1/integrations/intervals").await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        fake.data.lock().unwrap().disconnected,
        vec!["tok-1".to_owned()]
    );
    assert_eq!(
        client.get("/v1/integrations/intervals").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        client.delete("/v1/integrations/intervals").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn intervals_down_is_a_bad_gateway(db: PgPool) {
    let fake = FakeIntervals::start().await;
    fake.add_athlete("i7", "Self Hoster", "key-123");
    fake.data.lock().unwrap().rate_limited = true;
    let client = linked_client(db, &fake, "rider@example.com").await;
    let res = client
        .put(
            "/v1/integrations/intervals",
            json!({ "method": "api_key", "api_key": "key-123" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::BAD_GATEWAY);
    assert_eq!(res.code(), "provider_unavailable");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn integrations_list_every_provider(db: PgPool) {
    let fake = FakeIntervals::start().await;
    fake.add_athlete("i100", "Markus", "unused");
    let client = linked_client(db.clone(), &fake, "rider@example.com").await;

    let list = client.get("/v1/integrations").await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(
        list.body,
        json!([{ "provider": "intervals", "methods": ["oauth", "api_key"], "connection": null }])
    );

    link_oauth(&client, &fake, "i100", "tok-1").await;
    let list = client.get("/v1/integrations").await;
    assert_eq!(list.body[0]["connection"]["provider"], "intervals");
    assert_eq!(list.body[0]["connection"]["account_id"], "i100");

    // Off on a server without the key.
    let plain = Client::logged_in(db, "plain@example.com").await;
    let list = plain.get("/v1/integrations").await;
    assert_eq!(list.body[0]["methods"], json!([]));

    // Unknown providers do not exist.
    assert_eq!(
        client.get("/v1/integrations/nope").await.status,
        StatusCode::NOT_FOUND
    );
}
