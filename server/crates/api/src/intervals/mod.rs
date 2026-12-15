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
pub mod sync;
mod webhooks;

use std::collections::{HashMap, HashSet};

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, types::Json as SqlJson};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState, activities,
    auth::CurrentUser,
    components::{Fields, NewFields},
    crypto::{self, Cipher},
    error::{ApiError, JsonBody, Problem},
    fields::{Day, MAX_NAME_LEN, Timestamp},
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
    /// Shared secret of the webhooks from our OAuth app; `None`: webhooks
    /// off, syncing only on schedule.
    pub webhook_secret: Option<String>,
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
            webhook_secret: None,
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
        .routes(routes!(setup_connection))
        .routes(routes!(request_sync))
        .routes(routes!(webhooks::receive_webhook))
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
    pub status: ConnectionStatus,
    /// First day imported; `null`: everything.
    pub history_from: Option<Day>,
    /// Bike for rides without gear in Intervals; `null`: unassigned.
    pub without_gear_bike_id: Option<Uuid>,
    /// When the last sync that went through started.
    pub synced_at: Option<Timestamp>,
    /// Why syncing stopped: `unauthorized` (access revoked at Intervals,
    /// link again). `null` while all is well.
    pub sync_error: Option<String>,
    /// Rides Intervals has but does not pass on: those it got from Strava.
    /// Connect the device to Intervals directly; import older ones from the
    /// Strava export.
    pub withheld_rides: i64,
    /// The athlete's bikes in Intervals, for the mapping.
    pub gear: Vec<IntervalsBike>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionStatus {
    /// Linked; map the gear with `POST /v1/intervals-connection/setup` to
    /// start importing.
    Setup,
    /// Rides are synced in the background.
    Active,
}

/// A bike as Intervals knows it.
#[derive(Debug, Serialize, ToSchema)]
pub struct IntervalsBike {
    /// Intervals' gear id, e.g. `b12345`.
    #[schema(example = "b12345")]
    pub id: String,
    pub name: Option<String>,
    pub retired: bool,
    /// Metres, as Intervals counts them.
    pub distance: Option<i64>,
    /// The app bike its rides go to; `null`: not mapped (rides unassigned).
    pub bike_id: Option<Uuid>,
    /// When not mapped: an app bike with the same name.
    pub suggested_bike_id: Option<Uuid>,
    /// Rides from Intervals with this gear that have no bike, e.g. because
    /// the gear was new. Mapping it moves them.
    pub unassigned_rides: i64,
}

#[derive(sqlx::FromRow)]
struct ConnectionRow {
    athlete_id: String,
    athlete_name: Option<String>,
    method: String,
    scope: Option<String>,
    connected_at: time::OffsetDateTime,
    status: String,
    history_from: Option<time::Date>,
    without_gear_bike_id: Option<Uuid>,
    synced_at: Option<time::OffsetDateTime>,
    sync_error: Option<String>,
    gear: SqlJson<Vec<client::Gear>>,
    withheld_rides: i64,
}

impl IntervalsConnection {
    fn from_row(row: ConnectionRow, gear: Vec<IntervalsBike>) -> Self {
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
            status: if row.status == "active" {
                ConnectionStatus::Active
            } else {
                ConnectionStatus::Setup
            },
            history_from: row.history_from.map(Day),
            without_gear_bike_id: row.without_gear_bike_id,
            synced_at: row.synced_at.map(Into::into),
            sync_error: row.sync_error,
            withheld_rides: row.withheld_rides,
            gear,
        }
    }
}

