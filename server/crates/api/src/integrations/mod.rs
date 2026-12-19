//! Links to accounts at other services that rides come from automatically.
//!
//! Intervals.icu is the first provider; Garmin, Wahoo or COROS may follow.
//! What every provider shares lives here: the HTTP endpoints under
//! `/v1/integrations`, sealed credentials, the OAuth flow with PKCE, and
//! the link's state. A provider only implements [`Service`] (and, later,
//! what syncing needs) in its own module.
//!
//! Linking normally goes through OAuth:
//!
//! 1. `POST /v1/integrations/{provider}/authorizations` returns the
//!    provider's URL to send the user to (with `state` and a PKCE challenge).
//! 2. The provider redirects to our web app with `code` and `state`, which
//!    passes them to `PUT /v1/integrations/{provider}`. We trade the code
//!    for an access token and keep it sealed (see [`crate::crypto`]).
//!
//! Self-hosted servers can allow linking with a personal API key instead
//! where the provider has them (`INTERVALS_ALLOW_API_KEY`); Intervals' API
//! terms reserve those for personal use, so a shared server must use OAuth.

pub mod intervals;
mod setup;
pub mod sync;
mod webhooks;

use std::future::Future;

use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{StatusCode, request::Parts},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

use sqlx::{PgConnection, types::Json as SqlJson};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::fields::saturating_i64;
use crate::{
    AppState,
    activities::Source,
    auth::CurrentUser,
    crypto::{self, Cipher},
    error::{ApiError, JsonBody, Problem},
    fields::{Day, Timestamp},
};
use intervals::Intervals;
use sync::{Remote, RemoteBike};

/// What the server knows to talk to the providers.
#[derive(Debug, Clone)]
pub struct Integrations {
    /// Seals tokens and keys. Without it, linking is off altogether.
    pub cipher: Option<Cipher>,
    pub intervals: Intervals,
}

impl Integrations {
    /// Linking switched off (no key, no OAuth apps).
    pub fn disabled() -> Self {
        Self {
            cipher: None,
            intervals: Intervals::disabled(),
        }
    }

    fn cipher(&self) -> Result<&Cipher, ApiError> {
        self.cipher
            .as_ref()
            .ok_or(ApiError::not_configured("integrations_not_configured"))
    }

    /// The ways users can link `provider` on this server; empty: not at all.
    fn methods(&self, provider: Provider) -> Vec<Method> {
        if self.cipher.is_none() {
            return Vec::new();
        }
        let service = match provider {
            Provider::Intervals => &self.intervals,
        };
        [
            (Method::Oauth, service.oauth_enabled()),
            (Method::ApiKey, service.api_key_allowed()),
        ]
        .into_iter()
        .filter_map(|(m, on)| on.then_some(m))
        .collect()
    }
}

/// A service rides come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// Intervals.icu, which collects rides from Garmin, Wahoo, COROS and others.
    Intervals,
}

impl Provider {
    pub const ALL: [Self; 1] = [Self::Intervals];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Intervals => "intervals",
        }
    }

    /// The provider stored as `s` (also an activity's `source`).
    pub fn from_source(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }

    /// What its rides carry as `source`.
    pub fn source(self) -> Source {
        match self {
            Self::Intervals => Source::Intervals,
        }
    }

    /// The `bike_profile` column with the provider's gear id of a bike.
    fn gear_column(self) -> &'static str {
        match self {
            Self::Intervals => "intervals_gear_id",
        }
    }
}

/// The `{provider}` path segment; an unknown provider is a 404.
pub struct ProviderPath(pub Provider);

impl<S: Send + Sync> FromRequestParts<S> for ProviderPath {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        axum::extract::Path::<Provider>::from_request_parts(parts, state)
            .await
            .map(|p| Self(p.0))
            .map_err(|_| ApiError::not_found())
    }
}

/// How we authenticate at a provider.
#[derive(Clone)]
pub enum Credentials {
    /// Access token from the OAuth flow (`Authorization: Bearer`).
    Token(String),
    /// The user's personal API key.
    ApiKey(String),
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Token(_) => "Token(..)",
            Self::ApiKey(_) => "ApiKey(..)",
        })
    }
}

