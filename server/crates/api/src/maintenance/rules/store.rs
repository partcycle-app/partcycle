//! Loading and changing service rules in the database.

use domain::{
    error::Violation,
    measurement::MeasurementKind,
    part::{ComponentType, PartKind},
    rule::{
        Cycle, DeferralPolicy, Deferred, Interval, IntervalSource, Intervals, NotedDry, RuleStatus,
    },
    service::ServiceKind,
    timestamp::Timestamp,
};
use serde::Serialize;
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor, postgres::PgDatabaseError};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    options::{self, IntervalOption, Offered},
    templates,
};
use crate::{components::store::part_kind, error::ApiError};

/// A recurring maintenance task with its current state.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ServiceRule {
    pub id: Uuid,
    /// The bike or component it applies to.
    pub component_id: Uuid,
    /// The service kind that resets it.
    pub kind: ServiceKind,
    /// Where the active intervals below come from. `manufacturer` only while
    /// the maker of the part, or of the product used last, has an interval:
    /// after that it is `partcycle`.
    pub interval_source: IntervalSource,
    /// Metres.
    #[schema(example = 500_000)]
    pub interval_distance: Option<i64>,
    /// Seconds.
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    /// The intervals the rule can use: the manufacturer's, PartCycle's and
    /// the user's own, where there are any. Those of the first two are as of
    /// now. The rule keeps the values it was given: where they differ from
    /// its source's option, there is newer guidance to offer.
    pub options: Vec<IntervalOption>,
    /// Send a reminder when it is due.
    pub notify: bool,
    /// Counting starts here until the first service of this kind. `null`:
    /// everything the part has been through counts, with what it had ridden
    /// before.
    pub starts_at: Option<Timestamp>,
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
    pub interval_source: IntervalSource,
    pub interval_distance: Option<i64>,
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    pub own_interval_distance: Option<i64>,
    pub own_interval_moving_time: Option<i32>,
    pub own_interval_days: Option<i32>,
    pub notify: bool,
    /// The user was reminded in this cycle.
    pub reminded: bool,
    pub starts_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub counted_from: OffsetDateTime,
    /// Never serviced and without a start: `distance` and `moving_time` are
    /// all the part has ridden.
    pub whole_life: bool,
    pub last_service_id: Option<Uuid>,
    pub distance: i64,
    pub moving_time: i64,
    pub deferred_count: i64,
    pub deferred_distance: i64,
    pub deferred_moving_time: i64,
    pub deferred_days: i64,
    /// The user noted in this cycle that the chain sounds dry.
    pub dry_note_id: Option<Uuid>,
    pub dry_noted_at: Option<OffsetDateTime>,
    pub dry_used_distance: Option<i64>,
    pub dry_used_moving_time: Option<i64>,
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

    /// The state by the intervals alone, whatever the user noted.
    pub fn status_by_interval(&self, now: OffsetDateTime) -> RuleStatus {
        self.intervals().status(&self.cycle(), now)
    }

    pub fn status(&self, now: OffsetDateTime) -> RuleStatus {
        let status = self.status_by_interval(now);
        match self.noted_dry() {
            Some(note) => status.noted_dry(note),
            None => status,
        }
    }

    fn noted_dry(&self) -> Option<NotedDry> {
        Some(NotedDry {
            id: self.dry_note_id?,
            noted_at: self.dry_noted_at?.into(),
            distance: self.dry_used_distance?,
            moving_time: self.dry_used_moving_time?,
        })
    }

    pub fn policy(&self) -> (DeferralPolicy, Option<MeasurementKind>) {
        DeferralPolicy::of(self.component_type, self.kind)
    }

    /// The user's own intervals, active or kept to switch back to.
    fn own_intervals(&self) -> Intervals {
        match self.interval_source {
            IntervalSource::Own => self.intervals(),
            IntervalSource::Manufacturer | IntervalSource::Partcycle => Intervals {
                distance: self.own_interval_distance,
                moving_time: self.own_interval_moving_time,
                days: self.own_interval_days,
            },
        }
    }

    /// Where the active interval comes from as shown. A maker's interval is
    /// only named on parts, or after products, of a brand that has one: a
    /// rule that took it before then counts as using our recommendation, with
    /// the values it was given.
    fn shown_source(&self, offered: &[IntervalOption]) -> IntervalSource {
        let has = |source| options::of_source(offered, source).is_some();
        match self.interval_source {
            IntervalSource::Manufacturer
                if !has(IntervalSource::Manufacturer) && has(IntervalSource::Partcycle) =>
            {
                IntervalSource::Partcycle
            }
            source => source,
        }
    }

    /// The rule at `now`, with its options taken from `offered`.
    pub fn into_rule(self, now: OffsetDateTime, offered: &mut Offered) -> ServiceRule {
        let status = self.status(now);
        let mut options = offered
            .remove(&(self.component_id, self.kind))
            .unwrap_or_default();
        let interval_source = self.shown_source(&options);
        let own = self.own_intervals();
        if !own.is_empty() {
            options.push(IntervalOption::own(own));
        }
        let (deferral, measured_by) = self.policy();
        ServiceRule {
            id: self.id,
            component_id: self.component_id,
            kind: self.kind,
            interval_source,
            interval_distance: self.interval_distance,
            interval_moving_time: self.interval_moving_time,
            interval_days: self.interval_days,
            options,
            notify: self.notify,
            starts_at: self.starts_at.map(Into::into),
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

/// Since when a rule `r` on component `c` counts, given its latest service `ls`:
/// `cycle (counted_from, whole_life)`. With `whole_life` the part's initial
/// values count too, and `counted_from` is its first mount. A bike hangs on
/// nothing: it starts with its first ride or part.
pub(super) const CYCLE_SQL: &str = r"
    CROSS JOIN LATERAL (
        SELECT ls.id IS NULL AND r.from_start AS whole_life,
               CASE
                   WHEN ls.id IS NOT NULL THEN ls.performed_at
                   WHEN NOT r.from_start THEN r.starts_at
                   WHEN c.type = 'bike' THEN LEAST(
                       c.created_at,
                       (SELECT min(m.mounted_at) FROM mount m WHERE m.parent_id = c.id),
                       (SELECT min(a.started_at) FROM activity a WHERE a.bike_id = c.id))
                   ELSE COALESCE(
                       (SELECT min(m.mounted_at) FROM mount m WHERE m.child_id = c.id),
                       c.created_at)
               END AS counted_from
    ) cycle
";

/// Rules with their usage and deferrals since `counted_from`, in one query.
/// Usage is that of [`crate::components::usage`], from `counted_from` on. It is
/// summed up once for all rules, not per rule: that would ask for every
/// part's bikes for each.
/// `{cycle}` is [`CYCLE_SQL`]; `{filter}` is a condition on `r` (service_rule)
/// and `c` (its component).
const RULES_SQL: &str = r"
WITH base AS (
    SELECT r.id, c.user_id, r.component_id, r.kind, r.interval_source,
           r.interval_distance, r.interval_moving_time, r.interval_days,
           r.own_interval_distance, r.own_interval_moving_time, r.own_interval_days,
           r.notify, CASE WHEN NOT r.from_start THEN r.starts_at END AS starts_at,
           r.created_at, c.initial_distance, c.initial_moving_time,
           c.type AS component_type,
           cycle.counted_from, cycle.whole_life,
           r.reminded_from IS NOT DISTINCT FROM cycle.counted_from AS reminded,
           ls.id AS last_service_id,
           df.deferred_count, df.deferred_distance, df.deferred_moving_time, df.deferred_days,
           dn.id AS dry_note_id, dn.noted_at AS dry_noted_at,
           dn.used_distance AS dry_used_distance, dn.used_moving_time AS dry_used_moving_time
    FROM service_rule r
    JOIN component c ON c.id = r.component_id
    LEFT JOIN LATERAL (
        SELECT e.id, e.performed_at FROM service_event e
        WHERE e.component_id = r.component_id AND e.kind = r.kind
        ORDER BY e.performed_at DESC, e.id DESC
        LIMIT 1
    ) ls ON true
    {cycle}
    CROSS JOIN LATERAL (
        SELECT count(*)                                     AS deferred_count,
               COALESCE(SUM(d.extend_distance), 0)::bigint    AS deferred_distance,
               COALESCE(SUM(d.extend_moving_time), 0)::bigint AS deferred_moving_time,
               COALESCE(SUM(d.extend_days), 0)::bigint        AS deferred_days
        FROM service_rule_deferral d
        WHERE d.component_id = r.component_id AND d.kind = r.kind
          AND d.inspected_at >= cycle.counted_from
    ) df
    LEFT JOIN LATERAL (
        SELECT n.id, n.noted_at, n.used_distance, n.used_moving_time
        FROM dry_note n
        WHERE n.component_id = r.component_id AND n.kind = r.kind
          AND n.noted_at >= cycle.counted_from
        ORDER BY n.noted_at
        LIMIT 1
    ) dn ON true
    WHERE {filter}
)
SELECT b.id, b.user_id, b.component_id, b.component_type, b.kind, b.interval_source,
       b.interval_distance, b.interval_moving_time, b.interval_days,
       b.own_interval_distance, b.own_interval_moving_time, b.own_interval_days,
       b.notify, b.reminded, b.starts_at,
       b.created_at, b.counted_from, b.whole_life, b.last_service_id,
       CASE WHEN b.whole_life THEN b.initial_distance ELSE 0 END
           + COALESCE(u.distance, 0)::bigint AS distance,
       CASE WHEN b.whole_life THEN b.initial_moving_time ELSE 0 END
           + COALESCE(u.moving_time, 0)::bigint AS moving_time,
       b.deferred_count, b.deferred_distance, b.deferred_moving_time, b.deferred_days,
       b.dry_note_id, b.dry_noted_at, b.dry_used_distance, b.dry_used_moving_time
FROM base b
LEFT JOIN (
    SELECT r.id, SUM(a.distance) AS distance, SUM(a.moving_time) AS moving_time
    FROM base r
    JOIN part_on_bike(ARRAY(SELECT component_id FROM base)) p ON p.component_id = r.component_id
    JOIN component_type t ON t.key = r.component_type
    JOIN activity a
      ON a.bike_id = p.bike_id
     -- Both skip the bounds that are NULL.
     AND a.started_at >= GREATEST(lower(p.during), '-infinity',
                                  CASE WHEN NOT r.whole_life THEN r.counted_from END)
     AND a.started_at < COALESCE(upper(p.during), 'infinity')
     AND a.type = ANY (t.counted_activity_types)
    GROUP BY r.id
) u ON u.id = b.id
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
    /// The same for several users.
    Reminders(&'a [Uuid]),
}

pub(crate) async fn load(db: &mut PgConnection, filter: Filter<'_>) -> sqlx::Result<Vec<RuleRow>> {
    let condition = match filter {
        Filter::User(_) => "c.user_id = $1",
        Filter::Rule { .. } => "c.user_id = $1 AND r.id = $2",
        Filter::UserReminders(_) => "c.user_id = $1 AND r.notify AND c.retired_at IS NULL",
        Filter::Reminders(_) => "c.user_id = ANY ($1) AND r.notify AND c.retired_at IS NULL",
    };
    let sql = RULES_SQL
        .replace("{cycle}", CYCLE_SQL)
        .replace("{filter}", condition);
    let query = sqlx::query_as(AssertSqlSafe(sql));
    let query = match filter {
        Filter::User(user_id) | Filter::UserReminders(user_id) => query.bind(user_id),
        Filter::Rule { user_id, id } => query.bind(user_id).bind(id),
        Filter::Reminders(user_ids) => query.bind(user_ids),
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

/// A rule of the user, locked so that what depends on its state is written
/// one after the other; `404` if there is none.
pub(crate) async fn load_locked(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<RuleRow, ApiError> {
    sqlx::query(
        "SELECT r.id FROM service_rule r JOIN component c ON c.id = r.component_id
         WHERE r.id = $1 AND c.user_id = $2
         FOR UPDATE OF r",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(ApiError::not_found)?;
    load(db, Filter::Rule { user_id, id })
        .await?
        .pop()
        .ok_or_else(ApiError::not_found)
}

pub(crate) async fn load_one(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<ServiceRule, ApiError> {
    let row = load(&mut *db, Filter::Rule { user_id, id })
        .await?
        .pop()
        .ok_or_else(ApiError::not_found)?;
    let mut offered = options::offered(db, &[row.component_id]).await?;
    Ok(row.into_rule(OffsetDateTime::now_utc(), &mut offered))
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
    /// Takes the intervals this source offers.
    pub interval_source: Option<IntervalSource>,
    pub notify: bool,
    /// `None`: everything the part has been through counts.
    pub starts_at: Option<OffsetDateTime>,
}

/// Checks and stores a new rule.
pub async fn create(db: &mut PgConnection, user_id: Uuid, new: &NewRule) -> Result<Uuid, ApiError> {
    let part = owned_part(&mut *db, user_id, new.component_id).await?;
    if !part.serviceable() {
        return Err(ApiError::invalid("not_serviceable"));
    }
    let template = match &new.template {
        Some(key) => Some(templates::find(&mut *db, new.component_id, key).await?),
        None => None,
    };
    let kind = new
        .kind
        .or(template.as_ref().map(|t| t.kind))
        .ok_or(ApiError::invalid("no_kind"))?;
    kind.check_allowed(&part).map_err(ApiError::violation)?;
    let (source, intervals) = match (new.interval_source, template) {
        (Some(source), _) if source != IntervalSource::Own => {
            if !new.intervals.is_empty() {
                return Err(ApiError::violation(Violation::IntervalsNotOwn));
            }
            let offered = offered_for(&mut *db, new.component_id, kind, source).await?;
            (source, offered)
        }
        (None, Some(t)) if new.intervals.is_empty() => {
            let intervals = Intervals {
                distance: t.interval_distance,
                moving_time: t.interval_moving_time,
                days: t.interval_days,
            };
            (t.interval_source, intervals)
        }
        _ => (IntervalSource::Own, new.intervals),
    };
    let intervals = intervals.validate_for(kind).map_err(ApiError::violation)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO service_rule (component_id, kind, interval_distance, interval_moving_time,
                                   interval_days, notify, starts_at, from_start,
                                   interval_source)
         VALUES ($1, $2, $3, $4, $5, $6, COALESCE($7, now()), $7 IS NULL, $8)
         RETURNING id",
    )
    .bind(new.component_id)
    .bind(kind)
    .bind(intervals.distance)
    .bind(intervals.moving_time)
    .bind(intervals.days)
    .bind(new.notify)
    .bind(new.starts_at)
    .bind(source)
    .fetch_one(&mut *db)
    .await
    .map_err(rule_error)?;
    Ok(id)
}

/// The interval that `source` offers for `kind` on a component; `422
/// source_without_interval` if it has none.
async fn offered_for(
    db: &mut PgConnection,
    component_id: Uuid,
    kind: ServiceKind,
    source: IntervalSource,
) -> Result<Intervals, ApiError> {
    options::offered(db, &[component_id])
        .await?
        .get(&(component_id, kind))
        .and_then(|found| options::of_source(found, source))
        .map(IntervalOption::intervals)
        .ok_or(ApiError::violation(Violation::SourceWithoutInterval))
}

/// A rule's active intervals, where they come from, and the user's own ones
/// to switch back to.
#[derive(Debug, Clone, Copy)]
pub struct Choice {
    pub source: IntervalSource,
    pub active: Intervals,
    /// [`Intervals::NONE`] without any, or if they are active.
    pub own: Intervals,
}

/// What a user can change about a rule, with its part.
#[derive(Debug, sqlx::FromRow)]
pub struct StoredRule {
    #[sqlx(flatten)]
    pub part: PartKind,
    pub component_id: Uuid,
    pub kind: ServiceKind,
    interval_source: IntervalSource,
    pub interval_distance: Option<i64>,
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    own_interval_distance: Option<i64>,
    own_interval_moving_time: Option<i32>,
    own_interval_days: Option<i32>,
    pub notify: bool,
    pub starts_at: Option<OffsetDateTime>,
}

impl StoredRule {
    fn choice(&self) -> Choice {
        Choice {
            source: self.interval_source,
            active: Intervals {
                distance: self.interval_distance,
                moving_time: self.interval_moving_time,
                days: self.interval_days,
            },
            own: Intervals {
                distance: self.own_interval_distance,
                moving_time: self.own_interval_moving_time,
                days: self.own_interval_days,
            },
        }
    }
}

/// The intervals of `rule` after a change to `kind`: `edited` ones are the
/// user's own; `source` alone switches to what it offers now.
pub async fn choose(
    db: &mut PgConnection,
    rule: &StoredRule,
    kind: ServiceKind,
    source: Option<IntervalSource>,
    edited: Option<Intervals>,
) -> Result<Choice, ApiError> {
    let stored = rule.choice();
    let same_kind = kind == rule.kind;
    let own = |active| Choice {
        source: IntervalSource::Own,
        active,
        own: Intervals::NONE,
    };
    let choice = match (source, edited) {
        (None | Some(IntervalSource::Own), Some(edited)) => own(edited),
        (Some(_), Some(_)) => return Err(ApiError::violation(Violation::IntervalsNotOwn)),
        (None, None) if same_kind => stored,
        // Guidance is for one kind of service; kept for another, it is the
        // user's choice.
        (None, None) => own(stored.active),
        (Some(IntervalSource::Own), None) if stored.source == IntervalSource::Own => stored,
        (Some(IntervalSource::Own), None) if stored.own.is_empty() => {
            return Err(ApiError::violation(Violation::SourceWithoutInterval));
        }
        (Some(IntervalSource::Own), None) => own(stored.own),
        (Some(source), None) => Choice {
            source,
            active: offered_for(db, rule.component_id, kind, source).await?,
            own: match stored.source {
                _ if !same_kind => Intervals::NONE,
                IntervalSource::Own => stored.active,
                IntervalSource::Manufacturer | IntervalSource::Partcycle => stored.own,
            },
        },
    };
    choice
        .active
        .validate_for(kind)
        .map_err(ApiError::violation)?;
    Ok(choice)
}

/// Forgets the reminders of `rules` (id and start of the cycle), so that they
/// are reminded when they are due again.
pub(crate) async fn forget_reminders(
    db: impl PgExecutor<'_>,
    rules: &[(Uuid, OffsetDateTime)],
) -> sqlx::Result<()> {
    let (ids, cycles): (Vec<Uuid>, Vec<OffsetDateTime>) = rules.iter().copied().unzip();
    sqlx::query(
        "UPDATE service_rule r SET reminded_from = NULL
         FROM unnest($1::uuid[], $2::timestamptz[]) AS c (id, counted_from)
         WHERE r.id = c.id AND r.reminded_from = c.counted_from",
    )
    .bind(ids)
    .bind(cycles)
    .execute(db)
    .await?;
    Ok(())
}

/// Loads a rule of the user to change it, and locks it.
pub async fn load_for_update(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<StoredRule, ApiError> {
    sqlx::query_as(
        "SELECT c.type, c.subtype, r.component_id, r.kind, r.interval_source,
                r.interval_distance, r.interval_moving_time, r.interval_days,
                r.own_interval_distance, r.own_interval_moving_time, r.own_interval_days,
                r.notify, CASE WHEN NOT r.from_start THEN r.starts_at END AS starts_at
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
    Choice {
        source,
        active,
        own,
    }: Choice,
    notify: bool,
    starts_at: Option<OffsetDateTime>,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE service_rule
         SET kind = $2, interval_distance = $3, interval_moving_time = $4, interval_days = $5,
             notify = $6, starts_at = COALESCE($7, starts_at), from_start = $7 IS NULL,
             interval_source = $8, own_interval_distance = $9,
             own_interval_moving_time = $10, own_interval_days = $11,
             -- New intervals start a new reminder cycle.
             reminded_from = CASE
                 WHEN (interval_distance, interval_moving_time, interval_days,
                       CASE WHEN NOT from_start THEN starts_at END)
                      IS DISTINCT FROM ($3, $4, $5, $7) THEN NULL
                 ELSE reminded_from
             END
         WHERE id = $1",
    )
    .bind(id)
    .bind(kind)
    .bind(active.distance)
    .bind(active.moving_time)
    .bind(active.days)
    .bind(notify)
    .bind(starts_at)
    .bind(source)
    .bind(own.distance)
    .bind(own.moving_time)
    .bind(own.days)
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
