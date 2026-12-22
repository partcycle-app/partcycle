//! Login by email code, sessions and logout through the HTTP API.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

use std::sync::{Arc, Mutex};

use api::{
    AppParts, AppState,
    auth::{MAX_CODE_ATTEMPTS, MAX_CODES_PER_HOUR, SESSION_COOKIE},
    mail::{Email, Mailer},
    routes,
};
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

struct TestApp {
    app: Router,
    outbox: Arc<Mutex<Vec<Email>>>,
}

struct Reply {
    status: StatusCode,
    set_cookie: Option<String>,
    retry_after: Option<String>,
    www_authenticate: Option<String>,
    content_type: Option<String>,
    body: Value,
}

impl TestApp {
    fn new(db: PgPool) -> Self {
        let (mailer, outbox) = Mailer::memory();
        let app = routes::router(
            AppState::new(AppParts {
                db,
                mailer,
                cookie_secure: true,
                imports: api::config::ImportConfig::with_spool_dir(std::env::temp_dir()),
                integrations: api::integrations::Integrations::disabled(),
                web_url: None,
                reminder_check_every: api::maintenance::reminders::DEFAULT_CHECK_EVERY,
            })
            .unwrap(),
        );
        Self { app, outbox }
    }

    async fn call(&self, req: Request<Body>) -> Reply {
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let get = |name| {
            res.headers()
                .get(name)
                .map(|v: &header::HeaderValue| v.to_str().unwrap().to_owned())
        };
        let set_cookie = get(header::SET_COOKIE);
        let retry_after = get(header::RETRY_AFTER);
        let www_authenticate = get(header::WWW_AUTHENTICATE);
        let content_type = get(header::CONTENT_TYPE);
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        Reply {
            status,
            set_cookie,
            retry_after,
            www_authenticate,
            content_type,
            body,
        }
    }

