//! Service rules: recurring maintenance such as "wax the chain every 500 km",
//! due at whichever interval (distance, moving time, days) is reached first.
//!
//! A rule counts from the latest service of its kind on the component, or
//! from its `starts_at` before the first one. Usage since then is computed
//! on read like all usage (see [`crate::usage`]): the rides of whichever bike
//! the component hung on, through any number of mount levels.
//!
//! A user who inspected a part and found it still fine can push a rule's
//! due point back for the current cycle (see [`crate::deferrals`]); the
//! extensions are added to the intervals until the next service.

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, PgConnection, postgres::PgDatabaseError};
use time::{Duration, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    components::ComponentType,
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::{Timestamp, nullable},
    pagination::Page,
    services::{MeasurementKind, PartKind, ServiceKind},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_rules, create_rule))
        .routes(routes!(get_rule, update_rule, delete_rule))
        .routes(routes!(list_templates))
}

/// Longest interval we accept: about ten years, or 1,000,000 km.
pub(crate) const MAX_DAYS: i32 = 3_660;
pub(crate) const MAX_DISTANCE: i64 = 1_000_000_000;
pub(crate) const MAX_MOVING_TIME: i32 = 100_000 * 3_600;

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

/// Whether a rule's due point may be pushed back after an inspection.
/// Decided by the kind of rule (component type and service kind), not per
/// component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeferralPolicy {
    /// Any number of times.
    Allowed,
    /// Safety-relevant (e.g. bleeding brakes): in total at most half of
    /// each interval per cycle.
    Limited,
    /// Wear can only be told with a tool (chain checker, calliper on a
    /// rotor): record a measurement instead, with a service of the rule's
    /// kind where the rule is a check.
    MeasureInstead,
}

impl DeferralPolicy {
    /// The policy for rules of `kind` on components of `component_type`,
    /// and the measurement that tells whether the part is still fine.
    /// Wear that only a tool shows, and tyre tread, is settled by
    /// measuring; pads can be judged by eye, so the user may defer or
    /// measure.
    pub fn of(component_type: ComponentType, kind: ServiceKind) -> (Self, Option<MeasurementKind>) {
        if kind.inspects_wear()
            && let Some(m) = MeasurementKind::ALL
                .into_iter()
                .find(|m| m.component_type() == component_type)
        {
            let policy = if m.visible() {
                Self::Allowed
            } else {
                Self::MeasureInstead
            };
            return (policy, Some(m));
        }
        match kind {
            ServiceKind::BrakeBleed => (Self::Limited, None),
            _ => (Self::Allowed, None),
        }
    }
}

/// How far deferrals pushed a rule's due point back in its current cycle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct Deferred {
    /// Number of deferrals since `counted_from`.
    pub count: i64,
    /// Metres added to the distance interval.
    pub distance: i64,
    /// Seconds added to the moving time interval.
    pub moving_time: i64,
    /// Days added to the days interval.
    pub days: i64,
}

/// The usage of a rule's current cycle.
#[derive(Debug, Clone, Copy)]
pub struct Cycle {
    /// The latest service of the rule's kind, or `starts_at` without one.
    pub counted_from: OffsetDateTime,
    pub last_service_id: Option<Uuid>,
    /// Metres ridden since `counted_from`.
    pub distance: i64,
    /// Seconds ridden since `counted_from`.
    pub moving_time: i64,
    pub deferred: Deferred,
}

/// How far a rule is towards being due.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RuleStatus {
    /// The latest service of the rule's kind, or `starts_at` without one.
    pub counted_from: Timestamp,
    /// That service, `null` if counting from `starts_at`.
    pub last_service_id: Option<Uuid>,
    /// Metres ridden since `counted_from`.
    pub distance: i64,
    /// Seconds ridden since `counted_from`.
    pub moving_time: i64,
    /// Pushed back by deferrals in this cycle; added to the intervals below.
    pub deferred: Deferred,
    /// Metres left until due, negative when overdue; `null` without a
    /// distance interval.
    pub remaining_distance: Option<i64>,
    /// Seconds left until due, negative when overdue; `null` without a
    /// moving time interval.
    pub remaining_moving_time: Option<i64>,
    /// When the days interval runs out; `null` without one.
    pub due_by: Option<Timestamp>,
    /// The interval closest to due (largest share used up). Clients offer
    /// deferral presets in its unit: kilometres, hours or weeks.
    pub limiting: Interval,
    /// The largest share of an interval used up: `0.8` is 80 %, `1.0` and
    /// more means due.
    #[schema(example = 0.8)]
    pub progress: f64,
    pub due: bool,
}

