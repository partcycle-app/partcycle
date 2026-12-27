//! Test client for the resource endpoints: logs a user in and sends
//! authenticated JSON requests.

#![allow(dead_code, reason = "each test crate uses only some helpers")]

pub mod fit;
pub mod intervals;
#[cfg(unix)]
pub mod process;
pub mod s3;
pub mod spec;

use std::sync::{Arc, Mutex};

use api::{
    AppParts, AppState,
    config::ImportConfig,
    integrations::Integrations,
    mail::{Email, Mailer},
    routes,
};
use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub struct Client {
    app: Router,
    outbox: Arc<Mutex<Vec<Email>>>,
    token: Option<String>,
    jobs: Arc<Jobs>,
}

/// Background jobs of a test app: a spool folder of its own, and the job
/// workers once [`Client::start_jobs`] ran.
struct Jobs {
    db: PgPool,
    state: AppState,
    spool: tempfile::TempDir,
    runner: tokio::sync::Mutex<Option<riverqueue::RunHandle>>,
}

#[derive(Debug)]
pub struct Reply {
    pub status: StatusCode,
    pub content_type: Option<String>,
    pub location: Option<String>,
    pub body: Value,
}

impl Reply {
    /// The problem `code` of an error response.
    pub fn code(&self) -> &str {
        self.body["code"].as_str().unwrap_or_default()
    }
}

/// Where links in emails point in tests.
pub const WEB_URL: &str = "https://app.example";

/// Where the API runs, as far as the app knows.
pub const API_URL: &str = "https://api.example";

impl Client {
    pub fn new(db: PgPool) -> Self {
        Self::with_imports(db, |_| {})
    }

    /// An app with changed import settings.
    pub fn with_imports(db: PgPool, change: impl FnOnce(&mut ImportConfig)) -> Self {
        Self::build(db, change, Integrations::disabled())
    }

    /// An app that talks to the providers as configured.
    pub fn with_integrations(db: PgPool, integrations: Integrations) -> Self {
        Self::build(db, |_| {}, integrations)
    }

    fn build(
        db: PgPool,
        change: impl FnOnce(&mut ImportConfig),
        integrations: Integrations,
    ) -> Self {
        let (mailer, outbox) = Mailer::memory();
        let spool = tempfile::tempdir().unwrap();
        let mut imports = ImportConfig::with_spool_dir(spool.path().to_owned());
        change(&mut imports);
        let state = AppState::new(AppParts {
            db: db.clone(),
            mailer,
            cookie_secure: true,
            client_ip_header: None,
            allowed_emails: None,
            imports,
            integrations,
            web_url: Some(WEB_URL.parse().unwrap()),
            api_url: Some(API_URL.parse().unwrap()),
            reminder_check_every: api::maintenance::reminders::DEFAULT_CHECK_EVERY,
        })
        .unwrap();
        Self {
            app: routes::router(state.clone()),
            outbox,
            token: None,
            jobs: Arc::new(Jobs {
                db,
                state,
                spool,
                runner: tokio::sync::Mutex::new(None),
            }),
        }
    }

    /// Creates the job tables, so jobs can be inserted.
    pub async fn migrate_jobs(&self) {
        api::jobs::migrate(&self.jobs.db).await.unwrap();
    }

    /// Creates the job tables and starts working jobs.
    pub async fn start_jobs(&self) {
        let mut runner = self.jobs.runner.lock().await;
        if runner.is_none() {
            self.migrate_jobs().await;
            let mut handle = self.jobs.state.jobs.start().unwrap();
            handle.wait_ready().await.unwrap();
            *runner = Some(handle);
        }
    }

    /// The app's job client, for inserting jobs as the app does.
    pub fn jobs(&self) -> &riverqueue::Client {
        &self.jobs.state.jobs
    }

    /// Emails the app sent so far, login codes included.
    pub fn sent(&self) -> Vec<Email> {
        self.outbox.lock().unwrap().clone()
    }

    /// Files waiting in the spool folder.
    pub fn spooled_files(&self) -> usize {
        std::fs::read_dir(self.jobs.spool.path()).unwrap().count()
    }

    /// A client logged in as `email`.
    pub async fn logged_in(db: PgPool, email: &str) -> Self {
        let mut client = Self::new(db);
        client.login(email).await;
        client
    }

    /// The same app, logged in as another user.
    pub async fn other_user(&self, email: &str) -> Self {
        let mut other = self.anonymous();
        other.login(email).await;
        other
    }

