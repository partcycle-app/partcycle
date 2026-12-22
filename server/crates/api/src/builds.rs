//! Bike builds in the catalog: a bike type with the parts it comes with.
//!
//! The setup guide lists them (`GET /v1/catalog/builds`) and creates a bike
//! from one in a single step (`POST /v1/bikes` with `build`): the bike, its
//! parts mounted in their slots and the suggested service rules, in one
//! transaction. Generic builds ("Gravel 1×12") stand for a kind of bike;
//! builds of real bikes can follow as catalog data.

use domain::{
    part::{BikeType, ComponentType},
    timestamp::Timestamp,
};
use std::collections::{HashMap, HashSet};

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    components::mounts,
    error::{ApiError, QueryParams},
    pagination::Page,
    service_rules,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list_builds))
}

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
async fn parts_of(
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

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListBuildsParams {
    /// Only builds of this bike type.
    bike_type: Option<BikeType>,
}

/// List bike builds.
///
/// Generic builds first, one per bike type. A short list, always on one page.
#[utoipa::path(
    get,
    path = "/catalog/builds",
    tag = "catalog",
    params(ListBuildsParams),
    responses(
        (status = 200, description = "Builds with their parts", body = Page<CatalogBuild>),
        (status = 422, description = "`invalid_query`", body = crate::error::Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_builds(
    State(state): State<AppState>,
    _auth: CurrentUser,
    QueryParams(filter): QueryParams<ListBuildsParams>,
) -> Result<Json<Page<CatalogBuild>>, ApiError> {
    let mut db = state.db.acquire().await?;
    let rows: Vec<BuildRow> = sqlx::query_as(
        "SELECT id, name, brand, bike_type, generic FROM catalog_build
         WHERE $1::text IS NULL OR bike_type = $1
         ORDER BY NOT generic, position, lower(brand), lower(name)",
    )
    .bind(filter.bike_type)
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut parts = parts_of(&mut db, &ids).await?;
    let builds = rows
        .into_iter()
        .map(|row| CatalogBuild {
            parts: parts.remove(&row.id).unwrap_or_default(),
            id: row.id,
            name: row.name,
            brand: row.brand,
            bike_type: row.bike_type,
            generic: row.generic,
        })
        .collect();
    Ok(Json(Page::single(builds)))
}

/// Create the bike from a build (`POST /v1/bikes`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct FromBuild {
    /// A build from `/v1/catalog/builds`.
    pub id: Uuid,
    /// Paths of parts to leave out; parts mounted on them go too.
    #[serde(default)]
    pub omit: Vec<String>,
    /// Paths of optional parts to add (they are left out otherwise).
    #[serde(default)]
    pub include: Vec<String>,
    /// Service rules to start, from templates. Absent: every template that
    /// fits an added part or the bike.
    #[serde(default)]
    pub rules: Option<Vec<BuildRule>>,
    /// When the parts were mounted. Default: now.
    #[serde(default)]
    pub mounted_at: Option<Timestamp>,
}

/// A rule to start on a part of the build, or on the bike.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BuildRule {
    /// Path of the part, `null` for the bike itself.
    #[serde(default)]
    #[schema(example = "chain")]
    pub part: Option<String>,
    /// A template from `/v1/service-rule-templates` that fits the part.
    #[schema(example = "chain_wax")]
    pub template: String,
}

/// The build's bike type; `422 unknown_build` if there is no such build.
pub(crate) async fn bike_type_of(db: &mut PgConnection, id: Uuid) -> Result<BikeType, ApiError> {
    sqlx::query_scalar("SELECT bike_type FROM catalog_build WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or(ApiError::invalid("unknown_build"))
}

/// The parts to add: not omitted, optional ones only when included, and
/// only where the part they hang on is added too. Parents come first.
/// Paths that name no part of the build are `422 unknown_part`.
fn chosen(
    parts: Vec<BuildPart>,
    omit: &[String],
    include: &[String],
) -> Result<Vec<BuildPart>, ApiError> {
    let known: HashSet<&str> = parts.iter().map(|p| p.path.as_str()).collect();
    if omit
        .iter()
        .chain(include)
        .any(|p| !known.contains(p.as_str()))
    {
        return Err(ApiError::invalid("unknown_part"));
    }
    let mut added: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for part in parts {
        let wanted = if part.optional {
            include.contains(&part.path)
        } else {
            !omit.contains(&part.path)
        };
        let parent_added = part.parent().is_none_or(|p| added.contains(p));
        if wanted && parent_added {
            added.insert(part.path.clone());
            out.push(part);
        }
    }
    Ok(out)
}

/// Adds a build's parts and rules to a new bike. Runs in the bike's
/// transaction, so a refused part or rule leaves no bike behind.
pub(crate) async fn apply(
    db: &mut PgConnection,
    user_id: Uuid,
    bike_id: Uuid,
    build: FromBuild,
) -> Result<(), ApiError> {
    let parts = parts_of(&mut *db, &[build.id])
        .await?
        .remove(&build.id)
        .unwrap_or_default();
    let parts = chosen(parts, &build.omit, &build.include)?;
    let now = OffsetDateTime::now_utc();
    let mounted_at = build.mounted_at.map_or(now, |t| t.0);

    let mut ids: HashMap<String, Uuid> = HashMap::new();
    for part in &parts {
        let parent = match part.parent() {
            None => bike_id,
            Some(path) => *ids.get(path).ok_or(ApiError::invalid("unknown_part"))?,
        };
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO component (user_id, type, name, catalog_item_id, subtype)
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(user_id)
        .bind(part.r#type)
        .bind(&part.name)
        .bind(part.catalog_item_id)
        .bind(&part.subtype)
        .fetch_one(&mut *db)
        .await?;
        mounts::mount(
            &mut *db,
            user_id,
            id,
            parent,
            part.slot().to_owned(),
            mounted_at,
        )
        .await?;
        ids.insert(part.path.clone(), id);
    }

    // Rules count from when the parts went on, like a fresh service.
    let starts_at = Some(mounted_at);
    if let Some(rules) = build.rules {
        for rule in rules {
            let target = match &rule.part {
                None => bike_id,
                Some(path) => *ids.get(path).ok_or(ApiError::invalid("unknown_part"))?,
            };
            service_rules::create_from_template(
                &mut *db,
                user_id,
                target,
                rule.template,
                starts_at,
            )
            .await?;
        }
    } else {
        let targets =
            std::iter::once(bike_id).chain(parts.iter().filter_map(|p| ids.get(&p.path).copied()));
        for target in targets {
            for template in service_rules::template_keys_for(&mut *db, user_id, target).await? {
                service_rules::create_from_template(&mut *db, user_id, target, template, starts_at)
                    .await?;
            }
        }
    }
    Ok(())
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

    fn paths(parts: &[BuildPart]) -> Vec<&str> {
        parts.iter().map(|p| p.path.as_str()).collect()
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

    #[test]
    fn leaves_out_omitted_parts_with_their_children() {
        let parts = vec![
            part("chain", false),
            part("rear_wheel", false),
            part("rear_wheel/tire", false),
            part("rear_wheel/bearing_left", true),
        ];
        let out = chosen(parts.clone(), &["rear_wheel".to_owned()], &[]).unwrap();
        assert_eq!(paths(&out), ["chain"]);

        let out = chosen(parts.clone(), &[], &["rear_wheel/bearing_left".to_owned()]).unwrap();
        assert_eq!(
            paths(&out),
            [
                "chain",
                "rear_wheel",
                "rear_wheel/tire",
                "rear_wheel/bearing_left"
            ]
        );

        let out = chosen(parts.clone(), &[], &[]).unwrap();
        assert_eq!(paths(&out), ["chain", "rear_wheel", "rear_wheel/tire"]);

        let err = chosen(parts, &["saddle".to_owned()], &[]).unwrap_err();
        assert!(matches!(
            err,
            ApiError::Client {
                code: "unknown_part",
                ..
            }
        ));
    }
}