/// One of a rule's intervals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Interval {
    Distance,
    MovingTime,
    Days,
}

/// Intervals of a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Intervals {
    pub distance: Option<i64>,
    pub moving_time: Option<i32>,
    pub days: Option<i32>,
}

impl Intervals {
    /// The interval in `unit`, if the rule has one.
    pub fn get(self, unit: Interval) -> Option<i64> {
        match unit {
            Interval::Distance => self.distance,
            Interval::MovingTime => self.moving_time.map(i64::from),
            Interval::Days => self.days.map(i64::from),
        }
    }

    /// The unit a rule of `kind` with these intervals is pushed back in:
    /// the first of the kind's units the rule has an interval in.
    pub fn push_back_unit(self, kind: ServiceKind) -> Option<Interval> {
        kind.push_back_units()
            .iter()
            .copied()
            .find(|&u| self.get(u).is_some())
    }

    /// Checks the intervals of a rule of `kind`: valid, and one in a unit
    /// of the kind (`422 unit_interval_missing`), so the rule can always be
    /// pushed back.
    fn validate_for(self, kind: ServiceKind) -> Result<Self, ApiError> {
        let valid = self.validate()?;
        if valid.push_back_unit(kind).is_none() {
            return Err(ApiError::invalid("unit_interval_missing"));
        }
        Ok(valid)
    }

    fn validate(self) -> Result<Self, ApiError> {
        if self.distance.is_none() && self.moving_time.is_none() && self.days.is_none() {
            return Err(ApiError::invalid("no_interval"));
        }
        let ok = self
            .distance
            .is_none_or(|d| (1..=MAX_DISTANCE).contains(&d))
            && self
                .moving_time
                .is_none_or(|t| (1..=MAX_MOVING_TIME).contains(&t))
            && self.days.is_none_or(|d| (1..=MAX_DAYS).contains(&d));
        if ok {
            Ok(self)
        } else {
            Err(ApiError::invalid("invalid_interval"))
        }
    }

    /// The intervals with the deferrals of the current cycle added.
    fn extended(self, deferred: Deferred) -> (Option<i64>, Option<i64>, Option<i64>) {
        (
            self.distance.map(|d| d.saturating_add(deferred.distance)),
            self.moving_time
                .map(|t| i64::from(t).saturating_add(deferred.moving_time)),
            self.days
                .map(|d| i64::from(d).saturating_add(deferred.days)),
        )
    }

