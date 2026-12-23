#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

use api::{AppParts, AppState, routes};
use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn health_and_readiness(db: PgPool) {
    let (mailer, _) = api::mail::Mailer::memory();
    let app = routes::router(
        AppState::new(AppParts {
            db,
            mailer,
            cookie_secure: true,
            client_ip_header: None,
            imports: api::config::ImportConfig::with_spool_dir(std::env::temp_dir()),
            integrations: api::integrations::Integrations::disabled(),
            web_url: None,
            reminder_check_every: api::maintenance::reminders::DEFAULT_CHECK_EVERY,
        })
        .unwrap(),
    );

    for path in ["/healthz", "/readyz"] {
        let res = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), 200, "{path}");
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["status"], "ok", "{path}");
    }
}

#[sqlx::test(migrations = false)]
async fn database_meets_minimum_version(db: PgPool) {
    api::check_postgres_version(&db).await.unwrap();
}
