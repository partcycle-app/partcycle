//! Linking a user's Intervals.icu account, the automatic source of rides.
//!
//! Intervals collects rides straight from Garmin, Wahoo, COROS and others;
//! we read them from there. Linking normally goes through OAuth:
//!
//! 1. `POST /v1/intervals-authorizations` returns the Intervals URL to send
//!    the user to (with `state` and a PKCE challenge).
//! 2. Intervals redirects to our web app with `code` and `state`, which
//!    passes them to `PUT /v1/intervals-connection`. We trade the code for
//!    an access token and keep it sealed (see [`crate::crypto`]).
//!
//! Self-hosted servers can allow linking with the athlete's personal API key
//! instead (`INTERVALS_ALLOW_API_KEY`); Intervals' API terms reserve that for
//! personal use, so a shared server must use OAuth.

pub mod client;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    crypto::{self, Cipher},
    error::{ApiError, JsonBody, Problem},
    fields::Timestamp,
};
use client::{Client, Credentials, OAuthApp};

/// What the server knows to talk to Intervals.icu.
#[derive(Debug, Clone)]
pub struct Intervals {
    pub client: Client,
    /// Our registered OAuth app; `None`: OAuth linking is off.
    pub oauth: Option<OAuthApp>,
    /// Whether users may link with a personal API key (self-hosting).
    pub allow_api_key: bool,
    /// Seals tokens and keys. Without it, linking is off altogether.
    pub cipher: Option<Cipher>,
}

impl Intervals {
    /// Linking switched off (no key, no OAuth app).
    pub fn disabled() -> Self {
        Self {
            client: Client::new(DEFAULT_BASE_URL.parse().expect("valid URL"))
                .expect("HTTP client builds"),
            oauth: None,
            allow_api_key: false,
            cipher: None,
        }
    }

    fn cipher(&self) -> Result<&Cipher, ApiError> {
        self.cipher
            .as_ref()
            .ok_or(ApiError::conflict("intervals_not_configured"))
    }
}

pub const DEFAULT_BASE_URL: &str = "https://intervals.icu";

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_authorization))
        .routes(routes!(get_connection, put_connection, delete_connection))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// Through our OAuth app.
    Oauth,
    /// With the athlete's personal API key.
    ApiKey,
}

impl Method {
    fn as_str(self) -> &'static str {
        match self {
            Self::Oauth => "oauth",
            Self::ApiKey => "api_key",
        }
    }
}

/// The linked Intervals.icu account.
#[derive(Debug, Serialize, ToSchema)]
pub struct IntervalsConnection {
    /// Intervals' athlete id, e.g. `i12345`.
    #[schema(example = "i12345")]
    pub athlete_id: String,
    pub athlete_name: Option<String>,
    pub method: Method,
    /// Granted OAuth scopes; `null` for API keys.
    #[schema(example = "ACTIVITY:READ")]
    pub scope: Option<String>,
    pub connected_at: Timestamp,
}

#[derive(sqlx::FromRow)]
struct ConnectionRow {
    athlete_id: String,
    athlete_name: Option<String>,
    method: String,
    scope: Option<String>,
    connected_at: time::OffsetDateTime,
}

impl From<ConnectionRow> for IntervalsConnection {
    fn from(row: ConnectionRow) -> Self {
        Self {
            athlete_id: row.athlete_id,
            athlete_name: row.athlete_name,
            method: if row.method == "api_key" {
                Method::ApiKey
            } else {
                Method::Oauth
            },
            scope: row.scope,
            connected_at: row.connected_at.into(),
        }
    }
}