    /// The state of `cycle` at `now`.
    pub fn status(self, cycle: &Cycle, now: OffsetDateTime) -> RuleStatus {
        let Cycle {
            counted_from,
            last_service_id,
            distance,
            moving_time,
            deferred,
        } = *cycle;
        let (eff_distance, eff_moving_time, eff_days) = self.extended(deferred);
        let mut progress: f64 = -1.0;
        let mut limiting = Interval::Days;
        let mut share = |which: Interval, used: f64, interval: f64| {
            let s = used / interval;
            if s > progress {
                progress = s;
                limiting = which;
            }
        };
        if let Some(d) = eff_distance {
            share(Interval::Distance, distance as f64, d as f64);
        }
        if let Some(t) = eff_moving_time {
            share(Interval::MovingTime, moving_time as f64, t as f64);
        }
        let due_by = eff_days.map(|d| counted_from + Duration::days(d));
        if let Some(d) = eff_days {
            let elapsed = (now - counted_from).as_seconds_f64().max(0.0);
            share(Interval::Days, elapsed, d as f64 * 86_400.0);
        }
        let progress = progress.max(0.0);
        let due = eff_distance.is_some_and(|d| distance >= d)
            || eff_moving_time.is_some_and(|t| moving_time >= t)
            || due_by.is_some_and(|by| now >= by);
        RuleStatus {
            counted_from: counted_from.into(),
            last_service_id,
            distance,
            moving_time,
            deferred,
            remaining_distance: eff_distance.map(|d| d - distance),
            remaining_moving_time: eff_moving_time.map(|t| t - moving_time),
            due_by: due_by.map(Timestamp),
            limiting,
            progress: (progress * 1000.0).round() / 1000.0,
            due,
        }
    }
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
    /// `counted_from` of the cycle that was last reminded.
    pub reminded_from: Option<OffsetDateTime>,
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
/// The path walk
/// is the one of [`crate::usage`], starting at `counted_from` instead of the
/// beginning of time. `{filter}` is a condition on `r` (service_rule) and
/// `c` (its component).
const RULES_SQL: &str = r"
WITH RECURSIVE base AS (
    SELECT r.id, c.user_id, r.component_id, r.kind, r.interval_distance,
           r.interval_moving_time, r.interval_days, r.notify, r.reminded_from, r.starts_at,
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
       b.interval_moving_time, b.interval_days, b.notify, b.reminded_from, b.starts_at,
       b.created_at, b.counted_from, b.last_service_id, u.distance, u.moving_time,
       b.deferred_count, b.deferred_distance, b.deferred_moving_time, b.deferred_days
FROM base b
JOIN component_type t ON t.key = b.component_type
CROSS JOIN LATERAL (
    SELECT COALESCE(SUM(a.distance), 0)::bigint     AS distance,
           COALESCE(SUM(a.moving_time), 0)::bigint  AS moving_time
    FROM path p
    JOIN activity a
      ON a.bike_id = p.ancestor_id
     AND p.valid @> a.started_at
     AND a.type = ANY (t.counted_activity_types)
    WHERE p.rule_id = b.id AND NOT p.is_cycle
) u
ORDER BY b.id
";

/// Which rules to load.
pub(crate) enum Filter {
    /// All rules of a user.
    User(Uuid),
    /// One rule of a user.
    Rule { user_id: Uuid, id: Uuid },
    /// Rules that send reminders, on components in use, of every user.
    Reminders,
    /// The same for one user.
    UserReminders(Uuid),
}

pub(crate) async fn load(db: &mut PgConnection, filter: Filter) -> sqlx::Result<Vec<RuleRow>> {
    let condition = match filter {
        Filter::User(_) => "c.user_id = $1",
        Filter::Rule { .. } => "c.user_id = $1 AND r.id = $2",
        Filter::Reminders => "r.notify AND c.retired_at IS NULL",
        Filter::UserReminders(_) => "c.user_id = $1 AND r.notify AND c.retired_at IS NULL",
    };
    let sql = RULES_SQL.replace("{filter}", condition);
    let query = sqlx::query_as(AssertSqlSafe(sql));
    let query = match filter {
        Filter::User(user_id) | Filter::UserReminders(user_id) => query.bind(user_id),
        Filter::Rule { user_id, id } => query.bind(user_id).bind(id),
        Filter::Reminders => query,
    };
    query.fetch_all(db).await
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

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct RuleFilter {
    /// Only rules of this bike or component.
    component_id: Option<Uuid>,
    /// `true`: only rules that are due; `false`: only those that are not.
    due: Option<bool>,
}

/// List service rules with their state.
///
/// Most urgent first (highest `progress`). A user has few rules, so the
/// list is always a single page.
#[utoipa::path(
    get,
    path = "/service-rules",
    tag = "service-rules",
    params(RuleFilter),
    responses(
        (status = 200, description = "Rules, most urgent first", body = Page<ServiceRule>),
        (status = 422, description = "`invalid_query`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_rules(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(filter): QueryParams<RuleFilter>,
) -> Result<Json<Page<ServiceRule>>, ApiError> {
    let mut db = state.db.acquire().await?;
    let now = OffsetDateTime::now_utc();
    let mut rules: Vec<ServiceRule> = load(&mut db, Filter::User(auth.user_id))
        .await?
        .into_iter()
        .filter(|r| filter.component_id.is_none_or(|c| r.component_id == c))
        .map(|r| r.into_rule(now))
        .filter(|r| filter.due.is_none_or(|due| r.status.due == due))
        .collect();
    rules.sort_by(|a, b| {
        b.status
            .progress
            .total_cmp(&a.status.progress)
            .then(a.id.cmp(&b.id))
    });
    Ok(Json(Page::single(rules)))
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateRule {
    /// The bike or component.
    component_id: Uuid,
    /// Start from a template (see `/v1/service-rule-templates`) of the
    /// component's type: it supplies `kind` and the intervals where the
    /// request leaves them out.
    #[serde(default)]
    #[schema(example = "chain_wax")]
    template: Option<String>,
    /// The service kind that resets the rule. Required without a template
    /// (`422 no_kind`).
    #[serde(default)]
    kind: Option<ServiceKind>,
    /// Metres.
    #[serde(default)]
    #[schema(example = 500_000, minimum = 1)]
    interval_distance: Option<i64>,
    /// Seconds.
    #[serde(default)]
    #[schema(minimum = 1)]
    interval_moving_time: Option<i32>,
    #[serde(default)]
    #[schema(minimum = 1)]
    interval_days: Option<i32>,
    /// Send a reminder when due. Default `true`.
    #[serde(default)]
    notify: Option<bool>,
    /// Count from here until the first service of this kind. Default: now.
    #[serde(default)]
    starts_at: Option<Timestamp>,
}

/// Create a service rule.
///
/// At least one interval is needed; the rule is due at whichever is reached
/// first. One rule per component and kind. With `template`, intervals sent
/// in the request replace all of the template's.
#[utoipa::path(
    post,
    path = "/service-rules",
    tag = "service-rules",
    request_body = CreateRule,
    responses(
        (status = 201, description = "Created", body = ServiceRule),
        (status = 409, description = "`rule_exists`: the component already has a rule of this kind", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed: `unknown_component`, `no_kind`, `kind_not_allowed` (see `service_kinds` of the component types), `no_interval`, `invalid_interval`, `unit_interval_missing` (no interval in the kind's push-back unit), `unknown_template`, `template_mismatch`, `not_serviceable` (the part takes no rules, e.g. a rigid fork)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_rule(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateRule>,
) -> Result<(StatusCode, Json<ServiceRule>), ApiError> {
    let mut tx = state.db.begin().await?;
    let id = insert_rule(&mut tx, auth.user_id, &req).await?;
    let rule = load_one(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(rule)))
}

/// Starts a rule for a bike or part from a template, with the template's
/// intervals (refined by catalog entries, see `based_on`).
pub(crate) async fn create_from_template(
    db: &mut PgConnection,
    user_id: Uuid,
    component_id: Uuid,
    template: String,
    starts_at: Option<OffsetDateTime>,
) -> Result<Uuid, ApiError> {
    let req = CreateRule {
        component_id,
        template: Some(template),
        kind: None,
        interval_distance: None,
        interval_moving_time: None,
        interval_days: None,
        notify: None,
        starts_at: starts_at.map(Timestamp),
    };
    insert_rule(db, user_id, &req).await
}

/// Checks and stores a new rule; see [`create_rule`].
async fn insert_rule(
    db: &mut PgConnection,
    user_id: Uuid,
    req: &CreateRule,
) -> Result<Uuid, ApiError> {
    let part = owned_component_type(&mut *db, user_id, req.component_id).await?;
    if !part.serviceable() {
        return Err(ApiError::invalid("not_serviceable"));
    }
    let (mut kind, mut intervals) = (
        req.kind,
        Intervals {
            distance: req.interval_distance,
            moving_time: req.interval_moving_time,
            days: req.interval_days,
        },
    );
    if let Some(template) = &req.template {
        let known: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM service_rule_template WHERE key = $1)",
        )
        .bind(template)
        .fetch_one(&mut *db)
        .await?;
        if !known {
            return Err(ApiError::invalid("unknown_template"));
        }
        let t = templates_for_component(&mut *db, req.component_id)
            .await?
            .into_iter()
            .find(|t| &t.key == template)
            .ok_or(ApiError::invalid("template_mismatch"))?;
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
    kind.check_allowed(&part)?;
    let intervals = intervals.validate_for(kind)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO service_rule (component_id, kind, interval_distance, interval_moving_time,
                                   interval_days, notify, starts_at)
         VALUES ($1, $2, $3, $4, $5, $6, COALESCE($7, now()))
         RETURNING id",
    )
    .bind(req.component_id)
    .bind(kind)
    .bind(intervals.distance)
    .bind(intervals.moving_time)
    .bind(intervals.days)
    .bind(req.notify.unwrap_or(true))
    .bind(req.starts_at.map(|t| t.0))
    .fetch_one(&mut *db)
    .await
    .map_err(rule_error)?;
    Ok(id)
}

/// Get a service rule with its state.
#[utoipa::path(
    get,
    path = "/service-rules/{id}",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    responses(
        (status = 200, description = "The rule", body = ServiceRule),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_rule(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<ServiceRule>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(load_one(&mut db, auth.user_id, id).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateRule {
    kind: Option<ServiceKind>,
    /// `null` removes the interval; at least one must remain.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<i64>)]
    interval_distance: Option<Option<i64>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<i32>)]
    interval_moving_time: Option<Option<i32>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<i32>)]
    interval_days: Option<Option<i32>>,
    notify: Option<bool>,
    starts_at: Option<Timestamp>,
}

/// A rule with its component's type and subtype, as `update_rule` reads it.
type StoredRule = (
    ComponentType,
    Option<String>,
    ServiceKind,
    Option<i64>,
    Option<i32>,
    Option<i32>,
    bool,
    OffsetDateTime,
);

/// Update a service rule (JSON merge patch).
#[utoipa::path(
    patch,
    path = "/service-rules/{id}",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    request_body = UpdateRule,
    responses(
        (status = 200, description = "Updated", body = ServiceRule),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`rule_exists`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`kind_not_allowed`, `no_interval`, `invalid_interval` or `unit_interval_missing`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_rule(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateRule>,
) -> Result<Json<ServiceRule>, ApiError> {
    let mut tx = state.db.begin().await?;
    let (r#type, subtype, mut kind, distance, moving_time, days, mut notify, mut starts_at): StoredRule = sqlx::query_as(
        "SELECT c.type, c.subtype, r.kind, r.interval_distance, r.interval_moving_time,
                r.interval_days,
                r.notify, r.starts_at
         FROM service_rule r JOIN component c ON c.id = r.component_id
         WHERE r.id = $1 AND c.user_id = $2
         FOR UPDATE OF r",
    )
    .bind(id)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    if let Some(k) = req.kind {
        k.check_allowed(&PartKind { r#type, subtype })?;
        kind = k;
    }
    let intervals = Intervals {
        distance: req.interval_distance.unwrap_or(distance),
        moving_time: req.interval_moving_time.unwrap_or(moving_time),
        days: req.interval_days.unwrap_or(days),
    }
    .validate_for(kind)?;
    if let Some(n) = req.notify {
        notify = n;
    }
    if let Some(at) = req.starts_at {
        starts_at = at.0;
    }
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
    .execute(&mut *tx)
    .await
    .map_err(rule_error)?;
    let rule = load_one(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(rule))
}

/// Delete a service rule. Recorded services stay.
#[utoipa::path(
    delete,
    path = "/service-rules/{id}",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_rule(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM service_rule r USING component c
         WHERE r.id = $1 AND c.id = r.component_id AND c.user_id = $2",
    )
    .bind(id)
    .bind(auth.user_id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// A suggested rule for a component type, from maker guidance.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
pub struct RuleTemplate {
    /// Pass as `template` when creating a rule.
    #[schema(example = "chain_wax")]
    pub key: String,
    pub component_type: ComponentType,
    pub kind: ServiceKind,
    /// Metres.
    pub interval_distance: Option<i64>,
    /// Seconds.
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    /// Where the interval comes from, e.g. the maker's service guide.
    pub source_url: String,
    /// The catalog entry whose maker intervals replace the template's for
    /// this component: the product of its latest service of this kind
    /// (e.g. the drip wax used) or else the component's own model. Only
    /// with `component_id`.
    pub based_on: Option<Uuid>,
}

async fn load_templates(
    db: &mut PgConnection,
    component_type: Option<ComponentType>,
) -> sqlx::Result<Vec<RuleTemplate>> {
    sqlx::query_as(
        "SELECT key, component_type, kind, interval_distance, interval_moving_time,
                interval_days, source_url, NULL::uuid AS based_on
         FROM service_rule_template
         WHERE $1::text IS NULL OR component_type = $1
         ORDER BY component_type, position, key",
    )
    .bind(component_type)
    .fetch_all(db)
    .await
}

/// The templates for one component, with intervals from the catalog where
/// it has some: the product of the latest service of the template's kind
/// wins over the component's own catalog entry, which wins over the template.
async fn templates_for_component(
    db: &mut PgConnection,
    component_id: Uuid,
) -> sqlx::Result<Vec<RuleTemplate>> {
    sqlx::query_as(
        "SELECT t.key, t.component_type, t.kind,
                CASE WHEN o.catalog_item_id IS NULL THEN t.interval_distance
                     ELSE o.interval_distance END AS interval_distance,
                CASE WHEN o.catalog_item_id IS NULL THEN t.interval_moving_time
                     ELSE o.interval_moving_time END AS interval_moving_time,
                CASE WHEN o.catalog_item_id IS NULL THEN t.interval_days
                     ELSE o.interval_days END AS interval_days,
                COALESCE(o.source_url, t.source_url) AS source_url,
                o.catalog_item_id AS based_on
         FROM component c
         JOIN service_rule_template t ON t.component_type = c.type
         LEFT JOIN LATERAL (
             SELECT * FROM (
                 SELECT i.*, 1 AS rank
                 FROM catalog_item_interval i
                 JOIN LATERAL (
                     SELECT e.product_id FROM service_event e
                     WHERE e.component_id = c.id AND e.kind = t.kind
                     ORDER BY e.performed_at DESC, e.id DESC LIMIT 1
                 ) latest ON latest.product_id = i.catalog_item_id
                 WHERE i.template = t.key
                 UNION ALL
                 SELECT i.*, 2 AS rank
                 FROM catalog_item_interval i
                 WHERE i.catalog_item_id = c.catalog_item_id AND i.template = t.key
             ) candidates
             ORDER BY rank LIMIT 1
         ) o ON true
         WHERE c.id = $1
         ORDER BY t.position, t.key",
    )
    .bind(component_id)
    .fetch_all(db)
    .await
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct TemplateFilter {
    /// Only templates for this component type, e.g. `chain`.
    component_type: Option<ComponentType>,
    /// Only templates for this bike or component, with the intervals its
    /// catalog entries give (see `based_on`).
    component_id: Option<Uuid>,
}

/// List suggested service rules.
///
/// Clients offer these when a component is added; nothing is created until
/// the user adopts one with `POST /v1/service-rules` and `template`. A small
/// fixed list, always on one page.
#[utoipa::path(
    get,
    path = "/service-rule-templates",
    tag = "service-rules",
    params(TemplateFilter),
    responses(
        (status = 200, description = "Templates by component type", body = Page<RuleTemplate>),
        (status = 422, description = "`invalid_query` or `unknown_component`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_templates(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(filter): QueryParams<TemplateFilter>,
) -> Result<Json<Page<RuleTemplate>>, ApiError> {
    let mut db = state.db.acquire().await?;
    let templates = match filter.component_id {
        None => load_templates(&mut db, filter.component_type).await?,
        Some(id) => {
            let part = owned_component_type(&mut db, auth.user_id, id).await?;
            templates_for_component(&mut db, id)
                .await?
                .into_iter()
                .filter(|_| part.serviceable())
                .filter(|t| filter.component_type.is_none_or(|c| t.component_type == c))
                .collect()
        }
    };
    Ok(Json(Page::single(templates)))
}

/// Type and subtype of a bike or component of the user, else
/// `unknown_component`.
/// Keys of the templates that fit a bike or part: its type, and a kind its
/// subtype takes (none for a rigid fork).
pub(crate) async fn template_keys_for(
    db: &mut PgConnection,
    user_id: Uuid,
    component_id: Uuid,
) -> Result<Vec<String>, ApiError> {
    let Some(part) = crate::services::part_kind(db, user_id, component_id).await? else {
        return Ok(Vec::new());
    };
    Ok(templates_for_component(db, component_id)
        .await?
        .into_iter()
        .filter(|t| t.kind.check_allowed(&part).is_ok())
        .map(|t| t.key)
        .collect())
}

async fn owned_component_type(
    db: &mut PgConnection,
    user_id: Uuid,
    component_id: Uuid,
) -> Result<PartKind, ApiError> {
    crate::services::part_kind(db, user_id, component_id)
        .await?
        .ok_or(ApiError::invalid("unknown_component"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    const FROM: OffsetDateTime = datetime!(2027-03-01 10:00 UTC);

    fn cycle(distance: i64, moving_time: i64) -> Cycle {
        Cycle {
            counted_from: FROM,
            last_service_id: None,
            distance,
            moving_time,
            deferred: Deferred::default(),
        }
    }

    #[test]
    fn due_at_whichever_interval_comes_first() {
        let rule = Intervals {
            distance: Some(500_000),
            moving_time: None,
            days: Some(30),
        };
        let s = rule.status(&cycle(400_000, 0), FROM + Duration::days(6));
        assert!(!s.due);
        assert_eq!(s.progress, 0.8);
        assert_eq!(s.remaining_distance, Some(100_000));
        assert_eq!(s.remaining_moving_time, None);
        assert_eq!(s.due_by, Some(Timestamp(FROM + Duration::days(30))));
        assert_eq!(s.limiting, Interval::Distance);

        let s = rule.status(&cycle(520_000, 0), FROM + Duration::days(6));
        assert!(s.due);
        assert_eq!(s.remaining_distance, Some(-20_000));
        assert_eq!(s.progress, 1.04);

        // Few rides, but the days ran out.
        let s = rule.status(&cycle(10_000, 0), FROM + Duration::days(30));
        assert!(s.due);
        assert_eq!(s.limiting, Interval::Days);
        assert_eq!(s.progress, 1.0);
    }

    #[test]
    fn moving_time_only() {
        let rule = Intervals {
            distance: None,
            moving_time: Some(50 * 3600),
            days: None,
        };
        let s = rule.status(&cycle(0, 25 * 3600), FROM + Duration::days(400));
        assert!(!s.due);
        assert_eq!(s.progress, 0.5);
        assert_eq!(s.due_by, None);
        assert_eq!(s.limiting, Interval::MovingTime);
    }

    #[test]
    fn deferrals_extend_the_intervals() {
        let rule = Intervals {
            distance: Some(500_000),
            moving_time: None,
            days: Some(30),
        };
        let deferred = Cycle {
            deferred: Deferred {
                count: 1,
                distance: 100_000,
                moving_time: 0,
                days: 6,
            },
            ..cycle(520_000, 0)
        };
        let s = rule.status(&deferred, FROM + Duration::days(31));
        assert!(!s.due);
        assert_eq!(s.remaining_distance, Some(80_000));
        assert_eq!(s.due_by, Some(Timestamp(FROM + Duration::days(36))));
        assert_eq!(s.progress, 0.867);
        assert!(rule.status(&deferred, FROM + Duration::days(36)).due);
    }

    #[test]
    fn policy_by_kind_of_rule() {
        assert_eq!(
            DeferralPolicy::of(ComponentType::Tire, ServiceKind::SealantRefresh),
            (DeferralPolicy::Allowed, None)
        );
        assert_eq!(
            DeferralPolicy::of(ComponentType::Bike, ServiceKind::BrakeBleed),
            (DeferralPolicy::Limited, None)
        );
        assert_eq!(
            DeferralPolicy::of(ComponentType::Chain, ServiceKind::Replace),
            (
                DeferralPolicy::MeasureInstead,
                Some(MeasurementKind::ChainElongation)
            )
        );
        assert_eq!(
            DeferralPolicy::of(ComponentType::Rotor, ServiceKind::Replace),
            (
                DeferralPolicy::MeasureInstead,
                Some(MeasurementKind::RotorThickness)
            )
        );
        // Pads can be judged by eye: defer or measure.
        assert_eq!(
            DeferralPolicy::of(ComponentType::Pads, ServiceKind::PadCheck),
            (DeferralPolicy::Allowed, Some(MeasurementKind::PadThickness))
        );
        // Tread is settled by measuring against a limit, never pushed back.
        assert_eq!(
            DeferralPolicy::of(ComponentType::Tire, ServiceKind::Replace),
            (
                DeferralPolicy::MeasureInstead,
                Some(MeasurementKind::TreadDepth)
            )
        );
        // Nothing to measure on a cassette: the user's judgement counts.
        assert_eq!(
            DeferralPolicy::of(ComponentType::Cassette, ServiceKind::Replace),
            (DeferralPolicy::Allowed, None)
        );
    }

    #[test]
    fn push_back_unit_follows_the_kind() {
        let days_only = Intervals {
            distance: None,
            moving_time: None,
            days: Some(90),
        };
        let both = Intervals {
            distance: Some(5_000_000),
            ..days_only
        };
        assert_eq!(
            days_only.push_back_unit(ServiceKind::SealantRefresh),
            Some(Interval::Days)
        );
        // Wheel work: km first, a maker's time interval allowed.
        assert_eq!(
            days_only.push_back_unit(ServiceKind::HubService),
            Some(Interval::Days)
        );
        assert_eq!(
            both.push_back_unit(ServiceKind::HubService),
            Some(Interval::Distance)
        );
        assert_eq!(
            both.push_back_unit(ServiceKind::BrakeBleed),
            Some(Interval::Days)
        );
        // Suspension: ride hours first, a maker's "or yearly" allowed.
        let hours = Intervals {
            moving_time: Some(180_000),
            ..both
        };
        assert_eq!(
            hours.push_back_unit(ServiceKind::DamperService),
            Some(Interval::MovingTime)
        );
        assert_eq!(
            days_only.push_back_unit(ServiceKind::LowerLegService),
            Some(Interval::Days)
        );
        assert_eq!(
            both.push_back_unit(ServiceKind::AirCanService),
            Some(Interval::Days)
        );
        assert!(days_only.validate_for(ServiceKind::SealantRefresh).is_ok());
        assert_eq!(
            format!(
                "{:?}",
                days_only.validate_for(ServiceKind::Wax).unwrap_err()
            ),
            format!("{:?}", ApiError::invalid("unit_interval_missing"))
        );
    }

    #[test]
    fn kinds_fit_their_component_type() {
        let part = |t: ComponentType, sub: Option<&str>| PartKind {
            r#type: t,
            subtype: sub.map(str::to_owned),
        };
        assert!(
            ServiceKind::Wax
                .check_allowed(&part(ComponentType::Chain, None))
                .is_ok()
        );
        assert!(
            ServiceKind::Wax
                .check_allowed(&part(ComponentType::Rotor, None))
                .is_err()
        );
        assert!(
            ServiceKind::BrakeBleed
                .check_allowed(&part(ComponentType::Bike, None))
                .is_ok()
        );
        assert!(
            ServiceKind::Replace
                .check_allowed(&part(ComponentType::Bike, None))
                .is_err()
        );
        // A rigid fork is not serviceable: it can only be replaced.
        let rigid = part(ComponentType::Fork, Some("rigid"));
        assert!(ServiceKind::LowerLegService.check_allowed(&rigid).is_err());
        assert!(ServiceKind::Check.check_allowed(&rigid).is_err());
        assert!(ServiceKind::Replace.check_allowed(&rigid).is_ok());
        assert!(!rigid.serviceable());
        assert!(part(ComponentType::Fork, Some("air")).serviceable());
        assert!(part(ComponentType::Fork, None).serviceable());
    }

    #[test]
    fn validates_intervals() {
        let none = Intervals {
            distance: None,
            moving_time: None,
            days: None,
        };
        assert_eq!(
            format!("{:?}", none.validate().unwrap_err()),
            format!("{:?}", ApiError::invalid("no_interval"))
        );
        for bad in [
            Intervals {
                distance: Some(0),
                ..none
            },
            Intervals {
                days: Some(-1),
                ..none
            },
            Intervals {
                days: Some(MAX_DAYS + 1),
                ..none
            },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }
}
