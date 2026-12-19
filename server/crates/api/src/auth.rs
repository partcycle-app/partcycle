//! Passwordless login with a one-time code sent by email.
//!
//! 1. `POST /v1/login-codes {email}` creates a 6-digit code, stores its hash
//!    and mails the code. The response is the same whether or not an account
//!    exists, so the endpoint does not reveal registered addresses.
//! 2. `POST /v1/sessions {login_code_id, code}` checks the code. On success the
//!    account is created if needed and a session is created. The session token
//!    is returned in the body (for apps) and as an HttpOnly cookie (for the web).
//! 3. `DELETE /v1/sessions/current` logs out, `GET /v1/users/me` returns the
//!    user and `PATCH /v1/users/me` changes their settings (unit system).
//!
//! Requests carry the token as `Authorization: Bearer <token>` or in the cookie.
//! The database only stores SHA-256 hashes of codes and tokens.

use axum::{
    Json,
    extract::{FromRequestParts, OptionalFromRequestParts, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState, PRODUCT_NAME,
    error::{ApiError, JsonBody, Problem},
    mail::Email,
};

/// Name of the session cookie.
pub const SESSION_COOKIE: &str = "flint_session";
/// How long a login code is valid.
pub const CODE_TTL_MINUTES: i32 = 10;
/// Wrong guesses allowed per code before it is burnt.
pub const MAX_CODE_ATTEMPTS: i32 = 5;
/// Codes that can be requested per email address and hour.
pub const MAX_CODES_PER_HOUR: i64 = 5;
/// Session lifetime; extended on use, so active devices stay logged in.
pub const SESSION_TTL_DAYS: i32 = 30;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_login_code))
        .routes(routes!(create_session))
        .routes(routes!(delete_current_session))
        .routes(routes!(me, update_me))
}

fn sha256(parts: &[&[u8]]) -> Vec<u8> {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().to_vec()
}

/// The code hash is bound to the login id so equal codes never share a hash.
fn code_hash(login_id: Uuid, code: &str) -> Vec<u8> {
    sha256(&[login_id.as_bytes(), code.as_bytes()])
}

pub(crate) fn token_hash(token: &str) -> Vec<u8> {
    sha256(&[token.as_bytes()])
}

/// Trims and checks the address. Returns `None` if it is not a valid mailbox.
fn normalize_email(raw: &str) -> Option<String> {
    let email = raw.trim();
    if email.len() > 254 {
        return None;
    }
    email
        .parse::<lettre::Address>()
        .ok()
        .map(|_| email.to_owned())
}

#[derive(Deserialize, ToSchema)]
struct CreateLoginCode {
    email: String,
}

#[derive(Serialize, ToSchema)]
struct LoginCode {
    id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// Mail a one-time login code.
///
/// The response is the same whether or not an account exists for the address.
#[utoipa::path(
    post,
    path = "/login-codes",
    tag = "auth",
    security(()),
    request_body = CreateLoginCode,
    responses(
        (status = 201, description = "Code sent", body = LoginCode),
        (status = 422, description = "`invalid_email`", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many codes for this address; see `Retry-After`", body = Problem, content_type = "application/problem+json",
            headers(("Retry-After" = u64, description = "Seconds until a new code can be requested"))),
    ),
)]
async fn create_login_code(
    State(state): State<AppState>,
    JsonBody(req): JsonBody<CreateLoginCode>,
) -> Result<(StatusCode, Json<LoginCode>), ApiError> {
    let email = normalize_email(&req.email).ok_or(ApiError::new(
        StatusCode::UNPROCESSABLE_ENTITY,
        "invalid_email",
    ))?;

    // Seconds until the oldest code of the last hour drops out of the window.
    let (recent, retry_after): (i64, Option<i64>) = sqlx::query_as(
        "SELECT count(*),
                ceil(extract(epoch FROM min(created_at) + interval '1 hour' - now()))::bigint
         FROM login_code
         WHERE lower(email) = lower($1) AND created_at > now() - interval '1 hour'",
    )
    .bind(&email)
    .fetch_one(&state.db)
    .await?;
    if recent >= MAX_CODES_PER_HOUR {
        let retry_after = retry_after.unwrap_or(1).max(1).unsigned_abs();
        return Err(ApiError::TooManyRequests { retry_after });
    }

    let code = format!("{:06}", rand::random_range(0..1_000_000u32));
    let login_id = Uuid::now_v7();
    let expires_at: OffsetDateTime = sqlx::query_scalar(
        "INSERT INTO login_code (id, email, code_hash, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(mins => $4))
         RETURNING expires_at",
    )
    .bind(login_id)
    .bind(&email)
    .bind(code_hash(login_id, &code))
    .bind(CODE_TTL_MINUTES)
    .fetch_one(&state.db)
    .await?;

    state
        .mailer
        .send(Email {
            to: email,
            subject: format!("{PRODUCT_NAME} login code: {code}"),
            body: format!(
                "Your login code is {code}\n\n\
                 It is valid for {CODE_TTL_MINUTES} minutes. If you did not try to log in, \
                 you can ignore this email.\n"
            ),
            id: None,
        })
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(LoginCode {
            id: login_id,
            expires_at,
        }),
    ))
}

