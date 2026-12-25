//! Notifications through the HTTP API: reading one, "remind me later" (see
//! [`super::snooze`]) and unsubscribing from a kind.

use axum::{Json, extract::State, http::StatusCode, response::Redirect};
use domain::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::{
    content::{Kind, Notification},
    settings,
    snooze::{self, SnoozeError},
    store,
};
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_notification))
        .routes(routes!(snooze_notification, unsnooze_notification))
        .routes(routes!(
            open_unsubscribe_page,
            unsubscribe,
            undo_unsubscribe
        ))
}

/// The user behind a request: the link `token` of the notification `id`
/// if one is sent, else the session. The token comes first, so an email
/// link still works in a browser whose session expired or belongs to
/// someone else.
async fn user(
    state: &AppState,
    auth: Result<CurrentUser, ApiError>,
    id: Uuid,
    token: Option<&str>,
) -> Result<Uuid, ApiError> {
    match token.filter(|token| !token.is_empty()) {
        Some(token) => store::link_token_user(&state.db, id, token)
            .await?
            .ok_or(ApiError::Unauthenticated),
        None => auth.map(|auth| auth.user_id),
    }
}

/// A notification sent to the user.
#[derive(Debug, Serialize, ToSchema)]
pub struct NotificationView {
    pub id: Uuid,
    /// What it says, tagged by `kind`. For `service_due`, `items` lists the
    /// rules, each with its `rule_id` to snooze it alone.
    pub content: Notification,
    pub created_at: Timestamp,
    /// Whether it can be put off ("remind me later").
    pub snoozable: bool,
    /// When it comes again, if snoozed.
    pub snoozed_until: Option<Timestamp>,
    /// Which items come again; `null`: all.
    pub snoozed_items: Option<Vec<Uuid>>,
    /// When it came again (or was found to no longer apply).
    pub resurfaced_at: Option<Timestamp>,
    /// How many times this was snoozed before (it repeats a snoozed one,
    /// which repeated ...). Clients can drop presets they offer only once.
    pub snooze_count: i64,
}

#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
struct TokenQuery {
    /// The token from a link in the delivered message, instead of a session.
    token: Option<String>,
}

