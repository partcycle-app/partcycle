//! Recording and reading deferrals in the database.

use domain::{
    deferral::{Extension, Requested},
    rule::DeferralPolicy,
    service::ServiceKind,
    timestamp::Timestamp,
};
use serde::Serialize;
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::ApiError,
    fields::{self, MAX_NOTES_LEN},
    maintenance::rules::store::{self as rules, Filter, ServiceRule},
};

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

/// Records that the user checked the part of the rule `id` and pushes the
/// rule back by `requested`.
pub async fn create(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    requested: Requested,
    notes: Option<&str>,
) -> Result<CreatedDeferral, ApiError> {
    // Deferrals of one rule one after the other, so the limit holds.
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
    let row = rules::load(&mut *db, Filter::Rule { user_id, id })
        .await?
        .pop()
        .ok_or_else(ApiError::not_found)?;

    // Push back only in the rule's unit (see `ServiceRule::push_back_unit`);
    // the other intervals move along by the same share.
    let unit = row
        .intervals()
        .push_back_unit(row.kind)
        .unwrap_or(row.kind.push_back_units()[0]);
    requested.check_unit(unit).map_err(ApiError::violation)?;
    let notes = fields::optional_text(notes, MAX_NOTES_LEN, "invalid_notes")?;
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
    .fetch_one(&mut *db)
    .await?;
    // A new due point: remind again once it is reached.
    sqlx::query("UPDATE service_rule SET reminded_from = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *db)
        .await?;
    let rule = rules::load_one(&mut *db, user_id, id).await?;
    Ok(CreatedDeferral {
        deferral: deferral.into(),
        rule,
    })
}

/// The deferrals of the rule's component and kind, newest first.
pub async fn of_rule(
    db: &mut PgConnection,
    user_id: Uuid,
    rule_id: Uuid,
) -> Result<Vec<Deferral>, ApiError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM service_rule r JOIN component c ON c.id = r.component_id
                        WHERE r.id = $1 AND c.user_id = $2)",
    )
    .bind(rule_id)
    .bind(user_id)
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
    .bind(rule_id)
    .fetch_all(&mut *db)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

/// Deletes a deferral of the user; `404` if there is none.
pub async fn delete(db: impl PgExecutor<'_>, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM service_rule_deferral d USING component c
         WHERE d.id = $1 AND c.id = d.component_id AND c.user_id = $2",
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
