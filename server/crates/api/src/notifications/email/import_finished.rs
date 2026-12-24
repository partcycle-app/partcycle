//! The email for [`ImportFinished`].

use super::Links;
use crate::{
    PRODUCT_NAME,
    mail::{Block, Message},
    notifications::{
        ImportFinished,
        import_finished::{ImportOutcome, ImportSource},
    },
};

pub(super) fn message(finished: &ImportFinished, links: &Links) -> Message {
    let what = match finished.source {
        ImportSource::StravaExport => "Strava export",
    };
    let (heading, text, action, note) = match &finished.outcome {
        ImportOutcome::Ready { bikes, rides } => (
            format!("Your {what} is ready to import"),
            format!(
                "It has {rides} {} on {bikes} {}.",
                plural(*rides, "ride", "rides"),
                plural(*bikes, "bike", "bikes"),
            ),
            "Finish the import",
            format!(
                "Choose in {PRODUCT_NAME} where each bike's rides go. The export \
                 is kept for a day after the upload."
            ),
        ),
        ImportOutcome::Failed { error } => (
            format!("Your {what} could not be read"),
            reason(error).to_owned(),
            "Upload it again",
            format!("Nothing was imported. You can upload it again in {PRODUCT_NAME}."),
        ),
    };
    Message {
        subject: heading.clone(),
        preheader: text.clone(),
        heading,
        blocks: vec![
            Block::Text(text),
            links.buttons(action, "/rides/import"),
            Block::Note(note),
        ],
        footer: Some(links.footer("You get this email because news about imports is on.")),
    }
}

fn plural(n: i64, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

/// The import's error code in words.
fn reason(code: &str) -> &'static str {
    match code {
        "not_a_zip" => "It is not a ZIP archive.",
        "no_activities_csv" => {
            "It has no activities.csv, so it does not look like a Strava export."
        }
        "export_too_large" => "It holds more than we can read.",
        "unknown_csv_layout" => "Its activities.csv has a layout we do not know.",
        "upload_lost" => "The upload was lost on our side.",
        _ => "Something went wrong on our side.",
    }
}
