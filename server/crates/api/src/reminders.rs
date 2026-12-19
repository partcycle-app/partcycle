//! Reminders for service rules that became due.
//!
//! A periodic job checks every rule with `notify` on components that are not
//! retired. Each user gets at most one notification per run (see
//! [`crate::notifications`]), listing every rule that is due and was not
//! reminded in its current cycle. A rule's cycle
//! starts when a service resets it (or its intervals change), so it is
//! reminded once per cycle, however long it stays overdue.
//!
//! A user who snoozes the reminder gets it again later for the rules that
//! are still due then ([`still_due`]).

use std::collections::{BTreeMap, HashMap};

use riverqueue::{Job, JobArgs, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use time::{OffsetDateTime, macros::format_description};
use uuid::Uuid;

use crate::{
    auth::UnitSystem,
    notifications::{Notification, Notifier, ServiceDue, service_due::DueItem},
    service_rules::{self, Filter, RuleRow, RuleStatus},
};

pub const QUEUE: &str = "reminders";

/// How often due rules are checked.
pub const CHECK_EVERY: std::time::Duration = std::time::Duration::from_hours(1);

/// Job: find due rules and notify their users. Periodic, so a failed run is
/// not retried for long: the next one comes within the hour.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(kind = "service_reminders", queue = "reminders", max_attempts = 3)]
pub struct ServiceReminders {}

pub struct ReminderWorker {
    pub db: PgPool,
}

impl Worker<ServiceReminders> for ReminderWorker {
    type Error = anyhow::Error;

    fn timeout(&self, _job: &Job<ServiceReminders>) -> WorkerTimeout {
        // Only database work; sending is up to the notification jobs.
        WorkerTimeout::After(std::time::Duration::from_mins(5))
    }

    async fn work(
        &self,
        context: WorkContext,
        _job: Job<ServiceReminders>,
    ) -> anyhow::Result<WorkOutcome> {
        let jobs = context
            .client()
            .ok_or_else(|| anyhow::anyhow!("job context without client"))?;
        let queued = queue_due(&self.db, jobs, OffsetDateTime::now_utc()).await?;
        if queued > 0 {
            tracing::info!(notifications = queued, "service reminders queued");
        }
        Ok(WorkOutcome::Complete)
    }
}

/// A due rule as shown in the notification.
struct DueRule {
    status: RuleStatus,
    row: RuleRow,
}

/// Creates one notification per user with rules that became due, and marks
/// those rules as reminded in the same transaction. Runs that overlap (a
/// rescued job next to a new one, several machines) cannot notify twice:
/// the mark is claimed row by row, and a rule another run claimed first is
/// left out. Returns the number of notifications created.
pub async fn queue_due(
    db: &PgPool,
    jobs: &riverqueue::Client,
    now: OffsetDateTime,
) -> anyhow::Result<usize> {
    let mut conn = db.acquire().await?;
    let rows = service_rules::load(&mut conn, Filter::Reminders).await?;
    drop(conn);

    let mut by_user: BTreeMap<Uuid, Vec<DueRule>> = BTreeMap::new();
    for row in rows {
        let status = row.status(now);
        let reminded = row.reminded_from == Some(row.counted_from);
        if status.due && !reminded {
            by_user
                .entry(row.user_id)
                .or_default()
                .push(DueRule { status, row });
        }
    }

    let mut queued = 0;
    for (user_id, rules) in by_user {
        if remind(db, jobs, user_id, rules, now).await? {
            queued += 1;
        }
    }
    Ok(queued)
}

/// Claims `rules` and creates the user's notification, all or nothing.
/// `false` if another run claimed every rule first.
async fn remind(
    db: &PgPool,
    jobs: &riverqueue::Client,
    user_id: Uuid,
    rules: Vec<DueRule>,
    now: OffsetDateTime,
) -> anyhow::Result<bool> {
    let mut tx = db.begin().await?;
    let rule_ids: Vec<Uuid> = rules.iter().map(|r| r.row.id).collect();
    let cycles: Vec<OffsetDateTime> = rules.iter().map(|r| r.row.counted_from).collect();
    // A concurrent run waits here for the row locks and then sees our mark.
    let claimed: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE service_rule r SET reminded_from = c.counted_from
         FROM unnest($1::uuid[], $2::timestamptz[]) AS c (id, counted_from)
         WHERE r.id = c.id AND r.reminded_from IS DISTINCT FROM c.counted_from
         RETURNING r.id",
    )
    .bind(&rule_ids)
    .bind(&cycles)
    .fetch_all(&mut *tx)
    .await?;
    let rules: Vec<DueRule> = rules
        .into_iter()
        .filter(|r| claimed.contains(&r.row.id))
        .collect();
    if rules.is_empty() {
        return Ok(false);
    }

    let items = due_items(&mut tx, user_id, &rules, now).await?;
    Notifier::create(
        &mut tx,
        jobs,
        user_id,
        &Notification::ServiceDue(ServiceDue { items }),
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// The notification items for `rules` of `user_id`.
async fn due_items(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    rules: &[DueRule],
    now: OffsetDateTime,
) -> sqlx::Result<Vec<DueItem>> {
    let ids: Vec<Uuid> = rules.iter().map(|r| r.row.component_id).collect();
    let names = places(tx, &ids).await?;
    let units: UnitSystem = sqlx::query_scalar("SELECT unit_system FROM app_user WHERE id = $1")
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await?;
    Ok(rules
        .iter()
        .map(|r| {
            let (component, bike) = names.get(&r.row.component_id).cloned().unwrap_or_default();
            DueItem {
                rule_id: Some(r.row.id),
                component,
                bike,
                kind: r.row.kind.clone(),
                details: details(&r.row, &r.status, units, now),
            }
        })
        .collect())
}

/// A snoozed reminder as it would be at `now`: the rules of `due` (only
/// those in `only`, if given) that still send reminders and are still due,
/// with their usage by then. `None` if none is (serviced, deferred, muted
/// or deleted meanwhile).
pub async fn still_due(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    due: &ServiceDue,
    only: Option<&[Uuid]>,
    now: OffsetDateTime,
) -> sqlx::Result<Option<ServiceDue>> {
    let wanted: Vec<Uuid> = due
        .items
        .iter()
        .filter_map(|i| i.rule_id)
        .filter(|id| only.is_none_or(|only| only.contains(id)))
        .collect();
    if wanted.is_empty() {
        return Ok(None);
    }
    let rules: Vec<DueRule> = service_rules::load(tx, Filter::UserReminders(user_id))
        .await?
        .into_iter()
        .filter(|row| wanted.contains(&row.id))
        .map(|row| DueRule {
            status: row.status(now),
            row,
        })
        .filter(|r| r.status.due)
        .collect();
    if rules.is_empty() {
        return Ok(None);
    }
    let items = due_items(tx, user_id, &rules, now).await?;
    Ok(Some(ServiceDue { items }))
}

/// Each component's name and the name of the bike it currently hangs on
/// (through any number of levels), if any.
pub(crate) async fn places(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, (String, Option<String>)>> {
    let rows: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "WITH RECURSIVE up (component_id, node_id, depth) AS (
             SELECT id, id, 0 FROM component WHERE id = ANY ($1)
           UNION ALL
             SELECT u.component_id, m.parent_id, u.depth + 1
             FROM up u
             JOIN mount m ON m.child_id = u.node_id AND m.unmounted_at IS NULL
             WHERE u.depth < 16
         )
         SELECT DISTINCT ON (u.component_id)
                u.component_id, c.name,
                CASE WHEN top.type = 'bike' AND top.id <> c.id THEN top.name END
         FROM up u
         JOIN component c ON c.id = u.component_id
         JOIN component top ON top.id = u.node_id
         ORDER BY u.component_id, u.depth DESC",
    )
    .bind(ids)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, bike)| (id, (name, bike)))
        .collect())
}

