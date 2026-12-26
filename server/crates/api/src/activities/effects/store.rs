//! Reading the effects of a ride from the database.

use std::collections::HashMap;

use domain::{part::ComponentType, rule::RuleStatus, service::ServiceKind, timestamp::Timestamp};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    activities::store::Activity,
    components::usage::{self, Span, Usage},
    error::ApiError,
    maintenance::rules::as_of::{self, RuleAsOf},
};

/// What an activity did to the parts of its bike.
#[derive(Debug, Serialize, ToSchema)]
pub struct ActivityEffects {
    /// The bike and every part mounted on it when the activity started, at
    /// any depth, also those that hang elsewhere today; parents come before
    /// their parts. Empty while the activity has no bike.
    pub parts: Vec<PartEffect>,
}

/// What an activity did to one part.
#[derive(Debug, Serialize, ToSchema)]
pub struct PartEffect {
    pub id: Uuid,
    pub r#type: ComponentType,
    pub name: String,
    /// What it was mounted on; the bike for a part older than the one it hangs
    /// on, while that was not there yet. `null` for the bike.
    pub parent_id: Option<Uuid>,
    /// The slot it was in; `null` for the bike.
    pub slot: Option<String>,
    /// What the part counted of the activity; `null` if its type does not
    /// count this type of activity, e.g. tyres a `virtual_ride`.
    pub counted: Option<Usage>,
    /// Usage of the part up to and including the activity.
    pub usage_after: Usage,
    /// Its service rules that count distance or moving time, closest to due
    /// first. Without rules that count days only, those that started after
    /// the activity, and all rules of parts that did not count it.
    pub rules: Vec<RuleEffect>,
}

/// A service rule before and after an activity.
#[derive(Debug, Serialize, ToSchema)]
pub struct RuleEffect {
    pub id: Uuid,
    pub kind: ServiceKind,
    /// Metres, as set today.
    #[schema(example = 400_000)]
    pub interval_distance: Option<i64>,
    /// Seconds, as set today.
    pub interval_moving_time: Option<i32>,
    /// Days, as set today.
    pub interval_days: Option<i32>,
    /// The state without the activity.
    pub before: RuleStatus,
    /// The state with it. Days count up to the start of the activity in
    /// both, so they differ only by the activity.
    pub after: RuleStatus,
    /// The service that ended this cycle after the activity, `null` while
    /// it is still the current one.
    pub reset_by: Option<ResetBy>,
}

/// The service that reset a rule.
#[derive(Debug, Serialize, ToSchema)]
pub struct ResetBy {
    pub service_id: Uuid,
    pub performed_at: Timestamp,
}

/// A part that was on the bike.
#[derive(sqlx::FromRow)]
struct PartRow {
    id: Uuid,
    r#type: ComponentType,
    name: String,
    parent_id: Option<Uuid>,
    slot: Option<String>,
    counts: bool,
}

/// The bike and everything mounted on it at `at`, parents before their parts.
///
/// A part can be older than the one it hangs on (`before_parent` of a mount).
/// While that one was not there yet, the part hangs on the bike.
async fn parts_at(
    db: &mut PgConnection,
    bike_id: Uuid,
    at: OffsetDateTime,
    activity: &Activity,
) -> sqlx::Result<Vec<PartRow>> {
    let mut parts: Vec<PartRow> = sqlx::query_as(
        "WITH there AS (
             SELECT p.component_id AS id
             FROM part_on_bike(ARRAY(
                 SELECT c.id FROM component c
                 JOIN component bike ON bike.user_id = c.user_id
                 WHERE bike.id = $1)) p
             WHERE p.bike_id = $1 AND p.during @> $2
         )
         SELECT c.id, c.type, c.name, m.slot,
                CASE WHEN m.parent_id IN (SELECT id FROM there) THEN m.parent_id
                     WHEN c.id <> $1 THEN $1 END AS parent_id,
                $3 = ANY (t.counted_activity_types) AS counts
         FROM there
         JOIN component c ON c.id = there.id
         JOIN component_type t ON t.key = c.type
         LEFT JOIN mount m
                ON m.child_id = c.id AND tstzrange(m.mounted_at, m.unmounted_at) @> $2
         LEFT JOIN component p ON p.id = m.parent_id
         LEFT JOIN slot s ON s.parent_type = p.type AND s.key = m.slot
         ORDER BY s.position, c.id",
    )
    .bind(bike_id)
    .bind(at)
    .bind(activity.r#type)
    .fetch_all(db)
    .await?;

    let parents: HashMap<Uuid, Option<Uuid>> = parts.iter().map(|p| (p.id, p.parent_id)).collect();
    // The bound only guards against corrupt data, mounting rejects cycles.
    let depth = |part: &PartRow| {
        std::iter::successors(part.parent_id, |id| parents.get(id).copied().flatten())
            .take(16)
            .count()
    };
    parts.sort_by_cached_key(depth);
    Ok(parts)
}