/// A failed call to a provider.
#[derive(Debug)]
pub enum UpstreamError {
    /// 401/403: the token or key no longer works (revoked, deleted app).
    Unauthorized,
    /// 404 for the account or a resource.
    NotFound,
    /// 429: retry after this many seconds.
    RateLimited(u64),
    /// Anything else: network trouble, 5xx, a body we can't read.
    Other(anyhow::Error),
}

impl std::fmt::Display for UpstreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("the provider rejected the credentials"),
            Self::NotFound => f.write_str("not found at the provider"),
            Self::RateLimited(s) => write!(f, "rate limited by the provider, retry in {s} s"),
            Self::Other(err) => write!(f, "request to the provider failed: {err:#}"),
        }
    }
}

impl std::error::Error for UpstreamError {}

impl From<reqwest::Error> for UpstreamError {
    fn from(err: reqwest::Error) -> Self {
        Self::Other(err.into())
    }
}

/// The account behind a token or key.
#[derive(Debug, Clone)]
pub struct Account {
    pub id: String,
    pub name: Option<String>,
}

/// What an OAuth code was traded for.
#[derive(Debug, Clone)]
pub struct Grant {
    pub access_token: String,
    pub scope: Option<String>,
    pub account: Account,
}

/// What a provider implements for linking.
pub trait Service: Sync {
    /// Whether our OAuth app for it is configured.
    fn oauth_enabled(&self) -> bool;
    /// Whether users may link with a personal API key (self-hosting).
    fn api_key_allowed(&self) -> bool;
    /// Where to send the user; `None` if OAuth is off.
    fn authorize_url(&self, state: &str, code_challenge: &str) -> Option<String>;
    /// Trades the redirect's code for a token.
    fn exchange_code(
        &self,
        code: &str,
        verifier: &str,
    ) -> impl Future<Output = Result<Grant, UpstreamError>> + Send;
    /// The account a personal API key belongs to.
    fn check_api_key(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Account, UpstreamError>> + Send;
    /// Revokes our app's access for the token's account.
    fn revoke(&self, token: &str) -> impl Future<Output = Result<(), UpstreamError>> + Send;
    /// The account's bikes (not shoes, not components).
    fn gear(
        &self,
        linked: &Linked,
    ) -> impl Future<Output = Result<Vec<RemoteBike>, UpstreamError>> + Send;
    /// The account's activities from `from` (a UTC day; everything if
    /// `None`) until now.
    fn activities(
        &self,
        linked: &Linked,
        from: Option<time::Date>,
    ) -> impl Future<Output = Result<Vec<Remote>, UpstreamError>> + Send;
    /// The accounts a webhook call asks to sync. `404 not_found` if the
    /// provider's webhooks are off here, `403 invalid_webhook_secret` if the
    /// call is not from the provider (check with `webhooks::same_secret`).
    fn webhook_accounts(&self, body: &serde_json::Value) -> Result<Vec<String>, ApiError>;
}

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_integrations))
        .routes(routes!(create_authorization))
        .routes(routes!(
            get_integration,
            put_integration,
            delete_integration
        ))
        .routes(routes!(setup::setup_integration))
        .routes(routes!(setup::request_sync))
        .routes(routes!(webhooks::receive_webhook))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// Through our OAuth app.
    Oauth,
    /// With the user's personal API key.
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

