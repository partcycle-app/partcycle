//! The endpoints: login codes, sessions and the logged-in user.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::{
    CODE_TTL_MINUTES, SESSION_TTL_DAYS,
    client::ClientAddr,
    hash::{code_hash, token_hash},
    session::{CurrentUser, cleared_cookie, session_cookie},
    store,
    user::{UnitSystem, User},
};
use crate::{
    AppState, PRODUCT_NAME,
    error::{ApiError, JsonBody, Problem},
    mail::{Block, Email, Message},
    telemetry,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_login_code))
        .routes(routes!(create_session, delete_sessions))
        .routes(routes!(delete_current_session))
        .routes(routes!(me, update_me))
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
        (status = 403, description = "`not_invited`: this server only lets in certain addresses, and this is none of them", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_email`", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many codes for this address or from this client, or on the server altogether; see `Retry-After`", body = Problem, content_type = "application/problem+json",
            headers(("Retry-After" = u64, description = "Seconds until a new code can be requested"))),
    ),
)]
async fn create_login_code(
    State(state): State<AppState>,
    ClientAddr(client): ClientAddr,
    JsonBody(req): JsonBody<CreateLoginCode>,
) -> Result<(StatusCode, Json<LoginCode>), ApiError> {
    let email = normalize_email(&req.email).ok_or(ApiError::new(
        StatusCode::UNPROCESSABLE_ENTITY,
        "invalid_email",
    ))?;

    if let Some(allowed) = &state.allowed_emails
        && !allowed.contains(&email)
    {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "not_invited"));
    }

    let mut tx = state.db.begin().await?;
    if let Err(retry_after) = store::check_limits(&mut tx, &email, client).await? {
        tracing::warn!(target: telemetry::PRIVATE, ?client, "too many login codes requested");
        return Err(ApiError::TooManyRequests { retry_after });
    }

    let code = format!("{:06}", rand::random_range(0..1_000_000u32));
    let login_id = Uuid::now_v7();
    let hash = code_hash(login_id, &code);
    let expires_at = store::create_code(&mut tx, login_id, &email, &hash, client).await?;
    // Before mailing: others wait for this transaction.
    tx.commit().await?;

    state
        .mailer
        .send(Email::new(
            email,
            None,
            &code_message(&code),
            state.web_url.as_deref(),
        )?)
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(LoginCode {
            id: login_id,
            expires_at,
        }),
    ))
}

/// The email with a login code.
fn code_message(code: &str) -> Message {
    Message {
        // The code comes in the subject too, so a notification shows it.
        subject: format!("{PRODUCT_NAME} login code: {code}"),
        preheader: format!("It is valid for {CODE_TTL_MINUTES} minutes."),
        heading: "Your login code".to_owned(),
        blocks: vec![
            Block::Code(code.to_owned()),
            Block::Text(format!("It is valid for {CODE_TTL_MINUTES} minutes.")),
            Block::Note("If you did not try to log in, you can ignore this email.".to_owned()),
        ],
        footer: None,
    }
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
    #[serde(default)]
    token_in: TokenIn,
}

/// Where a client gets the session token.
#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum TokenIn {
    /// In the body, for apps, which send it as `Authorization: Bearer`.
    #[default]
    Body,
    /// In an HttpOnly cookie, for web pages, whose scripts never see it.
    Cookie,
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
    /// `null` with `token_in: cookie`.
    token: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// Log in with a login code.
///
/// Creates the account on first login. The token is returned in the body, or
/// set as an HttpOnly cookie if `token_in` says so.
#[utoipa::path(
    post,
    path = "/sessions",
    tag = "auth",
    security(()),
    request_body = CreateSession,
    responses(
        (status = 201, description = "Logged in", body = Session,
            headers(("Set-Cookie" = String, description = "Session cookie, with `token_in: cookie`"))),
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
    let Some((email, expected)) = store::try_code(&mut tx, login_id).await? else {
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "code_expired"));
    };

    if code_hash(login_id, req.code.trim()) != expected {
        // Keep the attempt count.
        tx.commit().await?;
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "invalid_code"));
    }

    store::consume_code(&mut tx, login_id).await?;

    // First successful login creates the account.
    let unit_system = req.unit_system.unwrap_or_else(|| {
        headers
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok())
            .map_or(UnitSystem::Metric, UnitSystem::from_accept_language)
    });
    let user = store::find_or_create_user(&mut tx, &email, unit_system).await?;

    let token = hex::encode(rand::random::<[u8; 32]>());
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|ua| ua.chars().take(512).collect::<String>());
    let (session_id, expires_at) =
        store::create_session(&mut tx, user.id, &token_hash(&token), user_agent.as_deref()).await?;
    tx.commit().await?;

    let session = |token| {
        let body = Json(Session {
            id: session_id,
            user,
            token,
            expires_at,
        });
        (StatusCode::CREATED, body)
    };
    Ok(match req.token_in {
        TokenIn::Body => session(Some(token)).into_response(),
        TokenIn::Cookie => {
            let cookie = session_cookie(&token, SESSION_TTL_DAYS * 86_400, state.cookie_secure);
            ([(header::SET_COOKIE, cookie)], session(None)).into_response()
        }
    })
}

/// Log out on all devices: delete all of the user's sessions.
#[utoipa::path(
    delete,
    path = "/sessions",
    tag = "auth",
    responses((status = 204, description = "Logged out everywhere, cookie cleared")),
)]
async fn delete_sessions(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<Response, ApiError> {
    store::delete_sessions(&state.db, auth.user_id).await?;
    let cookie = cleared_cookie(state.cookie_secure);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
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
    store::delete_session(&state.db, auth.session_id).await?;
    let cookie = cleared_cookie(state.cookie_secure);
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
    Ok(Json(store::user(&state.db, auth.user_id).await?))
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
    let user = store::update_user(&state.db, auth.user_id, req.unit_system).await?;
    Ok(Json(user))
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
}
