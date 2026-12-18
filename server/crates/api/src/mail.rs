//! Outgoing email.

use std::sync::{Arc, Mutex};

use anyhow::Context;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
};

/// A message as handed to the mailer, before transport encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    pub to: String,
    pub subject: String,
    pub body: String,
    /// Makes the Message-ID `<id@sender-domain>` instead of a random one, so
    /// a copy sent again after a crash carries the same ID and mail
    /// providers can drop it.
    pub id: Option<uuid::Uuid>,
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
                let message_id = email.id.map(|id| format!("<{id}@{}>", from.email.domain()));
                let message = Message::builder()
                    .from(from.clone())
                    .message_id(message_id)
                    .to(email.to.parse().context("invalid recipient")?)
                    .subject(email.subject)
                    .header(ContentType::TEXT_PLAIN)
                    .body(email.body)?;
                transport
                    .send(message)
                    .await
                    .context("SMTP delivery failed")?;
            }
            Self::Log => {
                tracing::info!(to = %email.to, subject = %email.subject, body = %email.body, "email (not sent, SMTP_URL is unset)");
            }
            Self::Memory(outbox) => {
                outbox.lock().expect("outbox lock poisoned").push(email);
            }
        }
        Ok(())
    }
}