/// Adds what the activity counted for.
fn with(usage: Usage, counted: Usage) -> Usage {
    Usage {
        distance: usage.distance.saturating_add(counted.distance),
        moving_time: usage.moving_time.saturating_add(counted.moving_time),
    }
}

fn rule_effect(rule: RuleAsOf, before: Usage, counted: Usage, at: OffsetDateTime) -> RuleEffect {
    RuleEffect {
        before: rule.status(before, at),
        after: rule.status(with(before, counted), at),
        id: rule.id,
        kind: rule.kind,
        interval_distance: rule.interval_distance,
        interval_moving_time: rule.interval_moving_time,
        interval_days: rule.interval_days,
        reset_by: rule
            .reset_by
            .zip(rule.reset_at)
            .map(|(service_id, performed_at)| ResetBy {
                service_id,
                performed_at: performed_at.into(),
            }),
    }
}

/// The effects of `activity`.
pub async fn load(db: &mut PgConnection, activity: &Activity) -> Result<ActivityEffects, ApiError> {
    let Some(bike_id) = activity.bike_id else {
        return Ok(ActivityEffects { parts: Vec::new() });
    };
    let at = activity.started_at.0;
    let ride = Usage {
        distance: activity.distance,
        moving_time: activity.moving_time,
    };
    let parts = parts_at(&mut *db, bike_id, at, activity).await?;
    let counting: Vec<Uuid> = parts.iter().filter(|p| p.counts).map(|p| p.id).collect();
    let rules = as_of::load(&mut *db, &counting, at).await?;

    // One query for both: usage of the parts since ever, and of the rules
    // since their cycle began. Rides never overlap, so the ones that
    // started earlier are all there was before this one.
    let spans: Vec<Span> = parts
        .iter()
        .map(|p| Span {
            component_id: p.id,
            from: None,
        })
        .chain(rules.iter().map(|r| Span {
            component_id: r.component_id,
            from: (!r.whole_life).then_some(r.counted_from),
        }))
        .collect();
    let mut before = usage::within(&mut *db, &spans, at).await?.into_iter();
    let part_usage: Vec<Usage> = before.by_ref().take(parts.len()).collect();

    let mut by_part: HashMap<Uuid, Vec<RuleEffect>> = HashMap::new();
    for (rule, before) in rules.into_iter().zip(before) {
        by_part
            .entry(rule.component_id)
            .or_default()
            .push(rule_effect(rule, before, ride, at));
    }
    for rules in by_part.values_mut() {
        rules.sort_by(|a, b| b.after.progress.total_cmp(&a.after.progress));
    }

    let parts = parts
        .into_iter()
        .zip(part_usage)
        .map(|(part, before)| {
            let counted = part.counts.then_some(ride);
            PartEffect {
                rules: by_part.remove(&part.id).unwrap_or_default(),
                id: part.id,
                r#type: part.r#type,
                name: part.name,
                parent_id: part.parent_id,
                slot: part.slot,
                counted,
                usage_after: with(before, counted.unwrap_or_default()),
            }
        })
        .collect();
    Ok(ActivityEffects { parts })
}
