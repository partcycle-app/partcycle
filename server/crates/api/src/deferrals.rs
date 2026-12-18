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
    fields::{self, MAX_NOTES_LEN, Timestamp},
    pagination::Page,
    service_rules::{
        self, DeferralPolicy, Filter, Intervals, MAX_DAYS, MAX_DISTANCE, MAX_MOVING_TIME,
        RuleStatus, ServiceRule,
    },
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
    /// The service kind of the rule it pushed back, e.g. `sealant_refresh`.
    #[schema(example = "sealant_refresh")]
    pub kind: String,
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
    kind: String,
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

/// How far to push a rule back, as the user asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Requested {
    /// The same share of every interval, in percent.
    Percent(i64),
    /// Fixed amounts; intervals left out move by the largest share of the
    /// given ones.
    Amounts {
        distance: Option<i64>,
        moving_time: Option<i64>,
        days: Option<i64>,
    },
}

/// What a deferral adds to each interval of a rule.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Extension {
    distance: Option<i64>,
    moving_time: Option<i64>,
    days: Option<i64>,
}

/// `value * num / den`, rounded up, for non-negative values.
fn mul_div_ceil(value: i64, num: i64, den: i64) -> i64 {
    let product = i128::from(value) * i128::from(num);
    let den = i128::from(den);
    i64::try_from((product + den - 1) / den).unwrap_or(i64::MAX)
}

/// Seconds per day.
const DAY: i64 = 86_400;

impl Extension {
    /// The extension for `requested` on a rule with `intervals` in the
    /// state `status` at `now`. Every interval of the rule moves, and an
    /// overdue one first catches up to `now`, so the rule is no longer due
    /// afterwards.
    fn compute(
        intervals: Intervals,
        status: &RuleStatus,
        requested: Requested,
        now: OffsetDateTime,
    ) -> Result<Self, ApiError> {
        let base = [
            intervals.distance,
            intervals.moving_time.map(i64::from),
            intervals.days.map(i64::from),
        ];
        let added: [Option<i64>; 3] = match requested {
            Requested::Percent(p) => {
                if !(1..=100).contains(&p) {
                    return Err(ApiError::invalid("invalid_percent"));
                }
                base.map(|b| b.map(|b| mul_div_ceil(b, p, 100)))
            }
            Requested::Amounts {
                distance,
                moving_time,
                days,
            } => {
                let given = [distance, moving_time, days];
                if given.iter().all(Option::is_none) {
                    return Err(ApiError::invalid("no_extension"));
                }
                // The largest share of its interval among the given amounts,
                // as a fraction amount / interval.
                let mut share: Option<(i64, i64)> = None;
                for (amount, interval) in given.into_iter().zip(base) {
                    let Some(amount) = amount else { continue };
                    let Some(interval) = interval else {
                        return Err(ApiError::invalid("interval_not_on_rule"));
                    };
                    if amount < 1 {
                        return Err(ApiError::invalid("invalid_extension"));
                    }
                    let larger = share.is_none_or(|(a, i)| {
                        i128::from(amount) * i128::from(i) > i128::from(a) * i128::from(interval)
                    });
                    if larger {
                        share = Some((amount, interval));
                    }
                }
                let (num, den) = share.unwrap_or((0, 1));
                let mut added = [None; 3];
                for ((slot, amount), interval) in added.iter_mut().zip(given).zip(base) {
                    *slot = interval.map(|b| amount.unwrap_or_else(|| mul_div_ceil(b, num, den)));
                }
                added
            }
        };
        let overdue_days = status.due_by.map_or(0, |by| {
            let late = (now - by.0).whole_seconds();
            if late < 0 { 0 } else { (late + DAY - 1) / DAY }
        });
        let overdue = [
            status.remaining_distance.map_or(0, |r| (-r).max(0)),
            status.remaining_moving_time.map_or(0, |r| (-r).max(0)),
            overdue_days,
        ];
        let [distance, moving_time, days] =
            [0, 1, 2].map(|i| added[i].map(|a| a.max(1).saturating_add(overdue[i])));
        Ok(Self {
            distance,
            moving_time,
            days,
        })
    }

