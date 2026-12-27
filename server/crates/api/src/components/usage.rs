//! Component usage (distance and moving time), computed on read.
//!
//! A component's usage is the sum of all activities of a bike during the time
//! the component hung on that bike, across any number of mount levels
//! (e.g. cassette -> rear wheel -> bike), plus its initial values.

use std::collections::HashMap;

use domain::timestamp::Timestamp;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Usage {
    /// Metres.
    pub distance: i64,
    /// Seconds.
    pub moving_time: i64,
}

/// Sums the activities of each bike a component was on while it was there, as
/// the database function `part_on_bike` says. Bikes are covered by the same
/// query.
///
/// The activities are summed up per interval (`LATERAL`), so only those within
/// it are read, however often a component was moved.
const USAGE_SQL: &str = r"
SELECT
    c.id,
    c.initial_distance + COALESCE(SUM(a.distance), 0)::bigint          AS distance,
    c.initial_moving_time + COALESCE(SUM(a.moving_time), 0)::bigint    AS moving_time
FROM component c
JOIN component_type t ON t.key = c.type
LEFT JOIN part_on_bike($1) p ON p.component_id = c.id
LEFT JOIN LATERAL (
    SELECT SUM(a.distance) AS distance, SUM(a.moving_time) AS moving_time
    FROM activity a
    WHERE a.bike_id = p.bike_id
      -- `p.during @> a.started_at`, written so that it can use the index.
      AND a.started_at >= COALESCE(lower(p.during), '-infinity')
      AND a.started_at < COALESCE(upper(p.during), 'infinity')
      AND a.type = ANY (t.counted_activity_types)
) a ON true
WHERE c.id = ANY ($1)
GROUP BY c.id
";

/// The query for the usage of the components in `ids`, an SQL expression of
/// type `uuid[]`, for use within another one: columns `id`, `distance` and
/// `moving_time`.
pub(crate) fn sql(ids: &str) -> String {
    USAGE_SQL.replace("$1", ids)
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
    Ok(for_components(db, &[component_id])
        .await?
        .remove(&component_id))
}

/// Usage of several components, in one query.
pub async fn for_components<'e>(
    db: impl PgExecutor<'e>,
    component_ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, Usage>> {
    let rows = sqlx::query_as(USAGE_SQL)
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
/// order of `spans`.
pub async fn within<'e>(
    db: impl PgExecutor<'e>,
    spans: &[Span],
    until: OffsetDateTime,
) -> sqlx::Result<Vec<Usage>> {
    let ids: Vec<Uuid> = spans.iter().map(|s| s.component_id).collect();
    let from: Vec<Option<OffsetDateTime>> = spans.iter().map(|s| s.from).collect();
    let rows: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT CASE WHEN s.since IS NULL THEN c.initial_distance ELSE 0 END
                    + COALESCE(SUM(a.distance), 0)::bigint,
                CASE WHEN s.since IS NULL THEN c.initial_moving_time ELSE 0 END
                    + COALESCE(SUM(a.moving_time), 0)::bigint
         FROM unnest($1::uuid[], $2::timestamptz[])
             WITH ORDINALITY AS s (component_id, since, nr)
         JOIN component c ON c.id = s.component_id
         JOIN component_type t ON t.key = c.type
         LEFT JOIN part_on_bike($1) p ON p.component_id = s.component_id
         LEFT JOIN LATERAL (
             SELECT SUM(a.distance) AS distance, SUM(a.moving_time) AS moving_time
             FROM activity a
             WHERE a.bike_id = p.bike_id
               -- Both skip the bounds that are NULL.
               AND a.started_at >= GREATEST(lower(p.during), s.since, '-infinity')
               AND a.started_at < LEAST(upper(p.during), $3)
               AND a.type = ANY (t.counted_activity_types)
         ) a ON true
         GROUP BY s.nr, s.since, c.id
         ORDER BY s.nr",
    )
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

