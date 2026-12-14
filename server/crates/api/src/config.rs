use std::net::SocketAddr;

use anyhow::Context;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub listen_addr: SocketAddr,
    /// SMTP server, e.g. `smtps://user:pass@smtp.example.com:465`.
    /// Unset: emails (including login codes) are only written to the log.
    pub smtp_url: Option<String>,
    pub mail_from: String,
    pub cookie_secure: bool,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL is not set")?;
        let listen_addr = std::env::var("LISTEN_ADDR")
            .unwrap_or_else(|_| "0.0.0.0:8080".to_owned())
            .parse()
            .context("LISTEN_ADDR is not a valid socket address")?;

        let smtp_url = std::env::var("SMTP_URL").ok().filter(|v| !v.is_empty());
        let mail_from =
            std::env::var("MAIL_FROM").unwrap_or_else(|_| "Flint <noreply@localhost>".to_owned());
        let cookie_secure = match std::env::var("COOKIE_SECURE").as_deref() {
            Err(_) | Ok("true" | "1") => true,
            Ok("false" | "0") => false,
            Ok(other) => anyhow::bail!("COOKIE_SECURE must be true or false, got {other:?}"),
        };

        Ok(Self {
            database_url,
            listen_addr,
            smtp_url,
            mail_from,
            cookie_secure,
        })
    }
}
