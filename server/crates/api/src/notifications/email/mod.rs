//! The email channel: renders each kind of notification as a plain-text
//! email of its own (one module per kind) and sends it with the [`Mailer`].

mod activity_conflicts;
mod import_finished;
mod part_worn;
mod service_due;

use uuid::Uuid;

use super::{
    content::{Channel, Notification},
    transport::{Actions, Recipient, Transport},
};
use crate::mail::{Email, Mailer};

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

    /// The web app page that lets the user pick when to be reminded again.
    fn snooze_link(&self, id: Uuid, actions: &Actions) -> Option<String> {
        let web = self.web_url.as_deref()?;
        let token = actions.snooze_token.as_deref()?;
        Some(format!("{web}/notifications/{id}/snooze?token={token}"))
    }
}

/// Subject and plain-text body of a notification email.
struct Mail {
    subject: String,
    body: String,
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
        let snooze = self.snooze_link(id, actions);
        let Mail { subject, body } = match notification {
            Notification::ServiceDue(due) => {
                service_due::mail(due, to.unit_system, snooze.as_deref())
            }
            Notification::PartWorn(worn) => part_worn::mail(worn, snooze.as_deref()),
            Notification::ActivityConflicts(conflicts) => {
                activity_conflicts::mail(conflicts, to.unit_system, snooze.as_deref())
            }
            Notification::ImportFinished(finished) => import_finished::mail(finished),
        };
        self.mailer
            .send(Email {
                to: to.email.clone(),
                subject,
                body,
                // Stable Message-ID, so a resend after a crash is a duplicate.
                id: Some(id),
            })
            .await
    }
}

/// Text for a header or one line: no line breaks or other control
/// characters.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// Metres as whole kilometres, rounded.
fn km(metres: i64) -> i64 {
    (metres + 500).div_euclid(1000)
}

/// Metres as whole miles (1609.344 m), rounded.
fn miles(metres: i64) -> i64 {
    (metres * 1000 + 804_672).div_euclid(1_609_344)
}
