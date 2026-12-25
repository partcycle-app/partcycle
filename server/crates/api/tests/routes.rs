#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

use api::{AppParts, AppState, routes};
use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, header},
};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

fn app(db: PgPool, web_url: Option<&str>) -> Router {
    let (mailer, _) = api::mail::Mailer::memory();
    routes::router(
        AppState::new(AppParts {
            db,
            mailer,
            cookie_secure: true,
            client_ip_header: None,
            allowed_emails: None,
            imports: api::config::ImportConfig::with_spool_dir(std::env::temp_dir()),
            integrations: api::integrations::Integrations::disabled(),
            web_url: web_url.map(|url| url.parse().unwrap()),
            api_url: None,
            reminder_check_every: api::maintenance::reminders::DEFAULT_CHECK_EVERY,
        })
        .unwrap(),
    )
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn health_and_readiness(db: PgPool) {
    let app = app(db, None);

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

/// What the API answers a page at `origin`.
async fn ask(app: &Router, method: Method, origin: &str) -> (u16, HeaderMap) {
    let req = Request::builder()
        .method(&method)
        .uri("/v1/users/me")
        .header(header::ORIGIN, origin)
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "PATCH")
        .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    (res.status().as_u16(), res.headers().clone())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn only_the_web_app_may_call_from_another_address(db: PgPool) {
    let web = "https://app.example.com";
    let split = app(db.clone(), Some("https://app.example.com/"));

    let (status, headers) = ask(&split, Method::OPTIONS, web).await;
    assert_eq!(status, 200);
    assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], web);
    assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_CREDENTIALS], "true");
    assert_eq!(
        headers[header::ACCESS_CONTROL_ALLOW_HEADERS],
        "content-type"
    );
    let methods = headers[header::ACCESS_CONTROL_ALLOW_METHODS]
        .to_str()
        .unwrap();
    assert!(methods.contains("PATCH"), "{methods}");

    // Errors as well, or the page could not tell what went wrong.
    let (status, headers) = ask(&split, Method::GET, web).await;
    assert_eq!(status, 401);
    assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], web);

    // The browser compares: any other page is told of the web app only.
    for method in [Method::OPTIONS, Method::GET] {
        let (_, headers) = ask(&split, method, "https://evil.example.com").await;
        assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], web);
    }

    let (_, headers) = ask(&app(db, None), Method::GET, web).await;
    assert!(!headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn answers_carry_security_headers(db: PgPool) {
    let (_, headers) = ask(&app(db, None), Method::GET, "https://app.example.com").await;
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(headers[header::REFERRER_POLICY], "no-referrer");
    assert_eq!(
        headers[header::STRICT_TRANSPORT_SECURITY],
        "max-age=31536000"
    );
    assert_eq!(headers["cross-origin-resource-policy"], "same-site");
    assert_eq!(
        headers[header::CONTENT_SECURITY_POLICY],
        "default-src 'none'; frame-ancestors 'none'"
    );
}

/// As on a rollback, or when it restarts while a newer version takes over.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn starts_on_a_database_with_newer_migrations(db: PgPool) {
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99990101000000, 'from the future', true, '\\x00', 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    api::MIGRATOR.run(&db).await.unwrap();
}
