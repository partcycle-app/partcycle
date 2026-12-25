//! The stored switches, with defaults filled in.

use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::notifications::content::{Channel, Kind};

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

/// Stores a channel switch: `Some(Some(_))` sets it, `Some(None)` resets it
/// to the default, `None` leaves it.
pub(super) async fn set_channel(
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
            .bind(channel)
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
            .bind(channel)
            .bind(enabled)
            .execute(db)
            .await?;
        }
    }
    Ok(())
}

/// Stores a kind switch on one channel, like [`set_channel`].
pub(in crate::notifications) async fn set_kind(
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
            .bind(kind)
            .bind(channel)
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
            .bind(kind)
            .bind(channel)
            .bind(enabled)
            .execute(db)
            .await?;
        }
    }
    Ok(())
}

/// The stored settings of a user, with defaults filled in.
pub(super) async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
) -> sqlx::Result<NotificationSettings> {
    let channels: Vec<(Channel, bool)> = sqlx::query_as(
        "SELECT channel, enabled FROM notification_channel_setting WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let kinds: Vec<(Kind, Channel, bool)> = sqlx::query_as(
        "SELECT kind, channel, enabled FROM notification_kind_setting WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let channel_on = |channel: Channel| {
        channels
            .iter()
            .find(|(c, _)| *c == channel)
            .is_none_or(|&(_, enabled)| enabled)
    };
    let kind_on = |kind: Kind, channel: Channel| {
        kinds
            .iter()
            .find(|(k, c, _)| *k == kind && *c == channel)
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

/// Whether `user_id` wants notifications of `kind` on `channel`: the channel
/// and the kind on it must both be on. Channels are on unless the user
/// turned them off; kinds start at [`Kind::on_by_default`].
/// Delivering checks the same in its own query.
pub async fn wanted(
    db: &mut PgConnection,
    user_id: Uuid,
    kind: Kind,
    channel: Channel,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT coalesce((SELECT enabled FROM notification_channel_setting
                          WHERE user_id = $1 AND channel = $3), true)
            AND coalesce((SELECT enabled FROM notification_kind_setting
                          WHERE user_id = $1 AND kind = $2 AND channel = $3), $4)",
    )
    .bind(user_id)
    .bind(kind)
    .bind(channel)
    .bind(kind.on_by_default())
    .fetch_one(db)
    .await
}
