//! Component usage (distance and moving time), computed on read.
//!
//! A component's usage is the sum of all activities of a bike during the time
//! the component hung on that bike, across any number of mount levels
//! (e.g. cassette -> wheelset -> bike), plus its initial values.

use sqlx::PgExecutor;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Usage {
    /// Metres.
    pub distance: i64,
    /// Seconds.
    pub moving_time: i64,
}

/// Walks up the mount tree from the component, intersecting mount intervals,
/// and sums the activities of every ancestor (usually the bike) within the
/// resulting interval. The component itself is the first ancestor with an
/// unbounded interval, so bikes are covered by the same query.
const USAGE_SQL: &str = r#"
WITH RECURSIVE path (ancestor_id, valid) AS (
    SELECT c.id, tstzrange(NULL, NULL)
    FROM component c
    WHERE c.id = $1
  UNION ALL
    SELECT m.parent_id, p.valid * tstzrange(m.mounted_at, m.unmounted_at)
    FROM path p
    JOIN mount m ON m.child_id = p.ancestor_id
    WHERE p.valid && tstzrange(m.mounted_at, m.unmounted_at)
) CYCLE ancestor_id SET is_cycle USING visited
SELECT
    c.initial_distance + COALESCE(SUM(a.distance), 0)::bigint          AS distance,
    c.initial_hours::bigint * 3600 + COALESCE(SUM(a.moving_time), 0)   AS moving_time
FROM component c
JOIN component_type t ON t.key = c.type
LEFT JOIN path p ON NOT p.is_cycle
LEFT JOIN activity a
       ON a.bike_id = p.ancestor_id
      AND p.valid @> a.started_at
      AND a.type = ANY (t.counted_activity_types)
WHERE c.id = $1
GROUP BY c.id
"#;

/// Returns `None` if the component does not exist.
pub async fn for_component<'e>(
    db: impl PgExecutor<'e>,
    component_id: Uuid,
) -> sqlx::Result<Option<Usage>> {
    let row: Option<(i64, i64)> = sqlx::query_as(USAGE_SQL)
        .bind(component_id)
        .fetch_optional(db)
        .await?;

    Ok(row.map(|(distance, moving_time)| Usage {
        distance,
        moving_time,
    }))
}
