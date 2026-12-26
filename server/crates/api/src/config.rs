use std::{net::SocketAddr, path::PathBuf};

use anyhow::Context;

use crate::{
    auth::AllowedEmails,
    crypto::Cipher,
    integrations::{
        Integrations,
        intervals::{self, Intervals, client::OAuthApp},
    },
    strava_imports::Bucket,
};

// No `Debug`: it holds secrets (database and SMTP passwords, keys).
#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub listen_addr: SocketAddr,
    /// SMTP server, e.g. `smtps://user:pass@smtp.example.com:465`.
    /// `None` only with `LOG_EMAILS=true`: emails, login codes included, are
    /// then written to the log instead.
    pub smtp_url: Option<String>,
    pub mail_from: String,
    /// Where the web app runs (`WEB_URL`, e.g. `https://app.example.com`),
    /// for links in emails, and the only other address whose pages may call
    /// the API. Unset: emails carry no links, and the web app must share the
    /// API's address.
    pub web_url: Option<WebUrl>,
    /// The API's own address as others reach it (`API_URL`), for the
    /// unsubscribe link mail apps call. Unset: the same as `web_url`.
    pub api_url: Option<WebUrl>,
    /// Who can log in (`ALLOWED_EMAILS`, separated by commas). Unset:
    /// everybody.
    pub allowed_emails: Option<AllowedEmails>,
    /// Ends the app after this time without requests and jobs
    /// (`IDLE_EXIT_SECS`). Unset: never.
    pub idle_exit: Option<std::time::Duration>,
    pub cookie_secure: bool,
    /// Header in which the proxy in front passes the client's IP address
    /// (`CLIENT_IP_HEADER`), for rate limits. Unset: no proxy.
    pub client_ip_header: Option<axum::http::HeaderName>,
    /// How long running jobs and requests get to finish when the app stops,
    /// before they are cancelled. Jobs are handed out again. Keep it below the platform's
    /// kill timeout.
    pub job_stop_timeout: std::time::Duration,
    /// How often service rules are checked for reminders
    /// (`REMINDER_CHECK_SECS`, default one hour). Short only for tests.
    pub reminder_check_every: std::time::Duration,
    pub imports: ImportConfig,
    pub integrations: Integrations,
}

/// The address of the web app or the API.
#[derive(Debug, Clone)]
pub struct WebUrl {
    /// Without a slash at the end.
    pub url: String,
    /// Its scheme, host and port, as browsers send them in `Origin`.
    pub origin: axum::http::HeaderValue,
}

impl std::str::FromStr for WebUrl {
    type Err = anyhow::Error;

    fn from_str(url: &str) -> anyhow::Result<Self> {
        let url = url.trim().trim_end_matches('/');
        let parsed: reqwest::Url = url.parse()?;
        anyhow::ensure!(
            matches!(parsed.scheme(), "http" | "https"),
            "not an http(s) URL"
        );
        Ok(Self {
            url: url.to_owned(),
            origin: parsed.origin().ascii_serialization().parse()?,
        })
    }
}

/// Limits and storage for imports that run as background jobs.
#[derive(Debug, Clone)]
pub struct ImportConfig {
    /// Where uploaded exports wait for their job. With several app machines,
    /// use one shared volume or a bucket.
    pub spool_dir: PathBuf,
    /// Where exports wait instead, if set. `spool_dir` then only holds the
    /// one being read.
    pub bucket: Option<Bucket>,
    /// Largest Strava export accepted, in bytes.
    pub max_export_bytes: u64,
    /// How much may wait in `spool_dir` or the bucket altogether, in bytes.
    pub max_spool_bytes: u64,
    /// How much memory uploads of single ride files may take altogether on
    /// this machine, in bytes.
    pub max_upload_memory_bytes: u64,
    /// Exports read at the same time on this machine. Each one uses all
    /// cores while it parses, so more than a few gains nothing.
    pub workers: usize,
}

impl ImportConfig {
    pub const DEFAULT_MAX_EXPORT_BYTES: u64 = 1024 * 1024 * 1024;
    pub const DEFAULT_MAX_SPOOL_BYTES: u64 = 10 * 1024 * 1024 * 1024;
    pub const DEFAULT_MAX_UPLOAD_MEMORY_BYTES: u64 = 512 * 1024 * 1024;

