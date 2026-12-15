//! Test client for the resource endpoints: logs a user in and sends
//! authenticated JSON requests.

#![allow(dead_code)]

pub mod fit;

use std::sync::{Arc, Mutex};

use api::{
    AppState,
    mail::{Email, Mailer},
    routes,
};
use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub struct Client {
    app: Router,
    outbox: Arc<Mutex<Vec<Email>>>,
    token: Option<String>,
}

#[derive(Debug)]
pub struct Reply {
    pub status: StatusCode,
    pub content_type: Option<String>,
    pub body: Value,
}

impl Reply {
    /// The problem `code` of an error response.
    pub fn code(&self) -> &str {
        self.body["code"].as_str().unwrap_or_default()
    }
}

impl Client {
    pub fn new(db: PgPool) -> Self {
        let (mailer, outbox) = Mailer::memory();
        let app = routes::router(AppState {
            db,
            mailer,
            cookie_secure: true,
        });
        Self {
            app,
            outbox,
            token: None,
        }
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

    async fn login(&mut self, email: &str) {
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
                .body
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
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let content_type = res
            .headers()
            .get(header::CONTENT_TYPE)
            .map(|v| v.to_str().unwrap().to_owned());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        Reply {
            status,
            content_type,
            body,
        }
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
        let mut req = Request::builder().method(Method::POST).uri(path).header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={BOUNDARY}"),
        );
        if let Some(token) = &self.token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        self.send(req.body(Body::from(body)).unwrap()).await
    }

    pub async fn get(&self, path: &str) -> Reply {
        self.request(Method::GET, path, None).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Reply {
        self.request(Method::POST, path, Some(body)).await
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
