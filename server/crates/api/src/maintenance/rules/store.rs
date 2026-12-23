//! Loading and changing service rules in the database.

use domain::{
    measurement::MeasurementKind,
    part::{ComponentType, PartKind},
    rule::{Cycle, DeferralPolicy, Deferred, Interval, Intervals, RuleStatus},
    service::ServiceKind,
    timestamp::Timestamp,
};
use serde::Serialize;
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor, postgres::PgDatabaseError};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::templates;
use crate::{components::store::part_kind, error::ApiError};

/// A recurring maintenance task with its current state.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ServiceRule {
    pub id: Uuid,
    /// The bike or component it applies to.
    pub component_id: Uuid,
    /// The service kind that resets it.
    pub kind: ServiceKind,
    /// Metres.
    #[schema(example = 500_000)]
    pub interval_distance: Option<i64>,
    /// Seconds.
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    /// Send a reminder when it is due.
    pub notify: bool,
    /// Counting starts here until the first service of this kind.
    pub starts_at: Timestamp,
    pub created_at: Timestamp,
    /// Whether the user may push the due point back after checking the part
    /// (`POST /v1/service-rules/{id}/deferrals`).
    pub deferral: DeferralPolicy,
    /// The measurement that tells whether the part is still fine. With
    /// `deferral` `measure_instead` it replaces a deferral; with `allowed`
    /// (brake pads) the part can also be judged by eye, so measuring is
    /// offered next to "checked, still fine".
    pub measured_by: Option<MeasurementKind>,
    /// The unit the rule is pushed back in: the first unit of its kind
    /// (see `push_back_units` of the service kinds) that the rule has an
    /// interval in. `distance` for wear from riding, `days` for sealant and
    /// brake fluid; wheel work may follow a maker's time interval instead.
    pub push_back_unit: Interval,
    pub status: RuleStatus,
}

/// A rule with the usage since it last reset.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct RuleRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub component_id: Uuid,
    pub component_type: ComponentType,
    pub kind: ServiceKind,
    pub interval_distance: Option<i64>,
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    pub notify: bool,
    pub starts_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub counted_from: OffsetDateTime,
    pub last_service_id: Option<Uuid>,
    pub distance: i64,
    pub moving_time: i64,
    pub deferred_count: i64,
    pub deferred_distance: i64,
    pub deferred_moving_time: i64,
    pub deferred_days: i64,
}

impl RuleRow {
    pub fn intervals(&self) -> Intervals {
        Intervals {
            distance: self.interval_distance,
            moving_time: self.interval_moving_time,
            days: self.interval_days,
        }
    }

    pub fn cycle(&self) -> Cycle {
        Cycle {
            counted_from: self.counted_from,
            last_service_id: self.last_service_id,
            distance: self.distance,
            moving_time: self.moving_time,
            deferred: Deferred {
                count: self.deferred_count,
                distance: self.deferred_distance,
                moving_time: self.deferred_moving_time,
                days: self.deferred_days,
            },
        }
    }

    pub fn status(&self, now: OffsetDateTime) -> RuleStatus {
        self.intervals().status(&self.cycle(), now)
    }

    pub fn policy(&self) -> (DeferralPolicy, Option<MeasurementKind>) {
        DeferralPolicy::of(self.component_type, self.kind)
    }

    pub fn into_rule(self, now: OffsetDateTime) -> ServiceRule {
        let status = self.status(now);
        let (deferral, measured_by) = self.policy();
        ServiceRule {
            id: self.id,
            component_id: self.component_id,
            kind: self.kind,
            interval_distance: self.interval_distance,
            interval_moving_time: self.interval_moving_time,
            interval_days: self.interval_days,
            notify: self.notify,
            starts_at: self.starts_at.into(),
            created_at: self.created_at.into(),
            deferral,
            measured_by,
            push_back_unit: self
                .intervals()
                .push_back_unit(self.kind)
                // Every rule is created with one; a rule from before these
                // checks falls back to the kind's main unit.
                .unwrap_or(self.kind.push_back_units()[0]),
            status,
        }
    }
}

