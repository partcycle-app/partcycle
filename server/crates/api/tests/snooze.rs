//! What a notification email's links do: "remind me later" and unsubscribe.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use api::{
    mail::Mailer,
    notifications::{Channel, EmailTransport, Notifier, snooze::Resurface},
    resurface::resurface,
};
use axum::http::StatusCode;
use common::{API_URL, Client, WEB_URL};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}

fn rfc3339(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap()
}

async fn ride(db: &PgPool, bike: &str, at: &str, km: i64) {
    sqlx::query(
        "INSERT INTO activity (user_id, bike_id, type, started_at, ended_at, moving_time,
                               distance, source)
         SELECT user_id, id, 'gravel_ride', $2::timestamptz,
                $2::timestamptz + make_interval(secs => $3), $3, $4, 'manual'
         FROM component WHERE id = $1::uuid",
    )
    .bind(bike)
    .bind(at)
    .bind(i32::try_from(km * 120).unwrap())
    .bind(km * 1000)
    .execute(db)
    .await
    .unwrap();
}

/// A chain due for waxing and cleaning, its reminder created and emailed.
/// Returns the chain, the notification and the token from the email's link.
async fn reminded(client: &Client, db: &PgPool) -> (Value, Uuid, String) {
    client.migrate_jobs().await;
    let bike = client.create("/v1/bikes", json!({"name": "Gravel"})).await;
    let chain = client
        .create(
            "/v1/components",
            json!({
                "type": "chain", "name": "Chain A",
                "mount": {"parent_id": id(&bike), "slot": "chain", "mounted_at": "2025-06-01T00:00:00Z"}
            }),
        )
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "wax", "interval_distance": 500_000,
                   "starts_at": "2025-06-01T00:00:00Z"}),
        )
        .await;
    client
        .create(
            "/v1/service-rules",
            json!({"component_id": id(&chain), "kind": "clean", "interval_distance": 300_000,
                   "starts_at": "2025-06-01T00:00:00Z"}),
        )
        .await;
    ride(db, &id(&bike), "2025-06-02T10:00:00Z", 520).await;
    let now = OffsetDateTime::now_utc();
    api::maintenance::reminders::queue_due(db, client.jobs(), now)
        .await
        .unwrap();
    let notification: Uuid = sqlx::query_scalar("SELECT id FROM notification")
        .fetch_one(db)
        .await
        .unwrap();
    let (mailer, outbox) = Mailer::memory();
    let transport = EmailTransport::new(mailer)
        .with_web_url(Some(format!("{WEB_URL}/")))
        .with_api_url(Some(API_URL.to_owned()));
    assert!(
        Notifier::new(db.clone(), vec![transport.into()])
            .deliver(notification, Channel::Email)
            .await
            .unwrap()
    );
    let email = outbox.lock().unwrap()[0].clone();
    let body = email.text;
    let prefix = format!("{WEB_URL}/notifications/{notification}/snooze?token=");
    let start = body.find(&prefix).expect(&body) + prefix.len();
    let token = body[start..].lines().next().unwrap().to_owned();
    assert_eq!(token.len(), 64);
    assert_eq!(
        email.unsubscribe.unwrap(),
        format!("{API_URL}/v1/notifications/{notification}/unsubscribe?token={token}")
    );
    (chain, notification, token)
}

