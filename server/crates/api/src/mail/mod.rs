//! Outgoing email.
//!
//! Whoever sends an email only says what is in it: a [`Message`] of a few
//! kinds of [`Block`]s. [`Email::new`] turns it into the HTML version, laid
//! out in one template for all emails (`templates/email.html`), and the
//! plain-text version, and [`Mailer`] sends both; the mail app picks.

mod html;
mod message;
mod text;
mod theme;

pub use message::{Block, Button, Footer, Item, Message, one_line};

use std::sync::{Arc, Mutex};

use anyhow::Context;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
    message::{
        Mailbox, MultiPart,
        header::{HeaderName, HeaderValue},
    },
};

use crate::telemetry;

/// A message as handed to the mailer, before transport encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    pub to: String,
    pub subject: String,
    /// The plain-text version.
    pub text: String,
    /// The HTML version, a whole document.
    pub html: String,
    /// Makes the Message-ID `<id@sender-domain>` instead of a random one, so
    /// a copy sent again after a crash carries the same ID and mail
    /// providers can drop it.
    pub id: Option<uuid::Uuid>,
    /// Where a `POST` stops this kind of email, for the mail app's own
    /// unsubscribe button (RFC 8058).
    pub unsubscribe: Option<String>,
}

impl Email {
    /// Renders `message` for `to`; for `id` see [`Email::id`]. The logo
    /// comes from the web app at `web_url` (without a trailing slash);
    /// without one there is only the product's name.
    pub fn new(
        to: String,
        id: Option<uuid::Uuid>,
        message: &Message,
        web_url: Option<&str>,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            to,
            subject: one_line(&message.subject),
            text: text::render(message),
            html: html::render(message, web_url)?,
            id,
            unsubscribe: None,
        })
    }
}

/// Where email goes. An enum instead of a trait object keeps the async
/// send simple; there are only a few transports.
#[derive(Clone)]
pub enum Mailer {
    /// Real delivery over SMTP.
    Smtp {
        transport: AsyncSmtpTransport<Tokio1Executor>,
        from: Mailbox,
    },
    /// Development without SMTP: messages are written to the log.
    Log,
    /// Tests: messages are collected in memory.
    Memory(Arc<Mutex<Vec<Email>>>),
}

impl Mailer {
    /// SMTP from a URL such as `smtps://user:pass@smtp.example.com:465`
    /// or `smtp://localhost:1025` (see lettre's `from_url`).
    pub fn smtp(url: &str, from: &str) -> anyhow::Result<Self> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(url)
            .context("SMTP_URL is not a valid SMTP URL")?
            .build();
        let from = from.parse().context("MAIL_FROM is not a valid mailbox")?;
        Ok(Self::Smtp { transport, from })
    }

    pub fn memory() -> (Self, Arc<Mutex<Vec<Email>>>) {
        let outbox = Arc::new(Mutex::new(Vec::new()));
        (Self::Memory(outbox.clone()), outbox)
    }

    pub async fn send(&self, email: Email) -> anyhow::Result<()> {
        match self {
            Self::Smtp { transport, from } => {
                let to = email.to.clone();
                let message = mime(email, from.clone())?;
                // The error ends up in logs; mail servers like to repeat the
                // address in it.
                transport.send(message).await.map_err(|err| {
                    let reason = format!("{:#}", anyhow::Error::from(err));
                    anyhow::anyhow!(
                        "SMTP delivery failed: {}",
                        reason.replace(&to, "<recipient>")
                    )
                })?;
            }
            Self::Log => {
                tracing::info!(target: telemetry::PRIVATE, to = %email.to, subject = %email.subject, body = %email.text, "email (not sent, LOG_EMAILS is on)");
            }
            Self::Memory(outbox) => {
                outbox.lock().expect("outbox lock poisoned").push(email);
            }
        }
        Ok(())
    }
}

/// Both versions in one message, the plain-text one first: mail apps show
/// the last one they can.
fn mime(email: Email, from: Mailbox) -> anyhow::Result<lettre::Message> {
    let message_id = email.id.map(|id| format!("<{id}@{}>", from.email.domain()));
    let mut message = lettre::Message::builder()
        .from(from)
        .message_id(message_id)
        .to(email.to.parse().context("invalid recipient")?)
        .subject(email.subject)
        .multipart(MultiPart::alternative_plain_html(email.text, email.html))?;
    if let Some(url) = email.unsubscribe {
        for (name, value) in [
            ("List-Unsubscribe", format!("<{url}>")),
            (
                "List-Unsubscribe-Post",
                "List-Unsubscribe=One-Click".to_owned(),
            ),
        ] {
            message.headers_mut().insert_raw(HeaderValue::new(
                HeaderName::new_from_ascii_str(name),
                value,
            ));
        }
    }
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries_both_versions_and_a_stable_id() {
        let message = Message {
            subject: "A\nsubject".into(),
            preheader: String::new(),
            heading: "Heading".into(),
            blocks: vec![Block::Code("123456".into())],
            footer: None,
        };
        let id = uuid::Uuid::nil();
        let email = Email::new("rider@example.com".into(), Some(id), &message, None).unwrap();
        let from = "App <noreply@example.com>".parse().unwrap();
        let url = format!(
            "https://api.example.com/v1/notifications/{id}/unsubscribe?token={}",
            "a".repeat(64)
        );
        let email = Email {
            unsubscribe: Some(url.clone()),
            ..email
        };
        let raw = String::from_utf8(mime(email, from).unwrap().formatted()).unwrap();

        assert!(raw.contains("Subject: A subject\r\n"), "{raw}");
        assert!(
            raw.contains(&format!("Message-ID: <{id}@example.com>\r\n")),
            "{raw}"
        );
        // Whole, however long it is.
        assert!(
            raw.contains(&format!("List-Unsubscribe: <{url}>\r\n")),
            "{raw}"
        );
        assert!(
            raw.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n"),
            "{raw}"
        );
        assert!(
            raw.contains("Content-Type: multipart/alternative;"),
            "{raw}"
        );
        let plain = raw.find("Content-Type: text/plain").unwrap();
        let html = raw.find("Content-Type: text/html").unwrap();
        assert!(plain < html, "{raw}");
    }
}
