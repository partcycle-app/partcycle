//! Creating a bike from a catalog build ([`crate::catalog::builds`]): its
//! parts mounted in their slots and the suggested service rules, in the
//! transaction that creates the bike.

use std::collections::{HashMap, HashSet};

use domain::timestamp::Timestamp;
use serde::Deserialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    catalog::builds::{self, BuildPart},
    components::mounts,
    error::ApiError,
    service_rules,
};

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
    let parts = builds::parts_of(&mut *db, &[build.id])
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