#[derive(Deserialize, ToSchema)]
struct CreateSession {
    login_code_id: Uuid,
    code: String,
    /// Unit system for a new account, from the device's locale. Ignored for
    /// existing accounts. Without it, the region in `Accept-Language`
    /// decides (`imperial` for the US, Liberia and Myanmar).
    #[serde(default)]
    unit_system: Option<UnitSystem>,
}

/// How distances are shown to the user. The API is always metric; this is
/// for clients' display and for texts the server writes, such as emails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum UnitSystem {
    /// Kilometres.
    Metric,
    /// Miles.
    Imperial,
}

impl UnitSystem {
    /// The usual system in the region of the first language in an
    /// `Accept-Language` header: imperial in the US, Liberia and Myanmar.
    pub fn from_accept_language(header: &str) -> Self {
        let region = header
            .split(',')
            .next()
            .and_then(|tag| tag.split(';').next())
            .into_iter()
            .flat_map(|tag| tag.trim().split(['-', '_']).skip(1))
            .find(|sub| sub.len() == 2 && sub.bytes().all(|b| b.is_ascii_alphabetic()));
        match region.map(str::to_ascii_uppercase).as_deref() {
            Some("US" | "LR" | "MM") => Self::Imperial,
            _ => Self::Metric,
        }
    }
}

#[derive(Serialize, sqlx::FromRow, ToSchema)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub unit_system: UnitSystem,
}

/// Changes to the logged-in user (JSON merge patch).
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct UpdateUser {
    #[serde(default)]
    unit_system: Option<UnitSystem>,
}

#[derive(Serialize, ToSchema)]
struct Session {
    id: Uuid,
    user: User,
    token: String,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// Log in with a login code.
///
/// Creates the account on first login. The token is returned in the body for
/// apps and set as an HttpOnly cookie for the web.
#[utoipa::path(
    post,
    path = "/sessions",
    tag = "auth",
    security(()),
    request_body = CreateSession,
    responses(
        (status = 201, description = "Logged in", body = Session,
            headers(("Set-Cookie" = String, description = "Session cookie"))),
        (status = 401, description = "`invalid_code` or `code_expired`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonBody(req): JsonBody<CreateSession>,
) -> Result<Response, ApiError> {
    let login_id = req.login_code_id;
    let mut tx = state.db.begin().await?;

    // Count the attempt first, so parallel guesses cannot exceed the limit.
    let row: Option<(String, Vec<u8>)> = sqlx::query_as(
        "UPDATE login_code SET attempts = attempts + 1
         WHERE id = $1 AND consumed_at IS NULL AND expires_at > now() AND attempts < $2
         RETURNING email, code_hash",
    )
    .bind(login_id)
    .bind(MAX_CODE_ATTEMPTS)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((email, expected)) = row else {
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "code_expired"));
    };

    if code_hash(login_id, req.code.trim()) != expected {
        // Keep the attempt count.
        tx.commit().await?;
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "invalid_code"));
    }

    sqlx::query("UPDATE login_code SET consumed_at = now() WHERE id = $1")
        .bind(login_id)
        .execute(&mut *tx)
        .await?;

    // First successful login creates the account.
    let unit_system = req.unit_system.unwrap_or_else(|| {
        headers
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok())
            .map_or(UnitSystem::Metric, UnitSystem::from_accept_language)
    });
    let user: User = sqlx::query_as(
        "INSERT INTO app_user (email, unit_system) VALUES ($1, $2)
         ON CONFLICT ((lower(email))) DO UPDATE SET email = app_user.email
         RETURNING id, email, unit_system",
    )
    .bind(&email)
    .bind(unit_system)
    .fetch_one(&mut *tx)
    .await?;

    let token = hex::encode(rand::random::<[u8; 32]>());
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|ua| ua.chars().take(512).collect::<String>());
    let (session_id, expires_at): (Uuid, OffsetDateTime) = sqlx::query_as(
        "INSERT INTO session (user_id, token_hash, user_agent, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(days => $4))
         RETURNING id, expires_at",
    )
    .bind(user.id)
    .bind(token_hash(&token))
    .bind(user_agent)
    .bind(SESSION_TTL_DAYS)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    let cookie = session_cookie(&token, SESSION_TTL_DAYS * 86_400, state.cookie_secure);
    let body = Json(Session {
        id: session_id,
        user,
        token,
        expires_at,
    });
    Ok((StatusCode::CREATED, [(header::SET_COOKIE, cookie)], body).into_response())
}

