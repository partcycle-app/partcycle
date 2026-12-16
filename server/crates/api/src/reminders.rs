//! Email reminders for service rules that became due.
//!
//! A periodic job checks every rule with `notify` on components that are not
//! retired. Each user gets at most one email per run, listing every rule
//! that is due and was not reminded in its current cycle. A rule's cycle
//! starts when a service resets it (or its intervals change), so it is
//! reminded once per cycle, however long it stays overdue.

use std::collections::{BTreeMap, HashMap};

use riverqueue::{Job, JobArgs, WorkContext, WorkOutcome, Worker};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::{OffsetDateTime, macros::format_description};
use uuid::Uuid;

use crate::{
    PRODUCT_NAME,
    mail::{Email, Mailer},
    service_rules::{self, Filter, RuleRow, RuleStatus},
};

pub const QUEUE: &str = "reminders";

/// How often due rules are checked.
pub const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(60 * 60);

#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(kind = "service_reminders", queue = "reminders")]
pub struct ServiceReminders {}

pub struct ReminderWorker {
    pub db: PgPool,
    pub mailer: Mailer,
}

impl Worker<ServiceReminders> for ReminderWorker {
    type Error = anyhow::Error;

    async fn work(
        &self,
        _context: WorkContext,
        _job: Job<ServiceReminders>,
    ) -> anyhow::Result<WorkOutcome> {
        let sent = send_due(&self.db, &self.mailer, OffsetDateTime::now_utc()).await?;
        if sent > 0 {
            tracing::info!(emails = sent, "service reminders sent");
        }
        Ok(WorkOutcome::Complete)
    }
}

/// A due rule as shown in the email.
struct DueRule {
    status: RuleStatus,
    row: RuleRow,
}

/// Sends one email per user with rules that became due, and marks those
/// rules as reminded. A user whose email fails is tried again next run.
/// Returns the number of emails sent.
pub async fn send_due(db: &PgPool, mailer: &Mailer, now: OffsetDateTime) -> anyhow::Result<usize> {
    let mut conn = db.acquire().await?;
    let rows = service_rules::load(&mut conn, Filter::Reminders).await?;
    drop(conn);

    let mut by_user: BTreeMap<Uuid, Vec<DueRule>> = BTreeMap::new();
    for row in rows {
        let status = row.intervals().status(
            row.counted_from,
            row.last_service_id,
            row.distance,
            row.moving_time,
            now,
        );
        let reminded = row.reminded_from == Some(row.counted_from);
        if status.due && !reminded {
            by_user
                .entry(row.user_id)
                .or_default()
                .push(DueRule { status, row });
        }
    }

    let mut sent = 0;
    for (user_id, rules) in by_user {
        match remind(db, mailer, user_id, &rules, now).await {
            Ok(()) => sent += 1,
            Err(err) => {
                tracing::warn!(%user_id, error = ?err, "service reminder failed, retrying next run");
            }
        }
    }
    Ok(sent)
}

async fn remind(
    db: &PgPool,
    mailer: &Mailer,
    user_id: Uuid,
    rules: &[DueRule],
    now: OffsetDateTime,
) -> anyhow::Result<()> {
    let email: String = sqlx::query_scalar("SELECT email FROM app_user WHERE id = $1")
        .bind(user_id)
        .fetch_one(db)
        .await?;
    let ids: Vec<Uuid> = rules.iter().map(|r| r.row.component_id).collect();
    let names = places(db, &ids).await?;
    let items: Vec<Item> = rules
        .iter()
        .map(|r| {
            let (component, bike) = names.get(&r.row.component_id).cloned().unwrap_or_default();
            Item {
                component,
                bike,
                kind: r.row.kind.clone(),
                details: details(&r.row, &r.status, now),
            }
        })
        .collect();
    mailer.send(compose(email, &items)).await?;
    let rule_ids: Vec<Uuid> = rules.iter().map(|r| r.row.id).collect();
    let cycles: Vec<OffsetDateTime> = rules.iter().map(|r| r.row.counted_from).collect();
    sqlx::query(
        "UPDATE service_rule r SET reminded_from = c.counted_from
         FROM unnest($1::uuid[], $2::timestamptz[]) AS c (id, counted_from)
         WHERE r.id = c.id",
    )
    .bind(&rule_ids)
    .bind(&cycles)
    .execute(db)
    .await?;
    Ok(())
}

/// Each component's name and the name of the bike it currently hangs on
/// (through any number of levels), if any.
async fn places(
    db: &PgPool,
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

/// One line of the email.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    component: String,
    bike: Option<String>,
    kind: String,
    /// E.g. `520 of 500 km, 12 of 30 days since 1 Mar 2027`.
    details: String,
}

/// What a rule used of each of its intervals.
fn details(row: &RuleRow, status: &RuleStatus, now: OffsetDateTime) -> String {
    let mut parts = Vec::new();
    if let Some(d) = row.interval_distance {
        parts.push(format!("{} of {} km", km(status.distance), km(d)));
    }
    if let Some(t) = row.interval_moving_time {
        parts.push(format!(
            "{} of {} h",
            status.moving_time / 3600,
            i64::from(t) / 3600
        ));
    }
    if let Some(d) = row.interval_days {
        let days = (now - row.counted_from).whole_days().max(0);
        parts.push(format!("{days} of {d} days"));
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

/// Text for a header: no line breaks or other control characters.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn label(kind: &str) -> String {
    kind.replace('_', " ")
}

fn compose(to: String, items: &[Item]) -> Email {
    let subject = match items {
        [one] => one_line(&format!(
            "Maintenance due: {} ({})",
            label(&one.kind),
            one.component
        )),
        many => format!("{} maintenance tasks due", many.len()),
    };
    let mut body = String::from("Hi,\n\n");
    body.push_str(if items.len() == 1 {
        "this maintenance is due:\n\n"
    } else {
        "these maintenance tasks are due:\n\n"
    });
    for item in items {
        let place = match &item.bike {
            Some(bike) => format!("{} on {}", item.component, bike),
            None => item.component.clone(),
        };
        body.push_str(&format!(
            "- {}: {}\n  {}\n",
            one_line(&place),
            label(&item.kind),
            item.details
        ));
    }
    body.push_str(&format!(
        "\nRecord the service in {PRODUCT_NAME} to reset the reminder. \
         You will not get another one for it until then.\n\
         To stop these emails for a rule, turn off its reminder in {PRODUCT_NAME}.\n"
    ));
    Email { to, subject, body }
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
        }
    }

    #[test]
    fn describes_each_interval() {
        let r = row();
        let now = datetime!(2027-03-13 09:00 UTC);
        let status = r
            .intervals()
            .status(r.counted_from, None, r.distance, 0, now);
        assert_eq!(
            details(&r, &status, now),
            "520 of 500 km, 11 of 30 days since 1 Mar 2027"
        );
    }

    #[test]
    fn one_item_names_it_in_the_subject() {
        let item = Item {
            component: "Front\ntyre".into(),
            bike: Some("Gravel".into()),
            kind: "sealant_refresh".into(),
            details: "35 of 30 days since 1 Mar 2027".into(),
        };
        let email = compose("rider@example.com".into(), std::slice::from_ref(&item));
        assert_eq!(
            email.subject,
            "Maintenance due: sealant refresh (Front tyre)"
        );
        assert!(
            email
                .body
                .contains("- Front tyre on Gravel: sealant refresh\n  35 of 30 days")
        );

        let email = compose("rider@example.com".into(), &[item.clone(), item]);
        assert_eq!(email.subject, "2 maintenance tasks due");
    }
}