    async fn post(&self, path: &str, body: Value) -> Reply {
        self.call(
            Request::post(path)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
    }

    async fn start(&self, email: &str) -> Reply {
        self.post("/v1/login-codes", json!({ "email": email }))
            .await
    }

    async fn verify(&self, login_id: &Value, code: &str) -> Reply {
        self.post(
            "/v1/sessions",
            json!({ "login_code_id": login_id, "code": code }),
        )
        .await
    }

    /// The code from the most recent email.
    fn last_code(&self) -> String {
        let outbox = self.outbox.lock().unwrap();
        let mail = outbox.last().expect("an email was sent");
        mail.body
            .split_whitespace()
            .find(|w| w.len() == 6 && w.chars().all(|c| c.is_ascii_digit()))
            .expect("code in body")
            .to_owned()
    }

    /// Full login, returns the session token.
    async fn login(&self, email: &str) -> String {
        let started = self.start(email).await;
        assert_eq!(started.status, StatusCode::CREATED, "{:?}", started.body);
        let verified = self.verify(&started.body["id"], &self.last_code()).await;
        assert_eq!(verified.status, StatusCode::CREATED, "{:?}", verified.body);
        verified.body["token"].as_str().unwrap().to_owned()
    }

    async fn me_with(&self, name: &str, value: &str) -> Reply {
        self.call(
            Request::get("/v1/users/me")
                .header(name, value)
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }
}

fn wrong(code: &str) -> String {
    let n: u32 = code.parse().unwrap();
    format!("{:06}", (n + 1) % 1_000_000)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn login_creates_account_and_session(db: PgPool) {
    let t = TestApp::new(db.clone());

    let started = t.start("  Rider@Example.com ").await;
    assert_eq!(started.status, StatusCode::CREATED);
    {
        let outbox = t.outbox.lock().unwrap();
        assert_eq!(outbox.len(), 1);
        assert_eq!(outbox[0].to, "Rider@Example.com");
        assert!(outbox[0].subject.contains("login code"));
    }

    let verified = t.verify(&started.body["id"], &t.last_code()).await;
    assert_eq!(verified.status, StatusCode::CREATED, "{:?}", verified.body);
    assert!(verified.body["id"].is_string());
    assert_eq!(verified.body["user"]["email"], "Rider@Example.com");
    let token = verified.body["token"].as_str().unwrap();
    assert_eq!(token.len(), 64);

    let cookie = verified.set_cookie.unwrap();
    assert!(
        cookie.starts_with(&format!("{SESSION_COOKIE}={token};")),
        "{cookie}"
    );
    for attr in ["HttpOnly", "SameSite=Lax", "Secure", "Path=/"] {
        assert!(cookie.contains(attr), "{cookie} lacks {attr}");
    }

    // Only hashes are stored.
    let stored: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM session WHERE token_hash = convert_to($1, 'UTF8')",
    )
    .bind(token)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(stored, 0);

    let me = t.me_with("authorization", &format!("Bearer {token}")).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["id"], verified.body["user"]["id"]);

    let me = t
        .me_with("cookie", &format!("theme=dark; {SESSION_COOKIE}={token}"))
        .await;
    assert_eq!(me.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn second_login_reuses_account_regardless_of_case(db: PgPool) {
    let t = TestApp::new(db.clone());
    let first = t.login("rider@example.com").await;
    let second = t.login("RIDER@example.com").await;
    assert_ne!(first, second);

    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM app_user")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(users, 1);
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM session")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(sessions, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn code_works_only_once(db: PgPool) {
    let t = TestApp::new(db);
    let started = t.start("rider@example.com").await;
    let code = t.last_code();

    assert_eq!(
        t.verify(&started.body["id"], &code).await.status,
        StatusCode::CREATED
    );
    let again = t.verify(&started.body["id"], &code).await;
    assert_eq!(again.status, StatusCode::UNAUTHORIZED);
    assert_eq!(again.body["code"], "code_expired");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn wrong_codes_burn_the_login(db: PgPool) {
    let t = TestApp::new(db);
    let started = t.start("rider@example.com").await;
    let code = t.last_code();

    for _ in 0..MAX_CODE_ATTEMPTS {
        let res = t.verify(&started.body["id"], &wrong(&code)).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
        assert_eq!(res.body["code"], "invalid_code");
    }
    // Even the right code is refused now.
    let res = t.verify(&started.body["id"], &code).await;
    assert_eq!(res.body["code"], "code_expired");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn expired_code_is_refused(db: PgPool) {
    let t = TestApp::new(db.clone());
    let started = t.start("rider@example.com").await;
    sqlx::query("UPDATE login_code SET expires_at = now() - interval '1 second'")
        .execute(&db)
        .await
        .unwrap();

    let res = t.verify(&started.body["id"], &t.last_code()).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.body["code"], "code_expired");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn code_requests_are_rate_limited_per_address(db: PgPool) {
    let t = TestApp::new(db);
    for _ in 0..MAX_CODES_PER_HOUR {
        assert_eq!(
            t.start("rider@example.com").await.status,
            StatusCode::CREATED
        );
    }
    let res = t.start("Rider@Example.com").await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    let retry_after: u64 = res.retry_after.unwrap().parse().unwrap();
    assert!((3500..=3600).contains(&retry_after), "{retry_after}");
    assert_eq!(
        t.outbox.lock().unwrap().len(),
        usize::try_from(MAX_CODES_PER_HOUR).unwrap()
    );

    // Other addresses are not affected.
    assert_eq!(
        t.start("other@example.com").await.status,
        StatusCode::CREATED
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn invalid_email_is_rejected(db: PgPool) {
    let t = TestApp::new(db);
    let res = t.start("not-an-email").await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["code"], "invalid_email");
    assert!(t.outbox.lock().unwrap().is_empty());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn protected_routes_need_a_valid_session(db: PgPool) {
    let t = TestApp::new(db.clone());

    let res = t
        .call(Request::get("/v1/users/me").body(Body::empty()).unwrap())
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.www_authenticate.as_deref(), Some("Bearer"));
    assert_eq!(
        res.content_type.as_deref(),
        Some("application/problem+json")
    );
    assert_eq!(res.body["status"], 401);
    assert_eq!(res.body["code"], "unauthenticated");

    let res = t.me_with("authorization", "Bearer nope").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    let token = t.login("rider@example.com").await;
    sqlx::query("UPDATE session SET expires_at = now() - interval '1 second'")
        .execute(&db)
        .await
        .unwrap();
    let res = t.me_with("authorization", &format!("Bearer {token}")).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn logout_ends_only_this_session(db: PgPool) {
    let t = TestApp::new(db);
    let phone = t.login("rider@example.com").await;
    let laptop = t.login("rider@example.com").await;

    let res = t
        .call(
            Request::delete("/v1/sessions/current")
                .header("authorization", format!("Bearer {phone}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert!(res.set_cookie.unwrap().contains("Max-Age=0"));

    let me = t.me_with("authorization", &format!("Bearer {phone}")).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);

    // The logged-out session cannot be deleted again.
    let res = t
        .call(
            Request::delete("/v1/sessions/current")
                .header("authorization", format!("Bearer {phone}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let me = t
        .me_with("authorization", &format!("Bearer {laptop}"))
        .await;
    assert_eq!(me.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn session_use_extends_expiry(db: PgPool) {
    let t = TestApp::new(db.clone());
    let token = t.login("rider@example.com").await;
    sqlx::query("UPDATE session SET expires_at = now() + interval '1 day'")
        .execute(&db)
        .await
        .unwrap();

    let me = t.me_with("authorization", &format!("Bearer {token}")).await;
    assert_eq!(me.status, StatusCode::OK);

    let days_left: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM expires_at - now())::float8 / 86400 FROM session",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(days_left > 29.0, "{days_left}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn malformed_bodies_are_problem_details(db: PgPool) {
    let t = TestApp::new(db);

    let res = t.post("/v1/login-codes", json!({ "mail": "x" })).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["code"], "invalid_body");

    let res = t
        .call(
            Request::post("/v1/login-codes")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{"))
                .unwrap(),
        )
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(res.body["code"], "malformed_body");

    let res = t
        .call(
            Request::post("/v1/login-codes")
                .body(Body::from(r#"{"email":"rider@example.com"}"#))
                .unwrap(),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(
        res.content_type.as_deref(),
        Some("application/problem+json")
    );
}
