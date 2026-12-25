//! The log of a bike: the history of the bike and of every part mounted on
//! it now, newest first, so a bike's log screen needs one call per page.
//!
//! The history belongs to the parts and travels with them: a chain that
//! moves from the gravel bike to the MTB brings its waxing along, and its
//! entries leave the gravel bike's log. Each entry names the bike the part
//! was on at the time, so clients can mark entries from another bike. Where
//! a part took another's slot (what `replace` records), its mount entry is
//! `replaced` and names the old part, so its history stays one tap away.
//!
//! Computed from services, measurements and mounts on every read; nothing
//! is stored twice.

use std::collections::HashMap;

use domain::{part::ComponentType, timestamp::Timestamp};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::ApiError,
    maintenance::{
        measurements::store::{self as measurements, Measurement},
        services::store::{self as services, Service},
    },
};

/// A bike or component as named in a log entry.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LogPart {
    pub id: Uuid,
    /// `bike` for the bike itself.
    pub r#type: ComponentType,
    #[schema(example = "Chain A")]
    pub name: String,
}

/// One entry in a bike's log.
#[derive(Debug, Serialize, ToSchema)]
pub struct LogEntry {
    /// Id of the service, measurement or mount (for `replaced`, the mount of
    /// the new part). Unique within the log together with `at`.
    pub id: Uuid,
    pub at: Timestamp,
    /// The bike the part was on at the time (for mount changes: the bike
    /// of the parent); `null` if it was in stock. Differs from the bike
    /// asked for when a part brought its history from another bike.
    pub bike: Option<LogPart>,
    #[serde(flatten)]
    pub event: LogEvent,
}

/// What happened, by `kind`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LogEvent {
    /// Maintenance on the bike or a part, with the measurements taken at it.
    Service {
        /// The serviced bike or part.
        component: LogPart,
        service: Service,
    },
    /// A measurement taken on its own, not at a service.
    Measurement {
        component: LogPart,
        measurement: Measurement,
    },
    /// The part was mounted on a bike or another part.
    Mounted {
        component: LogPart,
        /// The bike or part it was mounted on.
        parent: LogPart,
        #[schema(example = "chain")]
        slot: String,
    },
    /// The part came off a bike or another part.
    Unmounted {
        component: LogPart,
        /// The bike or part it came off.
        parent: LogPart,
        #[schema(example = "chain")]
        slot: String,
    },
    /// The part was mounted in place of another one, at the same moment
    /// (what `replace` records).
    Replaced {
        /// The part now in the slot.
        component: LogPart,
        /// The part that came off; its history is no longer in this log.
        replaced: LogPart,
        /// The mount of the part that came off.
        replaced_mount_id: Uuid,
        parent: LogPart,
        #[schema(example = "chain")]
        slot: String,
    },
}

/// The kind of a row of [`EVENTS_SQL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
enum EventKind {
    Service,
    Measurement,
    Mounted,
    Unmounted,
    Replaced,
}

#[derive(sqlx::FromRow)]
struct EventRow {
    kind: EventKind,
    at: OffsetDateTime,
    id: Uuid,
    component_id: Uuid,
    parent_id: Option<Uuid>,
    slot: Option<String>,
    replaced_id: Option<Uuid>,
    replaced_mount_id: Option<Uuid>,
    bike_id: Option<Uuid>,
}

/// The bike's events, newest first, after the cursor.
///
/// `tree` is the bike and every part mounted below it now. Their whole
/// history counts, wherever it happened. For each entry on the page, `up`
/// walks the mounts that were open at that moment from the part (or, for
/// mount changes, from the parent) to the bike it hung on then; for an
/// unmount, the moment just before it. A part mounted with `before_parent`
/// was on that bike before the one it hangs on, see `components::usage`. Nothing is stored twice: the log is
/// computed from services, measurements and mounts on every read.
const EVENTS_SQL: &str = "
WITH RECURSIVE tree (component_id) AS (
    SELECT $1::uuid
  UNION
    SELECT m.child_id FROM mount m
    JOIN tree t ON m.parent_id = t.component_id
    WHERE m.unmounted_at IS NULL
),
events AS (
    SELECT 'service' AS kind, s.performed_at AS at, s.id, s.component_id,
           NULL::uuid AS parent_id, NULL::text AS slot,
           NULL::uuid AS replaced_id, NULL::uuid AS replaced_mount_id,
           s.component_id AS anchor, false AS ending, false AS before_parent
    FROM service_event s JOIN tree t ON t.component_id = s.component_id
  UNION ALL
    SELECT 'measurement', ms.measured_at, ms.id, ms.component_id, NULL, NULL, NULL, NULL,
           ms.component_id, false, false
    FROM measurement ms JOIN tree t ON t.component_id = ms.component_id
    WHERE ms.service_event_id IS NULL
  UNION ALL
    SELECT CASE WHEN o.id IS NULL THEN 'mounted' ELSE 'replaced' END,
           m.mounted_at, m.id, m.child_id, m.parent_id, m.slot, o.child_id, o.id,
           m.parent_id, false, m.before_parent
    FROM mount m
    JOIN tree t ON t.component_id = m.child_id
    LEFT JOIN mount o
           ON o.parent_id = m.parent_id AND o.slot = m.slot AND o.unmounted_at = m.mounted_at
  UNION ALL
    SELECT 'unmounted', m.unmounted_at, m.id, m.child_id, m.parent_id, m.slot, NULL, NULL,
           m.parent_id, true, m.before_parent
    FROM mount m
    JOIN tree t ON t.component_id = m.child_id
    WHERE m.unmounted_at IS NOT NULL
),
page AS (
    SELECT * FROM events
    WHERE $2::timestamptz IS NULL OR (at, id) < ($2, $3::uuid)
    ORDER BY at DESC, id DESC
    LIMIT $4
)
SELECT p.kind, p.at, p.id, p.component_id, p.parent_id, p.slot, p.replaced_id,
       p.replaced_mount_id, b.bike_id