/// Get a notification.
///
/// For the page an email's "remind me later" link opens (with `token`),
/// and later an inbox in the apps.
#[utoipa::path(
    get,
    path = "/notifications/{id}",
    tag = "notifications",
    security((), ("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Notification id"), TokenQuery),
    responses(
        (status = 200, description = "The notification", body = NotificationView),
        (status = 401, description = "Neither a valid session nor a valid `token`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_notification(
    State(state): State<AppState>,
    auth: Result<CurrentUser, ApiError>,
    IdPath(id): IdPath,
    QueryParams(query): QueryParams<TokenQuery>,
) -> Result<Json<NotificationView>, ApiError> {
    let user_id = user(&state, auth, id, query.token.as_deref()).await?;
    let view = store::view(&state.db, user_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(NotificationView {
        id: view.id,
        snoozable: view.content.kind().snoozable(),
        content: view.content,
        created_at: view.created_at.into(),
        snoozed_until: view.snoozed_until.map(Timestamp),
        snoozed_items: view.snoozed_items,
        resurfaced_at: view.resurfaced_at.map(Timestamp),
        snooze_count: view.snooze_count,
    }))
}

/// Undo "remind me later".
///
/// For the undo in the confirmation toast: the notification no longer
/// comes again. `409 already_resurfaced` once it came back.
#[utoipa::path(
    delete,
    path = "/notifications/{id}/snooze",
    tag = "notifications",
    security((), ("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Notification id"), TokenQuery),
    responses(
        (status = 204, description = "No longer snoozed"),
        (status = 401, description = "Neither a valid session nor a valid `token`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`already_resurfaced`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn unsnooze_notification(
    State(state): State<AppState>,
    auth: Result<CurrentUser, ApiError>,
    IdPath(id): IdPath,
    QueryParams(query): QueryParams<TokenQuery>,
) -> Result<StatusCode, ApiError> {
    let user_id = user(&state, auth, id, query.token.as_deref()).await?;
    snooze::unsnooze(&state.db, user_id, id)
        .await?
        .map_err(|err| match err {
            SnoozeError::AlreadyResurfaced => ApiError::conflict("already_resurfaced"),
            _ => ApiError::not_found(),
        })?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
struct SnoozeRequest {
    /// When to be reminded again: 15 minutes to 30 days ahead, in whole
    /// seconds. Clients offer presets such as tomorrow morning or in three
    /// days, in the user's time zone.
    until: Timestamp,
    /// Only these items come again (for `service_due`: rule ids from
    /// `content.items`); the user dealt with the others. Default: all.
    #[serde(default)]
    items: Option<Vec<Uuid>>,
    /// The token from a link in a delivered message (e.g. the email's
    /// "remind me later" link), instead of a session.
    #[serde(default)]
    token: Option<String>,
}

/// A notification put off until later.
#[derive(Debug, Serialize, ToSchema)]
pub struct SnoozedNotification {
    pub id: Uuid,
    pub kind: Kind,
    /// When it comes again, if it still applies then.
    pub snoozed_until: Timestamp,
    /// Which items come again; `null`: all.
    pub snoozed_items: Option<Vec<Uuid>>,
}

/// Remind me later.
///
/// Puts a notification off until `until`, all of it or only some `items`
/// (e.g. one of several due parts). Nothing else changes: a due
/// service rule stays due. At that time the notification comes again on the
/// user's channels as a new notification with the current state (e.g. only
/// the rules still due, with their usage by then), or not at all if nothing
/// applies any more. Snoozing again before then moves the time. Works with
/// a session or with the `token` from a link in the delivered message.
#[utoipa::path(
    post,
    path = "/notifications/{id}/snooze",
    tag = "notifications",
    security((), ("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Notification id")),
    request_body = SnoozeRequest,
    responses(
        (status = 200, description = "Snoozed", body = SnoozedNotification),
        (status = 401, description = "Neither a valid session nor a valid `token`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`not_snoozable`: news such as a finished import cannot be put off; `already_resurfaced`: it came back already, snooze the new one", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_until` or `invalid_items`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn snooze_notification(
    State(state): State<AppState>,
    auth: Result<CurrentUser, ApiError>,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<SnoozeRequest>,
) -> Result<Json<SnoozedNotification>, ApiError> {
    let user_id = user(&state, auth, id, req.token.as_deref()).await?;
    let mut tx = state.db.begin().await?;
    let now = OffsetDateTime::now_utc();
    let snoozed = snooze::snooze(
        &mut tx,
        &state.jobs,
        user_id,
        id,
        req.until.0,
        req.items,
        now,
    )
    .await?
    .map_err(|err| match err {
        SnoozeError::NotFound => ApiError::not_found(),
        SnoozeError::NotSnoozable => ApiError::conflict("not_snoozable"),
        SnoozeError::AlreadyResurfaced => ApiError::conflict("already_resurfaced"),
        SnoozeError::InvalidUntil => ApiError::invalid("invalid_until"),
        SnoozeError::InvalidItems => ApiError::invalid("invalid_items"),
    })?;
    tx.commit().await?;
    Ok(Json(SnoozedNotification {
        id: snoozed.id,
        kind: snoozed.kind,
        snoozed_until: snoozed.until.into(),
        snoozed_items: snoozed.items,
    }))
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
struct LinkQuery {
    /// The token from a link in the delivered message.
    token: String,
}

/// Unsubscribe from a kind of notification.
///
/// Turns off the notification's kind (e.g. `service_due`) on the channel
/// it came on, like the switch in the notification settings. Needs no
/// session, only the `token` from the delivered message, and works again
/// and again. Mail apps call it for their own unsubscribe button (RFC 8058);
/// what they send in the body does not matter.
#[utoipa::path(
    post,
    path = "/notifications/{id}/unsubscribe",
    tag = "notifications",
    security(()),
    params(("id" = Uuid, Path, description = "Notification id"), LinkQuery),
    responses(
        (status = 204, description = "Turned off"),
        (status = 401, description = "No valid `token`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn unsubscribe(
    State(state): State<AppState>,
    IdPath(id): IdPath,
    QueryParams(query): QueryParams<LinkQuery>,
) -> Result<StatusCode, ApiError> {
    set_subscribed(&state, id, &query.token, false).await
}

/// Undo unsubscribing: turns the kind on again.
#[utoipa::path(
    delete,
    path = "/notifications/{id}/unsubscribe",
    tag = "notifications",
    security(()),
    params(("id" = Uuid, Path, description = "Notification id"), LinkQuery),
    responses(
        (status = 204, description = "Turned on"),
        (status = 401, description = "No valid `token`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn undo_unsubscribe(
    State(state): State<AppState>,
    IdPath(id): IdPath,
    QueryParams(query): QueryParams<LinkQuery>,
) -> Result<StatusCode, ApiError> {
    set_subscribed(&state, id, &query.token, true).await
}

async fn set_subscribed(
    state: &AppState,
    id: Uuid,
    token: &str,
    subscribed: bool,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    let (user_id, kind, channel) = store::link_token_subscription(&mut tx, id, token)
        .await?
        .ok_or(ApiError::Unauthenticated)?;
    settings::set_kind(&mut tx, user_id, kind, channel, Some(Some(subscribed))).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Open the unsubscribe page.
///
/// For mail apps that open the unsubscribe address in a browser instead of
/// calling it. Changes nothing, as scanners follow links in emails: the web
/// app's page asks first.
#[utoipa::path(
    get,
    path = "/notifications/{id}/unsubscribe",
    tag = "notifications",
    security(()),
    params(("id" = Uuid, Path, description = "Notification id"), LinkQuery),
    responses(
        (status = 303, description = "To the page in the web app"),
        (status = 404, description = "`not_found`: the server knows no web app (`WEB_URL`)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn open_unsubscribe_page(
    State(state): State<AppState>,
    IdPath(id): IdPath,
    QueryParams(query): QueryParams<LinkQuery>,
) -> Result<Redirect, ApiError> {
    let web = state.web_url.as_deref().ok_or_else(ApiError::not_found)?;
    let mut page = format!("{web}/notifications/{id}/unsubscribe")
        .parse::<reqwest::Url>()
        .map_err(anyhow::Error::from)?;
    page.query_pairs_mut().append_pair("token", &query.token);
    Ok(Redirect::to(page.as_str()))
}