    /// Checks the totals of the cycle with this extension added: within
    /// the limits of an interval, and for [`DeferralPolicy::Limited`] at
    /// most half of each interval.
    fn check(
        self,
        intervals: Intervals,
        status: &RuleStatus,
        policy: DeferralPolicy,
    ) -> Result<Self, ApiError> {
        let rows = [
            (
                self.distance,
                status.deferred.distance,
                intervals.distance,
                MAX_DISTANCE,
            ),
            (
                self.moving_time,
                status.deferred.moving_time,
                intervals.moving_time.map(i64::from),
                i64::from(MAX_MOVING_TIME),
            ),
            (
                self.days,
                status.deferred.days,
                intervals.days.map(i64::from),
                i64::from(MAX_DAYS),
            ),
        ];
        for (added, before, interval, max) in rows {
            let (Some(added), Some(interval)) = (added, interval) else {
                continue;
            };
            let total = before.saturating_add(added);
            if added > max || total > max {
                return Err(ApiError::invalid("invalid_extension"));
            }
            if policy == DeferralPolicy::Limited && total.saturating_mul(2) > interval {
                return Err(ApiError::conflict("deferral_limit"));
            }
        }
        Ok(self)
    }
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateDeferral {
    /// Push every interval of the rule back by this share of it, 1 to 100,
    /// e.g. `10` or `25`. Instead of the `extend_*` fields.
    #[serde(default)]
    #[schema(example = 25, minimum = 1, maximum = 100)]
    percent: Option<i64>,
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
    fn requested(&self) -> Result<Requested, ApiError> {
        let amounts = self.extend_distance.is_some()
            || self.extend_moving_time.is_some()
            || self.extend_days.is_some();
        match (self.percent, amounts) {
            (Some(p), false) => Ok(Requested::Percent(p)),
            (None, true) => Ok(Requested::Amounts {
                distance: self.extend_distance,
                moving_time: self.extend_moving_time.map(i64::from),
                days: self.extend_days.map(i64::from),
            }),
            (Some(_), true) => Err(ApiError::invalid("percent_and_amounts")),
            (None, false) => Err(ApiError::invalid("no_extension")),
        }
    }
}

/// Push a service rule back after checking the part.
///
/// Records an inspection of the component ("checked, still fine") and
/// pushes the rule's due point back for its current cycle, either by a
/// share of each interval (`percent`, e.g. 10 or 25) or by fixed amounts.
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
        (status = 409, description = "`measure_instead`: wear of this part is measured, record a measurement; `deferral_limit`: a safety-relevant rule cannot move further in this cycle; `rule_not_started`: the rule's `starts_at` lies ahead", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`no_extension`, `percent_and_amounts`, `invalid_percent`, `invalid_extension`, `interval_not_on_rule` or `invalid_notes`", body = Problem, content_type = "application/problem+json"),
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

    let requested = req.requested()?;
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
    let extension = Extension::compute(intervals, &status, requested, now)?
        .check(intervals, &status, policy)?;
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
    .bind(&row.kind)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service_rules::{Cycle, Deferred};
    use time::{Duration, macros::datetime};

    const FROM: OffsetDateTime = datetime!(2027-03-01 10:00 UTC);

    fn rule(distance: Option<i64>, days: Option<i32>) -> Intervals {
        Intervals {
            distance,
            moving_time: None,
            days,
        }
    }

    fn status(
        intervals: Intervals,
        distance: i64,
        deferred: Deferred,
        now: OffsetDateTime,
    ) -> RuleStatus {
        intervals.status(
            &Cycle {
                counted_from: FROM,
                last_service_id: None,
                distance,
                moving_time: 0,
                deferred,
            },
            now,
        )
    }

    fn code(err: &ApiError) -> String {
        format!("{err:?}")
    }

    #[test]
    fn percent_moves_every_interval() {
        let r = rule(Some(3_000_000), Some(90));
        let now = FROM + Duration::days(20);
        let s = status(r, 2_500_000, Deferred::default(), now);
        let e = Extension::compute(r, &s, Requested::Percent(25), now).unwrap();
        assert_eq!(
            e,
            Extension {
                distance: Some(750_000),
                moving_time: None,
                days: Some(23), // 22.5 rounded up
            }
        );
    }

    #[test]
    fn overdue_intervals_catch_up_first() {
        let r = rule(Some(3_000_000), Some(90));
        // 400 km and 5.5 days over.
        let now = FROM + Duration::days(95) + Duration::hours(12);
        let s = status(r, 3_400_000, Deferred::default(), now);
        let e = Extension::compute(r, &s, Requested::Percent(10), now).unwrap();
        assert_eq!(e.distance, Some(400_000 + 300_000));
        assert_eq!(e.days, Some(6 + 9));
        let after = Deferred {
            count: 1,
            distance: e.distance.unwrap(),
            moving_time: 0,
            days: e.days.unwrap(),
        };
        let s = status(r, 3_400_000, after, now);
        assert!(!s.due);
        assert_eq!(s.remaining_distance, Some(300_000));
    }

    #[test]
    fn amounts_carry_their_share_to_the_other_intervals() {
        let r = rule(Some(3_000_000), Some(90));
        let now = FROM + Duration::days(10);
        let s = status(r, 1_000_000, Deferred::default(), now);
        let e = Extension::compute(
            r,
            &s,
            Requested::Amounts {
                distance: Some(600_000),
                moving_time: None,
                days: None,
            },
            now,
        )
        .unwrap();
        // 600 of 3000 km is 20 %: 18 of 90 days.
        assert_eq!(e.days, Some(18));
        assert_eq!(e.distance, Some(600_000));

        let err = Extension::compute(
            r,
            &s,
            Requested::Amounts {
                distance: None,
                moving_time: Some(3600),
                days: None,
            },
            now,
        )
        .unwrap_err();
        assert_eq!(code(&err), code(&ApiError::invalid("interval_not_on_rule")));
    }

    #[test]
    fn safety_rules_move_at_most_half_an_interval() {
        let r = rule(None, Some(365));
        let now = FROM + Duration::days(300);
        let s = status(r, 0, Deferred::default(), now);
        let e = Extension::compute(r, &s, Requested::Percent(25), now).unwrap();
        assert_eq!(e.days, Some(92));
        assert!(e.check(r, &s, DeferralPolicy::Limited).is_ok());

        let before = Deferred {
            count: 1,
            distance: 0,
            moving_time: 0,
            days: 92,
        };
        let s = status(r, 0, before, now);
        let e = Extension::compute(r, &s, Requested::Percent(25), now).unwrap();
        let err = e.check(r, &s, DeferralPolicy::Limited).unwrap_err();
        assert_eq!(code(&err), code(&ApiError::conflict("deferral_limit")));
        assert!(e.check(r, &s, DeferralPolicy::Allowed).is_ok());
    }

    #[test]
    fn rejects_bad_requests() {
        let r = rule(Some(3_000_000), None);
        let s = status(r, 0, Deferred::default(), FROM);
        for p in [0, 101, -5] {
            assert!(Extension::compute(r, &s, Requested::Percent(p), FROM).is_err());
        }
        let huge = Extension::compute(
            r,
            &s,
            Requested::Amounts {
                distance: Some(MAX_DISTANCE + 1),
                moving_time: None,
                days: None,
            },
            FROM,
        )
        .unwrap();
        assert!(huge.check(r, &s, DeferralPolicy::Allowed).is_err());
    }

    #[test]
    fn rounds_up() {
        assert_eq!(mul_div_ceil(90, 25, 100), 23);
        assert_eq!(mul_div_ceil(100, 25, 100), 25);
        assert_eq!(mul_div_ceil(0, 25, 100), 0);
        assert_eq!(mul_div_ceil(i64::MAX, 100, 1), i64::MAX);
    }
}
