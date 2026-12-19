//! The log of a bike: everything that happened on it and on the parts below
//! it, newest first, so a bike's log screen needs one call per page.
//!
//! A part counts for the bike only while it hung below it: a chain that
//! rotates between two bikes shows its waxing in the log of the bike it was
//! on at the time. The intervals come from walking the mount history down
//! from the bike, like usage does upwards (see [`crate::usage`]).
//!
//! Entries are services (with the measurements taken at them), measurements
//! taken on their own, and mount changes. An unmount and a mount in the same
//! slot at the same time (what `replace` records) become one `replaced`
//! entry.

use std::collections::HashMap;

use axum::{Json, extract::State};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, Problem, QueryParams},
    fields::Timestamp,
    pagination::{Page, PageParams, parse_time_id, time_id_key},
    services::{self, Measurement, Service},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get_bike_log))
}

/// A bike or component as named in a log entry.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LogPart {
    pub id: Uuid,
    /// Component type key; `bike` for the bike itself.
    #[schema(example = "chain")]
    pub r#type: String,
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
    /// A part was mounted on the bike or on a part below it.
    Mounted {
        component: LogPart,
        /// The bike or part it was mounted on.
        parent: LogPart,
        #[schema(example = "chain")]
        slot: String,
    },
    /// A part came off the bike or off a part below it.
    Unmounted {
        component: LogPart,
        /// The bike or part it came off.
        parent: LogPart,
        #[schema(example = "chain")]
        slot: String,
    },
    /// A part was swapped for another one in the same place.
    Replaced {
        /// The part now in the slot.
        component: LogPart,
        /// The part that came off.
        replaced: LogPart,
        /// The mount of the part that came off.
        replaced_mount_id: Uuid,
        parent: LogPart,
        #[schema(example = "chain")]
        slot: String,
    },
}

#[derive(sqlx::FromRow)]
struct EventRow {
    kind: String,
    at: OffsetDateTime,
    id: Uuid,
    component_id: Uuid,
    parent_id: Option<Uuid>,
    slot: Option<String>,
    replaced_id: Option<Uuid>,
    replaced_mount_id: Option<Uuid>,
}

/// The bike's events, newest first, after the cursor.
///
/// `tree` holds each part below the bike with the time range it hung there
/// (the intersection of the mount intervals up to the bike; a part that came
/// and went twice appears twice). An event belongs to the bike if it
/// happened within that range of its part: services, measurements and
/// mounts at a time inside `[start, end)`, unmounts at a time inside
/// `(start, end]`, since a part comes off at the end of the range of the
/// part it hung on.
const EVENTS_SQL: &str = "
WITH RECURSIVE sub (component_id, valid) AS (
    SELECT $1::uuid, tstzrange(NULL, NULL)
  UNION ALL
    SELECT m.child_id, s.valid * tstzrange(m.mounted_at, m.unmounted_at)
    FROM sub s
    JOIN mount m ON m.parent_id = s.component_id
    WHERE s.valid && tstzrange(m.mounted_at, m.unmounted_at)
) CYCLE component_id SET is_cycle USING visited,
tree AS (
    SELECT component_id, valid,
           tstzrange(lower(valid), upper(valid), '(]') AS ending
    FROM sub WHERE NOT is_cycle
),
events AS (
    SELECT 'service' AS kind, s.performed_at AS at, s.id, s.component_id,
           NULL::uuid AS parent_id, NULL::text AS slot,
           NULL::uuid AS replaced_id, NULL::uuid AS replaced_mount_id
    FROM service_event s
    JOIN tree t ON t.component_id = s.component_id AND t.valid @> s.performed_at
  UNION ALL
    SELECT 'measurement', ms.measured_at, ms.id, ms.component_id, NULL, NULL, NULL, NULL
    FROM measurement ms
    JOIN tree t ON t.component_id = ms.component_id AND t.valid @> ms.measured_at
    WHERE ms.service_event_id IS NULL
  UNION ALL
    SELECT CASE WHEN o.id IS NULL THEN 'mounted' ELSE 'replaced' END,
           m.mounted_at, m.id, m.child_id, m.parent_id, m.slot, o.child_id, o.id
    FROM mount m
    JOIN tree t ON t.component_id = m.parent_id AND t.valid @> m.mounted_at
    LEFT JOIN mount o
           ON o.parent_id = m.parent_id AND o.slot = m.slot AND o.unmounted_at = m.mounted_at
  UNION ALL
    SELECT 'unmounted', m.unmounted_at, m.id, m.child_id, m.parent_id, m.slot, NULL, NULL
    FROM mount m
    JOIN tree t ON t.component_id = m.parent_id AND t.ending @> m.unmounted_at
    WHERE m.unmounted_at IS NOT NULL
      AND NOT EXISTS (
          SELECT 1 FROM mount n
          WHERE n.parent_id = m.parent_id AND n.slot = m.slot AND n.mounted_at = m.unmounted_at
      )
)
SELECT kind, at, id, component_id, parent_id, slot, replaced_id, replaced_mount_id
FROM events
WHERE $2::timestamptz IS NULL OR (at, id) < ($2, $3::uuid)
ORDER BY at DESC, id DESC
LIMIT $4";