async fn load_connection(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<Option<IntervalsConnection>, ApiError> {
    let row: Option<ConnectionRow> = sqlx::query_as(
        "SELECT athlete_id, athlete_name, method, scope, connected_at
         FROM intervals_connection WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(Into::into))
}

/// A user's stored credentials, opened.
#[derive(Debug, Clone)]
pub struct Linked {
    pub athlete_id: String,
    pub method: Method,
    pub credentials: Credentials,
}

/// The stored credentials of `user_id`, if linked.
pub async fn linked(
    db: &mut PgConnection,
    cipher: &Cipher,
    user_id: Uuid,
) -> anyhow::Result<Option<Linked>> {
    let row: Option<(String, String, Vec<u8>)> = sqlx::query_as(
        "SELECT athlete_id, method, secret FROM intervals_connection WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let Some((athlete_id, method, secret)) = row else {
        return Ok(None);
    };
    let secret = String::from_utf8(cipher.open(&secret, user_id.as_bytes())?)?;
    let (method, credentials) = if method == "api_key" {
        (Method::ApiKey, Credentials::ApiKey(secret))
    } else {
        (Method::Oauth, Credentials::Token(secret))
    };
    Ok(Some(Linked {
        athlete_id,
        method,
        credentials,
    }))
}

/// Where to send the user to link their account.
#[derive(Debug, Serialize, ToSchema)]
struct Authorization {
    /// Open this in the browser. Intervals sends the user back to the
    /// configured redirect URI with `code` and `state`.
    authorize_url: String,
    /// Pass it back with the code; it also lets the web app check that the
    /// redirect belongs to the flow it started.
    state: String,
    expires_at: Timestamp,
}

/// Start linking an Intervals.icu account (OAuth).
#[utoipa::path(
    post,
    path = "/intervals-authorizations",
    tag = "intervals",
    responses(
        (status = 201, description = "Started; valid for ten minutes", body = Authorization),
        (status = 409, description = "`oauth_not_configured`: this server has no Intervals.icu app", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_authorization(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<(StatusCode, Json<Authorization>), ApiError> {
    let intervals = &state.intervals;
    intervals.cipher()?;
    let app = intervals
        .oauth
        .as_ref()
        .ok_or(ApiError::conflict("oauth_not_configured"))?;

    let flow_state = hex::encode(rand::random::<[u8; 32]>());
    let verifier = hex::encode(rand::random::<[u8; 32]>());
    let challenge = crypto::base64url(&Sha256::digest(verifier.as_bytes()));

    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM intervals_authorization WHERE expires_at < now()")
        .execute(&mut *tx)
        .await?;
    let expires_at: time::OffsetDateTime = sqlx::query_scalar(
        "INSERT INTO intervals_authorization (state, user_id, code_verifier)
         VALUES ($1, $2, $3) RETURNING expires_at",
    )
    .bind(&flow_state)
    .bind(auth.user_id)
    .bind(&verifier)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    let url = intervals.client.authorize_url(app, &flow_state, &challenge);
    Ok((
        StatusCode::CREATED,
        Json(Authorization {
            authorize_url: url.into(),
            state: flow_state,
            expires_at: expires_at.into(),
        }),
    ))
}

/// The linked Intervals.icu account.
#[utoipa::path(
    get,
    path = "/intervals-connection",
    tag = "intervals",
    responses(
        (status = 200, description = "Linked", body = IntervalsConnection),
        (status = 404, description = "`not_found`: no account linked", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_connection(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<Json<IntervalsConnection>, ApiError> {
    let mut db = state.db.acquire().await?;
    load_connection(&mut db, auth.user_id)
        .await?
        .map(Json)
        .ok_or_else(ApiError::not_found)
}

/// How to link: finish OAuth, or a personal API key.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(tag = "method", rename_all = "snake_case")]
enum LinkRequest {
    /// The `code` and `state` Intervals redirected the user back with.
    Oauth { state: String, code: String },
    /// The key from Intervals' settings ("Developer Settings"). Only where
    /// the server allows it.
    ApiKey { api_key: String },
}

/// Link an Intervals.icu account, or replace the linked one.
#[utoipa::path(
    put,
    path = "/intervals-connection",
    tag = "intervals",
    request_body = LinkRequest,
    responses(
        (status = 200, description = "Linked", body = IntervalsConnection),
        (status = 409, description = "`oauth_not_configured`, `api_key_not_allowed`, `intervals_not_configured`, or `athlete_already_linked` (linked to another user)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_state` (unknown, expired or someone else's), `intervals_rejected` (code or key refused), or `invalid_body`", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "`intervals_unavailable`: Intervals.icu did not answer properly; try again", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn put_connection(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<LinkRequest>,
) -> Result<Json<IntervalsConnection>, ApiError> {
    let intervals = &state.intervals;
    let cipher = intervals.cipher()?;
    let user_id = auth.user_id;

    let (method, secret, scope, athlete) = match req {
        LinkRequest::Oauth {
            state: flow_state,
            code,
        } => {
            let app = intervals
                .oauth
                .as_ref()
                .ok_or(ApiError::conflict("oauth_not_configured"))?;
            // Single use: the state goes whether the exchange works or not.
            let verifier: Option<String> = sqlx::query_scalar(
                "DELETE FROM intervals_authorization
                 WHERE state = $1 AND user_id = $2 AND expires_at > now()
                 RETURNING code_verifier",
            )
            .bind(&flow_state)
            .bind(user_id)
            .fetch_optional(&state.db)
            .await?;
            let verifier = verifier.ok_or(ApiError::invalid("invalid_state"))?;
            let token = intervals
                .client
                .exchange_code(app, code.trim(), &verifier)
                .await
                .map_err(upstream_error)?;
            (
                Method::Oauth,
                token.access_token,
                token.scope,
                token.athlete,
            )
        }
        LinkRequest::ApiKey { api_key } => {
            if !intervals.allow_api_key {
                return Err(ApiError::conflict("api_key_not_allowed"));
            }
            let api_key = api_key.trim().to_owned();
            if api_key.is_empty() {
                return Err(ApiError::invalid("invalid_body"));
            }
            let athlete = intervals
                .client
                .athlete(&Credentials::ApiKey(api_key.clone()), "0")
                .await
                .map_err(upstream_error)?;
            (Method::ApiKey, api_key, None, athlete)
        }
    };

    let sealed = cipher.seal(secret.as_bytes(), user_id.as_bytes());
    let mut tx = state.db.begin().await?;
    let taken: Option<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM intervals_connection WHERE athlete_id = $1 AND user_id <> $2",
    )
    .bind(&athlete.id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    if taken.is_some() {
        return Err(ApiError::conflict("athlete_already_linked"));
    }
    sqlx::query(
        "INSERT INTO intervals_connection (user_id, athlete_id, athlete_name, method, secret, scope)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (user_id) DO UPDATE
         SET athlete_id = EXCLUDED.athlete_id, athlete_name = EXCLUDED.athlete_name,
             method = EXCLUDED.method, secret = EXCLUDED.secret, scope = EXCLUDED.scope,
             connected_at = now()",
    )
    .bind(user_id)
    .bind(&athlete.id)
    .bind(&athlete.name)
    .bind(method.as_str())
    .bind(&sealed)
    .bind(&scope)
    .execute(&mut *tx)
    .await
    .map_err(|err| match &err {
        // Another user linked the same athlete in the meantime.
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            ApiError::conflict("athlete_already_linked")
        }
        _ => err.into(),
    })?;
    let connection = load_connection(&mut tx, user_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("connection vanished"))?;
    tx.commit().await?;
    Ok(Json(connection))
}

/// Unlink the Intervals.icu account. Rides already imported stay.
#[utoipa::path(
    delete,
    path = "/intervals-connection",
    tag = "intervals",
    responses(
        (status = 204, description = "Unlinked"),
        (status = 404, description = "`not_found`: no account linked", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_connection(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<StatusCode, ApiError> {
    let user_id = auth.user_id;
    let linked = match &state.intervals.cipher {
        Some(cipher) => {
            let mut db = state.db.acquire().await?;
            linked(&mut db, cipher, user_id)
                .await
                .unwrap_or_else(|err| {
                    tracing::warn!(error = %err, "cannot open Intervals.icu credentials");
                    None
                })
        }
        None => None,
    };
    let deleted = sqlx::query("DELETE FROM intervals_connection WHERE user_id = $1")
        .bind(user_id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    // Revoke our app's access too, so Intervals stops listing it for the
    // athlete. Best effort: unlinking here must work even if Intervals is down.
    if let Some(Linked {
        credentials: Credentials::Token(token),
        ..
    }) = linked
        && let Err(err) = state.intervals.client.disconnect(&token).await
    {
        tracing::warn!(error = %err, "revoking Intervals.icu access failed");
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Maps a failed call to Intervals while linking to a problem response.
fn upstream_error(err: client::Error) -> ApiError {
    match err {
        client::Error::Unauthorized | client::Error::NotFound => {
            ApiError::invalid("intervals_rejected")
        }
        client::Error::RateLimited(_) | client::Error::Other(_) => {
            tracing::warn!(error = %err, "Intervals.icu request failed while linking");
            ApiError::new(StatusCode::BAD_GATEWAY, "intervals_unavailable")
        }
    }
}