/// What a rule used of each of its intervals (with deferrals added),
/// distances in `units`.
fn details(row: &RuleRow, status: &RuleStatus, units: UnitSystem, now: OffsetDateTime) -> String {
    let deferred = status.deferred;
    let mut parts = Vec::new();
    if let Some(d) = row.interval_distance {
        let d = d.saturating_add(deferred.distance);
        let (used, limit, unit) = match units {
            UnitSystem::Metric => (km(status.distance), km(d), "km"),
            UnitSystem::Imperial => (miles(status.distance), miles(d), "mi"),
        };
        parts.push(format!("{used} of {limit} {unit}"));
    }
    if let Some(t) = row.interval_moving_time {
        parts.push(format!(
            "{} of {} h",
            status.moving_time / 3600,
            i64::from(t).saturating_add(deferred.moving_time) / 3600
        ));
    }
    if let Some(d) = row.interval_days {
        let days = (now - row.counted_from).whole_days().max(0);
        let limit = i64::from(d).saturating_add(deferred.days);
        parts.push(format!("{days} of {limit} days"));
    }
    let since = row
        .counted_from
        .to_offset(time::UtcOffset::UTC)
        .format(format_description!(
            "[day padding:none] [month repr:short] [year]"
        ))
        .unwrap_or_default();
    format!("{} since {since}", parts.join(", "))
}

/// Metres as whole kilometres, rounded.
fn km(metres: i64) -> i64 {
    (metres + 500).div_euclid(1000)
}

/// Metres as whole miles (1609.344 m), rounded.
fn miles(metres: i64) -> i64 {
    (metres * 1000 + 804_672).div_euclid(1_609_344)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    fn row() -> RuleRow {
        RuleRow {
            id: Uuid::nil(),
            user_id: Uuid::nil(),
            component_id: Uuid::nil(),
            component_type: "tire".into(),
            kind: "sealant_refresh".into(),
            interval_distance: Some(500_000),
            interval_moving_time: None,
            interval_days: Some(30),
            notify: true,
            reminded_from: None,
            starts_at: datetime!(2027-03-01 10:00 UTC),
            created_at: datetime!(2027-03-01 10:00 UTC),
            counted_from: datetime!(2027-03-01 10:00 UTC),
            last_service_id: None,
            distance: 520_400,
            moving_time: 0,
            deferred_count: 0,
            deferred_distance: 0,
            deferred_moving_time: 0,
            deferred_days: 0,
        }
    }

    #[test]
    fn describes_each_interval() {
        let r = row();
        let now = datetime!(2027-03-13 09:00 UTC);
        let status = r.status(now);
        assert_eq!(
            details(&r, &status, UnitSystem::Metric, now),
            "520 of 500 km, 11 of 30 days since 1 Mar 2027"
        );
        assert_eq!(
            details(&r, &status, UnitSystem::Imperial, now),
            "323 of 311 mi, 11 of 30 days since 1 Mar 2027"
        );
    }

    #[test]
    fn rounds_miles() {
        assert_eq!(miles(0), 0);
        assert_eq!(miles(804), 0);
        assert_eq!(miles(805), 1);
        assert_eq!(miles(1_609), 1);
        assert_eq!(miles(1_609_344), 1_000);
        assert_eq!(miles(500_000), 311);
    }
}
