//! Which channels a user gets notifications on: a switch per channel (e.g.
//! no email at all) and one per kind and channel (e.g. no `service_due`
//! emails). A notification goes out on a channel only if both are on.
//!
//! Channels are on by default; each kind has its own default
//! ([`Kind::on_by_default`]: on for things to act on, off for mere news).
//! Only changes are stored, so a new kind or channel starts at its default
//! for everyone. A setting set to `null` goes back to the default.

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, JsonBody, Problem},
    fields::nullable,
    notifications::{Channel, Kind},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get_settings, update_settings))
}

/// The user's notification settings.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct NotificationSettings {
    /// Each channel as a whole.
    pub channels: Channels,
    /// Each kind of notification per channel. Applies only while the
    /// channel itself is enabled; clients show it as off otherwise.
    pub kinds: Kinds,
}

/// One entry per channel.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Channels {
    pub email: ChannelSetting,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ChannelSetting {
    /// Whether notifications go out on this channel at all.
    pub enabled: bool,
}

/// One entry per kind of notification.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Kinds {
    /// Service rules that became due. Default: on.
    pub service_due: KindChannels,
    /// A measurement shows a part is worn out (e.g. brake pads at 0.5 mm).
    /// Default: on.
    pub part_worn: KindChannels,
    /// Imported rides that overlap others and wait to be resolved. Default: on.
    pub activity_conflicts: KindChannels,
    /// A long-running import, such as a Strava export, finished. Default: off.
    pub import_finished: KindChannels,
}

/// Whether a kind goes out on each channel.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct KindChannels {
    pub email: bool,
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
    Ok(Json(load(&mut db, auth.user_id).await?))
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
        set_channel(&mut tx, user, Channel::Email, email.enabled).await?;
    }
    let kinds = req.kinds.unwrap_or_default();
    for (kind, change) in [
        (Kind::ServiceDue, kinds.service_due),
        (Kind::PartWorn, kinds.part_worn),
        (Kind::ActivityConflicts, kinds.activity_conflicts),
        (Kind::ImportFinished, kinds.import_finished),
    ] {
        if let Some(change) = change {
            set_kind(&mut tx, user, kind, Channel::Email, change.email).await?;
        }
    }
    let settings = load(&mut tx, user).await?;
    tx.commit().await?;
    Ok(Json(settings))
}

/// Stores a channel switch: `Some(Some(_))` sets it, `Some(None)` resets it
/// to the default, `None` leaves it.
async fn set_channel(
    db: &mut PgConnection,
    user_id: Uuid,
    channel: Channel,
    enabled: Option<Option<bool>>,
) -> sqlx::Result<()> {
    match enabled {
        None => {}
        Some(None) => {
            sqlx::query(
                "DELETE FROM notification_channel_setting WHERE user_id = $1 AND channel = $2",
            )
            .bind(user_id)
            .bind(channel.as_str())
            .execute(db)
            .await?;
        }
        Some(Some(enabled)) => {
            sqlx::query(
                "INSERT INTO notification_channel_setting (user_id, channel, enabled)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (user_id, channel) DO UPDATE SET enabled = excluded.enabled",
            )
            .bind(user_id)
            .bind(channel.as_str())
            .bind(enabled)
            .execute(db)
            .await?;
        }
    }
    Ok(())
}

/// Stores a kind switch on one channel, like [`set_channel`].
async fn set_kind(
    db: &mut PgConnection,
    user_id: Uuid,
    kind: Kind,
    channel: Channel,
    enabled: Option<Option<bool>>,
) -> sqlx::Result<()> {
    match enabled {
        None => {}
        Some(None) => {
            sqlx::query(
                "DELETE FROM notification_kind_setting
                 WHERE user_id = $1 AND kind = $2 AND channel = $3",
            )
            .bind(user_id)
            .bind(kind.as_str())
            .bind(channel.as_str())
            .execute(db)
            .await?;
        }
        Some(Some(enabled)) => {
            sqlx::query(
                "INSERT INTO notification_kind_setting (user_id, kind, channel, enabled)
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (user_id, kind, channel) DO UPDATE SET enabled = excluded.enabled",
            )
            .bind(user_id)
            .bind(kind.as_str())
            .bind(channel.as_str())
            .bind(enabled)
            .execute(db)
            .await?;
        }
    }
    Ok(())
}

/// The stored settings of a user, with defaults filled in.
async fn load(db: &mut PgConnection, user_id: Uuid) -> sqlx::Result<NotificationSettings> {
    let channels: Vec<(String, bool)> = sqlx::query_as(
        "SELECT channel, enabled FROM notification_channel_setting WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let kinds: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT kind, channel, enabled FROM notification_kind_setting WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let channel_on = |channel: Channel| {
        channels
            .iter()
            .find(|(c, _)| c == channel.as_str())
            .is_none_or(|&(_, enabled)| enabled)
    };
    let kind_on = |kind: Kind, channel: Channel| {
        kinds
            .iter()
            .find(|(k, c, _)| k == kind.as_str() && c == channel.as_str())
            .map_or(kind.on_by_default(), |&(_, _, enabled)| enabled)
    };
    let kind = |kind: Kind| KindChannels {
        email: kind_on(kind, Channel::Email),
    };
    Ok(NotificationSettings {
        channels: Channels {
            email: ChannelSetting {
                enabled: channel_on(Channel::Email),
            },
        },
        kinds: Kinds {
            service_due: kind(Kind::ServiceDue),
            part_worn: kind(Kind::PartWorn),
            activity_conflicts: kind(Kind::ActivityConflicts),
            import_finished: kind(Kind::ImportFinished),
        },
    })
}
