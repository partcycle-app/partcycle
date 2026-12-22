//! "Checked, still fine": pushing a service rule's due point back after the
//! user inspected the part.
//!
//! A deferral adds to the rule's intervals until the next service of its
//! kind starts a new cycle; the intervals themselves stay. It is stored as
//! an inspection of the component with the usage seen at that point, so it
//! shows in the component's history and can later refine intervals.
//!
//! Whether a rule may be deferred depends on its kind (see
//! [`DeferralPolicy`]): parts whose wear is measured objectively get a
//! measurement instead, and safety-relevant work can be pushed back by at
//! most half of each interval per cycle.

use axum::{Json, extract::State, http::StatusCode};
use domain::{
    deferral::{Extension, Requested},
    rule::DeferralPolicy,
    service::ServiceKind,
    timestamp::Timestamp,
};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, JsonBody, Problem},
    fields::{self, MAX_NOTES_LEN},
    pagination::Page,
    service_rules::{self, Filter, ServiceRule},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_deferrals, create_deferral))
        .routes(routes!(delete_deferral))
}

/// An inspection after which the user pushed a rule's due point back.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Deferral {
    pub id: Uuid,
    /// The bike or component that was inspected.
    pub component_id: Uuid,
    /// The service kind of the rule it pushed back.
    pub kind: ServiceKind,
    pub inspected_at: Timestamp,
    /// Metres added to the distance interval for the current cycle. Where
    /// the rule was overdue, this includes the overdue part, so the new due
    /// point lies ahead of the inspection.
    pub extend_distance: Option<i64>,
    /// Seconds added to the moving time interval.
    pub extend_moving_time: Option<i32>,
    /// Days added to the days interval.
    pub extend_days: Option<i32>,
    /// The rule's intervals at the inspection.
    pub interval_distance: Option<i64>,
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    /// Metres ridden in the cycle up to the inspection.
    pub used_distance: i64,
    /// Seconds ridden in the cycle up to the inspection.
    pub used_moving_time: i64,
    pub notes: Option<String>,
    pub created_at: Timestamp,
}

/// A new deferral with the rule's state after it.
#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedDeferral {
    #[serde(flatten)]
    pub deferral: Deferral,
    /// The rule, now pushed back.
    pub rule: ServiceRule,
}

#[derive(Debug, sqlx::FromRow)]
struct DeferralRow {
    id: Uuid,
    component_id: Uuid,
    kind: ServiceKind,
    inspected_at: OffsetDateTime,
    extend_distance: Option<i64>,
    extend_moving_time: Option<i32>,
    extend_days: Option<i32>,
    interval_distance: Option<i64>,
    interval_moving_time: Option<i32>,
    interval_days: Option<i32>,
    used_distance: i64,
    used_moving_time: i64,
    notes: Option<String>,
    created_at: OffsetDateTime,
}

impl From<DeferralRow> for Deferral {
    fn from(r: DeferralRow) -> Self {
        Self {
            id: r.id,
            component_id: r.component_id,
            kind: r.kind,
            inspected_at: r.inspected_at.into(),
            extend_distance: r.extend_distance,
            extend_moving_time: r.extend_moving_time,
            extend_days: r.extend_days,
            interval_distance: r.interval_distance,
            interval_moving_time: r.interval_moving_time,
            interval_days: r.interval_days,
            used_distance: r.used_distance,
            used_moving_time: r.used_moving_time,
            notes: r.notes,
            created_at: r.created_at.into(),
        }
    }
}

const COLUMNS: &str = "d.id, d.component_id, d.kind, d.inspected_at, d.extend_distance,
     d.extend_moving_time, d.extend_days, d.interval_distance, d.interval_moving_time,
     d.interval_days, d.used_distance, d.used_moving_time, d.notes, d.created_at";

#[derive(Debug, Deserialize, ToSchema)]
struct CreateDeferral {
    /// Metres. Intervals of the rule that are left out move by the same
    /// share of their length as the largest one given.
    #[serde(default)]
    #[schema(minimum = 1)]
    extend_distance: Option<i64>,
    /// Seconds.
    #[serde(default)]
    #[schema(minimum = 1)]
    extend_moving_time: Option<i32>,
    #[serde(default)]
    #[schema(minimum = 1)]
    extend_days: Option<i32>,
    /// What the inspection found, e.g. "tread still fine, no cuts".
    #[serde(default)]
    notes: Option<String>,
}

impl CreateDeferral {
    fn requested(&self) -> Requested {
        Requested {
            distance: self.extend_distance,
            moving_time: self.extend_moving_time.map(i64::from),
            days: self.extend_days.map(i64::from),
        }
    }
}