FROM page p
LEFT JOIN LATERAL (
    WITH RECURSIVE up (id, before_parent, depth) AS (
        SELECT p.anchor, p.before_parent, 0
      UNION ALL
        SELECT m.parent_id, up.before_parent OR m.before_parent, up.depth + 1
        FROM up
        JOIN mount m ON m.child_id = up.id
        WHERE up.depth < 32
          AND (CASE WHEN p.ending
                    THEN tstzrange(m.mounted_at, m.unmounted_at, '(]') @> p.at
                    ELSE tstzrange(m.mounted_at, m.unmounted_at) @> p.at END
               OR (up.before_parent AND m.mounted_at >= p.at AND NOT EXISTS (
                   SELECT 1 FROM mount e
                   WHERE e.child_id = m.child_id AND e.mounted_at < m.mounted_at)))
    )
    SELECT c.id AS bike_id FROM up JOIN component c ON c.id = up.id
    WHERE c.type = 'bike'
    LIMIT 1
) b ON true
ORDER BY p.at DESC, p.id DESC";

/// The log of the user's bike `id`: the entries after `after` (time and
/// id), at most `limit`.
pub async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    after: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> Result<Vec<LogEntry>, ApiError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM component WHERE id = $1 AND user_id = $2 AND type = 'bike')",
    )
    .bind(id)
    .bind(user_id)
    .fetch_one(&mut *db)
    .await?;
    if !exists {
        return Err(ApiError::not_found());
    }

    let rows: Vec<EventRow> = sqlx::query_as(EVENTS_SQL)
        .bind(id)
        .bind(after.map(|(at, _)| at))
        .bind(after.map(|(_, id)| id))
        .bind(limit)
        .fetch_all(&mut *db)
        .await?;

    let ids_of = |kind: EventKind| -> Vec<Uuid> {
        rows.iter()
            .filter(|r| r.kind == kind)
            .map(|r| r.id)
            .collect()
    };
    let mut services: HashMap<Uuid, Service> =
        services::load_many(&mut *db, &ids_of(EventKind::Service))
            .await?
            .into_iter()
            .map(|s| (s.id, s))
            .collect();
    let mut measured: HashMap<Uuid, Measurement> =
        measurements::load_many(&mut *db, &ids_of(EventKind::Measurement))
            .await?
            .into_iter()
            .map(|m| (m.id, m))
            .collect();

    let mut part_ids: Vec<Uuid> = rows
        .iter()
        .flat_map(|r| [Some(r.component_id), r.parent_id, r.replaced_id, r.bike_id])
        .flatten()
        .collect();
    part_ids.sort_unstable();
    part_ids.dedup();
    let parts: HashMap<Uuid, LogPart> = sqlx::query_as::<_, (Uuid, ComponentType, String)>(
        "SELECT id, type, name FROM component WHERE id = ANY ($1)",
    )
    .bind(&part_ids)
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .map(|(id, r#type, name)| (id, LogPart { id, r#type, name }))
    .collect();
    let part = |id: Option<Uuid>| -> Result<LogPart, ApiError> {
        id.and_then(|id| parts.get(&id).cloned())
            .ok_or_else(|| anyhow::anyhow!("log entry names a missing component").into())
    };

    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let slot = || {
            row.slot
                .clone()
                .ok_or_else(|| ApiError::from(anyhow::anyhow!("mount without slot")))
        };
        let missing = || ApiError::from(anyhow::anyhow!("log entry {} vanished", row.id));
        let event = match row.kind {
            EventKind::Service => LogEvent::Service {
                component: part(Some(row.component_id))?,
                service: services.remove(&row.id).ok_or_else(missing)?,
            },
            EventKind::Measurement => LogEvent::Measurement {
                component: part(Some(row.component_id))?,
                measurement: measured.remove(&row.id).ok_or_else(missing)?,
            },
            EventKind::Mounted => LogEvent::Mounted {
                component: part(Some(row.component_id))?,
                parent: part(row.parent_id)?,
                slot: slot()?,
            },
            EventKind::Unmounted => LogEvent::Unmounted {
                component: part(Some(row.component_id))?,
                parent: part(row.parent_id)?,
                slot: slot()?,
            },
            EventKind::Replaced => LogEvent::Replaced {
                component: part(Some(row.component_id))?,
                replaced: part(row.replaced_id)?,
                replaced_mount_id: row.replaced_mount_id.ok_or_else(missing)?,
                parent: part(row.parent_id)?,
                slot: slot()?,
            },
        };
        entries.push(LogEntry {
            id: row.id,
            at: row.at.into(),
            bike: row.bike_id.map(|b| part(Some(b))).transpose()?,
            event,
        });
    }
    Ok(entries)
}
