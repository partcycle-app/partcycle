pub mod config;
pub mod routes;
pub mod usage;

/// Product name shown to users. This is a codename for now; keep every
/// user-facing mention behind this constant so a rename touches one place.
pub const PRODUCT_NAME: &str = "Flint";

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
}