/// Log out: delete the current session.
#[utoipa::path(
    delete,
    path = "/sessions/current",
    tag = "auth",
    responses((status = 204, description = "Logged out, cookie cleared")),
)]
async fn delete_current_session(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<Response, ApiError> {
    sqlx::query("DELETE FROM session WHERE id = $1")
        .bind(auth.session_id)
        .execute(&state.db)
        .await?;
    let cookie = session_cookie("", 0, state.cookie_secure);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

/// The logged-in user.
#[utoipa::path(
    get,
    path = "/users/me",
    tag = "auth",
    responses((status = 200, description = "The user", body = User)),
)]
async fn me(State(state): State<AppState>, auth: CurrentUser) -> Result<Json<User>, ApiError> {
    let user = sqlx::query_as("SELECT id, email, unit_system FROM app_user WHERE id = $1")
        .bind(auth.user_id)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(user))
}

/// Change the logged-in user's settings (JSON merge patch).
#[utoipa::path(
    patch,
    path = "/users/me",
    tag = "auth",
    request_body = UpdateUser,
    responses(
        (status = 200, description = "The updated user", body = User),
        (status = 422, description = "`invalid_body`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_me(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<UpdateUser>,
) -> Result<Json<User>, ApiError> {
    let user = sqlx::query_as(
        "UPDATE app_user SET unit_system = coalesce($2, unit_system)
         WHERE id = $1
         RETURNING id, email, unit_system",
    )
    .bind(auth.user_id)
    .bind(req.unit_system)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(user))
}

fn session_cookie(token: &str, max_age: i32, secure: bool) -> HeaderValue {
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

        // Sliding expiry: every use pushes the end out to a full lifetime again.
        let row: Option<(Uuid, Uuid)> = sqlx::query_as(
            "UPDATE session
             SET last_seen_at = now(),
                 expires_at = greatest(expires_at, now() + make_interval(days => $2))
             WHERE token_hash = $1 AND expires_at > now()
             RETURNING id, user_id",
        )
        .bind(token_hash(token))
        .bind(SESSION_TTL_DAYS)
        .fetch_optional(&state.db)
        .await?;

        let (session_id, user_id) = row.ok_or(ApiError::Unauthenticated)?;
        Ok(Self {
            user_id,
            session_id,
        })
    }
}

/// `Option<CurrentUser>`: `None` without any credentials, for endpoints
/// that also take another proof (e.g. a link token). Credentials that are
/// sent but invalid are still rejected.
impl OptionalFromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, ApiError> {
        let sent = bearer_token(parts)
            .or_else(|| cookie_token(parts))
            .is_some_and(|t| !t.is_empty());
        if !sent {
            return Ok(None);
        }
        <Self as FromRequestParts<AppState>>::from_request_parts(parts, state)
            .await
            .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_is_trimmed_and_validated() {
        assert_eq!(
            normalize_email("  Rider@Example.com "),
            Some("Rider@Example.com".to_owned())
        );
        assert_eq!(normalize_email("not an email"), None);
        assert_eq!(normalize_email(""), None);
        assert_eq!(
            normalize_email(&format!("{}@example.com", "a".repeat(250))),
            None
        );
    }

    #[test]
    fn code_hash_depends_on_login() {
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        assert_ne!(code_hash(a, "123456"), code_hash(b, "123456"));
        assert_eq!(code_hash(a, "123456"), code_hash(a, "123456"));
    }

    #[test]
    fn unit_system_from_the_language_region() {
        for (header, expected) in [
            ("en-US,en;q=0.9", UnitSystem::Imperial),
            ("en_us", UnitSystem::Imperial),
            ("my-MM", UnitSystem::Imperial),
            ("en-GB,en;q=0.8", UnitSystem::Metric),
            ("de-DE", UnitSystem::Metric),
            ("zh-Hant-TW", UnitSystem::Metric),
            ("es-419", UnitSystem::Metric),
            ("en", UnitSystem::Metric),
            ("de-DE,en-US;q=0.5", UnitSystem::Metric),
            ("", UnitSystem::Metric),
        ] {
            assert_eq!(
                UnitSystem::from_accept_language(header),
                expected,
                "{header}"
            );
        }
    }
}
