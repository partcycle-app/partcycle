//! The email for [`ActivityConflicts`].

use domain::activity::Source;
use time::macros::format_description;

use super::{Links, first_and_more, km, miles};
use crate::{
    PRODUCT_NAME,
    auth::UnitSystem,
    mail::{Block, Item, Message, one_line},
    notifications::{ActivityConflicts, activity_conflicts::ConflictItem},
};

/// The email, distances in `units`.
pub(super) fn message(conflicts: &ActivityConflicts, units: UnitSystem, links: &Links) -> Message {
    let items = &conflicts.items;
    let from = source(conflicts.source);
    let (subject, heading, intro) = match items.len() {
        1 => (
            format!("A ride from {from} needs your decision"),
            "A ride needs your decision".to_owned(),
            format!("This ride from {from} overlaps a ride you already have."),
        ),
        n => (
            format!("{n} rides from {from} need your decision"),
            format!("{n} rides need your decision"),
            format!("These rides from {from} overlap rides you already have."),
        ),
    };
    let preheader = items.first().map(|item| {
        let first = format!("{}, {}", title(item), details(item, units));
        first_and_more(first, items.len())
    });
    let rows = items.iter().map(|item| Item {
        title: title(item),
        what: None,
        detail: details(item, units),
        link: None,
    });
    Message {
        subject,
        preheader: preheader.unwrap_or_default(),
        heading,
        blocks: vec![
            Block::Text(intro),
            Block::Items(rows.collect()),
            links.buttons("Decide now", "/rides"),
            Block::Note(format!(
                "Keep a ride in {PRODUCT_NAME} and it replaces the one it overlaps, \
                 or drop it. Until then it counts for no part."
            )),
        ],
        footer: Some(
            links.footer("You get this email because reminders for overlapping rides are on."),
        ),
    }
}

fn title(item: &ConflictItem) -> String {
    one_line(item.name.as_deref().unwrap_or("Ride"))
}

/// E.g. `3 Mar 2027, 14:05 UTC, 42 km`.
fn details(item: &ConflictItem, units: UnitSystem) -> String {
    let at = item
        .started_at
        .0
        .to_offset(time::UtcOffset::UTC)
        .format(format_description!(
            "[day padding:none] [month repr:short] [year], [hour]:[minute] UTC"
        ))
        .unwrap_or_default();
    match units {
        UnitSystem::Metric => format!("{at}, {} km", km(item.distance)),
        UnitSystem::Imperial => format!("{at}, {} mi", miles(item.distance)),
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
