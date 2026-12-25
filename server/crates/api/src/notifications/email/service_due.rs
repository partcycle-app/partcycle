//! The email for [`ServiceDue`].

use time::macros::format_description;

use super::{Links, first_and_more, km, miles, parts_path, place};
use crate::{
    PRODUCT_NAME,
    auth::UnitSystem,
    mail::{Block, Item, Message},
    notifications::{ServiceDue, service_due::DueItem},
};

/// The email, distances in `units`.
pub(super) fn message(due: &ServiceDue, units: UnitSystem, links: &Links) -> Message {
    let items = &due.items;
    let (subject, heading) = match items.as_slice() {
        [one] => (
            format!("Maintenance due: {} ({})", label(one), one.component),
            "Maintenance due".to_owned(),
        ),
        many => {
            let heading = format!("{} maintenance tasks due", many.len());
            (heading.clone(), heading)
        }
    };
    let preheader = items.first().map(|item| {
        let place = place(&item.component, item.bike.as_deref());
        let first = format!("{place}: {}, {}", label(item), details(item, units));
        first_and_more(first, items.len())
    });
    let rows = items.iter().map(|item| Item {
        title: place(&item.component, item.bike.as_deref()),
        what: Some(label(item)),
        detail: details(item, units),
        link: links.part(item.component_id, item.bike.as_deref()),
    });
    let path = parts_path(
        items
            .iter()
            .map(|item| (item.component_id, item.bike.as_deref())),
    );
    Message {
        subject,
        preheader: preheader.unwrap_or_default(),
        heading,
        blocks: vec![
            Block::Items(rows.collect()),
            links.buttons(&format!("Open {PRODUCT_NAME}"), &path),
            Block::Note(format!(
                "Log the service in {PRODUCT_NAME} to reset the reminder. If you \
                 checked the part and it is still fine, push it back there instead."
            )),
        ],
        footer: Some(links.footer("You get this email because reminders for due services are on.")),
    }
}

fn label(item: &DueItem) -> String {
    item.kind.as_str().replace('_', " ")
}

/// What the rule used of each of its intervals, e.g.
/// `520 of 500 km, 11 of 30 days since 1 Mar 2027`. Before the first service
/// all the part has ridden counts, also before it was mounted, so there is no
/// day to name.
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
    if item.never_serviced {
        return format!("{}, no service logged yet", parts.join(", "));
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
    use domain::service::ServiceKind;
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;

    fn item() -> DueItem {
        DueItem {
            rule_id: Uuid::nil(),
            component_id: Uuid::nil(),
            component: "Front tyre".into(),
            bike: Some("Gravel".into()),
            kind: ServiceKind::SealantRefresh,
            counted_from: datetime!(2027-03-01 10:00 UTC).into(),
            never_serviced: false,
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
        let item = DueItem {
            never_serviced: true,
            ..item()
        };
        assert_eq!(
            details(&item, UnitSystem::Metric),
            "520 of 500 km, 11 of 30 days, no service logged yet"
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
