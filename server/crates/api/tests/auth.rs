//! Login by email code, sessions and logout through the HTTP API.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

use std::sync::{Arc, Mutex};

use api::{
    AppParts, AppState,
    auth::{
        MAX_CODE_ATTEMPTS, MAX_CODES_PER_ADDRESS, MAX_CODES_PER_CLIENT, MAX_CODES_PER_HOUR,
        MAX_CODES_TOTAL, cookie_name,
    },
    mail::{Email, Mailer},
    routes,
};
use axum::{
    Router,
    body::Body,
    http::{HeaderName, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const CLIENT_IP: HeaderName = HeaderName::from_static("x-client-ip");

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
        Self::allowing(db, None)
    }

    /// An app that only lets in the addresses in `allowed`.
    fn allowing(db: PgPool, allowed: Option<&str>) -> Self {
        let (mailer, outbox) = Mailer::memory();
        let app = routes::router(
            AppState::new(AppParts {
                db,
                mailer,
                cookie_secure: true,
                client_ip_header: Some(CLIENT_IP),
                allowed_emails: allowed.map(|list| list.parse().unwrap()),
                imports: api::config::ImportConfig::with_spool_dir(std::env::temp_dir()),
                integrations: api::integrations::Integrations::disabled(),
                web_url: None,
                api_url: None,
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

    /// Requests a code from the given IP address.
    async fn start_from(&self, client: &str, email: &str) -> StatusCode {
        let body = json!({ "email": email }).to_string();
        let req = Request::post("/v1/login-codes")
            .header(header::CONTENT_TYPE, "application/json")
            .header(CLIENT_IP, client)
            .body(Body::from(body))
            .unwrap();
        self.call(req).await.status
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
        mail.text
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
    assert_eq!(verified.set_cookie, None);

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
}

/// The web gets the token where its scripts cannot read it.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn web_login_keeps_the_token_in_the_cookie(db: PgPool) {
    let t = TestApp::new(db);
    let started = t.start("rider@example.com").await;
    let body = json!({
        "login_code_id": started.body["id"],
        "code": t.last_code(),
        "token_in": "cookie",
    });
    let session = t.post("/v1/sessions", body).await;
    assert_eq!(session.status, StatusCode::CREATED, "{:?}", session.body);
    assert_eq!(session.body["token"], Value::Null);

    let cookie = session.set_cookie.unwrap();
    let (pair, attrs) = cookie.split_once("; ").unwrap();
    let (name, token) = pair.split_once('=').unwrap();
    assert_eq!(name, "__Host-partcycle_session");
    assert_eq!(
        attrs,
        "Path=/; Max-Age=2592000; HttpOnly; SameSite=Lax; Secure"
    );

    let me = t.me_with("cookie", &format!("theme=dark; {pair}")).await;
    assert_eq!(me.status, StatusCode::OK);
    // Without the prefix, another subdomain may have set it.
    let unprefixed = format!("{}={token}", cookie_name(false));
    let me = t.me_with("cookie", &unprefixed).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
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
async fn only_invited_addresses_get_a_code(db: PgPool) {
    let t = TestApp::allowing(db, Some("rider@example.com, friend@example.com"));
    let refused = t.start("stranger@example.com").await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.body["code"], "not_invited");
    assert!(t.outbox.lock().unwrap().is_empty());

    t.login(" Rider@Example.com").await;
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

/// Codes requested by one client leave the address some for others.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn code_requests_are_limited_per_client_and_address(db: PgPool) {
    let t = TestApp::new(db);
    let email = "rider@example.com";
    let clients = MAX_CODES_PER_ADDRESS / MAX_CODES_PER_HOUR;
    for client in 1..=clients {
        let ip = format!("203.0.113.{client}");
        for _ in 0..MAX_CODES_PER_HOUR {
            assert_eq!(t.start_from(&ip, email).await, StatusCode::CREATED);
        }
        let more = t.start_from(&ip, email).await;
        assert_eq!(more, StatusCode::TOO_MANY_REQUESTS);
    }
    let other = t.start_from("203.0.113.99", email).await;
    assert_eq!(other, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn code_requests_are_limited_per_client(db: PgPool) {
    let t = TestApp::new(db);
    for n in 0..MAX_CODES_PER_CLIENT {
        let email = format!("rider{n}@example.com");
        // All of one IPv6 network.
        let status = t.start_from(&format!("2001:db8::{n}"), &email).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let email = "one-more@example.com";
    let refused = t.start_from("2001:db8::ffff", email).await;
    assert_eq!(refused, StatusCode::TOO_MANY_REQUESTS);
    let other = t.start_from("2001:db8:0:1::1", email).await;
    assert_eq!(other, StatusCode::CREATED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn code_requests_are_limited_altogether(db: PgPool) {
    let t = TestApp::new(db.clone());
    let add = |n: i64, age: &'static str| {
        sqlx::query(
            "INSERT INTO login_code (email, code_hash, created_at, expires_at)
             SELECT n || '@example.com', '', now() - $2::text::interval, now()
             FROM generate_series(1, $1) n",
        )
        .bind(n)
        .bind(age)
        .execute(&db)
    };
    add(MAX_CODES_TOTAL - 1, "10 minutes").await.unwrap();
    add(10, "2 days").await.unwrap();
    let email = "rider@example.com";
    assert_eq!(t.start(email).await.status, StatusCode::CREATED);
    let refused = t.start(email).await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(refused.retry_after.as_deref(), Some("3000"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn parallel_code_requests_are_counted(db: PgPool) {
    let t = TestApp::new(db);
    let mut requests = tokio::task::JoinSet::new();
    for _ in 0..20 {
        let body = json!({ "email": "rider@example.com" }).to_string();
        let req = Request::post("/v1/login-codes")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap();
        requests.spawn(t.app.clone().oneshot(req));
    }
    let replies = requests.join_all().await;
    let created = replies
        .iter()
        .filter(|r| r.as_ref().unwrap().status() == StatusCode::CREATED)
        .count();
    assert_eq!(created, usize::try_from(MAX_CODES_PER_HOUR).unwrap());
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
async fn logout_everywhere_ends_all_sessions_of_the_user(db: PgPool) {
    let t = TestApp::new(db);
    let phone = t.login("rider@example.com").await;
    let laptop = t.login("rider@example.com").await;
    let other = t.login("other@example.com").await;

    let req = Request::delete("/v1/sessions")
        .header("authorization", format!("Bearer {phone}"))
        .body(Body::empty())
        .unwrap();
    let res = t.call(req).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert!(res.set_cookie.unwrap().contains("Max-Age=0"));

    for (token, status) in [
        (phone, StatusCode::UNAUTHORIZED),
        (laptop, StatusCode::UNAUTHORIZED),
        (other, StatusCode::OK),
    ] {
        let me = t.me_with("authorization", &format!("Bearer {token}")).await;
        assert_eq!(me.status, status);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn session_use_extends_expiry_every_few_minutes(db: PgPool) {
    let t = TestApp::new(db.clone());
    let token = t.login("rider@example.com").await;
    for (last_seen, extended) in [("1 minute", false), ("6 minutes", true)] {
        sqlx::query(
            "UPDATE session SET expires_at = now() + interval '1 day',
                                last_seen_at = now() - $1::text::interval",
        )
        .bind(last_seen)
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
        assert_eq!(days_left > 29.0, extended, "{last_seen}: {days_left}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn cleanup_deletes_only_what_has_expired(db: PgPool) {
    let t = TestApp::new(db.clone());
    t.login("old@example.com").await;
    sqlx::raw_sql(
        "UPDATE login_code SET created_at = now() - interval '25 hours';
         UPDATE session SET expires_at = now() - interval '1 second';
         INSERT INTO strava_import (user_id, expires_at)
         SELECT id, now() - interval '1 second' FROM app_user",
    )
    .execute(&db)
    .await
    .unwrap();
    let token = t.login("new@example.com").await;
    sqlx::query(
        "INSERT INTO strava_import (user_id)
         SELECT id FROM app_user WHERE email = 'new@example.com'",
    )
    .execute(&db)
    .await
    .unwrap();

    api::cleanup::clean_up(&db).await.unwrap();

    let left: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM login_code), (SELECT count(*) FROM session),
                (SELECT count(*) FROM strava_import)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(left, (1, 1, 1));
    let me = t.me_with("authorization", &format!("Bearer {token}")).await;
    assert_eq!(me.status, StatusCode::OK);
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
