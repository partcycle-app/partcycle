//! Component usage (distance and moving time), computed on read.
//!
//! A component's usage is the sum of all activities of a bike during the time
//! the component hung on that bike, across any number of mount levels
//! (e.g. cassette -> rear wheel -> bike), plus its initial values.

use std::collections::HashMap;

use sqlx::{AssertSqlSafe, PgExecutor};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Usage {
    /// Metres.
    pub distance: i64,
    /// Seconds.
    pub moving_time: i64,
}

/// Walks up the mount tree from each selected component, intersecting mount
/// intervals, and sums the activities of every ancestor (usually the bike)
/// within the resulting interval. The component itself is the first ancestor
/// with an unbounded interval, so bikes are covered by the same query.
///
/// The activities are summed up per interval (`LATERAL`), so only those within
/// it are read, however often a component was moved.
///
/// `$1` selects the components: `WHERE {filter}` is spliced in below.
const USAGE_SQL: &str = r"
WITH RECURSIVE path (component_id, ancestor_id, valid) AS (
    SELECT c.id, c.id, tstzrange(NULL, NULL)
    FROM component c
    WHERE {filter}
  UNION ALL
    SELECT p.component_id, m.parent_id, p.valid * tstzrange(m.mounted_at, m.unmounted_at)
    FROM path p
    JOIN mount m ON m.child_id = p.ancestor_id
    WHERE p.valid && tstzrange(m.mounted_at, m.unmounted_at)
) CYCLE ancestor_id SET is_cycle USING visited
SELECT
    c.id,
    c.initial_distance + COALESCE(SUM(a.distance), 0)::bigint          AS distance,
    c.initial_moving_time + COALESCE(SUM(a.moving_time), 0)::bigint    AS moving_time
FROM component c
JOIN component_type t ON t.key = c.type
LEFT JOIN path p ON p.component_id = c.id AND NOT p.is_cycle
LEFT JOIN LATERAL (
    SELECT SUM(a.distance) AS distance, SUM(a.moving_time) AS moving_time
    FROM activity a
    WHERE a.bike_id = p.ancestor_id
      -- `p.valid @> a.started_at`, written so that it can use the index.
      AND a.started_at >= COALESCE(lower(p.valid), '-infinity')
      AND a.started_at < COALESCE(upper(p.valid), 'infinity')
      AND a.type = ANY (t.counted_activity_types)
) a ON true
WHERE {filter}
GROUP BY c.id
";

fn rows_to_map(rows: Vec<(Uuid, i64, i64)>) -> HashMap<Uuid, Usage> {
    rows.into_iter()
        .map(|(id, distance, moving_time)| {
            (
                id,
                Usage {
                    distance,
                    moving_time,
                },
            )
        })
        .collect()
}

/// Returns `None` if the component does not exist.
pub async fn for_component<'e>(
    db: impl PgExecutor<'e>,
    component_id: Uuid,
) -> sqlx::Result<Option<Usage>> {
    let rows = sqlx::query_as(AssertSqlSafe(USAGE_SQL.replace("{filter}", "c.id = $1")))
        .bind(component_id)
        .fetch_all(db)
        .await?;
    Ok(rows_to_map(rows).remove(&component_id))
}

/// Usage of several components, in one query.
pub async fn for_components<'e>(
    db: impl PgExecutor<'e>,
    component_ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Usage>> {
    let rows = sqlx::query_as(AssertSqlSafe(
        USAGE_SQL.replace("{filter}", "c.id = ANY ($1)"),
    ))
    .bind(component_ids)
    .fetch_all(db)
    .await?;
    Ok(rows_to_map(rows))
}
