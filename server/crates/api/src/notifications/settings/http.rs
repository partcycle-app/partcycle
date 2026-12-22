//! The endpoints under `/v1/users/me/notification-settings`.

use axum::{Json, extract::State};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::store::{self, NotificationSettings};
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, JsonBody, Problem},
    fields::nullable,
    notifications::content::{Channel, Kind},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get_settings, update_settings))
}

/// Changes to the notification settings (JSON merge patch). `null` resets a
/// setting to its default.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateNotificationSettings {
    #[serde(default)]
    pub channels: Option<UpdateChannels>,
    #[serde(default)]
    pub kinds: Option<UpdateKinds>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateChannels {
    #[serde(default)]
    pub email: Option<UpdateChannelSetting>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateChannelSetting {
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<bool>)]
    pub enabled: Option<Option<bool>>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateKinds {
    #[serde(default)]
    pub service_due: Option<UpdateKindChannels>,
    #[serde(default)]
    pub part_worn: Option<UpdateKindChannels>,
    #[serde(default)]
    pub activity_conflicts: Option<UpdateKindChannels>,
    #[serde(default)]
    pub import_finished: Option<UpdateKindChannels>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateKindChannels {
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<bool>)]
    pub email: Option<Option<bool>>,
}

/// Get the notification settings of the logged-in user.
#[utoipa::path(
    get,
    path = "/users/me/notification-settings",
    tag = "notification-settings",
    responses((status = 200, description = "The settings", body = NotificationSettings)),
)]
async fn get_settings(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<Json<NotificationSettings>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(store::load(&mut db, auth.user_id).await?))
}

/// Change the notification settings of the logged-in user (JSON merge
/// patch); returns all of them.
#[utoipa::path(
    patch,
    path = "/users/me/notification-settings",
    tag = "notification-settings",
    request_body = UpdateNotificationSettings,
    responses(
        (status = 200, description = "Updated", body = NotificationSettings),
        (status = 422, description = "`invalid_body`, e.g. an unknown channel or kind", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_settings(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<UpdateNotificationSettings>,
) -> Result<Json<NotificationSettings>, ApiError> {
    let mut tx = state.db.begin().await?;
    let user = auth.user_id;
    let channels = req.channels.unwrap_or_default();
    if let Some(email) = channels.email {
        store::set_channel(&mut tx, user, Channel::Email, email.enabled).await?;
    }
    let kinds = req.kinds.unwrap_or_default();
    for (kind, change) in [
        (Kind::ServiceDue, kinds.service_due),
        (Kind::PartWorn, kinds.part_worn),
        (Kind::ActivityConflicts, kinds.activity_conflicts),
        (Kind::ImportFinished, kinds.import_finished),
    ] {
        if let Some(change) = change {
            store::set_kind(&mut tx, user, kind, Channel::Email, change.email).await?;
        }
    }
    let settings = store::load(&mut tx, user).await?;
    tx.commit().await?;
    Ok(Json(settings))
}
