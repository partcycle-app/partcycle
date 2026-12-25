//! The account and its settings.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow, ToSchema)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub unit_system: UnitSystem,
}

/// How distances are shown to the user. The API is always metric; this is
/// for clients' display and for texts the server writes, such as emails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum UnitSystem {
    /// Kilometres.
    Metric,
    /// Miles.
    Imperial,
}

impl UnitSystem {
    /// The usual system in the region of the first language in an
    /// `Accept-Language` header: imperial in the US, Liberia and Myanmar.
    pub fn from_accept_language(header: &str) -> Self {
        let region = header
            .split(',')
            .next()
            .and_then(|tag| tag.split(';').next())
            .into_iter()
            .flat_map(|tag| tag.trim().split(['-', '_']).skip(1))
            .find(|sub| sub.len() == 2 && sub.bytes().all(|b| b.is_ascii_alphabetic()));
        match region.map(str::to_ascii_uppercase).as_deref() {
            Some("US" | "LR" | "MM") => Self::Imperial,
            _ => Self::Metric,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_system_from_the_language_region() {
        for (header, expected) in [
            ("en-US,en;q=0.9", UnitSystem::Imperial),
            ("en_us", UnitSystem::Imperial),
            ("my-MM", UnitSystem::Imperial),
            ("en-GB,en;q=0.8", UnitSystem::Metric),
            ("de-DE", UnitSystem::Metric),
            ("zh-Hant-TW", UnitSystem::Metric),
            ("es-419", UnitSystem::Metric),
            ("en", UnitSystem::Metric),
            ("de-DE,en-US;q=0.5", UnitSystem::Metric),
            ("", UnitSystem::Metric),
        ] {
            assert_eq!(
                UnitSystem::from_accept_language(header),
                expected,
                "{header}"
            );
        }
    }
}