/// The usage of a component at one moment of its history.
#[derive(Debug, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct UsagePoint {
    pub at: Timestamp,
    /// By the activities that started before `at`, with the initial values.
    pub usage: Usage,
}

/// A time a component was on a bike, without a break.
#[derive(Debug, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct TimeOnBike {
    pub bike_id: Uuid,
    /// `null` for a bike itself, which is always on itself.
    pub from: Option<Timestamp>,
    /// `null` while it is still there.
    pub until: Option<Timestamp>,
}

/// The bikes a component was on, through whatever it hung on. Oldest first.
pub async fn times_on_bikes<'e>(
    db: impl PgExecutor<'e>,
    component_id: Uuid,
) -> sqlx::Result<Vec<TimeOnBike>> {
    // Mounts that follow each other on the same bike are one time.
    let rows: Vec<(Uuid, Option<OffsetDateTime>, Option<OffsetDateTime>)> = sqlx::query_as(
        "SELECT bike_id, lower(during), upper(during)
         FROM (SELECT bike_id, unnest(range_agg(during)) AS during
               FROM part_on_bike(ARRAY[$1]) GROUP BY bike_id) t
         ORDER BY during",
    )
    .bind(component_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(bike_id, from, until)| TimeOnBike {
            bike_id,
            from: from.map(Timestamp),
            until: until.map(Timestamp),
        })
        .collect())
}

/// The usage of a component at each moment something happened to it: a service, a
/// measurement, the start or end of a mount or of its time on a bike. Oldest first,
/// each moment once.
pub async fn history<'e>(
    db: impl PgExecutor<'e>,
    component_id: Uuid,
) -> sqlx::Result<Vec<UsagePoint>> {
    // One pass over moments and activities in order, with running sums. At the same time
    // the moment comes first: mounts are half-open, a ride then counts for what follows.
    let rows: Vec<(OffsetDateTime, i64, i64)> = sqlx::query_as(
        "WITH on_bike AS (
             SELECT bike_id, during FROM part_on_bike(ARRAY[$1])
         ), entry (at, is_ride, distance, moving_time) AS (
             SELECT at, false, 0, 0 FROM (
                 SELECT performed_at FROM service_event WHERE component_id = $1
                 UNION SELECT measured_at FROM measurement WHERE component_id = $1
                 UNION SELECT mounted_at FROM mount WHERE child_id = $1
                 UNION SELECT unmounted_at FROM mount
                       WHERE child_id = $1 AND unmounted_at IS NOT NULL
                 UNION SELECT lower(during) FROM on_bike WHERE NOT lower_inf(during)
                 UNION SELECT upper(during) FROM on_bike WHERE NOT upper_inf(during)
             ) m (at)
             UNION ALL
             SELECT a.started_at, true, a.distance, a.moving_time
             FROM component c
             JOIN component_type t ON t.key = c.type
             CROSS JOIN on_bike p
             JOIN activity a ON a.bike_id = p.bike_id
                 AND a.started_at >= COALESCE(lower(p.during), '-infinity')
                 AND a.started_at < COALESCE(upper(p.during), 'infinity')
                 AND a.type = ANY (t.counted_activity_types)
             WHERE c.id = $1
         ), total AS (
             SELECT at, is_ride,
                    SUM(distance) OVER so_far AS distance,
                    SUM(moving_time) OVER so_far AS moving_time
             FROM entry
             WINDOW so_far AS (ORDER BY at, is_ride ROWS UNBOUNDED PRECEDING)
         )
         SELECT t.at, c.initial_distance + t.distance::bigint,
                c.initial_moving_time + t.moving_time::bigint
         FROM total t CROSS JOIN component c
         WHERE NOT t.is_ride AND c.id = $1
         ORDER BY t.at",
    )
    .bind(component_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(at, distance, moving_time)| UsagePoint {
            at: at.into(),
            usage: Usage {
                distance,
                moving_time,
            },
        })
        .collect())
}
