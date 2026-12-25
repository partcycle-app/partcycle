//! The email channel: words each kind of notification as an email of its own
//! (one module per kind) and sends it with the [`Mailer`]. The kinds only
//! say what is in the email; [`crate::mail`] lays it out.

mod activity_conflicts;
mod import_finished;
mod part_worn;
mod service_due;

use uuid::Uuid;

use super::{
    content::{Channel, Notification},
    transport::{Actions, Recipient, Transport},
};
use crate::{
    PRODUCT_NAME,
    mail::{Block, Button, Email, Footer, Mailer, one_line},
};

/// Sends notifications as email.
#[derive(Clone)]
pub struct EmailTransport {
    mailer: Mailer,
    /// Where the web app runs, for links in emails (`WEB_URL`, without a
    /// trailing slash). Without it, emails carry no links.
    web_url: Option<String>,
}

impl EmailTransport {
    pub fn new(mailer: Mailer) -> Self {
        Self {
            mailer,
            web_url: None,
        }
    }

    /// Links in emails point to the web app at `web_url`.
    #[must_use]
    pub fn with_web_url(mut self, web_url: Option<String>) -> Self {
        self.web_url = web_url.map(|u| u.trim_end_matches('/').to_owned());
        self
    }

    fn links(&self, id: Uuid, actions: &Actions) -> Links<'_> {
        Links {
            web: self.web_url.as_deref(),
            snooze: actions
                .snooze_token
                .as_deref()
                .map(|token| format!("/notifications/{id}/snooze?token={token}")),
        }
    }
}

/// Where an email can link to; without a web app nowhere.
struct Links<'a> {
    /// The web app's address, without a trailing slash.
    web: Option<&'a str>,
    /// The page that lets the user pick when to be reminded again, if the
    /// notification can be put off.
    snooze: Option<String>,
}

impl Links<'_> {
    /// The page at `path` in the web app.
    fn page(&self, path: &str) -> Option<String> {
        self.web.map(|web| format!("{web}{path}"))
    }

    /// The page of a part on `bike`.
    fn part(&self, id: Uuid, bike: Option<&str>) -> Option<String> {
        self.page(&part_path(id, bike)?)
    }

    /// The main action, opening the web app at `path`, and "Remind me later".
    fn buttons(&self, label: &str, path: &str) -> Block {
        let button = |label: &str, path: &str| {
            Some(Button {
                label: label.to_owned(),
                url: self.page(path)?,
            })
        };
        let snooze = self
            .snooze
            .as_deref()
            .and_then(|path| button("Remind me later", path));
        Block::Buttons(button(label, path).into_iter().chain(snooze).collect())
    }

    /// `why` the user gets the email, and where to turn it off.
    fn footer(&self, why: &str) -> Footer {
        let settings = self.page("/more");
        Footer {
            reason: match settings {
                Some(_) => why.to_owned(),
                None => {
                    format!(
                        "{why} You can turn it off in {PRODUCT_NAME}, in your notification settings."
                    )
                }
            },
            settings,
        }
    }
}

/// Where the web app shows a part on `bike`. What hangs on no bike can be a
/// bike itself, which has no such page.
fn part_path(id: Uuid, bike: Option<&str>) -> Option<String> {
    bike.map(|_| format!("/parts/{id}"))
}

/// Where to go from an email about `parts`: to the part if it is only one,
/// else to the garage.
fn parts_path<'a>(mut parts: impl Iterator<Item = (Uuid, Option<&'a str>)>) -> String {
    match (parts.next(), parts.next()) {
        (Some((id, bike)), None) => part_path(id, bike),
        _ => None,
    }
    .unwrap_or_else(|| "/".to_owned())
}

/// `Front tyre on Gravel`, or only the part if it is on no bike.
fn place(component: &str, bike: Option<&str>) -> String {
    one_line(&match bike {
        Some(bike) => format!("{component} on {bike}"),
        None => component.to_owned(),
    })
}

/// `first`, and how many more there are, for the line next to the subject.
fn first_and_more(first: String, count: usize) -> String {
    match count {
        0 | 1 => first,
        n => format!("{first}, and {} more", n - 1),
    }
}

impl Transport for EmailTransport {
    fn channel(&self) -> Channel {
        Channel::Email
    }

    async fn send(
        &self,
        id: Uuid,
        to: &Recipient,
        notification: &Notification,
        actions: &Actions,
    ) -> anyhow::Result<()> {
        let links = self.links(id, actions);
        let message = match notification {
            Notification::ServiceDue(due) => service_due::message(due, to.unit_system, &links),
            Notification::PartWorn(worn) => part_worn::message(worn, &links),
            Notification::ActivityConflicts(conflicts) => {
                activity_conflicts::message(conflicts, to.unit_system, &links)
            }
            Notification::ImportFinished(finished) => import_finished::message(finished, &links),
        };
        // The id makes a stable Message-ID, so a resend after a crash is a
        // duplicate.
        self.mailer
            .send(Email::new(
                to.email.clone(),
                Some(id),
                &message,
                self.web_url.as_deref(),
            )?)
            .await
    }
}

/// Metres as whole kilometres, rounded.
fn km(metres: i64) -> i64 {
    (metres + 500).div_euclid(1000)
}

/// Metres as whole miles (1609.344 m), rounded.
fn miles(metres: i64) -> i64 {
    (metres * 1000 + 804_672).div_euclid(1_609_344)
}
