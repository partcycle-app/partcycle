//! The parts of a catalog build ([`crate::catalog::builds`]) mounted in their
//! slots, with the suggested service rules: for a new bike, in the
//! transaction that creates it, or for one that has no parts yet.

use std::collections::{HashMap, HashSet};

use domain::timestamp::Timestamp;
use serde::Deserialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::store;
use crate::{
    catalog::builds::{self, BuildPart},
    components::{mounts, usage::Usage},
    error::ApiError,
    maintenance::rules::{store::create_from_template, templates},
};

/// What to take from a build.
#[derive(Debug, Deserialize, ToSchema)]
pub struct Selection {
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
}

/// Create the bike from a build (`POST /v1/bikes`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct FromBuild {
    #[serde(flatten)]
    pub selection: Selection,
    /// When the parts were mounted. Default: now.
    #[serde(default)]
    pub mounted_at: Option<Timestamp>,
}

/// Add the parts of a build to a bike without any
/// (`POST /v1/bikes/{id}/build`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct AddBuild {
    #[serde(flatten)]
    pub selection: Selection,
    pub since: PartsSince,
}

/// What the added parts have been through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PartsSince {
    /// Everything the bike has ridden so far counts for them.
    FirstRide,
    /// They start at zero.
    Now,
}

/// Since when the parts are on the bike and what they count.
#[derive(Debug, Clone, Copy)]
struct Start {
    mounted_at: OffsetDateTime,
    /// The rules count from here, like from a fresh service.
    rules_at: OffsetDateTime,
    /// What the bike had ridden before its first ride here.
    initial: Usage,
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
/// transaction, so a refused part or rule leaves no bike behind. What the
/// bike has ridden before counts for its parts too.
pub(crate) async fn apply(
    db: &mut PgConnection,
    user_id: Uuid,
    bike_id: Uuid,
    build: FromBuild,
) -> Result<(), ApiError> {
    let mounted_at = build
        .mounted_at
        .map_or_else(OffsetDateTime::now_utc, |t| t.0);
    let start = Start {
        mounted_at,
        rules_at: mounted_at,
        initial: initial_usage(db, bike_id).await?,
    };
    mount_all(db, user_id, bike_id, build.selection, start).await
}

/// Adds a build's parts and rules to a bike that has none, e.g. one from a
/// Strava import, and makes it the build's type.
pub(crate) async fn add(
    db: &mut PgConnection,
    user_id: Uuid,
    bike_id: Uuid,
    build: AddBuild,
) -> Result<(), ApiError> {
    // Locked, so that two requests at once don't both find it empty.
    let retired_at: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT retired_at FROM component
         WHERE id = $1 AND user_id = $2 AND type = 'bike' FOR UPDATE",
    )
    .bind(bike_id)
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(ApiError::not_found)?;
    if retired_at.is_some() {
        return Err(ApiError::conflict("component_retired"));
    }
    // Parts that came off left their slots free from then on.
    let (has_parts, free_from, first_ride): (bool, Option<OffsetDateTime>, Option<OffsetDateTime>) =
        sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM mount WHERE parent_id = $1 AND unmounted_at IS NULL),
                    (SELECT max(unmounted_at) FROM mount WHERE parent_id = $1),
                    (SELECT min(started_at) FROM activity WHERE bike_id = $1)",
        )
        .bind(bike_id)
        .fetch_one(&mut *db)
        .await?;
    if has_parts {
        return Err(ApiError::conflict("has_parts"));
    }

    let bike_type = builds::bike_type_of(&mut *db, build.selection.id).await?;
    store::set_type(&mut *db, bike_id, Some(bike_type)).await?;

    let now = OffsetDateTime::now_utc();
    let start = match build.since {
        PartsSince::Now => Start {
            mounted_at: now,
            rules_at: now,
            initial: Usage::default(),
        },
        PartsSince::FirstRide => Start {
            // `None` is less than any time.
            mounted_at: free_from.max(first_ride).unwrap_or(now),
            rules_at: now,
            // With parts before them, they were not there from the start.
            initial: match free_from {
                None => initial_usage(db, bike_id).await?,
                Some(_) => Usage::default(),
            },
        },
    };
    mount_all(db, user_id, bike_id, build.selection, start).await
}

async fn initial_usage(db: &mut PgConnection, bike_id: Uuid) -> sqlx::Result<Usage> {
    let (distance, moving_time) =
        sqlx::query_as("SELECT initial_distance, initial_moving_time FROM component WHERE id = $1")
            .bind(bike_id)
            .fetch_one(db)
            .await?;
    Ok(Usage {
        distance,
        moving_time,
    })
}

async fn mount_all(
    db: &mut PgConnection,
    user_id: Uuid,
    bike_id: Uuid,
    build: Selection,
    start: Start,
) -> Result<(), ApiError> {
    let parts = builds::parts_of(&mut *db, &[build.id])
        .await?
        .remove(&build.id)
        .unwrap_or_default();
    let parts = chosen(parts, &build.omit, &build.include)?;

    let mut ids: HashMap<String, Uuid> = HashMap::new();
    for part in &parts {
        let parent = match part.parent() {
            None => bike_id,
            Some(path) => *ids.get(path).ok_or(ApiError::invalid("unknown_part"))?,
        };
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO component (user_id, type, name, catalog_item_id, subtype,
                                    initial_distance, initial_moving_time)
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        )
        .bind(user_id)
        .bind(part.r#type)
        .bind(&part.name)
        .bind(part.catalog_item_id)
        .bind(&part.subtype)
        .bind(start.initial.distance)
        .bind(start.initial.moving_time)
        .fetch_one(&mut *db)
        .await?;
        mounts::mount(
            &mut *db,
            user_id,
            id,
            parent,
            part.slot().to_owned(),
            start.mounted_at,
        )
        .await?;
        ids.insert(part.path.clone(), id);
    }

    let starts_at = Some(start.rules_at);
    if let Some(rules) = build.rules {
        for rule in rules {
            let target = match &rule.part {
                None => bike_id,
                Some(path) => *ids.get(path).ok_or(ApiError::invalid("unknown_part"))?,
            };
            create_from_template(&mut *db, user_id, target, rule.template, starts_at).await?;
        }
    } else {
        // The bike itself may have rules already.
        let targets =
            std::iter::once(bike_id).chain(parts.iter().filter_map(|p| ids.get(&p.path).copied()));
        for target in targets {
            for template in templates::new_keys_for(&mut *db, user_id, target).await? {
                create_from_template(&mut *db, user_id, target, template, starts_at).await?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use domain::part::ComponentType;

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