/// Get the log of a bike.
///
/// Services, measurements and mount changes on the bike and on every part
/// while it hung below the bike, newest first. Parts that have since moved
/// to another bike or into stock keep their entries from their time here.
#[utoipa::path(
    get,
    path = "/bikes/{id}/log",
    tag = "bikes",
    params(("id" = Uuid, Path, description = "Bike id"), PageParams),
    responses(
        (status = 200, description = "Log entries, newest first", body = Page<LogEntry>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_bike_log(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<LogEntry>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_time_id(&page)?;
    let mut db = state.db.acquire().await?;

    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM component WHERE id = $1 AND user_id = $2 AND type = 'bike')",
    )
    .bind(id)
    .bind(auth.user_id)
    .fetch_one(&mut *db)
    .await?;
    if !exists {
        return Err(ApiError::not_found());
    }

    let rows: Vec<EventRow> = sqlx::query_as(EVENTS_SQL)
        .bind(id)
        .bind(after.map(|(at, _)| at))
        .bind(after.map(|(_, id)| id))
        .bind(i64::from(limit) + 1)
        .fetch_all(&mut *db)
        .await?;

    let ids_of = |kind: &str| -> Vec<Uuid> {
        rows.iter()
            .filter(|r| r.kind == kind)
            .map(|r| r.id)
            .collect()
    };
    let mut services: HashMap<Uuid, Service> = services::load_many(&mut db, &ids_of("service"))
        .await?
        .into_iter()
        .map(|s| (s.id, s))
        .collect();
    let mut measurements: HashMap<Uuid, Measurement> =
        services::load_measurements(&mut db, &ids_of("measurement"))
            .await?
            .into_iter()
            .map(|m| (m.id, m))
            .collect();

    let mut part_ids: Vec<Uuid> = rows
        .iter()
        .flat_map(|r| [Some(r.component_id), r.parent_id, r.replaced_id])
        .flatten()
        .collect();
    part_ids.sort_unstable();
    part_ids.dedup();
    let parts: HashMap<Uuid, LogPart> = sqlx::query_as::<_, (Uuid, String, String)>(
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
        let event = match row.kind.as_str() {
            "service" => LogEvent::Service {
                component: part(Some(row.component_id))?,
                service: services.remove(&row.id).ok_or_else(missing)?,
            },
            "measurement" => LogEvent::Measurement {
                component: part(Some(row.component_id))?,
                measurement: measurements.remove(&row.id).ok_or_else(missing)?,
            },
            "mounted" => LogEvent::Mounted {
                component: part(Some(row.component_id))?,
                parent: part(row.parent_id)?,
                slot: slot()?,
            },
            "unmounted" => LogEvent::Unmounted {
                component: part(Some(row.component_id))?,
                parent: part(row.parent_id)?,
                slot: slot()?,
            },
            "replaced" => LogEvent::Replaced {
                component: part(Some(row.component_id))?,
                replaced: part(row.replaced_id)?,
                replaced_mount_id: row.replaced_mount_id.ok_or_else(missing)?,
                parent: part(row.parent_id)?,
                slot: slot()?,
            },
            other => return Err(anyhow::anyhow!("unknown log kind {other:?}").into()),
        };
        entries.push(LogEntry {
            id: row.id,
            at: row.at.into(),
            event,
        });
    }
    Ok(Json(Page::new(entries, limit, |e| {
        time_id_key(e.at.0, e.id)
    })))
}
