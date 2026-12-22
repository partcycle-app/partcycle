//! Bike builds in the catalog: a bike type with the parts it comes with.
//!
//! Generic builds ("Gravel 1×12") stand for a kind of bike; builds of real
//! bikes can follow as catalog data. [`crate::bikes::build`] creates a bike
//! from one.

use std::collections::HashMap;

use domain::part::{BikeType, ComponentType};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::ApiError;

/// A bike as it comes: its type and parts.
#[derive(Debug, Serialize, ToSchema)]
pub struct CatalogBuild {
    pub id: Uuid,
    #[schema(example = "Gravel 1×12")]
    pub name: String,
    /// "Generic" for generic builds.
    pub brand: String,
    pub bike_type: BikeType,
    /// Stands for a kind of bike rather than a model you can buy.
    pub generic: bool,
    /// Parents before the parts mounted on them.
    pub parts: Vec<BuildPart>,
}

/// One part of a build.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
pub struct BuildPart {
    /// Slot keys from the bike down to this part, e.g.
    /// `fork/front_wheel/tire`. The last key is its slot, the rest the path
    /// of the part it is mounted on.
    #[schema(example = "rear_wheel/tire")]
    pub path: String,
    #[sqlx(rename = "component_type")]
    pub r#type: ComponentType,
    /// e.g. `rigid` for the fork of a gravel bike.
    pub subtype: Option<String>,
    /// The catalog entry the part is, if the build says.
    pub catalog_item_id: Option<Uuid>,
    /// Name of the new part, e.g. "Rear tire".
    pub name: String,
    /// Offered, but only added when the client asks for it (wheel
    /// bearings); see `include` when creating a bike.
    pub optional: bool,
}

impl BuildPart {
    /// The path of the part this one is mounted on; `None` for the bike.
    pub fn parent(&self) -> Option<&str> {
        self.path.rsplit_once('/').map(|(parent, _)| parent)
    }

    pub fn slot(&self) -> &str {
        self.path
            .rsplit_once('/')
            .map_or(self.path.as_str(), |(_, slot)| slot)
    }

    fn depth(&self) -> usize {
        self.path.matches('/').count()
    }
}

#[derive(Debug, sqlx::FromRow)]
struct BuildRow {
    id: Uuid,
    name: String,
    brand: String,
    bike_type: BikeType,
    generic: bool,
}

/// Parts of the given builds, parents first.
pub(crate) async fn parts_of(
    db: &mut PgConnection,
    builds: &[Uuid],
) -> Result<HashMap<Uuid, Vec<BuildPart>>, ApiError> {
    #[derive(sqlx::FromRow)]
    struct Row {
        build_id: Uuid,
        #[sqlx(flatten)]
        part: BuildPart,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT build_id, path, component_type, subtype, catalog_item_id, name, optional
         FROM catalog_build_part WHERE build_id = ANY ($1)
         ORDER BY build_id, position, path",
    )
    .bind(builds)
    .fetch_all(db)
    .await?;
    let mut parts: HashMap<Uuid, Vec<BuildPart>> = HashMap::new();
    for row in rows {
        parts.entry(row.build_id).or_default().push(row.part);
    }
    for list in parts.values_mut() {
        // Stable: keeps the display position within a depth.
        list.sort_by_key(BuildPart::depth);
    }
    Ok(parts)
}

/// The builds, generic ones first; with `bike_type` only those of that type.
pub async fn list(
    db: &mut PgConnection,
    bike_type: Option<BikeType>,
) -> Result<Vec<CatalogBuild>, ApiError> {
    let rows: Vec<BuildRow> = sqlx::query_as(
        "SELECT id, name, brand, bike_type, generic FROM catalog_build
         WHERE $1::text IS NULL OR bike_type = $1
         ORDER BY NOT generic, position, lower(brand), lower(name)",
    )
    .bind(bike_type)
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut parts = parts_of(&mut *db, &ids).await?;
    Ok(rows
        .into_iter()
        .map(|row| CatalogBuild {
            parts: parts.remove(&row.id).unwrap_or_default(),
            id: row.id,
            name: row.name,
            brand: row.brand,
            bike_type: row.bike_type,
            generic: row.generic,
        })
        .collect())
}

/// The build's bike type; `422 unknown_build` if there is no such build.
pub(crate) async fn bike_type_of(db: &mut PgConnection, id: Uuid) -> Result<BikeType, ApiError> {
    sqlx::query_scalar("SELECT bike_type FROM catalog_build WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or(ApiError::invalid("unknown_build"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(path: &str, optional: bool) -> BuildPart {
        BuildPart {
            path: path.to_owned(),
            r#type: ComponentType::Tire,
            subtype: None,
            catalog_item_id: None,
            name: path.to_owned(),
            optional,
        }
    }

    #[test]
    fn splits_path_into_parent_and_slot() {
        let p = part("fork/front_wheel/tire", false);
        assert_eq!(p.parent(), Some("fork/front_wheel"));
        assert_eq!(p.slot(), "tire");
        let top = part("chain", false);
        assert_eq!(top.parent(), None);
        assert_eq!(top.slot(), "chain");
    }
}
