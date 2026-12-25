//! A fake Intervals.icu API on a local port, for the parts we call.

#![allow(
    clippy::cast_possible_truncation,
    reason = "base64 digits fit in u8 and u32"
)]

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use api::{
    crypto::{Cipher, base64url},
    integrations::{
        Integrations,
        intervals::{Intervals, client::OAuthApp},
    },
};
use axum::{
    Form, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const CLIENT_ID: &str = "partcycle-test";
pub const CLIENT_SECRET: &str = "s3cret";
pub const WEBHOOK_SECRET: &str = "hook-secret";
pub const REDIRECT_URI: &str = "https://app.example/intervals/callback";

#[derive(Default)]
pub struct Data {
    /// OAuth code → (PKCE challenge, athlete id, token).
    pub codes: HashMap<String, (String, String, String)>,
    /// Access token or API key → athlete id.
    pub credentials: HashMap<String, String>,
    /// Athlete id → name.
    pub athletes: HashMap<String, String>,
    /// Athlete id → gear list.
    pub gear: HashMap<String, Vec<Value>>,
    /// Athlete id → activities (newest first is not required).
    pub activities: HashMap<String, Vec<Value>>,
    /// Tokens revoked through `disconnect-app`.
    pub disconnected: Vec<String>,
    /// `oldest..newest` of every activity list request.
    pub list_requests: Vec<(String, String)>,
    /// Answer every API call with 429 while set.
    pub rate_limited: bool,
}

#[derive(Clone)]
pub struct FakeIntervals {
    pub data: Arc<Mutex<Data>>,
    pub base: String,
    /// The server's key, random per test.
    cipher: Cipher,
}

impl FakeIntervals {
    pub async fn start() -> Self {
        let data = Arc::new(Mutex::new(Data::default()));
        let app = Router::new()
            .route("/api/oauth/token", post(token))
            .route("/api/v1/athlete/{id}", get(athlete))
            .route("/api/v1/athlete/{id}/gear", get(gear))
            .route("/api/v1/athlete/{id}/activities", get(activities))
            .route("/api/v1/disconnect-app", delete(disconnect))
            .with_state(data.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self {
            data,
            base,
            cipher: Cipher::new(&rand::random()),
        }
    }

    /// Server settings pointing at this fake, with OAuth and API keys on.
    pub fn config(&self) -> Integrations {
        Integrations {
            cipher: Some(self.cipher.clone()),
            intervals: self.intervals(),
        }
    }

    /// The Intervals part of [`Self::config`].
    pub fn intervals(&self) -> Intervals {
        Intervals {
            client: api::integrations::intervals::client::Client::new(self.base.parse().unwrap())
                .unwrap(),
            oauth: Some(OAuthApp {
                client_id: CLIENT_ID.to_owned(),
                client_secret: CLIENT_SECRET.to_owned(),
                redirect_uri: REDIRECT_URI.to_owned(),
            }),
            allow_api_key: true,
            webhook_secret: Some(WEBHOOK_SECRET.to_owned()),
        }
    }

    /// An athlete who can log in with `secret` (as token or API key).
    pub fn add_athlete(&self, id: &str, name: &str, secret: &str) {
        let mut data = self.data.lock().unwrap();
        data.athletes.insert(id.to_owned(), name.to_owned());
        data.credentials.insert(secret.to_owned(), id.to_owned());
    }

    /// What Intervals does when the user grants access: a code for the
    /// challenge in `authorize_url`, which later yields `token`.
    pub fn grant(&self, authorize_url: &str, code: &str, athlete_id: &str, token: &str) {
        let url: reqwest::Url = authorize_url.parse().unwrap();
        let challenge = url
            .query_pairs()
            .find(|(k, _)| k == "code_challenge")
            .unwrap()
            .1
            .into_owned();
        let mut data = self.data.lock().unwrap();
        data.codes.insert(
            code.to_owned(),
            (challenge, athlete_id.to_owned(), token.to_owned()),
        );
        data.credentials
            .insert(token.to_owned(), athlete_id.to_owned());
    }
}

type Shared = State<Arc<Mutex<Data>>>;

fn status(code: StatusCode) -> Response {
    (code, Json(json!({ "status": code.as_u16() }))).into_response()
}

/// The athlete the request authenticates as, or the error to answer.
fn authenticate(data: &Data, headers: &HeaderMap, path_id: &str) -> Result<String, Response> {
    if data.rate_limited {
        return Err((
            [(header::RETRY_AFTER, "30")],
            status(StatusCode::TOO_MANY_REQUESTS),
        )
            .into_response());
    }
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let secret = if let Some(token) = auth.strip_prefix("Bearer ") {
        token.to_owned()
    } else if let Some(basic) = auth.strip_prefix("Basic ") {
        let decoded = decode_base64(basic);
        match decoded.strip_prefix("API_KEY:") {
            Some(key) => key.to_owned(),
            None => return Err(status(StatusCode::UNAUTHORIZED)),
        }
    } else {
        return Err(status(StatusCode::UNAUTHORIZED));
    };
    let Some(athlete) = data.credentials.get(&secret) else {
        return Err(status(StatusCode::UNAUTHORIZED));
    };
    if path_id != "0" && path_id != athlete {
        return Err(status(StatusCode::FORBIDDEN));
    }
    Ok(athlete.clone())
}

fn decode_base64(input: &str) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bits = 0u32;
    let mut n = 0;
    let mut out = Vec::new();
    for c in input.bytes().filter(|c| *c != b'=') {
        let v = ALPHABET.iter().position(|a| *a == c).unwrap() as u32;
        bits = bits << 6 | v;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    String::from_utf8(out).unwrap()
}

#[derive(Deserialize)]
struct TokenForm {
    client_id: String,
    client_secret: String,
    code: String,
    code_verifier: String,
}

async fn token(State(data): Shared, Form(form): Form<TokenForm>) -> Response {
    let mut data = data.lock().unwrap();
    if form.client_id != CLIENT_ID || form.client_secret != CLIENT_SECRET {
        return status(StatusCode::UNAUTHORIZED);
    }
    let Some((challenge, athlete, token)) = data.codes.remove(&form.code) else {
        return status(StatusCode::BAD_REQUEST);
    };
    if base64url(&Sha256::digest(form.code_verifier.as_bytes())) != challenge {
        return status(StatusCode::BAD_REQUEST);
    }
    let name = data.athletes.get(&athlete).cloned();
    Json(json!({
        "token_type": "Bearer",
        "access_token": token,
        "scope": "ACTIVITY:READ",
        "athlete": { "id": athlete, "name": name },
    }))
    .into_response()
}

async fn athlete(State(data): Shared, headers: HeaderMap, Path(id): Path<String>) -> Response {
    let data = data.lock().unwrap();
    match authenticate(&data, &headers, &id) {
        Ok(athlete) => Json(json!({
            "id": athlete,
            "name": data.athletes.get(&athlete),
        }))
        .into_response(),
        Err(res) => res,
    }
}

async fn gear(State(data): Shared, headers: HeaderMap, Path(id): Path<String>) -> Response {
    let data = data.lock().unwrap();
    match authenticate(&data, &headers, &id) {
        Ok(athlete) => Json(data.gear.get(&athlete).cloned().unwrap_or_default()).into_response(),
        Err(res) => res,
    }
}

#[derive(Deserialize)]
struct ListParams {
    oldest: String,
    newest: Option<String>,
}

async fn activities(
    State(data): Shared,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(params): Query<ListParams>,
) -> Response {
    let mut data = data.lock().unwrap();
    let athlete = match authenticate(&data, &headers, &id) {
        Ok(athlete) => athlete,
        Err(res) => return res,
    };
    let newest = params.newest.unwrap_or_else(|| "9999-12-31".to_owned());
    data.list_requests
        .push((params.oldest.clone(), newest.clone()));
    // Dates compare as strings; local date = the UTC date here.
    let day = |a: &Value| {
        a["start_date"]
            .as_str()
            .or(a["start_date_local"].as_str())
            .unwrap_or_default()[..10]
            .to_owned()
    };
    let mut list: Vec<Value> = data
        .activities
        .get(&athlete)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|a| *day(a) >= params.oldest[..10] && *day(a) <= newest[..10])
        .collect();
    list.sort_by_key(|a| std::cmp::Reverse(day(a)));
    Json(list).into_response()
}

async fn disconnect(State(data): Shared, headers: HeaderMap) -> Response {
    let mut data = data.lock().unwrap();
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default()
        .to_owned();
    if !data.credentials.contains_key(&token) {
        return status(StatusCode::UNAUTHORIZED);
    }
    data.disconnected.push(token);
    StatusCode::NO_CONTENT.into_response()
}
