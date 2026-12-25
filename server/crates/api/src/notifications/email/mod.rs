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
    /// Where the API runs, for the unsubscribe address in the email's
    /// headers. Without it, there is none.
    api_url: Option<String>,
}

impl EmailTransport {
    pub fn new(mailer: Mailer) -> Self {
        Self {
            mailer,
            web_url: None,
            api_url: None,
        }
    }

    /// Links in emails point to the web app at `web_url`.
    #[must_use]
    pub fn with_web_url(mut self, web_url: Option<String>) -> Self {
        self.web_url = web_url.map(|u| u.trim_end_matches('/').to_owned());
        self
    }

    /// Mail apps unsubscribe through the API at `api_url`.
    #[must_use]
    pub fn with_api_url(mut self, api_url: Option<String>) -> Self {
        self.api_url = api_url.map(|u| u.trim_end_matches('/').to_owned());
        self
    }

    /// Where mail apps unsubscribe the user from this kind of email.
    fn unsubscribe(&self, id: Uuid, actions: &Actions) -> Option<String> {
        let (api, token) = (self.api_url.as_deref()?, actions.token.as_deref()?);
        Some(format!(
            "{api}/v1/notifications/{id}/unsubscribe?token={token}"
        ))
    }

    fn links(&self, id: Uuid, actions: &Actions) -> Links<'_> {
        let page = |name: &str| {
            let token = actions.token.as_deref()?;
            Some(format!("/notifications/{id}/{name}?token={token}"))
        };
        Links {
            web: self.web_url.as_deref(),
            snooze: page("snooze").filter(|_| actions.snoozable),
            unsubscribe: page("unsubscribe"),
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
    /// The page that turns off this kind of email.
    unsubscribe: Option<String>,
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
            unsubscribe: self.unsubscribe.as_deref().and_then(|path| self.page(path)),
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
        let web_url = self.web_url.as_deref();
        let email = Email {
            unsubscribe: self.unsubscribe(id, actions),
            ..Email::new(to.email.clone(), Some(id), &message, web_url)?
        };
        self.mailer.send(email).await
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