async fn load_connection(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<Option<IntervalsConnection>, ApiError> {
    let row: Option<ConnectionRow> = sqlx::query_as(
        "SELECT athlete_id, athlete_name, method, scope, connected_at, status, history_from,
                without_gear_bike_id, synced_at, sync_error, gear,
                (SELECT count(*) FROM intervals_withheld w WHERE w.user_id = ic.user_id)
                    AS withheld_rides
         FROM intervals_connection ic WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?;
    let Some(row) = row else { return Ok(None) };

    let mapping = sync::gear_mapping(&mut *db, user_id).await?;
    let names: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, lower(name) FROM component WHERE user_id = $1 AND type = 'bike' ORDER BY id",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let unassigned: HashMap<String, i64> = sqlx::query_as(
        "SELECT source_gear_id, count(*) FROM activity
         WHERE user_id = $1 AND source = 'intervals' AND source_gear_id IS NOT NULL
           AND bike_id IS NULL
         GROUP BY source_gear_id",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .collect();
    let gear = row
        .gear
        .0
        .iter()
        .map(|g| {
            let bike_id = mapping.get(&g.id).copied();
            let suggested_bike_id = bike_id.is_none().then(|| {
                let name = g.name.as_deref()?.trim().to_lowercase();
                names.iter().find(|(_, n)| *n == name).map(|(id, _)| *id)
            });
            IntervalsBike {
                id: g.id.clone(),
                name: g.name.clone(),
                retired: g.retired.is_some(),
                distance: g.distance.map(|d| d.round() as i64),
                bike_id,
                suggested_bike_id: suggested_bike_id.flatten(),
                unassigned_rides: unassigned.get(&g.id).copied().unwrap_or(0),
            }
        })
        .collect();
    Ok(Some(IntervalsConnection::from_row(row, gear)))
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
             connected_at = now(), sync_error = NULL,
             -- Another athlete: their gear and rides need a new setup.
             status = CASE WHEN intervals_connection.athlete_id = EXCLUDED.athlete_id
                           THEN intervals_connection.status ELSE 'setup' END,
             synced_at = CASE WHEN intervals_connection.athlete_id = EXCLUDED.athlete_id
                              THEN intervals_connection.synced_at END",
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
    tx.commit().await?;

    // The gear, for the mapping screen. Best effort: the next sync reads it
    // as well.
    let creds = match method {
        Method::Oauth => Credentials::Token(secret),
        Method::ApiKey => Credentials::ApiKey(secret),
    };
    match intervals.client.gear(&creds, &athlete.id).await {
        Ok(gear) => sync::store_gear(&state.db, user_id, &gear).await?,
        Err(err) => tracing::warn!(error = %err, "reading Intervals.icu gear failed"),
    }

    let mut db = state.db.acquire().await?;
    let connection = load_connection(&mut db, user_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("connection vanished"))?;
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

/// What to do with the rides of one Intervals bike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum MappingAction {
    /// Put them on the existing bike `bike_id`.
    Assign,
    /// Create a bike named like the Intervals one and put them on it.
    Create,
    /// Leave them without a bike.
    Unassigned,
}

#[derive(Debug, Deserialize, ToSchema)]
struct GearMapping {
    /// `id` of a bike in the connection's `gear`.
    gear_id: String,
    action: MappingAction,
    /// With `assign`: the app bike.
    #[serde(default)]
    bike_id: Option<Uuid>,
    /// With `create`: create the bike retired (for bikes that are gone).
    #[serde(default)]
    retired: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
struct SetupIntervals {
    /// Intervals bikes not listed keep their current mapping (none at first:
    /// their rides stay unassigned).
    bikes: Vec<GearMapping>,
    /// Bike for rides without gear in Intervals; `null`: unassigned.
    #[serde(default)]
    without_gear: Option<Uuid>,
    /// First day to import; absent or `null`: everything Intervals has.
    #[serde(default)]
    history_from: Option<Day>,
}

/// Map the Intervals bikes and start importing.
///
/// Can be sent again any time, e.g. for a new bike: rides from Intervals
/// that sit where the old mapping put them (or nowhere) move along; rides
/// moved by hand stay. Each call queues a full sync from `history_from`.
#[utoipa::path(
    post,
    path = "/intervals-connection/setup",
    tag = "intervals",
    request_body = SetupIntervals,
    responses(
        (status = 202, description = "Saved; the sync runs in the background", body = IntervalsConnection),
        (status = 404, description = "`not_found`: no account linked", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`unknown_gear`, `duplicate_gear`, `unknown_bike`, or `invalid_body` (e.g. `assign` without `bike_id`)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn setup_connection(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<SetupIntervals>,
) -> Result<(StatusCode, Json<IntervalsConnection>), ApiError> {
    let user_id = auth.user_id;
    let mut tx = state.db.begin().await?;
    activities::lock_user(&mut tx, user_id).await?;
    let current: Option<(SqlJson<Vec<client::Gear>>, Option<Uuid>)> = sqlx::query_as(
        "SELECT gear, without_gear_bike_id FROM intervals_connection
         WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (SqlJson(gear), old_without_gear) = current.ok_or_else(ApiError::not_found)?;

    let known: HashMap<&str, &client::Gear> = gear.iter().map(|g| (g.id.as_str(), g)).collect();
    let mut seen = HashSet::new();
    for m in &req.bikes {
        if !known.contains_key(m.gear_id.as_str()) {
            return Err(ApiError::invalid("unknown_gear"));
        }
        if !seen.insert(m.gear_id.as_str()) {
            return Err(ApiError::invalid("duplicate_gear"));
        }
        match (m.action, m.bike_id) {
            (MappingAction::Assign, None) => return Err(ApiError::invalid("invalid_body")),
            (MappingAction::Assign, bike) => activities::check_bike(&mut tx, user_id, bike).await?,
            (_, Some(_)) => return Err(ApiError::invalid("invalid_body")),
            _ => {}
        }
    }
    activities::check_bike(&mut tx, user_id, req.without_gear).await?;

    let old = sync::gear_mapping(&mut tx, user_id).await?;
    for m in &req.bikes {
        let bike_id = match m.action {
            MappingAction::Unassigned => None,
            MappingAction::Assign => m.bike_id,
            MappingAction::Create => {
                Some(create_bike(&mut tx, user_id, known[m.gear_id.as_str()], m.retired).await?)
            }
        };
        // One gear per bike and one bike per gear.
        sqlx::query(
            "UPDATE bike_profile bp SET intervals_gear_id = NULL
             FROM component c
             WHERE c.id = bp.component_id AND c.user_id = $1
               AND (bp.intervals_gear_id = $2 OR c.id = $3)",
        )
        .bind(user_id)
        .bind(&m.gear_id)
        .bind(bike_id)
        .execute(&mut *tx)
        .await?;
        if let Some(bike) = bike_id {
            sqlx::query(
                "INSERT INTO bike_profile (component_id, intervals_gear_id) VALUES ($1, $2)
                 ON CONFLICT (component_id) DO UPDATE SET intervals_gear_id = EXCLUDED.intervals_gear_id",
            )
            .bind(bike)
            .bind(&m.gear_id)
            .execute(&mut *tx)
            .await?;
        }
        // Rides still where the old mapping put them follow the new one.
        sqlx::query(
            "UPDATE activity SET bike_id = $4
             WHERE user_id = $1 AND source = 'intervals' AND source_gear_id = $2
               AND (bike_id IS NULL OR bike_id IS NOT DISTINCT FROM $3)",
        )
        .bind(user_id)
        .bind(&m.gear_id)
        .bind(old.get(&m.gear_id).copied())
        .bind(bike_id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE activity SET bike_id = $3
         WHERE user_id = $1 AND source = 'intervals' AND source_gear_id IS NULL
           AND (bike_id IS NULL OR bike_id IS NOT DISTINCT FROM $2)",
    )
    .bind(user_id)
    .bind(old_without_gear)
    .bind(req.without_gear)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE intervals_connection
         SET status = 'active', history_from = $2, without_gear_bike_id = $3
         WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(req.history_from.map(|d| d.0))
    .bind(req.without_gear)
    .execute(&mut *tx)
    .await?;
    state
        .jobs
        .insert(sync::IntervalsSync {
            user_id,
            full: true,
        })
        .tx(&mut tx)
        .await
        .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    let connection = load_connection(&mut tx, user_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("connection vanished"))?;
    tx.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(connection)))
}

/// Creates a bike named like the Intervals one, with a bike profile.
async fn create_bike(
    db: &mut PgConnection,
    user_id: Uuid,
    gear: &client::Gear,
    retired: bool,
) -> Result<Uuid, ApiError> {
    let name = gear
        .name
        .as_deref()
        .map(|n| n.trim().chars().take(MAX_NAME_LEN).collect::<String>())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Bike".to_owned());
    let fields = Fields::from_new(NewFields {
        name,
        brand: None,
        model: None,
        purchased_at: None,
        price: None,
        initial_distance: 0,
        initial_moving_time: 0,
        notes: None,
    })?;
    let id = fields.insert(&mut *db, user_id, "bike", None).await?;
    if retired {
        sqlx::query("UPDATE component SET retired_at = now() WHERE id = $1")
            .bind(id)
            .execute(&mut *db)
            .await?;
    }
    sqlx::query("INSERT INTO bike_profile (component_id, is_default) VALUES ($1, false)")
        .bind(id)
        .execute(&mut *db)
        .await?;
    Ok(id)
}

/// Sync now, e.g. after recording a ride. Reads the last few days.
#[utoipa::path(
    post,
    path = "/intervals-connection/sync",
    tag = "intervals",
    responses(
        (status = 202, description = "Queued (or already waiting)"),
        (status = 404, description = "`not_found`: no account linked", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`setup_required`: map the gear first", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn request_sync(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<StatusCode, ApiError> {
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM intervals_connection WHERE user_id = $1")
            .bind(auth.user_id)
            .fetch_optional(&state.db)
            .await?;
    match status.as_deref() {
        None => return Err(ApiError::not_found()),
        Some("active") => {}
        Some(_) => return Err(ApiError::conflict("setup_required")),
    }
    state
        .jobs
        .insert(sync::IntervalsSync {
            user_id: auth.user_id,
            full: false,
        })
        .await
        .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    Ok(StatusCode::ACCEPTED)
}