    /// Defaults: a folder in the system's temp dir, 1 GiB per export and
    /// 10 GiB altogether, 512 MiB of memory for ride files, 2 workers.
    pub fn with_spool_dir(spool_dir: PathBuf) -> Self {
        Self {
            spool_dir,
            bucket: None,
            max_export_bytes: Self::DEFAULT_MAX_EXPORT_BYTES,
            max_spool_bytes: Self::DEFAULT_MAX_SPOOL_BYTES,
            max_upload_memory_bytes: Self::DEFAULT_MAX_UPLOAD_MEMORY_BYTES,
            workers: 2,
        }
    }

    fn from_env() -> anyhow::Result<Self> {
        let mut config = Self::with_spool_dir(std::env::var_os("SPOOL_DIR").map_or_else(
            || std::env::temp_dir().join("partcycle-spool"),
            PathBuf::from,
        ));
        config.bucket = bucket_from_env()?;
        if let Ok(v) = std::env::var("STRAVA_IMPORT_MAX_BYTES") {
            config.max_export_bytes = v
                .parse()
                .context("STRAVA_IMPORT_MAX_BYTES must be a number of bytes")?;
        }
        if let Ok(v) = std::env::var("SPOOL_MAX_BYTES") {
            config.max_spool_bytes = v
                .parse()
                .context("SPOOL_MAX_BYTES must be a number of bytes")?;
        }
        if let Ok(v) = std::env::var("UPLOAD_MEMORY_MAX_BYTES") {
            config.max_upload_memory_bytes = v
                .parse()
                .context("UPLOAD_MEMORY_MAX_BYTES must be a number of bytes")?;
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

        let smtp_url = env("SMTP_URL");
        let log_emails = match env("LOG_EMAILS").as_deref() {
            None | Some("false" | "0") => false,
            Some("true" | "1") => true,
            Some(other) => anyhow::bail!("LOG_EMAILS must be true or false, got {other:?}"),
        };
        match (&smtp_url, log_emails) {
            (None, false) => anyhow::bail!(
                "SMTP_URL is not set. For development, LOG_EMAILS=true writes emails (login codes included) to the log"
            ),
            (Some(_), true) => anyhow::bail!("set either SMTP_URL or LOG_EMAILS=true, not both"),
            _ => {}
        }
        let mail_from = std::env::var("MAIL_FROM")
            .unwrap_or_else(|_| "PartCycle <noreply@localhost>".to_owned());
        let address = |name: &str| {
            env(name)
                .map(|url| {
                    url.parse()
                        .with_context(|| format!("{name} must be an http(s) URL, got {url:?}"))
                })
                .transpose()
        };
        let web_url = address("WEB_URL")?;
        let api_url = address("API_URL")?;
        let allowed_emails = env("ALLOWED_EMAILS")
            .map(|list| list.parse())
            .transpose()
            .context("ALLOWED_EMAILS must be email addresses, separated by commas")?;
        let cookie_secure = match std::env::var("COOKIE_SECURE").as_deref() {
            Err(_) | Ok("true" | "1") => true,
            Ok("false" | "0") => false,
            Ok(other) => anyhow::bail!("COOKIE_SECURE must be true or false, got {other:?}"),
        };

        let client_ip_header = env("CLIENT_IP_HEADER")
            .map(|name| name.trim().parse())
            .transpose()
            .context("CLIENT_IP_HEADER is not a valid header name")?;

        let job_stop_timeout = match env("JOB_STOP_TIMEOUT_SECS") {
            None => std::time::Duration::from_secs(15),
            Some(v) => std::time::Duration::from_secs(
                v.trim()
                    .parse()
                    .context("JOB_STOP_TIMEOUT_SECS must be a whole number of seconds")?,
            ),
        };

        let reminder_check_every = match env("REMINDER_CHECK_SECS") {
            None => crate::maintenance::reminders::DEFAULT_CHECK_EVERY,
            Some(v) => {
                let secs = v.trim().parse().ok().filter(|secs| *secs > 0);
                std::time::Duration::from_secs(
                    secs.context("REMINDER_CHECK_SECS must be a positive whole number")?,
                )
            }
        };

        let idle_exit = env("IDLE_EXIT_SECS")
            .map(|v| {
                v.trim()
                    .parse()
                    .ok()
                    .filter(|secs| *secs > 0)
                    .map(std::time::Duration::from_secs)
                    .context("IDLE_EXIT_SECS must be a positive whole number")
            })
            .transpose()?;

        Ok(Self {
            database_url,
            listen_addr,
            smtp_url,
            mail_from,
            web_url,
            api_url,
            allowed_emails,
            idle_exit,
            cookie_secure,
            client_ip_header,
            job_stop_timeout,
            reminder_check_every,
            imports: ImportConfig::from_env()?,
            integrations: integrations_from_env()?,
        })
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// Storage with an S3 API: `S3_BUCKET`, `S3_ENDPOINT`, `S3_ACCESS_KEY_ID` and
/// `S3_SECRET_ACCESS_KEY`, plus `S3_REGION` where the provider has regions.
fn bucket_from_env() -> anyhow::Result<Option<Bucket>> {
    match (
        env("S3_BUCKET"),
        env("S3_ENDPOINT"),
        env("S3_ACCESS_KEY_ID"),
        env("S3_SECRET_ACCESS_KEY"),
    ) {
        (Some(name), Some(endpoint), Some(key_id), Some(secret)) => {
            let region = env("S3_REGION").unwrap_or_else(|| "auto".to_owned());
            Bucket::new(&name, &endpoint, &region, &key_id, &secret)
                .context("the S3_ settings are not valid")
                .map(Some)
        }
        (None, None, None, None) => Ok(None),
        _ => anyhow::bail!(
            "set all of S3_BUCKET, S3_ENDPOINT, S3_ACCESS_KEY_ID and S3_SECRET_ACCESS_KEY, or none"
        ),
    }
}

/// Linking accounts: `TOKEN_ENCRYPTION_KEY` (64 hex digits) is needed for
/// any of it. Then each provider's settings.
fn integrations_from_env() -> anyhow::Result<Integrations> {
    let cipher = env("TOKEN_ENCRYPTION_KEY")
        .map(|key| Cipher::from_hex(&key))
        .transpose()
        .context("TOKEN_ENCRYPTION_KEY")?;
    let intervals = intervals_from_env()?;
    if cipher.is_none() && (intervals.oauth.is_some() || intervals.allow_api_key) {
        anyhow::bail!("Intervals.icu linking needs TOKEN_ENCRYPTION_KEY (32 bytes as hex)");
    }
    Ok(Integrations { cipher, intervals })
}

/// Intervals.icu: OAuth needs `INTERVALS_CLIENT_ID`, `INTERVALS_CLIENT_SECRET`
/// and `INTERVALS_REDIRECT_URI`; `INTERVALS_ALLOW_API_KEY=true` lets users
/// link with a personal API key (self-hosting only). `INTERVALS_BASE_URL`
/// overrides `https://intervals.icu`.
fn intervals_from_env() -> anyhow::Result<Intervals> {
    let base = env("INTERVALS_BASE_URL").unwrap_or_else(|| intervals::DEFAULT_BASE_URL.to_owned());
    let client = intervals::client::Client::new(
        base.parse()
            .context("INTERVALS_BASE_URL is not a valid URL")?,
    )?;
    let oauth = match (
        env("INTERVALS_CLIENT_ID"),
        env("INTERVALS_CLIENT_SECRET"),
        env("INTERVALS_REDIRECT_URI"),
    ) {
        (Some(client_id), Some(client_secret), Some(redirect_uri)) => Some(OAuthApp {
            client_id,
            client_secret,
            redirect_uri,
        }),
        (None, None, None) => None,
        _ => anyhow::bail!(
            "set all of INTERVALS_CLIENT_ID, INTERVALS_CLIENT_SECRET and INTERVALS_REDIRECT_URI, or none"
        ),
    };
    let allow_api_key = match env("INTERVALS_ALLOW_API_KEY").as_deref() {
        None | Some("false" | "0") => false,
        Some("true" | "1") => true,
        Some(other) => {
            anyhow::bail!("INTERVALS_ALLOW_API_KEY must be true or false, got {other:?}")
        }
    };
    Ok(Intervals {
        client,
        oauth,
        allow_api_key,
        webhook_secret: env("INTERVALS_WEBHOOK_SECRET"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_url_knows_its_origin() {
        let web = |url: &str| {
            let web: WebUrl = url.parse().unwrap();
            (web.url, web.origin.to_str().unwrap().to_owned())
        };
        let pair = |url: &str, origin: &str| (url.to_owned(), origin.to_owned());
        assert_eq!(
            web("https://app.example.com/"),
            pair("https://app.example.com", "https://app.example.com")
        );
        // Browsers leave out the usual port and never send a path.
        assert_eq!(
            web("https://Example.com:443/bikes"),
            pair("https://Example.com:443/bikes", "https://example.com")
        );
        assert_eq!(
            web("http://localhost:5173"),
            pair("http://localhost:5173", "http://localhost:5173")
        );
        for url in ["app.example.com", "ftp://example.com", "*"] {
            assert!(url.parse::<WebUrl>().is_err(), "{url}");
        }
    }
}
