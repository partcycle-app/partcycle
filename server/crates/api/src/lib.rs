#![cfg_attr(
    test,
    allow(
        clippy::float_cmp,
        reason = "tests compare values that compute exactly"
    )
)]

pub mod activities;
pub mod auth;
pub mod bike_log;
pub mod bike_mapping;
pub mod bikes;
pub mod builds;
pub mod catalog;
pub mod components;
pub mod config;
pub mod conflicts;
pub mod crypto;
pub mod deferrals;
pub mod error;
pub mod fields;
pub mod file_import;
pub mod integrations;
pub mod jobs;
pub mod mail;
pub mod mounts;
pub mod notification_settings;
pub mod notification_snooze;
pub mod notifications;
pub mod openapi;
pub mod pagination;
pub mod reminders;
pub mod resurface;
pub mod routes;
pub mod service_rules;
pub mod services;
pub mod strava_imports;
pub mod usage;
pub mod wear;
pub mod wear_alerts;

/// Product name shown to users. This is a codename for now; keep every
/// user-facing mention behind this constant so a rename touches one place.
pub const PRODUCT_NAME: &str = "Flint";

/// Oldest PostgreSQL major version we support (`server_version_num` / 10000).
pub const MIN_POSTGRES_MAJOR: i32 = 19;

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

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub mailer: mail::Mailer,
    /// Mark the session cookie `Secure`. Off only for local development over plain HTTP.
    pub cookie_secure: bool,
    /// Inserts background jobs.
    pub jobs: riverqueue::Client,
    pub imports: std::sync::Arc<config::ImportConfig>,
    /// Linking accounts at providers (Intervals.icu) and reading rides from there.
    pub integrations: std::sync::Arc<integrations::Integrations>,
}

/// What the app is put together from.
pub struct AppParts {
    pub db: sqlx::PgPool,
    pub mailer: mail::Mailer,
    /// See [`AppState::cookie_secure`].
    pub cookie_secure: bool,
    pub imports: config::ImportConfig,
    pub integrations: integrations::Integrations,
    /// Where the web app runs, for links in emails.
    pub web_url: Option<String>,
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
            imports,
            integrations,
            web_url,
            reminder_check_every,
        } = parts;
        let imports = std::sync::Arc::new(imports);
        let integrations = std::sync::Arc::new(integrations);
        Ok(Self {
            jobs: jobs::client(jobs::JobParts {
                db: db.clone(),
                imports: imports.clone(),
                integrations: integrations.clone(),
                mailer: mailer.clone(),
                web_url,
                reminder_check_every,
            })?,
            db,
            mailer,
            cookie_secure,
            imports,
            integrations,
        })
    }
}