    pub async fn login(&mut self, email: &str) {
        let started = self
            .request(
                Method::POST,
                "/v1/login-codes",
                Some(json!({ "email": email })),
            )
            .await;
        assert_eq!(started.status, StatusCode::CREATED, "{:?}", started.body);
        let code = {
            let outbox = self.outbox.lock().unwrap();
            outbox
                .last()
                .unwrap()
                .text
                .split_whitespace()
                .find(|w| w.len() == 6 && w.chars().all(|c| c.is_ascii_digit()))
                .unwrap()
                .to_owned()
        };
        let session = self
            .request(
                Method::POST,
                "/v1/sessions",
                Some(json!({ "login_code_id": started.body["id"], "code": code })),
            )
            .await;
        assert_eq!(session.status, StatusCode::CREATED, "{:?}", session.body);
        self.token = Some(session.body["token"].as_str().unwrap().to_owned());
    }

    pub fn anonymous(&self) -> Self {
        Self {
            app: self.app.clone(),
            outbox: self.outbox.clone(),
            token: None,
            jobs: self.jobs.clone(),
        }
    }

    pub async fn request(&self, method: Method, path: &str, body: Option<Value>) -> Reply {
        let mut req = Request::builder().method(method).uri(path);
        if let Some(token) = &self.token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let req = match body {
            Some(body) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        self.send(req).await
    }

    async fn send(&self, req: Request<Body>) -> Reply {
        let (method, path) = (req.method().clone(), req.uri().path().to_owned());
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let content_type = res
            .headers()
            .get(header::CONTENT_TYPE)
            .map(|v| v.to_str().unwrap().to_owned());
        let location = res
            .headers()
            .get(header::LOCATION)
            .map(|v| v.to_str().unwrap().to_owned());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        spec::assert_complete(&method, &path, status, &body);
        Reply {
            status,
            content_type,
            location,
            body,
        }
    }

    /// GET of a file: its headers and content.
    pub async fn download(&self, path: &str) -> (HeaderMap, Vec<u8>) {
        let mut req = Request::builder().uri(path);
        if let Some(token) = &self.token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let req = req.body(Body::empty()).unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (headers, bytes.to_vec())
    }

    /// A `multipart/form-data` POST. Parts are (name, file name, content).
    pub async fn upload(&self, path: &str, parts: &[(&str, Option<&str>, &[u8])]) -> Reply {
        const BOUNDARY: &str = "test-boundary-7d1f";
        let mut body = Vec::new();
        for (name, file_name, content) in parts {
            body.extend(format!("--{BOUNDARY}\r\n").bytes());
            let disposition = match file_name {
                Some(f) => format!("form-data; name=\"{name}\"; filename=\"{f}\""),
                None => format!("form-data; name=\"{name}\""),
            };
            body.extend(format!("Content-Disposition: {disposition}\r\n\r\n").bytes());
            body.extend(*content);
            body.extend(b"\r\n");
        }
        body.extend(format!("--{BOUNDARY}--\r\n").bytes());
        let length = body.len();
        self.upload_body(path, BOUNDARY, Some(length), Body::from(body))
            .await
    }

    /// Sends a multipart body as is, announcing its `length` if there is one.
    pub async fn upload_body(
        &self,
        path: &str,
        boundary: &str,
        length: Option<usize>,
        body: Body,
    ) -> Reply {
        let mut req = Request::builder().method(Method::POST).uri(path).header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        );
        if let Some(token) = &self.token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        if let Some(length) = length {
            req = req.header(header::CONTENT_LENGTH, length);
        }
        self.send(req.body(body).unwrap()).await
    }

    pub async fn get(&self, path: &str) -> Reply {
        self.request(Method::GET, path, None).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Reply {
        self.request(Method::POST, path, Some(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Reply {
        self.request(Method::PUT, path, Some(body)).await
    }

    pub async fn patch(&self, path: &str, body: Value) -> Reply {
        self.request(Method::PATCH, path, Some(body)).await
    }

    pub async fn delete(&self, path: &str) -> Reply {
        self.request(Method::DELETE, path, None).await
    }

    /// POST that must succeed with 201; returns the body.
    pub async fn create(&self, path: &str, body: Value) -> Value {
        let reply = self.post(path, body).await;
        assert_eq!(
            reply.status,
            StatusCode::CREATED,
            "{path}: {:?}",
            reply.body
        );
        reply.body
    }
}
