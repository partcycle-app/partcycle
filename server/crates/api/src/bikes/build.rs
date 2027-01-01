//! The parts of a catalog build ([`crate::catalog::builds`]) mounted in their
//! slots, with the service rules the user picked: for a new bike, in the
//! transaction that creates it, or for one that has no parts yet.

use std::collections::{HashMap, HashSet};

use domain::{
    rule::{IntervalSource, Intervals, MAX_DISTANCE, MAX_MOVING_TIME},
    service::ServiceKind,
    timestamp::Timestamp,
};
use serde::Deserialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::store;
use crate::{
    catalog::builds::{self, BuildPart},
    components::{mounts, store as components, usage::Usage},
    error::ApiError,
    fields::{self, MAX_NAME_LEN},
    maintenance::{
        rules::store::{self as rules, NewRule},
        services,
    },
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
    /// Service rules to start. Absent: none.
    #[serde(default)]
    pub rules: Vec<BuildRule>,
    /// Parts that are older or newer than the others.
    #[serde(default)]
    pub starts: Vec<PartStart>,
    /// What parts are, where it differs from what the build says.
    #[serde(default)]
    pub makes: Vec<PartMake>,
}

/// Brand and model of one part of the build. They take the place of the
/// build's catalog entry, and name the part. Service rules take the intervals
/// that fit them.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PartMake {
    /// Path of the part.
    #[schema(example = "rear_wheel/tire")]
    pub path: String,
    #[serde(default)]
    #[schema(example = "Continental")]
    pub brand: Option<String>,
    #[serde(default)]
    #[schema(example = "Terra Speed")]
    pub model: Option<String>,
    /// The catalog entry it is, of the part's type. The part gets its
    /// subtype, if it has one.
    #[serde(default)]
    pub catalog_item_id: Option<Uuid>,
}

/// What is stored of a part besides its type.
struct Identity {
    name: String,
    brand: Option<String>,
    model: Option<String>,
    catalog_item_id: Option<Uuid>,
    subtype: Option<String>,
}

impl Identity {
    /// What the build says, or `make` instead. Without a brand and a model
    /// the part goes by the build's name.
    async fn of(
        db: &mut PgConnection,
        part: &BuildPart,
        make: Option<&PartMake>,
    ) -> Result<Self, ApiError> {
        let Some(make) = make else {
            return Ok(Self {
                name: part.name.clone(),
                brand: None,
                model: None,
                catalog_item_id: part.catalog_item_id,
                subtype: part.subtype.clone(),
            });
        };
        let brand = fields::optional_text(make.brand.as_deref(), MAX_NAME_LEN, "invalid_brand")?;
        let model = fields::optional_text(make.model.as_deref(), MAX_NAME_LEN, "invalid_model")?;
        let item = make.catalog_item_id;
        components::check_catalog_item(&mut *db, item, part.r#type).await?;
        let name = match (&brand, &model) {
            (None, None) => part.name.clone(),
            (Some(one), None) | (None, Some(one)) => one.clone(),
            (Some(brand), Some(model)) => fields::name(&format!("{brand} {model}"))?,
        };
        Ok(Self {
            name,
            brand,
            model,
            catalog_item_id: item,
            subtype: components::catalog_subtype(db, item)
                .await?
                .or_else(|| part.subtype.clone()),
        })
    }
}

/// Since when one part of the build is on the bike. Parts mounted on it
/// start with it unless they have a start of their own.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PartStart {
    /// Path of the part.
    #[schema(example = "rear_wheel/cassette")]
    pub path: String,
    /// When it was mounted. Absent: like the part it hangs on, else like
    /// the other parts. Rides before that don't count for it, nor what the
    /// bike had ridden before its first ride here. Those after it do, also
    /// where the part it hangs on is newer.
    #[serde(default)]
    pub mounted_at: Option<Timestamp>,
    /// Metres it had ridden before, on top of the rides that count. Absent:
    /// none with `mounted_at`, else like the other parts.
    #[serde(default)]
    #[schema(minimum = 0)]
    pub initial_distance: Option<i64>,
    /// Seconds, the same way; none with only `initial_distance`.
    #[serde(default)]
    #[schema(minimum = 0)]
    pub initial_moving_time: Option<i64>,
}

impl PartStart {
    /// What the part had ridden before, if this says so.
    fn initial(&self) -> Result<Option<Usage>, ApiError> {
        if self.initial_distance.is_none() && self.initial_moving_time.is_none() {
            return Ok(None);
        }
        Ok(Some(Usage {
            distance: fields::initial_usage(
                self.initial_distance.unwrap_or_default(),
                MAX_DISTANCE,
                "invalid_initial_distance",
            )?,
            moving_time: fields::initial_usage(
                self.initial_moving_time.unwrap_or_default(),
                i64::from(MAX_MOVING_TIME),
                "invalid_initial_moving_time",
            )?,
        }))
    }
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
    /// A template from `/v1/service-rule-templates` that fits the part: it
    /// supplies `kind` and the intervals where they are left out.
    #[serde(default)]
    #[schema(example = "chain_wax")]
    pub template: Option<String>,
    /// The service kind that resets the rule. Required without a template
    /// (`422 no_kind`).
    #[serde(default)]
    pub kind: Option<ServiceKind>,
    /// Metres.
    #[serde(default)]
    #[schema(example = 500_000, minimum = 1)]
    pub interval_distance: Option<i64>,
    /// Seconds.
    #[serde(default)]
    #[schema(minimum = 1)]
    pub interval_moving_time: Option<i32>,
    #[serde(default)]
    #[schema(minimum = 1)]
    pub interval_days: Option<i32>,
    /// Take the intervals of `manufacturer` or `partcycle` instead of
    /// sending any. Default with a template: the one it suggests.
    #[serde(default)]
    pub interval_source: Option<IntervalSource>,
    /// When this was last done. Recorded as a service, so the rule counts
    /// from then. Absent: it counts everything the part has been through.
    #[serde(default)]
    pub last_service_at: Option<Timestamp>,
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
        initial: initial_usage(db, bike_id).await?,
    };
    mount_all(db, user_id, bike_id, build.selection, start, None).await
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
            initial: Usage::default(),
        },
        PartsSince::FirstRide => Start {
            // `None` is less than any time.
            mounted_at: free_from.max(first_ride).unwrap_or(now),
            // With parts before them, they were not there from the start.
            initial: match free_from {
                None => initial_usage(db, bike_id).await?,
                Some(_) => Usage::default(),
            },
        },
    };
    // The bike is older than its new parts. Its own rules start with them.
    let bike_rules_at = match build.since {
        PartsSince::Now => Some(now),
        PartsSince::FirstRide => None,
    };
    mount_all(db, user_id, bike_id, build.selection, start, bike_rules_at).await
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

