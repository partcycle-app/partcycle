use std::{net::SocketAddr, path::PathBuf};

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
    pub imports: ImportConfig,
}

/// Limits and storage for imports that run as background jobs.
#[derive(Debug, Clone)]
pub struct ImportConfig {
    /// Where uploaded exports wait for their job. Must be on the machine
    /// that runs the jobs; with several app machines, use one shared volume.
    pub spool_dir: PathBuf,
    /// Largest Strava export accepted, in bytes.
    pub max_export_bytes: u64,
    /// Exports read at the same time on this machine. Each one uses all
    /// cores while it parses, so more than a few gains nothing.
    pub workers: usize,
}

impl ImportConfig {
    pub const DEFAULT_MAX_EXPORT_BYTES: u64 = 4 * 1024 * 1024 * 1024;

    /// Defaults: a folder in the system's temp dir, 4 GiB, 2 workers.
    pub fn with_spool_dir(spool_dir: PathBuf) -> Self {
        Self {
            spool_dir,
            max_export_bytes: Self::DEFAULT_MAX_EXPORT_BYTES,
            workers: 2,
        }
    }

    fn from_env() -> anyhow::Result<Self> {
        let mut config = Self::with_spool_dir(
            std::env::var_os("SPOOL_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::temp_dir().join("flint-spool")),
        );
        if let Ok(v) = std::env::var("STRAVA_IMPORT_MAX_BYTES") {
            config.max_export_bytes = v
                .parse()
                .context("STRAVA_IMPORT_MAX_BYTES must be a number of bytes")?;
        }
        if let Ok(v) = std::env::var("IMPORT_WORKERS") {
            config.workers = v
                .parse()
                .ok()
                .filter(|n| *n > 0)
                .context("IMPORT_WORKERS must be a positive number")?;
        }
        Ok(config)
    }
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
            imports: ImportConfig::from_env()?,
        })
    }
}