/// A linked account.
#[derive(Debug, Serialize, ToSchema)]
pub struct Connection {
    pub provider: Provider,
    /// The account at the provider, e.g. Intervals' athlete id.
    #[schema(example = "i12345")]
    pub account_id: String,
    pub account_name: Option<String>,
    pub method: Method,
    /// Granted OAuth scopes; `null` for API keys.
    #[schema(example = "ACTIVITY:READ")]
    pub scope: Option<String>,
    pub connected_at: Timestamp,
    pub status: ConnectionStatus,
    /// First day imported; `null`: everything.
    pub history_from: Option<Day>,
    /// Bike for rides without gear at the provider; `null`: unassigned.
    pub without_gear_bike_id: Option<Uuid>,
    /// When the last sync that went through started.
    pub synced_at: Option<Timestamp>,
    /// Why syncing stopped: `unauthorized` (access revoked at the provider,
    /// link again). `null` while all is well.
    pub sync_error: Option<String>,
    /// Rides the provider has but does not pass on. Intervals: those it got
    /// from Strava; connect the device to Intervals directly, and import
    /// older ones from the Strava export.
    pub withheld_rides: i64,
    /// The account's bikes at the provider, for the mapping.
    pub gear: Vec<ProviderBike>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionStatus {
    /// Linked; map the gear with `POST /v1/integrations/{provider}/setup`
    /// to start importing.
    Setup,
    /// Rides are synced in the background.
    Active,
}

/// A bike as the provider knows it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProviderBike {
    /// The provider's gear id, e.g. Intervals' `b12345`; refer to the bike
    /// by it in the setup.
    #[schema(example = "b12345")]
    pub key: String,
    pub name: Option<String>,
    pub retired: bool,
    /// Metres, as the provider counts them.
    pub distance: Option<i64>,
    /// The app bike its rides go to; `null`: not mapped (rides unassigned).
    pub bike_id: Option<Uuid>,
    /// When not mapped: an app bike with the same name.
    pub suggested_bike_id: Option<Uuid>,
    /// Rides with this gear that have no bike, e.g. because the gear was
    /// new. Mapping it moves them.
    pub unassigned_rides: i64,
}

#[derive(sqlx::FromRow)]
struct ConnectionRow {
    account_id: String,
    account_name: Option<String>,
    method: String,
    scope: Option<String>,
    connected_at: time::OffsetDateTime,
    status: String,
    history_from: Option<time::Date>,
    without_gear_bike_id: Option<Uuid>,
    synced_at: Option<time::OffsetDateTime>,
    sync_error: Option<String>,
    gear: SqlJson<Vec<RemoteBike>>,
    withheld_rides: i64,
}

impl ConnectionRow {
    fn into_connection(self, provider: Provider, gear: Vec<ProviderBike>) -> Connection {
        Connection {
            provider,
            account_id: self.account_id,
            account_name: self.account_name,
            method: if self.method == "api_key" {
                Method::ApiKey
            } else {
                Method::Oauth
            },
            scope: self.scope,
            connected_at: self.connected_at.into(),
            status: if self.status == "active" {
                ConnectionStatus::Active
            } else {
                ConnectionStatus::Setup
            },
            history_from: self.history_from.map(Day),
            without_gear_bike_id: self.without_gear_bike_id,
            synced_at: self.synced_at.map(Into::into),
            sync_error: self.sync_error,
            withheld_rides: self.withheld_rides,
            gear,
        }
    }
}

async fn load_connection(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
) -> Result<Option<Connection>, ApiError> {
    let row: Option<ConnectionRow> = sqlx::query_as(
        "SELECT account_id, account_name, method, scope, connected_at, status, history_from,
                without_gear_bike_id, synced_at, sync_error, gear,
                (SELECT count(*) FROM integration_withheld w
                 WHERE w.user_id = i.user_id AND w.provider = i.provider) AS withheld_rides
         FROM integration i WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider.as_str())
    .fetch_optional(&mut *db)
    .await?;
    let Some(row) = row else { return Ok(None) };

    let mapping = sync::gear_mapping(&mut *db, provider, user_id).await?;
    let names: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, lower(name) FROM component WHERE user_id = $1 AND type = 'bike' ORDER BY id",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let unassigned: HashMap<String, i64> = sqlx::query_as(
        "SELECT source_gear_id, count(*) FROM activity
         WHERE user_id = $1 AND source = $2 AND source_gear_id IS NOT NULL
           AND bike_id IS NULL
         GROUP BY source_gear_id",
    )
    .bind(user_id)
    .bind(provider.source().as_str())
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
            ProviderBike {
                key: g.id.clone(),
                name: g.name.clone(),
                retired: g.retired,
                distance: g.distance.map(|d| saturating_i64(d.round())),
                bike_id,
                suggested_bike_id: suggested_bike_id.flatten(),
                unassigned_rides: unassigned.get(&g.id).copied().unwrap_or(0),
            }
        })
        .collect();
    Ok(Some(row.into_connection(provider, gear)))
}

/// A user's stored credentials, opened.
#[derive(Debug, Clone)]
pub struct Linked {
    pub account_id: String,
    pub method: Method,
    pub credentials: Credentials,
}