/// Rules with their usage and deferrals since `counted_from`, in one query.
/// The path walk is the one of [`crate::components::usage`], starting at
/// `counted_from` instead of the beginning of time. Usage is summed up once
/// for all rules, not per rule: that would read the whole `path` for each.
/// `{filter}` is a condition on `r` (service_rule), `c` (its component) and
/// `ls` (its latest service).
const RULES_SQL: &str = r"
WITH RECURSIVE base AS (
    SELECT r.id, c.user_id, r.component_id, r.kind, r.interval_distance,
           r.interval_moving_time, r.interval_days, r.notify, r.starts_at,
           r.created_at,
           c.type AS component_type,
           COALESCE(ls.performed_at, r.starts_at) AS counted_from,
           ls.id AS last_service_id,
           df.deferred_count, df.deferred_distance, df.deferred_moving_time, df.deferred_days
    FROM service_rule r
    JOIN component c ON c.id = r.component_id
    LEFT JOIN LATERAL (
        SELECT e.id, e.performed_at FROM service_event e
        WHERE e.component_id = r.component_id AND e.kind = r.kind
        ORDER BY e.performed_at DESC, e.id DESC
        LIMIT 1
    ) ls ON true
    CROSS JOIN LATERAL (
        SELECT count(*)                                     AS deferred_count,
               COALESCE(SUM(d.extend_distance), 0)::bigint    AS deferred_distance,
               COALESCE(SUM(d.extend_moving_time), 0)::bigint AS deferred_moving_time,
               COALESCE(SUM(d.extend_days), 0)::bigint        AS deferred_days
        FROM service_rule_deferral d
        WHERE d.component_id = r.component_id AND d.kind = r.kind
          AND d.inspected_at >= COALESCE(ls.performed_at, r.starts_at)
    ) df
    WHERE {filter}
),
path (rule_id, ancestor_id, valid) AS (
    SELECT b.id, b.component_id, tstzrange(b.counted_from, NULL) FROM base b
  UNION ALL
    SELECT p.rule_id, m.parent_id, p.valid * tstzrange(m.mounted_at, m.unmounted_at)
    FROM path p
    JOIN mount m ON m.child_id = p.ancestor_id
    WHERE p.valid && tstzrange(m.mounted_at, m.unmounted_at)
) CYCLE ancestor_id SET is_cycle USING visited
SELECT b.id, b.user_id, b.component_id, b.component_type, b.kind, b.interval_distance,
       b.interval_moving_time, b.interval_days, b.notify, b.starts_at,
       b.created_at, b.counted_from, b.last_service_id,
       COALESCE(u.distance, 0)::bigint AS distance,
       COALESCE(u.moving_time, 0)::bigint AS moving_time,
       b.deferred_count, b.deferred_distance, b.deferred_moving_time, b.deferred_days
FROM base b
LEFT JOIN (
    SELECT p.rule_id, SUM(a.distance) AS distance, SUM(a.moving_time) AS moving_time
    FROM path p
    JOIN base r ON r.id = p.rule_id
    JOIN component_type t ON t.key = r.component_type
    JOIN activity a
      ON a.bike_id = p.ancestor_id
     -- `p.valid @> a.started_at`, written so that it can use the index.
     AND a.started_at >= COALESCE(lower(p.valid), '-infinity')
     AND a.started_at < COALESCE(upper(p.valid), 'infinity')
     AND a.type = ANY (t.counted_activity_types)
    WHERE NOT p.is_cycle
    GROUP BY p.rule_id
) u ON u.rule_id = b.id
ORDER BY b.id
";

