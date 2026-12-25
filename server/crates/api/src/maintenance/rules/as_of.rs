//! Service rules as they stood at some time in the past.

use domain::{
    rule::{Cycle, Deferred, Intervals, RuleStatus},
    service::ServiceKind,
};
use sqlx::{AssertSqlSafe, PgConnection};
use time::OffsetDateTime;
use uuid::Uuid;

use super::store::CYCLE_SQL;
use crate::components::usage::Usage;

/// A rule with the cycle it was in at that time.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct RuleAsOf {
    pub id: Uuid,
    pub component_id: Uuid,
    pub kind: ServiceKind,
    /// The intervals are today's, earlier ones are not kept.
    pub interval_distance: Option<i64>,
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    pub counted_from: OffsetDateTime,
    /// Counts all the part had ridden, see `store::RuleRow`.
    pub whole_life: bool,
    last_service_id: Option<Uuid>,
    deferred_count: i64,
    deferred_distance: i64,
    deferred_moving_time: i64,
    deferred_days: i64,
    /// The service that ended the cycle later, and when.
    pub reset_by: Option<Uuid>,
    pub reset_at: Option<OffsetDateTime>,
}

impl RuleAsOf {
    /// The state at `at` with `usage` since `counted_from`.
    pub fn status(&self, usage: Usage, at: OffsetDateTime) -> RuleStatus {
        Intervals {
            distance: self.interval_distance,
            moving_time: self.interval_moving_time,
            days: self.interval_days,
        }
        .status(
            &Cycle {
                counted_from: self.counted_from,
                last_service_id: self.last_service_id,
                distance: usage.distance,
                moving_time: usage.moving_time,
                deferred: Deferred {
                    count: self.deferred_count,
                    distance: self.deferred_distance,
                    moving_time: self.deferred_moving_time,
                    days: self.deferred_days,
                },
            },
            at,
        )
    }
}

/// The rules of `component_ids` that count distance or moving time and had
/// started by `at`, with the latest service and the deferrals up to then.
pub(crate) async fn load(
    db: &mut PgConnection,
    component_ids: &[Uuid],
    at: OffsetDateTime,
) -> sqlx::Result<Vec<RuleAsOf>> {
    let sql = format!(
        "SELECT r.id, r.component_id, r.kind, r.interval_distance, r.interval_moving_time,
                r.interval_days, cycle.counted_from, cycle.whole_life,
                ls.id AS last_service_id,
                df.deferred_count, df.deferred_distance, df.deferred_moving_time,
                df.deferred_days, ns.id AS reset_by, ns.performed_at AS reset_at
         FROM service_rule r
         JOIN component c ON c.id = r.component_id
         LEFT JOIN LATERAL (
             SELECT e.id, e.performed_at FROM service_event e
             WHERE e.component_id = r.component_id AND e.kind = r.kind AND e.performed_at <= $2
             ORDER BY e.performed_at DESC, e.id DESC
             LIMIT 1
         ) ls ON true
         LEFT JOIN LATERAL (
             SELECT e.id, e.performed_at FROM service_event e
             WHERE e.component_id = r.component_id AND e.kind = r.kind AND e.performed_at > $2
             ORDER BY e.performed_at, e.id
             LIMIT 1
         ) ns ON true
         {CYCLE_SQL}
         CROSS JOIN LATERAL (
             SELECT count(*)                                       AS deferred_count,
                    COALESCE(SUM(d.extend_distance), 0)::bigint    AS deferred_distance,
                    COALESCE(SUM(d.extend_moving_time), 0)::bigint AS deferred_moving_time,
                    COALESCE(SUM(d.extend_days), 0)::bigint        AS deferred_days
             FROM service_rule_deferral d
             WHERE d.component_id = r.component_id AND d.kind = r.kind
               AND d.inspected_at BETWEEN cycle.counted_from AND $2
         ) df
         WHERE r.component_id = ANY ($1)
           AND num_nonnulls(r.interval_distance, r.interval_moving_time) > 0
           AND cycle.counted_from <= $2
         ORDER BY r.id"
    );
    sqlx::query_as(AssertSqlSafe(sql))
        .bind(component_ids)
        .bind(at)
        .fetch_all(db)
        .await
}