/// Push a service rule back after checking the part.
///
/// Records an inspection of the component ("checked, still fine") and
/// pushes the rule's due point back for its current cycle by a fixed amount
/// in the rule's `push_back_unit` (`extend_distance` for waxing,
/// `extend_days` for sealant); other units are refused (`422 wrong_unit`).
/// Every interval of the rule moves, and one that is overdue first catches
/// up to now, so the rule is no longer due afterwards. The next service of
/// the rule's kind starts a fresh cycle without the extension. The rule is
/// reminded again when it becomes due again.
///
/// Allowed for rules whose `deferral` is `allowed`; `limited` rules
/// (safety-relevant work such as bleeding brakes) can move at most half of
/// each interval per cycle; for `measure_instead` rules record the
/// measurement named in `measured_by`.
#[utoipa::path(
    post,
    path = "/service-rules/{id}/deferrals",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    request_body = CreateDeferral,
    responses(
        (status = 201, description = "Recorded; with the rule's new state", body = CreatedDeferral),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`measure_instead`: wear of this part only shows with a tool, record a measurement; `deferral_limit`: a safety-relevant rule cannot move further in this cycle; `rule_not_started`: the rule's `starts_at` lies ahead", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`no_extension`, `wrong_unit` (only the rule's `push_back_unit`), `invalid_extension`, `interval_not_on_rule` or `invalid_notes`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_deferral(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<CreateDeferral>,
) -> Result<(StatusCode, Json<CreatedDeferral>), ApiError> {
    let mut tx = state.db.begin().await?;
    // Deferrals of one rule one after the other, so the limit holds.
    sqlx::query(
        "SELECT r.id FROM service_rule r JOIN component c ON c.id = r.component_id
         WHERE r.id = $1 AND c.user_id = $2
         FOR UPDATE OF r",
    )
    .bind(id)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let row = service_rules::load(
        &mut tx,
        Filter::Rule {
            user_id: auth.user_id,
            id,
        },
    )
    .await?
    .pop()
    .ok_or_else(ApiError::not_found)?;

    let requested = req.requested();
    // Push back only in the rule's unit (see `ServiceRule::push_back_unit`);
    // the other intervals move along by the same share.
    let unit = row
        .intervals()
        .push_back_unit(row.kind)
        .unwrap_or(row.kind.push_back_units()[0]);
    requested.check_unit(unit).map_err(ApiError::violation)?;
    let notes = fields::optional_text(req.notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?;
    let (policy, _) = row.policy();
    if policy == DeferralPolicy::MeasureInstead {
        return Err(ApiError::conflict("measure_instead"));
    }
    let now = OffsetDateTime::now_utc();
    if row.counted_from > now {
        return Err(ApiError::conflict("rule_not_started"));
    }
    let intervals = row.intervals();
    let status = row.status(now);
    let extension = Extension::compute(intervals, &status, requested, now)
        .and_then(|e| e.check(intervals, &status, policy))
        .map_err(ApiError::violation)?;
    let to_i32 = |v: Option<i64>| {
        v.map(i32::try_from)
            .transpose()
            .map_err(|_| ApiError::invalid("invalid_extension"))
    };

    let deferral: DeferralRow = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO service_rule_deferral AS d
             (component_id, kind, inspected_at, extend_distance, extend_moving_time,
              extend_days, interval_distance, interval_moving_time, interval_days,
              used_distance, used_moving_time, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         RETURNING {COLUMNS}"
    )))
    .bind(row.component_id)
    .bind(row.kind)
    .bind(now)
    .bind(extension.distance)
    .bind(to_i32(extension.moving_time)?)
    .bind(to_i32(extension.days)?)
    .bind(intervals.distance)
    .bind(intervals.moving_time)
    .bind(intervals.days)
    .bind(status.distance)
    .bind(status.moving_time)
    .bind(notes)
    .fetch_one(&mut *tx)
    .await?;
    // A new due point: remind again once it is reached.
    sqlx::query("UPDATE service_rule SET reminded_from = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let rule = service_rules::load_one(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(CreatedDeferral {
            deferral: deferral.into(),
            rule,
        }),
    ))
}

/// List the inspections that pushed a rule back.
///
/// All deferrals of the rule's component and kind, newest first, also
/// those of earlier cycles (before `status.counted_from`). A rule is
/// deferred a few times per cycle at most, so this is a single page.
#[utoipa::path(
    get,
    path = "/service-rules/{id}/deferrals",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    responses(
        (status = 200, description = "Deferrals, newest first", body = Page<Deferral>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_deferrals(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<Page<Deferral>>, ApiError> {
    let mut db = state.db.acquire().await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM service_rule r JOIN component c ON c.id = r.component_id
                        WHERE r.id = $1 AND c.user_id = $2)",
    )
    .bind(id)
    .bind(auth.user_id)
    .fetch_one(&mut *db)
    .await?;
    if !exists {
        return Err(ApiError::not_found());
    }
    let rows: Vec<DeferralRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS}
         FROM service_rule r
         JOIN service_rule_deferral d ON d.component_id = r.component_id AND d.kind = r.kind
         WHERE r.id = $1
         ORDER BY d.inspected_at DESC, d.id DESC"
    )))
    .bind(id)
    .fetch_all(&mut *db)
    .await?;
    Ok(Json(Page::single(
        rows.into_iter().map(Into::into).collect(),
    )))
}

/// Delete a deferral, e.g. one recorded by mistake.
///
/// The rule it pushed back is due as before again.
#[utoipa::path(
    delete,
    path = "/service-rule-deferrals/{id}",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Deferral id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_deferral(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM service_rule_deferral d USING component c
         WHERE d.id = $1 AND c.id = d.component_id AND c.user_id = $2",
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