/// Mounts the chosen parts and starts the rules. Those of a part count
/// everything it has been through, those of the bike itself from
/// `bike_rules_at` on if given.
async fn mount_all(
    db: &mut PgConnection,
    user_id: Uuid,
    bike_id: Uuid,
    build: Selection,
    start: Start,
    bike_rules_at: Option<OffsetDateTime>,
) -> Result<(), ApiError> {
    let parts = builds::parts_of(&mut *db, &[build.id])
        .await?
        .remove(&build.id)
        .unwrap_or_default();
    let starts = build.starts.iter().map(|s| &s.path);
    let makes = build.makes.iter().map(|m| &m.path);
    if starts
        .chain(makes)
        .any(|path| parts.iter().all(|p| p.path != *path))
    {
        return Err(ApiError::invalid("unknown_part"));
    }
    let starts: HashMap<&str, &PartStart> =
        build.starts.iter().map(|s| (s.path.as_str(), s)).collect();
    let makes: HashMap<&str, &PartMake> =
        build.makes.iter().map(|m| (m.path.as_str(), m)).collect();
    let parts = chosen(parts, &build.omit, &build.include)?;

    let mut ids: HashMap<String, Uuid> = HashMap::new();
    // What parts mounted on each one start with, see `PartStart`.
    let mut passed_on: HashMap<&str, Start> = HashMap::new();
    // Since when each one is on the bike with all that it hangs on.
    let mut there: HashMap<&str, OffsetDateTime> = HashMap::new();
    for part in &parts {
        let (parent, inherited) = match part.parent() {
            None => (bike_id, start),
            Some(path) => ids
                .get(path)
                .copied()
                .zip(passed_on.get(path).copied())
                .ok_or(ApiError::invalid("unknown_part"))?,
        };
        let own = starts.get(part.path.as_str());
        let begins = match own.and_then(|s| s.mounted_at) {
            None => inherited,
            Some(at) => Start {
                mounted_at: at.0,
                initial: Usage::default(),
            },
        };
        passed_on.insert(&part.path, begins);
        let initial = match own {
            None => begins.initial,
            Some(own) => own.initial()?.unwrap_or(begins.initial),
        };
        let identity = Identity::of(&mut *db, part, makes.get(part.path.as_str()).copied()).await?;
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO component (user_id, type, name, brand, model, catalog_item_id, subtype,
                                    initial_distance, initial_moving_time)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id",
        )
        .bind(user_id)
        .bind(part.r#type)
        .bind(identity.name)
        .bind(identity.brand)
        .bind(identity.model)
        .bind(identity.catalog_item_id)
        .bind(identity.subtype)
        .bind(initial.distance)
        .bind(initial.moving_time)
        .fetch_one(&mut *db)
        .await?;
        // What an older part hung on before is not known, only the bike.
        let from = part
            .parent()
            .and_then(|path| there.get(path).copied())
            .map_or(begins.mounted_at, |parent| parent.max(begins.mounted_at));
        there.insert(&part.path, from);
        if begins.mounted_at < from {
            let earlier = mounts::Planned {
                child: id,
                parent: bike_id,
                slot: None,
                from: begins.mounted_at,
                until: Some(from),
            };
            mounts::insert(&mut *db, user_id, earlier).await?;
        }
        let mount = mounts::Planned {
            child: id,
            parent,
            slot: Some(part.slot().to_owned()),
            from,
            until: None,
        };
        mounts::insert(&mut *db, user_id, mount).await?;
        ids.insert(part.path.clone(), id);
    }

    let rules_at = |target: Uuid| bike_rules_at.filter(|_| target == bike_id);
    for rule in build.rules {
        let target = match &rule.part {
            None => bike_id,
            Some(path) => *ids.get(path).ok_or(ApiError::invalid("unknown_part"))?,
        };
        let new = NewRule {
            component_id: target,
            template: rule.template,
            kind: rule.kind,
            intervals: Intervals {
                distance: rule.interval_distance,
                moving_time: rule.interval_moving_time,
                days: rule.interval_days,
            },
            interval_source: rule.interval_source,
            notify: true,
            starts_at: rules_at(target),
        };
        let id = rules::create(&mut *db, user_id, &new).await?;
        if let Some(at) = rule.last_service_at {
            services::store::insert_for_rule(&mut *db, id, at.0).await?;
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
