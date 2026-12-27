#![cfg_attr(
    test,
    allow(
        clippy::float_cmp,
        reason = "tests compare values that compute exactly"
    )
)]

pub mod account;
pub mod activities;
pub mod auth;
pub mod bikes;
pub mod catalog;
pub mod cleanup;
pub mod client_errors;
pub mod components;
pub mod config;
pub mod crypto;
pub mod error;
pub mod fields;
pub mod headers;
pub mod idle;
pub mod integrations;
pub mod jobs;
pub mod mail;
pub mod maintenance;
pub mod notifications;
pub mod openapi;
pub mod pagination;
pub mod resurface;
pub mod routes;
pub mod strava_imports;
pub mod telemetry;
pub mod tls;

/// Product name shown to users.
pub const PRODUCT_NAME: &str = "PartCycle";

/// Oldest PostgreSQL major version we support (`server_version_num` / 10000).
pub const MIN_POSTGRES_MAJOR: i32 = 19;

/// How often [`connect`] tries before it gives up.
const CONNECT_ATTEMPTS: u32 = 3;

/// Opens the pool, and tries again if the database does not answer within the
/// pool's acquire timeout: a suspended database sometimes takes longer than
/// usual to wake up. Other errors, like a wrong password, fail at once.
pub async fn connect(
    options: sqlx::postgres::PgPoolOptions,
    url: &str,
) -> Result<sqlx::PgPool, sqlx::Error> {
    let mut attempt = 1;
    loop {
        match options.clone().connect(url).await {
            Err(sqlx::Error::PoolTimedOut) if attempt < CONNECT_ATTEMPTS => {
                tracing::warn!(attempt, "the database does not answer yet, trying again");
                attempt += 1;
            }
            result => return result,
        }
    }
}

/// Fails if the database is older than [`MIN_POSTGRES_MAJOR`].
pub async fn check_postgres_version<'e>(db: impl sqlx::PgExecutor<'e>) -> anyhow::Result<()> {
    let num: String = sqlx::query_scalar("SHOW server_version_num")
        .fetch_one(db)
        .await?;
    let major = num.parse::<i32>()? / 10_000;
    anyhow::ensure!(
        major >= MIN_POSTGRES_MAJOR,
        "PostgreSQL {major} is not supported, version {MIN_POSTGRES_MAJOR} or newer is required"
    );
    Ok(())
}

/// The migrations. A deployment runs the old and the new version side by side
/// for a moment, and a rollback runs an old one on a newer database, so
/// migrations this version does not know are no error.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate::Migrator {
    ignore_missing: true,
    ..sqlx::migrate!("../../migrations")
};

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub mailer: mail::Mailer,
    /// Mark the session cookie `Secure`. Off only for local development over plain HTTP.
    pub cookie_secure: bool,
    /// Header in which the proxy in front passes the client's IP address.
    /// `None`: there is no proxy, the address of the connection counts.
    pub client_ip_header: Option<axum::http::HeaderName>,
    /// Who can log in; `None`: everybody.
    pub allowed_emails: Option<auth::AllowedEmails>,
    /// Where the web app runs, without a trailing slash.
    pub web_url: Option<String>,
    /// The web app's origin, which may call the API from the browser.
    pub web_origin: Option<axum::http::HeaderValue>,
    /// Inserts background jobs.
    pub jobs: riverqueue::Client,
    pub imports: std::sync::Arc<config::ImportConfig>,
    pub uploads: activities::upload::UploadSlots,
    /// Memory for those uploads, shared by all users.
    pub upload_memory: activities::upload::UploadMemory,
    /// One upload per user, too, for Strava exports.
    pub exports: activities::upload::UploadSlots,
    /// How many errors the web app has reported lately.
    pub client_errors: client_errors::ReportLimits,
    /// Linking accounts at providers (Intervals.icu) and reading rides from there.
    pub integrations: std::sync::Arc<integrations::Integrations>,
}

/// What the app is put together from.
pub struct AppParts {
    pub db: sqlx::PgPool,
    pub mailer: mail::Mailer,
    /// See [`AppState::cookie_secure`].
    pub cookie_secure: bool,
    /// See [`AppState::client_ip_header`].
    pub client_ip_header: Option<axum::http::HeaderName>,
    /// See [`AppState::allowed_emails`].
    pub allowed_emails: Option<auth::AllowedEmails>,
    pub imports: config::ImportConfig,
    pub integrations: integrations::Integrations,
    /// Where the web app runs, for links in emails and for its requests to
    /// the API if that has another address.
    pub web_url: Option<config::WebUrl>,
    /// The API's own address, for links mail apps call. `None`: the same
    /// as `web_url`.
    pub api_url: Option<config::WebUrl>,
    /// How often service rules are checked for reminders.
    pub reminder_check_every: std::time::Duration,
}

impl AppState {
    /// The state with a job client (not started: call `jobs.start()` to
    /// also work jobs on this machine).
    pub fn new(parts: AppParts) -> Result<Self, riverqueue::Error> {
        let AppParts {
            db,
            mailer,
            cookie_secure,
            client_ip_header,
            allowed_emails,
            imports,
            integrations,
            web_url,
            api_url,
            reminder_check_every,
        } = parts;
        let upload_memory = activities::upload::UploadMemory::new(imports.max_upload_memory_bytes);
        let imports = std::sync::Arc::new(imports);
        let integrations = std::sync::Arc::new(integrations);
        Ok(Self {
            jobs: jobs::client(jobs::JobParts {
                db: db.clone(),
                imports: imports.clone(),
                integrations: integrations.clone(),
                mailer: mailer.clone(),
                web_url: web_url.as_ref().map(|url| url.url.clone()),
                api_url: api_url.or(web_url.clone()).map(|url| url.url),
                reminder_check_every,
            })?,
            db,
            mailer,
            cookie_secure,
            client_ip_header,
            allowed_emails,
            web_url: web_url
                .as_ref()
                .map(|url| url.url.trim_end_matches('/').to_owned()),
            web_origin: web_url.map(|url| url.origin),
            imports,
            uploads: activities::upload::UploadSlots::default(),
            upload_memory,
            exports: activities::upload::UploadSlots::default(),
            client_errors: client_errors::ReportLimits::default(),
            integrations,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    #[tokio::test]
    async fn tries_again_if_the_database_does_not_answer() {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a free port");
        let url = format!(
            "postgres://user@{}/db?sslmode=disable",
            server.local_addr().expect("an address")
        );
        // Accepts every connection and never says a word.
        let silent = tokio::spawn(async move {
            let mut open = Vec::new();
            while let Ok((stream, _)) = server.accept().await {
                open.push(stream);
                if open.len() == 3 {
                    break;
                }
            }
            open
        });

        let options =
            sqlx::postgres::PgPoolOptions::new().acquire_timeout(Duration::from_millis(200));
        let result = super::connect(options, &url).await;

        assert!(matches!(result, Err(sqlx::Error::PoolTimedOut)));
        let open = tokio::time::timeout(Duration::from_secs(1), silent)
            .await
            .expect("three attempts")
            .expect("the server runs");
        assert_eq!(open.len(), 3);
    }
}