/// Which rules to load.
pub(crate) enum Filter<'a> {
    /// All rules of a user.
    User(Uuid),
    /// One rule of a user.
    Rule { user_id: Uuid, id: Uuid },
    /// Rules that send reminders, on components in use, of one user.
    UserReminders(Uuid),
    /// The same for several users, without those already reminded in their
    /// current cycle.
    NewReminders(&'a [Uuid]),
}

pub(crate) async fn load(db: &mut PgConnection, filter: Filter<'_>) -> sqlx::Result<Vec<RuleRow>> {
    let condition = match filter {
        Filter::User(_) => "c.user_id = $1",
        Filter::Rule { .. } => "c.user_id = $1 AND r.id = $2",
        Filter::UserReminders(_) => "c.user_id = $1 AND r.notify AND c.retired_at IS NULL",
        Filter::NewReminders(_) => {
            "c.user_id = ANY ($1) AND r.notify AND c.retired_at IS NULL
             AND r.reminded_from IS DISTINCT FROM COALESCE(ls.performed_at, r.starts_at)"
        }
    };
    let sql = RULES_SQL.replace("{filter}", condition);
    let query = sqlx::query_as(AssertSqlSafe(sql));
    let query = match filter {
        Filter::User(user_id) | Filter::UserReminders(user_id) => query.bind(user_id),
        Filter::Rule { user_id, id } => query.bind(user_id).bind(id),
        Filter::NewReminders(user_ids) => query.bind(user_ids),
    };
    query.fetch_all(db).await
}

/// Up to `limit` users with rules that send reminders, by id, starting after
/// `after`.
pub(crate) async fn users_with_reminders(
    db: &mut PgConnection,
    after: Option<Uuid>,
    limit: i64,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT u.id FROM app_user u
         WHERE ($1::uuid IS NULL OR u.id > $1)
           AND EXISTS (
               SELECT 1 FROM component c JOIN service_rule r ON r.component_id = c.id
               WHERE c.user_id = u.id AND r.notify AND c.retired_at IS NULL
           )
         ORDER BY u.id
         LIMIT $2",
    )
    .bind(after)
    .bind(limit)
    .fetch_all(db)
    .await
}

pub(crate) async fn load_one(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<ServiceRule, ApiError> {
    load(db, Filter::Rule { user_id, id })
        .await?
        .pop()
        .map(|row| row.into_rule(OffsetDateTime::now_utc()))
        .ok_or_else(ApiError::not_found)
}

/// Maps violations of the rule constraints to client errors.
fn rule_error(err: sqlx::Error) -> ApiError {
    if let Some(db) = err.as_database_error()
        && let Some(pg) = db.try_downcast_ref::<PgDatabaseError>()
        && pg.constraint() == Some("service_rule_component_kind_key")
    {
        return ApiError::conflict("rule_exists");
    }
    err.into()
}

/// A rule to create.
#[derive(Debug, Clone)]
pub struct NewRule {
    pub component_id: Uuid,
    /// Supplies `kind` and `intervals` where they are left out.
    pub template: Option<String>,
    pub kind: Option<ServiceKind>,
    pub intervals: Intervals,
    pub notify: bool,
    /// `None`: now.
    pub starts_at: Option<OffsetDateTime>,
}

/// Checks and stores a new rule.
pub async fn create(db: &mut PgConnection, user_id: Uuid, new: &NewRule) -> Result<Uuid, ApiError> {
    let part = owned_part(&mut *db, user_id, new.component_id).await?;
    if !part.serviceable() {
        return Err(ApiError::invalid("not_serviceable"));
    }
    let (mut kind, mut intervals) = (new.kind, new.intervals);
    if let Some(template) = &new.template {
        let t = templates::find(&mut *db, new.component_id, template).await?;
        kind.get_or_insert(t.kind);
        if intervals.distance.is_none()
            && intervals.moving_time.is_none()
            && intervals.days.is_none()
        {
            intervals = Intervals {
                distance: t.interval_distance,
                moving_time: t.interval_moving_time,
                days: t.interval_days,
            };
        }
    }
    let kind = kind.ok_or(ApiError::invalid("no_kind"))?;
    kind.check_allowed(&part).map_err(ApiError::violation)?;
    let intervals = intervals.validate_for(kind).map_err(ApiError::violation)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO service_rule (component_id, kind, interval_distance, interval_moving_time,
                                   interval_days, notify, starts_at)
         VALUES ($1, $2, $3, $4, $5, $6, COALESCE($7, now()))
         RETURNING id",
    )
    .bind(new.component_id)
    .bind(kind)
    .bind(intervals.distance)
    .bind(intervals.moving_time)
    .bind(intervals.days)
    .bind(new.notify)
    .bind(new.starts_at)
    .fetch_one(&mut *db)
    .await
    .map_err(rule_error)?;
    Ok(id)
}