async fn notifications(db: &PgPool) -> Vec<(Uuid, Option<Uuid>)> {
    sqlx::query_as("SELECT id, snoozed_from FROM notification ORDER BY id")
        .fetch_all(db)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn email_link_snoozes_and_it_comes_back_with_the_current_state(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, notification, token) = reminded(&client, &db).await;
    let path = format!("/v1/notifications/{notification}/snooze");
    let now = OffsetDateTime::now_utc();
    let until = (now + Duration::days(1)).replace_nanosecond(0).unwrap();

    let anonymous = client.anonymous();
    let reply = anonymous
        .post(&path, json!({"until": rfc3339(until)}))
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    let reply = anonymous
        .post(
            &path,
            json!({"until": rfc3339(until), "token": "0".repeat(64)}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);

    let reply = anonymous
        .post(&path, json!({"until": rfc3339(until), "token": token}))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["kind"], "service_due");
    assert_eq!(reply.body["snoozed_until"], rfc3339(until));

    // The job waits for that time.
    let scheduled: OffsetDateTime = sqlx::query_scalar(
        "SELECT scheduled_at FROM river_job WHERE kind = 'notification_resurface'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(scheduled, until);

    // Still due then: a new notification, linked to the snoozed one.
    let args = Resurface {
        notification_id: notification,
        until,
    };
    let fresh = resurface(&db, client.jobs(), &args, until).await.unwrap();
    let fresh = fresh.expect("still due");
    assert_eq!(
        notifications(&db).await,
        [(notification, None), (fresh, Some(notification))]
    );
    let content: Value = sqlx::query_scalar("SELECT content FROM notification WHERE id = $1")
        .bind(fresh)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(content["items"][0]["kind"], "wax");
    // The current state: the rides since the snooze count.
    assert_eq!(content["items"][0]["distance"], 520_000);
    assert_eq!(content["items"][0]["interval_distance"], 500_000);

    // Once only.
    assert_eq!(
        resurface(&db, client.jobs(), &args, until).await.unwrap(),
        None
    );
    let reply = client.post(&path, json!({"until": rfc3339(until)})).await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(reply.code(), "already_resurfaced");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nothing_comes_back_once_serviced(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (chain, notification, _) = reminded(&client, &db).await;
    let path = format!("/v1/notifications/{notification}/snooze");
    let now = OffsetDateTime::now_utc();
    let first = (now + Duration::hours(2)).replace_nanosecond(0).unwrap();
    let until = (now + Duration::days(3)).replace_nanosecond(0).unwrap();
    for at in [first, until] {
        let reply = client.post(&path, json!({"until": rfc3339(at)})).await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    }
    // Snoozed again: the job for the first time does nothing.
    let stale = Resurface {
        notification_id: notification,
        until: first,
    };
    assert_eq!(
        resurface(&db, client.jobs(), &stale, first).await.unwrap(),
        None
    );

    for kind in ["wax", "clean"] {
        client
            .create(
                "/v1/services",
                json!({"component_id": id(&chain), "kind": kind, "performed_at": rfc3339(now)}),
            )
            .await;
    }
    let args = Resurface {
        notification_id: notification,
        until,
    };
    assert_eq!(
        resurface(&db, client.jobs(), &args, until).await.unwrap(),
        None
    );
    assert_eq!(notifications(&db).await.len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn checks_time_owner_and_kind(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, notification, _) = reminded(&client, &db).await;
    let path = format!("/v1/notifications/{notification}/snooze");
    let now = OffsetDateTime::now_utc();
    for at in [now + Duration::minutes(5), now + Duration::days(31)] {
        let reply = client.post(&path, json!({"until": rfc3339(at)})).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(reply.code(), "invalid_until");
    }
    let tomorrow = rfc3339(now + Duration::days(1));
    let other = client.other_user("other@example.com").await;
    assert_eq!(
        other.post(&path, json!({"until": tomorrow})).await.status,
        StatusCode::NOT_FOUND
    );

    // News cannot be put off.
    sqlx::query("UPDATE notification SET kind = 'import_finished'")
        .execute(&db)
        .await
        .unwrap();
    let reply = client.post(&path, json!({"until": tomorrow})).await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(reply.code(), "not_snoozable");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn single_parts_and_undo(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, notification, token) = reminded(&client, &db).await;
    let path = format!("/v1/notifications/{notification}");
    let snooze = format!("{path}/snooze");

    // The page behind the email link reads it with the token.
    let anonymous = client.anonymous();
    assert_eq!(
        anonymous.get(&path).await.status,
        axum::http::StatusCode::UNAUTHORIZED
    );
    let view = anonymous.get(&format!("{path}?token={token}")).await;
    assert_eq!(view.status, StatusCode::OK, "{:?}", view.body);
    assert_eq!(view.body["content"]["kind"], "service_due");
    assert_eq!(view.body["snoozable"], true);
    assert_eq!(view.body["snooze_count"], 0);
    // The token wins over a session: the link works in a browser signed in
    // as someone else (or with an expired session).
    let other = client.other_user("someone@example.com").await;
    assert_eq!(other.get(&path).await.status, StatusCode::NOT_FOUND);
    let view = other.get(&format!("{path}?token={token}")).await;
    assert_eq!(view.status, StatusCode::OK, "{:?}", view.body);
    let items = view.body["content"]["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 2);
    let clean = items.iter().find(|i| i["kind"] == "clean").unwrap()["rule_id"].clone();

    let now = OffsetDateTime::now_utc();
    let until = (now + Duration::days(1)).replace_nanosecond(0).unwrap();
    for (items, code) in [
        (json!([]), "invalid_items"),
        (json!([Uuid::nil()]), "invalid_items"),
    ] {
        let reply = client
            .post(&snooze, json!({"until": rfc3339(until), "items": items}))
            .await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(reply.code(), code);
    }

    // Undo from the toast: nothing comes back.
    let reply = client.post(&snooze, json!({"until": rfc3339(until)})).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(
        anonymous
            .delete(&format!("{snooze}?token={token}"))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(client.get(&path).await.body["snoozed_until"], Value::Null);
    let args = Resurface {
        notification_id: notification,
        until,
    };
    assert_eq!(
        resurface(&db, client.jobs(), &args, until).await.unwrap(),
        None
    );

    // Only the cleaning comes back.
    let reply = client
        .post(&snooze, json!({"until": rfc3339(until), "items": [clean]}))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.body["snoozed_items"], json!([clean]));
    let fresh = resurface(&db, client.jobs(), &args, until)
        .await
        .unwrap()
        .unwrap();
    let again = client.get(&format!("/v1/notifications/{fresh}")).await.body;
    assert_eq!(again["snooze_count"], 1);
    let items = again["content"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["rule_id"], clean);

    let other = client.other_user("other@example.com").await;
    assert_eq!(other.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        client.delete(&snooze).await.status,
        StatusCode::CONFLICT,
        "came back already"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn links_stop_working_after_60_days(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, notification, token) = reminded(&client, &db).await;
    let link = format!("/v1/notifications/{notification}?token={token}");
    for (days, status) in [(59, StatusCode::OK), (60, StatusCode::UNAUTHORIZED)] {
        sqlx::query("UPDATE notification SET created_at = now() - make_interval(days => $1)")
            .bind(days)
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(client.anonymous().get(&link).await.status, status);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unsubscribing_turns_off_that_kind_of_email(db: PgPool) {
    const SETTINGS: &str = "/v1/users/me/notification-settings";
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, notification, token) = reminded(&client, &db).await;
    let path = format!("/v1/notifications/{notification}/unsubscribe");
    let link = format!("{path}?token={token}");
    let anonymous = client.anonymous();

    // Opening the link only leads to the page that asks.
    let reply = anonymous.get(&link).await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER);
    assert_eq!(
        reply.location.unwrap(),
        format!("{WEB_URL}/notifications/{notification}/unsubscribe?token={token}")
    );
    let kinds = client.get(SETTINGS).await.body["kinds"].clone();
    assert_eq!(kinds["service_due"]["email"], true);

    // As mail apps call it; a second call changes nothing.
    for _ in 0..2 {
        let one_click: &[u8] = b"One-Click";
        let reply = anonymous
            .upload(&link, &[("List-Unsubscribe", None, one_click)])
            .await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{:?}", reply.body);
        let settings = client.get(SETTINGS).await.body;
        assert_eq!(settings["kinds"]["service_due"]["email"], false);
        assert_eq!(settings["kinds"]["part_worn"]["email"], true);
        assert_eq!(settings["channels"]["email"]["enabled"], true);
    }

    let undone = anonymous.delete(&link).await;
    assert_eq!(undone.status, StatusCode::NO_CONTENT);
    let kinds = client.get(SETTINGS).await.body["kinds"].clone();
    assert_eq!(kinds["service_due"]["email"], true);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unsubscribing_needs_the_token_of_that_email(db: PgPool) {
    let client = Client::logged_in(db.clone(), "rider@example.com").await;
    let (_, notification, token) = reminded(&client, &db).await;
    let wrong = "0".repeat(64);
    for link in [
        format!("/v1/notifications/{notification}/unsubscribe?token={wrong}"),
        format!(
            "/v1/notifications/{}/unsubscribe?token={token}",
            Uuid::nil()
        ),
    ] {
        let reply = client.post(&link, json!({})).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    }

    sqlx::query("UPDATE notification SET created_at = now() - interval '61 days'")
        .execute(&db)
        .await
        .unwrap();
    let old = format!("/v1/notifications/{notification}/unsubscribe?token={token}");
    let reply = client.post(&old, json!({})).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}
