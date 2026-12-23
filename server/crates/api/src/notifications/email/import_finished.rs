//! The email for [`ImportFinished`].

use super::Mail;
use crate::{
    PRODUCT_NAME,
    notifications::{
        ImportFinished,
        import_finished::{ImportOutcome, ImportSource},
    },
};

pub(super) fn mail(finished: &ImportFinished) -> Mail {
    let what = match finished.source {
        ImportSource::StravaExport => "Strava export",
    };
    match &finished.outcome {
        ImportOutcome::Ready { bikes, rides } => Mail {
            subject: format!("Your {what} is ready to import"),
            body: format!(
                "Hi,\n\n\
                 we have read your {what}: {rides} {} on {bikes} {}.\n\n\
                 Open {PRODUCT_NAME} to choose where each bike's rides go and \
                 finish the import. It is kept for a day after the upload.\n",
                plural(*rides, "ride", "rides"),
                plural(*bikes, "bike", "bikes"),
            ),
        },
        ImportOutcome::Failed { error } => Mail {
            subject: format!("Your {what} could not be read"),
            body: format!(
                "Hi,\n\n\
                 we could not read your {what}: {}\n\n\
                 Nothing was imported. You can upload it again in {PRODUCT_NAME}.\n",
                reason(error),
            ),
        },
    }
}

fn plural(n: i64, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

/// The import's error code in words.
fn reason(code: &str) -> &'static str {
    match code {
        "not_a_zip" => "it is not a ZIP archive.",
        "no_activities_csv" => {
            "it has no activities.csv, so it does not look like a Strava export."
        }
        "export_too_large" => "it holds more than we can read.",
        "unknown_csv_layout" => "its activities.csv has a layout we do not know.",
        "upload_lost" => "the upload was lost on our side.",
        _ => "something went wrong on our side.",
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn ready_counts_rides_and_bikes() {
        let mail = mail(&ImportFinished {
            import_id: Uuid::nil(),
            source: ImportSource::StravaExport,
            outcome: ImportOutcome::Ready { bikes: 1, rides: 2 },
        });
        assert_eq!(mail.subject, "Your Strava export is ready to import");
        assert!(mail.body.contains("2 rides on 1 bike."), "{}", mail.body);
    }

    #[test]
    fn failed_names_the_reason() {
        let mail = mail(&ImportFinished {
            import_id: Uuid::nil(),
            source: ImportSource::StravaExport,
            outcome: ImportOutcome::Failed {
                error: "not_a_zip".into(),
            },
        });
        assert!(
            mail.body.contains("it is not a ZIP archive."),
            "{}",
            mail.body
        );
    }
}