/// The stored credentials of `user_id` at `provider`, if linked.
pub async fn linked(
    db: &mut PgConnection,
    cipher: &Cipher,
    provider: Provider,
    user_id: Uuid,
) -> anyhow::Result<Option<Linked>> {
    let row: Option<(String, String, Vec<u8>)> = sqlx::query_as(
        "SELECT account_id, method, secret FROM integration
         WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider.as_str())
    .fetch_optional(db)
    .await?;
    let Some((account_id, method, secret)) = row else {
        return Ok(None);
    };
    let secret = String::from_utf8(cipher.open(&secret, user_id.as_bytes())?)?;
    let (method, credentials) = if method == "api_key" {
        (Method::ApiKey, Credentials::ApiKey(secret))
    } else {
        (Method::Oauth, Credentials::Token(secret))
    };
    Ok(Some(Linked {
        account_id,
        method,
        credentials,
    }))
}

/// A provider and whether the user linked it.
#[derive(Debug, Serialize, ToSchema)]
struct Integration {
    provider: Provider,
    /// How users can link it on this server; empty: not offered here.
    methods: Vec<Method>,
    /// The linked account; `null`: not linked.
    connection: Option<Connection>,
}

/// All providers, with the user's links.
#[utoipa::path(
    get,
    path = "/integrations",
    tag = "integrations",
    responses((status = 200, description = "Every provider, linked or not", body = Vec<Integration>)),
)]
async fn list_integrations(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<Json<Vec<Integration>>, ApiError> {
    let mut db = state.db.acquire().await?;
    let mut out = Vec::with_capacity(Provider::ALL.len());
    for provider in Provider::ALL {
        out.push(Integration {
            provider,
            methods: state.integrations.methods(provider),
            connection: load_connection(&mut db, provider, auth.user_id).await?,
        });
    }
    Ok(Json(out))
}

/// Where to send the user to link their account.
#[derive(Debug, Serialize, ToSchema)]
struct Authorization {
    /// Open this in the browser. The provider sends the user back to the
    /// configured redirect URI with `code` and `state`.
    authorize_url: String,
    /// Pass it back with the code; it also lets the web app check that the
    /// redirect belongs to the flow it started.
    state: String,
    expires_at: Timestamp,
}

/// Start linking an account (OAuth).
#[utoipa::path(
    post,
    path = "/integrations/{provider}/authorizations",
    tag = "integrations",
    params(("provider" = Provider, Path, description = "The provider")),
    responses(
        (status = 201, description = "Started; valid for ten minutes", body = Authorization),
        (status = 404, description = "`not_found`: unknown provider", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "`integrations_not_configured`: this server has no `TOKEN_ENCRYPTION_KEY`; `oauth_not_configured`: no OAuth app for the provider", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_authorization(
    State(state): State<AppState>,
    auth: CurrentUser,
    ProviderPath(provider): ProviderPath,
) -> Result<(StatusCode, Json<Authorization>), ApiError> {
    match provider {
        Provider::Intervals => {
            start_oauth(
                &state,
                &state.integrations.intervals,
                provider,
                auth.user_id,
            )
            .await
        }
    }
}

async fn start_oauth(
    state: &AppState,
    service: &impl Service,
    provider: Provider,
    user_id: Uuid,
) -> Result<(StatusCode, Json<Authorization>), ApiError> {
    state.integrations.cipher()?;
    if !service.oauth_enabled() {
        return Err(ApiError::not_configured("oauth_not_configured"));
    }

    let flow_state = hex::encode(rand::random::<[u8; 32]>());
    let verifier = hex::encode(rand::random::<[u8; 32]>());
    let challenge = crypto::base64url(&Sha256::digest(verifier.as_bytes()));
    let url = service
        .authorize_url(&flow_state, &challenge)
        .ok_or(ApiError::not_configured("oauth_not_configured"))?;

    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM integration_authorization WHERE expires_at < now()")
        .execute(&mut *tx)
        .await?;
    let expires_at: time::OffsetDateTime = sqlx::query_scalar(
        "INSERT INTO integration_authorization (state, user_id, provider, code_verifier)
         VALUES ($1, $2, $3, $4) RETURNING expires_at",
    )
    .bind(&flow_state)
    .bind(user_id)
    .bind(provider.as_str())
    .bind(&verifier)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(Authorization {
            authorize_url: url,
            state: flow_state,
            expires_at: expires_at.into(),
        }),
    ))
}

/// The linked account at a provider.
#[utoipa::path(
    get,
    path = "/integrations/{provider}",
    tag = "integrations",
    params(("provider" = Provider, Path, description = "The provider")),
    responses(
        (status = 200, description = "Linked", body = Connection),
        (status = 404, description = "`not_found`: unknown provider or no account linked", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_integration(
    State(state): State<AppState>,
    auth: CurrentUser,
    ProviderPath(provider): ProviderPath,
) -> Result<Json<Connection>, ApiError> {
    let mut db = state.db.acquire().await?;
    load_connection(&mut db, provider, auth.user_id)
        .await?
        .map(Json)
        .ok_or_else(ApiError::not_found)
}

/// How to link: finish OAuth, or a personal API key.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(tag = "method", rename_all = "snake_case")]
enum LinkRequest {
    /// The `code` and `state` the provider redirected the user back with.
    Oauth { state: String, code: String },
    /// A personal API key (Intervals: "Developer Settings"). Only where
    /// the server allows it.
    ApiKey { api_key: String },
}

/// Link an account, or replace the linked one.
#[utoipa::path(
    put,
    path = "/integrations/{provider}",
    tag = "integrations",
    params(("provider" = Provider, Path, description = "The provider")),
    request_body = LinkRequest,
    responses(
        (status = 200, description = "Linked", body = Connection),
        (status = 404, description = "`not_found`: unknown provider", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`api_key_not_allowed`, or `account_already_linked` (linked to another user)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_state` (unknown, expired or someone else's), `provider_rejected` (code or key refused), or `invalid_body`", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "`provider_unavailable`: the provider did not answer properly; try again", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "`integrations_not_configured` or `oauth_not_configured`: this server is not set up for it", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn put_integration(
    State(state): State<AppState>,
    auth: CurrentUser,
    ProviderPath(provider): ProviderPath,
    JsonBody(req): JsonBody<LinkRequest>,
) -> Result<Json<Connection>, ApiError> {
    let connection = match provider {
        Provider::Intervals => {
            link(
                &state,
                &state.integrations.intervals,
                provider,
                auth.user_id,
                req,
            )
            .await?
        }
    };
    Ok(Json(connection))
}

async fn link(
    state: &AppState,
    service: &impl Service,
    provider: Provider,
    user_id: Uuid,
    req: LinkRequest,
) -> Result<Connection, ApiError> {
    let cipher = state.integrations.cipher()?;

    let (method, secret, scope, account) = match req {
        LinkRequest::Oauth {
            state: flow_state,
            code,
        } => {
            if !service.oauth_enabled() {
                return Err(ApiError::not_configured("oauth_not_configured"));
            }
            // Single use: the state goes whether the exchange works or not.
            let verifier: Option<String> = sqlx::query_scalar(
                "DELETE FROM integration_authorization
                 WHERE state = $1 AND user_id = $2 AND provider = $3 AND expires_at > now()
                 RETURNING code_verifier",
            )
            .bind(&flow_state)
            .bind(user_id)
            .bind(provider.as_str())
            .fetch_optional(&state.db)
            .await?;
            let verifier = verifier.ok_or(ApiError::invalid("invalid_state"))?;
            let grant = service
                .exchange_code(code.trim(), &verifier)
                .await
                .map_err(|err| upstream_error(provider, err))?;
            (
                Method::Oauth,
                grant.access_token,
                grant.scope,
                grant.account,
            )
        }
        LinkRequest::ApiKey { api_key } => {
            if !service.api_key_allowed() {
                return Err(ApiError::conflict("api_key_not_allowed"));
            }
            let api_key = api_key.trim().to_owned();
            if api_key.is_empty() {
                return Err(ApiError::invalid("invalid_body"));
            }
            let account = service
                .check_api_key(&api_key)
                .await
                .map_err(|err| upstream_error(provider, err))?;
            (Method::ApiKey, api_key, None, account)
        }
    };

    let sealed = cipher.seal(secret.as_bytes(), user_id.as_bytes());
    let mut tx = state.db.begin().await?;
    let taken: Option<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM integration
         WHERE provider = $1 AND account_id = $2 AND user_id <> $3",
    )
    .bind(provider.as_str())
    .bind(&account.id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    if taken.is_some() {
        return Err(ApiError::conflict("account_already_linked"));
    }
    sqlx::query(
        "INSERT INTO integration (user_id, provider, account_id, account_name, method, secret, scope)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (user_id, provider) DO UPDATE
         SET account_id = EXCLUDED.account_id, account_name = EXCLUDED.account_name,
             method = EXCLUDED.method, secret = EXCLUDED.secret, scope = EXCLUDED.scope,
             connected_at = now(), sync_error = NULL,
             -- Another account: its gear and rides need a new setup.
             status = CASE WHEN integration.account_id = EXCLUDED.account_id
                           THEN integration.status ELSE 'setup' END,
             synced_at = CASE WHEN integration.account_id = EXCLUDED.account_id
                              THEN integration.synced_at END",
    )
    .bind(user_id)
    .bind(provider.as_str())
    .bind(&account.id)
    .bind(&account.name)
    .bind(method.as_str())
    .bind(&sealed)
    .bind(&scope)
    .execute(&mut *tx)
    .await
    .map_err(|err| match &err {
        // Another user linked the same account in the meantime.
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            ApiError::conflict("account_already_linked")
        }
        _ => err.into(),
    })?;
    tx.commit().await?;

    // The gear, for the mapping screen. Best effort: the next sync reads it
    // as well.
    let linked = Linked {
        account_id: account.id,
        method,
        credentials: match method {
            Method::Oauth => Credentials::Token(secret),
            Method::ApiKey => Credentials::ApiKey(secret),
        },
    };
    match service.gear(&linked).await {
        Ok(gear) => sync::store_gear(&state.db, provider, user_id, &gear).await?,
        Err(err) => {
            tracing::warn!(provider = provider.as_str(), error = %err, "reading gear failed");
        }
    }

    let mut db = state.db.acquire().await?;
    let connection = load_connection(&mut db, provider, user_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("connection vanished"))?;
    Ok(connection)
}

/// Unlink an account. Rides already imported stay.
#[utoipa::path(
    delete,
    path = "/integrations/{provider}",
    tag = "integrations",
    params(("provider" = Provider, Path, description = "The provider")),
    responses(
        (status = 204, description = "Unlinked"),
        (status = 404, description = "`not_found`: unknown provider or no account linked", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_integration(
    State(state): State<AppState>,
    auth: CurrentUser,
    ProviderPath(provider): ProviderPath,
) -> Result<StatusCode, ApiError> {
    let user_id = auth.user_id;
    let linked = match &state.integrations.cipher {
        Some(cipher) => {
            let mut db = state.db.acquire().await?;
            linked(&mut db, cipher, provider, user_id)
                .await
                .unwrap_or_else(|err| {
                    tracing::warn!(provider = provider.as_str(), error = %err, "cannot open credentials");
                    None
                })
        }
        None => None,
    };
    let deleted = sqlx::query("DELETE FROM integration WHERE user_id = $1 AND provider = $2")
        .bind(user_id)
        .bind(provider.as_str())
        .execute(&state.db)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    // Revoke our app's access too, so the provider stops listing it for the
    // user. Best effort: unlinking here must work even if the provider is down.
    if let Some(Linked {
        credentials: Credentials::Token(token),
        ..
    }) = linked
    {
        let revoked = match provider {
            Provider::Intervals => state.integrations.intervals.revoke(&token).await,
        };
        if let Err(err) = revoked {
            tracing::warn!(provider = provider.as_str(), error = %err, "revoking access failed");
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Maps a failed call to a provider while linking to a problem response.
fn upstream_error(provider: Provider, err: UpstreamError) -> ApiError {
    match err {
        UpstreamError::Unauthorized | UpstreamError::NotFound => {
            ApiError::invalid("provider_rejected")
        }
        UpstreamError::RateLimited(_) | UpstreamError::Other(_) => {
            tracing::warn!(provider = provider.as_str(), error = %err, "provider request failed while linking");
            ApiError::new(StatusCode::BAD_GATEWAY, "provider_unavailable")
        }
    }
}
