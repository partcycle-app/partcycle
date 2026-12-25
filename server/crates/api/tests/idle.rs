//! When the app ends itself because nobody uses it.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

use std::time::Duration;

use api::idle::{self, Activity};
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    middleware::from_fn_with_state,
    routing::get,
};
use sqlx::PgPool;
use tower::ServiceExt;

const IDLE: Duration = Duration::from_millis(500);

/// Whether the app would have ended itself within `time`.
async fn ends_within(db: &PgPool, activity: &Activity, time: Duration) -> bool {
    tokio::time::timeout(time, idle::wait(db, activity, IDLE))
        .await
        .is_ok()
}

fn app(activity: &Activity) -> Router {
    Router::new()
        .route("/healthz", get(async || "ok"))
        .route("/ok", get(async || "ok"))
        .route("/slow", get(async || tokio::time::sleep(IDLE * 3).await))
        .layer(from_fn_with_state(activity.clone(), idle::track))
}

async fn call(app: &Router, path: &str) -> StatusCode {
    let req = Request::get(path).body(Body::empty()).unwrap();
    app.clone().oneshot(req).await.unwrap().status()
}

#[sqlx::test(migrations = false)]
async fn ends_after_the_last_use(db: PgPool) {
    api::jobs::migrate(&db).await.unwrap();
    let activity = Activity::new();
    let app = app(&activity);
    assert!(!ends_within(&db, &activity, IDLE / 2).await);

    // A request starts the wait over; a running one holds it up.
    call(&app, "/ok").await;
    assert!(!ends_within(&db, &activity, IDLE * 4 / 5).await);
    let slow = tokio::spawn({
        let app = app.clone();
        async move { call(&app, "/slow").await }
    });
    tokio::time::sleep(IDLE / 10).await;
    assert!(!ends_within(&db, &activity, IDLE * 2).await);
    slow.await.unwrap();
    assert!(ends_within(&db, &activity, IDLE * 4).await);

    // Scanners and health checks do not count.
    assert_eq!(call(&app, "/wp-login.php").await, StatusCode::NOT_FOUND);
    assert_eq!(call(&app, "/healthz").await, StatusCode::OK);
    assert!(ends_within(&db, &activity, IDLE / 2).await);
}

#[sqlx::test(migrations = false)]
async fn waits_for_jobs(db: PgPool) {
    api::jobs::migrate(&db).await.unwrap();
    let activity = Activity::new();
    let job = async |state: &str, due: &str| {
        sqlx::query("DELETE FROM river_job")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO river_job (kind, args, max_attempts, state, scheduled_at)
             VALUES ('test', '{}', 5, $1::river_job_state, now() + $2::interval)",
        )
        .bind(state)
        .bind(due)
        .execute(&db)
        .await
        .unwrap();
    };

    for (state, due) in [
        ("available", "0"),
        ("running", "0"),
        ("retryable", "100 ms"),
    ] {
        job(state, due).await;
        assert!(!ends_within(&db, &activity, IDLE * 3).await, "{state}");
    }
    // The next start is early enough for this one.
    job("retryable", "1 hour").await;
    assert!(ends_within(&db, &activity, IDLE * 3).await);
}
