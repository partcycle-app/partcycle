//! The email for [`ActivityConflicts`].

use domain::activity::Source;
use time::macros::format_description;

use super::{Mail, km, miles, one_line};
use crate::{
    PRODUCT_NAME,
    auth::UnitSystem,
    notifications::{ActivityConflicts, activity_conflicts::ConflictItem},
};

/// The email, distances in `units`; `snooze` is the link to be reminded
/// later, if there is one.
pub(super) fn mail(conflicts: &ActivityConflicts, units: UnitSystem, snooze: Option<&str>) -> Mail {
    let items = &conflicts.items;
    let from = source(conflicts.source);
    let subject = match items.len() {
        1 => format!("A ride from {from} needs your decision"),
        n => format!("{n} rides from {from} need your decision"),
    };
    let mut body = String::from("Hi,\n\n");
    body.push_str(&if items.len() == 1 {
        format!("this ride from {from} overlaps a ride you already have:\n\n")
    } else {
        format!("these rides from {from} overlap rides you already have:\n\n")
    });
    for item in items {
        body.push_str(&format!("- {}\n", line(item, units)));
    }
    body.push_str(&format!(
        "\nThey are waiting in {PRODUCT_NAME} under \"To resolve\": keep each one \
         (it replaces the ride it overlaps) or drop it. Until then, they count \
         for no part.\n"
    ));
    if let Some(link) = snooze {
        body.push_str(&format!("\nNot now? Remind me later:\n{link}\n"));
    }
    Mail { subject, body }
}

/// E.g. `3 Mar 2027, 14:05 UTC, Morning ride, 42 km`.
fn line(item: &ConflictItem, units: UnitSystem) -> String {
    let at = item
        .started_at
        .0
        .to_offset(time::UtcOffset::UTC)
        .format(format_description!(
            "[day padding:none] [month repr:short] [year], [hour]:[minute] UTC"
        ))
        .unwrap_or_default();
    let distance = match units {
        UnitSystem::Metric => format!("{} km", km(item.distance)),
        UnitSystem::Imperial => format!("{} mi", miles(item.distance)),
    };
    match &item.name {
        Some(name) => format!("{at}, {}, {distance}", one_line(name)),
        None => format!("{at}, {distance}"),
    }
}

fn source(source: Source) -> &'static str {
    match source {
        Source::Intervals => "Intervals.icu",
        Source::Strava => "your Strava export",
        Source::Fit | Source::Gpx | Source::Tcx => "your upload",
        Source::Manual => "your entries",
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;

    #[test]
    fn lists_each_ride() {
        let item = ConflictItem {
            conflict_id: Uuid::nil(),
            name: Some("Morning\nride".into()),
            started_at: datetime!(2027-03-03 14:05 UTC).into(),
            distance: 42_300,
        };
        let conflicts = ActivityConflicts {
            source: Source::Intervals,
            items: vec![item],
        };
        let mail = mail(&conflicts, UnitSystem::Metric, Some("https://x/s"));
        assert_eq!(
            mail.subject,
            "A ride from Intervals.icu needs your decision"
        );
        assert!(
            mail.body
                .contains("- 3 Mar 2027, 14:05 UTC, Morning ride, 42 km\n"),
            "{}",
            mail.body
        );
        assert!(mail.body.contains("Remind me later:\nhttps://x/s\n"));
    }
}
