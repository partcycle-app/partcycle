//! Component usage (distance and moving time), computed on read.
//!
//! A component's usage is the sum of all activities of a bike during the time
//! the component hung on that bike, across any number of mount levels
//! (e.g. cassette -> rear wheel -> bike), plus its initial values.

use std::collections::HashMap;

use sqlx::{AssertSqlSafe, PgExecutor};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Usage {
    /// Metres.
    pub distance: i64,
    /// Seconds.
    pub moving_time: i64,
}

/// The step up of a recursive `path (key, ancestor_id, valid, before_parent)`:
/// the parents of each ancestor and when the part hung on them.
///
/// A part mounted with `before_parent` was on the bike before the one it hangs
/// on. So on the way up, the first mount of that one (and of those above it)
/// has no beginning: what is left is the time the part itself was there.
/// `{key}` is the name of the first column.
pub(crate) const STEP_UP_SQL: &str = r"
    SELECT p.{key}, m.parent_id, p.valid * hung.valid, p.before_parent OR m.before_parent
    FROM path p
    JOIN mount m ON m.child_id = p.ancestor_id
    CROSS JOIN LATERAL (
        SELECT tstzrange(
            CASE WHEN NOT p.before_parent OR EXISTS (
                SELECT 1 FROM mount e
                WHERE e.child_id = m.child_id AND e.mounted_at < m.mounted_at
            ) THEN m.mounted_at END,
            m.unmounted_at) AS valid
    ) hung
    WHERE p.valid && hung.valid
";

/// Walks up the mount tree from each selected component, intersecting mount
/// intervals, and sums the activities of every ancestor (usually the bike)
/// within the resulting interval. The component itself is the first ancestor
/// with an unbounded interval, so bikes are covered by the same query.
///
/// The activities are summed up per interval (`LATERAL`), so only those within
/// it are read, however often a component was moved.
///
/// `$1` selects the components: `WHERE {filter}` is spliced in below, and
/// [`STEP_UP_SQL`] as `{step_up}`.
const USAGE_SQL: &str = r"
WITH RECURSIVE path (component_id, ancestor_id, valid, before_parent) AS (
    SELECT c.id, c.id, tstzrange(NULL, NULL), false
    FROM component c
    WHERE {filter}
  UNION ALL
    {step_up}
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

fn usage_sql(filter: &str) -> AssertSqlSafe<String> {
    AssertSqlSafe(
        USAGE_SQL
            .replace("{step_up}", &STEP_UP_SQL.replace("{key}", "component_id"))
            .replace("{filter}", filter),
    )
}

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
    let rows = sqlx::query_as(usage_sql("c.id = $1"))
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
    let rows = sqlx::query_as(usage_sql("c.id = ANY ($1)"))
        .bind(component_ids)
        .fetch_all(db)
        .await?;
    Ok(rows_to_map(rows))
}

/// A component and the time its usage counts from.
#[derive(Debug, Clone, Copy)]
pub struct Span {
    pub component_id: Uuid,
    /// `None`: since ever, with the component's initial values.
    pub from: Option<OffsetDateTime>,
}

/// Usage of each span by the activities that started before `until`, in the
/// order of `spans`. The path walk is the one of `USAGE_SQL`, bounded by
/// the span.
pub async fn within<'e>(
    db: impl PgExecutor<'e>,
    spans: &[Span],
    until: OffsetDateTime,
) -> sqlx::Result<Vec<Usage>> {
    let ids: Vec<Uuid> = spans.iter().map(|s| s.component_id).collect();
    let from: Vec<Option<OffsetDateTime>> = spans.iter().map(|s| s.from).collect();
    let sql = "WITH RECURSIVE span AS (
             SELECT * FROM unnest($1::uuid[], $2::timestamptz[])
                 WITH ORDINALITY AS s (component_id, since, nr)
         ),
         path (nr, ancestor_id, valid, before_parent) AS (
             SELECT s.nr, s.component_id, tstzrange(s.since, $3), false FROM span s
             -- An empty range has no bounds, it would count everything.
             WHERE s.since IS NULL OR s.since < $3
           UNION ALL
             {step_up}
         ) CYCLE ancestor_id SET is_cycle USING visited
         SELECT CASE WHEN s.since IS NULL THEN c.initial_distance ELSE 0 END
                    + COALESCE(SUM(a.distance), 0)::bigint,
                CASE WHEN s.since IS NULL THEN c.initial_moving_time ELSE 0 END
                    + COALESCE(SUM(a.moving_time), 0)::bigint
         FROM span s
         JOIN component c ON c.id = s.component_id
         JOIN component_type t ON t.key = c.type
         LEFT JOIN path p ON p.nr = s.nr AND NOT p.is_cycle
         LEFT JOIN LATERAL (
             SELECT SUM(a.distance) AS distance, SUM(a.moving_time) AS moving_time
             FROM activity a
             WHERE a.bike_id = p.ancestor_id
               -- `p.valid @> a.started_at`, written so that it can use the index.
               AND a.started_at >= COALESCE(lower(p.valid), '-infinity')
               AND a.started_at < upper(p.valid)
               AND a.type = ANY (t.counted_activity_types)
         ) a ON true
         GROUP BY s.nr, s.since, c.id
         ORDER BY s.nr"
        .replace("{step_up}", &STEP_UP_SQL.replace("{key}", "nr"));
    let rows: Vec<(i64, i64)> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(&ids)
        .bind(&from)
        .bind(until)
        .fetch_all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(distance, moving_time)| Usage {
            distance,
            moving_time,
        })
        .collect())
}
