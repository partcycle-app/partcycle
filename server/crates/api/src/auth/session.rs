//! Who sends a request: the session token in its header or cookie.

use axum::{
    extract::FromRequestParts,
    http::{HeaderValue, header, request::Parts},
};
use uuid::Uuid;

use super::{hash::token_hash, store};
use crate::{AppState, error::ApiError};

/// Name of the session cookie. Over HTTPS it has a prefix that makes browsers
/// accept it only from this very host, not from another subdomain.
pub fn cookie_name(secure: bool) -> &'static str {
    if secure {
        "__Host-partcycle_session"
    } else {
        "partcycle_session"
    }
}

/// The `Set-Cookie` value for a session.
pub(super) fn session_cookie(token: &str, max_age: i32, secure: bool) -> HeaderValue {
    let name = cookie_name(secure);
    let secure = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{name}={token}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}"
    ))
    .expect("cookie is valid ASCII")
}

/// The `Set-Cookie` value that ends a session in the browser.
pub(crate) fn cleared_cookie(secure: bool) -> HeaderValue {
    session_cookie("", 0, secure)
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

fn cookie_token<'p>(parts: &'p Parts, cookie: &str) -> Option<&'p str> {
    parts
        .headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == cookie)
        .map(|(_, value)| value)
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = bearer_token(parts)
            .or_else(|| cookie_token(parts, cookie_name(state.cookie_secure)))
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
