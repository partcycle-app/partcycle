//! The email for [`ServiceDue`].

use time::macros::format_description;

use super::{Mail, km, miles, one_line};
use crate::{
    PRODUCT_NAME,
    auth::UnitSystem,
    notifications::{ServiceDue, service_due::DueItem},
};

/// The email, distances in `units`; `snooze` is the link to be reminded
/// later, if there is one.
pub(super) fn mail(due: &ServiceDue, units: UnitSystem, snooze: Option<&str>) -> Mail {
    let items = &due.items;
    let subject = match items.as_slice() {
        [one] => one_line(&format!(
            "Maintenance due: {} ({})",
            label(one),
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
            label(item),
            details(item, units)
        ));
    }
    if let Some(link) = snooze {
        body.push_str(&format!("\nNot now? Remind me later:\n{link}\n"));
    }
    body.push_str(&format!(
        "\nRecord the service in {PRODUCT_NAME} to reset the reminder. \
         You will not get another one for it until then. \
         If you checked the part and it is still fine, push the rule back there instead.\n\
         To stop these emails for a rule, turn off its reminder in {PRODUCT_NAME}; \
         for all maintenance emails, change your notification settings.\n"
    ));
    Mail { subject, body }
}

fn label(item: &DueItem) -> String {
    item.kind.as_str().replace('_', " ")
}

/// What the rule used of each of its intervals, e.g.
/// `520 of 500 km, 11 of 30 days since 1 Mar 2027`.
fn details(item: &DueItem, units: UnitSystem) -> String {
    let mut parts = Vec::new();
    if let Some(limit) = item.interval_distance {
        let (used, limit, unit) = match units {
            UnitSystem::Metric => (km(item.distance), km(limit), "km"),
            UnitSystem::Imperial => (miles(item.distance), miles(limit), "mi"),
        };
        parts.push(format!("{used} of {limit} {unit}"));
    }
    if let Some(limit) = item.interval_moving_time {
        parts.push(format!("{} of {} h", item.moving_time / 3600, limit / 3600));
    }
    if let Some(limit) = item.interval_days {
        parts.push(format!("{} of {limit} days", item.days));
    }
    let since = item
        .counted_from
        .0
        .to_offset(time::UtcOffset::UTC)
        .format(format_description!(
            "[day padding:none] [month repr:short] [year]"
        ))
        .unwrap_or_default();
    format!("{} since {since}", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;
    use crate::services::ServiceKind;

    fn item() -> DueItem {
        DueItem {
            rule_id: Uuid::nil(),
            component_id: Uuid::nil(),
            component: "Front\ntyre".into(),
            bike: Some("Gravel".into()),
            kind: ServiceKind::SealantRefresh,
            counted_from: datetime!(2027-03-01 10:00 UTC).into(),
            distance: 520_400,
            moving_time: 0,
            days: 11,
            interval_distance: Some(500_000),
            interval_moving_time: None,
            interval_days: Some(30),
        }
    }

    #[test]
    fn describes_each_interval() {
        assert_eq!(
            details(&item(), UnitSystem::Metric),
            "520 of 500 km, 11 of 30 days since 1 Mar 2027"
        );
        assert_eq!(
            details(&item(), UnitSystem::Imperial),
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

    #[test]
    fn one_item_names_it_in_the_subject() {
        let one = mail(
            &ServiceDue {
                items: vec![item()],
            },
            UnitSystem::Metric,
            None,
        );
        assert_eq!(one.subject, "Maintenance due: sealant refresh (Front tyre)");
        assert!(
            one.body
                .contains("- Front tyre on Gravel: sealant refresh\n  520 of 500 km")
        );

        assert!(!one.body.contains("Remind me later"));
        let two = mail(
            &ServiceDue {
                items: vec![item(), item()],
            },
            UnitSystem::Metric,
            Some("https://app.example/notifications/1/snooze?token=t"),
        );
        assert_eq!(two.subject, "2 maintenance tasks due");
        assert!(two.body.contains(
            "Not now? Remind me later:\nhttps://app.example/notifications/1/snooze?token=t\n"
        ));
    }
}