/// Starts a rule for a bike or part from a template, with the template's
/// intervals (refined by catalog entries, see [`templates`]).
pub(crate) async fn create_from_template(
    db: &mut PgConnection,
    user_id: Uuid,
    component_id: Uuid,
    template: String,
    starts_at: Option<OffsetDateTime>,
) -> Result<Uuid, ApiError> {
    let new = NewRule {
        component_id,
        template: Some(template),
        kind: None,
        intervals: Intervals {
            distance: None,
            moving_time: None,
            days: None,
        },
        notify: true,
        starts_at,
    };
    create(db, user_id, &new).await
}

/// What a user can change about a rule, with its part.
#[derive(Debug, sqlx::FromRow)]
pub struct StoredRule {
    #[sqlx(flatten)]
    pub part: PartKind,
    pub kind: ServiceKind,
    pub interval_distance: Option<i64>,
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    pub notify: bool,
    pub starts_at: OffsetDateTime,
}

/// Loads a rule of the user to change it, and locks it.
pub async fn load_for_update(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<StoredRule, ApiError> {
    sqlx::query_as(
        "SELECT c.type, c.subtype, r.kind, r.interval_distance, r.interval_moving_time,
                r.interval_days,
                r.notify, r.starts_at
         FROM service_rule r JOIN component c ON c.id = r.component_id
         WHERE r.id = $1 AND c.user_id = $2
         FOR UPDATE OF r",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(ApiError::not_found)
}

/// Writes a rule's changed values. New intervals start a new reminder cycle.
pub async fn update(
    db: &mut PgConnection,
    id: Uuid,
    kind: ServiceKind,
    intervals: Intervals,
    notify: bool,
    starts_at: OffsetDateTime,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE service_rule
         SET kind = $2, interval_distance = $3, interval_moving_time = $4, interval_days = $5,
             notify = $6, starts_at = $7,
             -- New intervals start a new reminder cycle.
             reminded_from = CASE
                 WHEN (interval_distance, interval_moving_time, interval_days, starts_at)
                      IS DISTINCT FROM ($3, $4, $5, $7) THEN NULL
                 ELSE reminded_from
             END
         WHERE id = $1",
    )
    .bind(id)
    .bind(kind)
    .bind(intervals.distance)
    .bind(intervals.moving_time)
    .bind(intervals.days)
    .bind(notify)
    .bind(starts_at)
    .execute(db)
    .await
    .map_err(rule_error)?;
    Ok(())
}

/// Deletes a rule of the user; `404` if there is none.
pub async fn delete(db: impl PgExecutor<'_>, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM service_rule r USING component c
         WHERE r.id = $1 AND c.id = r.component_id AND c.user_id = $2",
    )
    .bind(id)
    .bind(user_id)
    .execute(db)
    .await?
    .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    Ok(())
}

/// Type and subtype of a bike or component of the user, else
/// `unknown_component`.
pub(crate) async fn owned_part(
    db: &mut PgConnection,
    user_id: Uuid,
    component_id: Uuid,
) -> Result<PartKind, ApiError> {
    part_kind(db, user_id, component_id)
        .await?
        .ok_or(ApiError::invalid("unknown_component"))
}
