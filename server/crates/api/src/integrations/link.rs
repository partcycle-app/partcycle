//! Linking and unlinking an account: the OAuth flow with PKCE, or an API key.

use axum::http::StatusCode;
use domain::{activity::Provider, timestamp::Timestamp};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    provider::{Credentials, Linked, Method, Service, UpstreamError},
    store::{self, Connection},
};
use crate::{AppState, crypto, error::ApiError};

/// Where to send the user to link their account.
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct Authorization {
    /// Open this in the browser. The provider sends the user back to the
    /// configured redirect URI with `code` and `state`.
    authorize_url: String,
    /// Pass it back with the code; it also lets the web app check that the
    /// redirect belongs to the flow it started.
    state: String,
    expires_at: Timestamp,
}

/// Starts an OAuth flow for the user.
pub(super) async fn start_oauth(
    state: &AppState,
    service: &impl Service,
    provider: Provider,
    user_id: Uuid,
) -> Result<Authorization, ApiError> {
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
    let expires_at =
        store::start_authorization(&mut tx, provider, user_id, &flow_state, &verifier).await?;
    tx.commit().await?;

    Ok(Authorization {
        authorize_url: url,
        state: flow_state,
        expires_at: expires_at.into(),
    })
}

/// How to link: finish OAuth, or a personal API key.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(tag = "method", rename_all = "snake_case")]
pub(super) enum LinkRequest {
    /// The `code` and `state` the provider redirected the user back with.
    Oauth { state: String, code: String },
    /// A personal API key (Intervals: "Developer Settings"). Only where
    /// the server allows it.
    ApiKey { api_key: String },
}

/// Links the account the user proved to own, or replaces the linked one.
pub(super) async fn link(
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
            let verifier =
                store::take_authorization(&state.db, provider, user_id, &flow_state).await?;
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
    store::save(
        &mut tx,
        provider,
        user_id,
        &account,
        method,
        &sealed,
        scope.as_deref(),
    )
    .await?;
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
        Ok(gear) => store::set_gear(&state.db, provider, user_id, &gear).await?,
        Err(err) => {
            tracing::warn!(provider = provider.as_str(), error = %err, "reading gear failed");
        }
    }

    let mut db = state.db.acquire().await?;
    let connection = store::load(&mut db, provider, user_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("connection vanished"))?;
    Ok(connection)
}

/// Unlinks the user's account and gives back our access to it.
pub(super) async fn unlink(
    state: &AppState,
    provider: Provider,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let token = access_token(state, provider, user_id).await?;
    if !store::delete(&state.db, provider, user_id).await? {
        return Err(ApiError::not_found());
    }
    if let Some(token) = token {
        revoke(state, provider, &token).await;
    }
    Ok(())
}

/// The access we got to the user's accounts through OAuth, to give it back
/// with [`revoke`] once the links are gone.
pub(crate) async fn access_tokens(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<(Provider, String)>, ApiError> {
    let mut tokens = Vec::new();
    for provider in Provider::ALL {
        if let Some(token) = access_token(state, provider, user_id).await? {
            tokens.push((provider, token));
        }
    }
    Ok(tokens)
}

async fn access_token(
    state: &AppState,
    provider: Provider,
    user_id: Uuid,
) -> Result<Option<String>, ApiError> {
    let Some(cipher) = &state.integrations.cipher else {
        return Ok(None);
    };
    let mut db = state.db.acquire().await?;
    let linked = store::credentials(&mut db, cipher, provider, user_id)
        .await
        .unwrap_or_else(|err| {
            tracing::warn!(provider = provider.as_str(), error = %err, "cannot open credentials");
            None
        });
    Ok(match linked {
        Some(Linked {
            credentials: Credentials::Token(token),
            ..
        }) => Some(token),
        _ => None,
    })
}

/// Gives back our app's access, so the provider stops listing it for the
/// user. Best effort: unlinking here must work even if the provider is down.
pub(crate) async fn revoke(state: &AppState, provider: Provider, token: &str) {
    let revoked = match provider {
        Provider::Intervals => state.integrations.intervals.revoke(token).await,
    };
    if let Err(err) = revoked {
        tracing::warn!(provider = provider.as_str(), error = %err, "revoking access failed");
    }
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
