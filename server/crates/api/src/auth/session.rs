//! Who sends a request: the session token in its header or cookie.

use axum::{
    extract::FromRequestParts,
    http::{HeaderValue, header, request::Parts},
};
use uuid::Uuid;

use super::{hash::token_hash, store};
use crate::{AppState, error::ApiError};

/// Name of the session cookie.
pub const SESSION_COOKIE: &str = "flint_session";

/// The `Set-Cookie` value for a session; `max_age` 0 clears it.
pub(super) fn session_cookie(token: &str, max_age: i32, secure: bool) -> HeaderValue {
    let secure = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}={token}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}"
    ))
    .expect("cookie is valid ASCII")
}

/// The logged-in user. Use as a handler argument to require a session.
#[derive(Debug, Clone, Copy)]
pub struct CurrentUser {
    pub user_id: Uuid,
    pub session_id: Uuid,
}

fn bearer_token(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::trim)
}

fn cookie_token(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == SESSION_COOKIE)
        .map(|(_, value)| value)
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = bearer_token(parts)
            .or_else(|| cookie_token(parts))
            .filter(|t| !t.is_empty())
            .ok_or(ApiError::Unauthenticated)?;

        let (session_id, user_id) = store::use_session(&state.db, &token_hash(token))
            .await?
            .ok_or(ApiError::Unauthenticated)?;
        Ok(Self {
            user_id,
            session_id,
        })
    }
}
