//! The endpoints under `/v1/integrations` and `/v1/webhooks`.
//!
//! A provider posts to `/v1/webhooks/{provider}` when a ride was uploaded,
//! analysed or changed, and retries until it gets a 2xx. Its [`Service`]
//! checks the call and names the accounts; we queue an incremental sync for
//! each active link among them. The sync reads the last days anyway, so the
//! event's details do not matter, and bursts of events (upload, then analysis
//! a minute later) fold into few syncs through the job's uniqueness.

use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{StatusCode, request::Parts},
};
use domain::activity::Provider;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    link::{self, Authorization, LinkRequest},
    provider::{Method, Service},
    setup::{self, Setup},
    store::{self, Connection, ConnectionStatus},
    sync::IntegrationSync,
};
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, JsonBody, Problem},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_integrations))
        .routes(routes!(create_authorization))
        .routes(routes!(
            get_integration,
            put_integration,
            delete_integration
        ))
        .routes(routes!(setup_integration))
        .routes(routes!(request_sync))
        .routes(routes!(receive_webhook))
}

/// The `{provider}` path segment; an unknown provider is a 404.
struct ProviderPath(Provider);

impl<S: Send + Sync> FromRequestParts<S> for ProviderPath {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        axum::extract::Path::<Provider>::from_request_parts(parts, state)
            .await
            .map(|p| Self(p.0))
            .map_err(|_| ApiError::not_found())
    }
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
            connection: store::load(&mut db, provider, auth.user_id).await?,
        });
    }
    Ok(Json(out))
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
    let authorization = match provider {
        Provider::Intervals => {
            link::start_oauth(
                &state,
                &state.integrations.intervals,
                provider,
                auth.user_id,
            )
            .await?
        }
    };
    Ok((StatusCode::CREATED, Json(authorization)))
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
    store::load(&mut db, provider, auth.user_id)
        .await?
        .map(Json)
        .ok_or_else(ApiError::not_found)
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
            link::link(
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
    link::unlink(&state, provider, auth.user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Map the provider's bikes and start importing.
///
/// Can be sent again any time, e.g. for a new bike: rides from the provider
/// that sit where the old mapping put them (or nowhere) move along; rides
/// moved by hand stay. Each call queues a full sync from `history_from`.
#[utoipa::path(
    post,
    path = "/integrations/{provider}/setup",
    tag = "integrations",
    params(("provider" = Provider, Path, description = "The provider")),
    request_body = Setup,
    responses(
        (status = 202, description = "Saved; the sync runs in the background", body = Connection),
        (status = 404, description = "`not_found`: unknown provider or no account linked", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`unknown_bike_key`, `duplicate_bike_key`, `unknown_bike`, or `invalid_body` (e.g. `assign` without `bike_id`)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn setup_integration(
    State(state): State<AppState>,
    auth: CurrentUser,
    ProviderPath(provider): ProviderPath,
    JsonBody(req): JsonBody<Setup>,
) -> Result<(StatusCode, Json<Connection>), ApiError> {
    let mut tx = state.db.begin().await?;
    let connection = setup::setup(&mut tx, &state.jobs, provider, auth.user_id, &req).await?;
    tx.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(connection)))
}

/// Sync now, e.g. after recording a ride. Reads the last few days.
#[utoipa::path(
    post,
    path = "/integrations/{provider}/sync",
    tag = "integrations",
    params(("provider" = Provider, Path, description = "The provider")),
    responses(
        (status = 202, description = "Queued (or already waiting)"),
        (status = 404, description = "`not_found`: unknown provider or no account linked", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`setup_required`: map the gear first", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn request_sync(
    State(state): State<AppState>,
    auth: CurrentUser,
    ProviderPath(provider): ProviderPath,
) -> Result<StatusCode, ApiError> {
    match store::status(&state.db, provider, auth.user_id).await? {
        None => return Err(ApiError::not_found()),
        Some(ConnectionStatus::Active) => {}
        Some(ConnectionStatus::Setup) => return Err(ApiError::conflict("setup_required")),
    }
    state
        .jobs
        .insert(IntegrationSync {
            provider,
            user_id: auth.user_id,
            full: false,
        })
        .await
        .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    Ok(StatusCode::ACCEPTED)
}

/// Receive webhook events from a provider.
///
/// Not for clients: the provider calls it, authenticated by its shared
/// secret. Intervals.icu sends `{"secret", "events": [{"athlete_id",
/// "type"}]}`; events whose type does not start with `ACTIVITY_` are ignored.
#[utoipa::path(
    post,
    path = "/webhooks/{provider}",
    tag = "integrations",
    security(()),
    params(("provider" = Provider, Path, description = "The provider")),
    request_body(content = serde_json::Value, description = "The provider's payload"),
    responses(
        (status = 204, description = "Received"),
        (status = 403, description = "`invalid_webhook_secret`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "`not_found`: unknown provider, or its webhooks are not configured on this server", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_body`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn receive_webhook(
    State(state): State<AppState>,
    ProviderPath(provider): ProviderPath,
    JsonBody(body): JsonBody<serde_json::Value>,
) -> Result<StatusCode, ApiError> {
    let mut accounts = match provider {
        Provider::Intervals => state.integrations.intervals.webhook_accounts(&body)?,
    };
    accounts.sort_unstable();
    accounts.dedup();
    if accounts.is_empty() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let users = store::active_users(&state.db, provider, &accounts).await?;
    for user_id in users {
        state
            .jobs
            .insert(IntegrationSync {
                provider,
                user_id,
                full: false,
            })
            .await
            .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    }
    Ok(StatusCode::NO_CONTENT)
}
