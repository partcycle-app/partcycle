//! How far guidance on service and wear reaches.

use serde::Serialize;
use utoipa::ToSchema;

/// What an interval or a wear limit holds for, the most specific first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum GuidanceScope {
    /// This very model or product, by its catalog entry.
    Model,
    /// All parts or products of its brand of the kind.
    Brand,
    /// Any maker's.
    General,
}
