//! Loading and changing components in the database.

use std::collections::HashMap;

use domain::{
    part::{ComponentType, PartKind, Subtype, serviceable},
    timestamp::Timestamp,
};
use serde::{Deserialize, Serialize};
// Dynamic SQL below only splices in constant fragments; values are bound.
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    fields::Fields,
    usage::{self, Usage},
};
use crate::{error::ApiError, fields::Day};

/// The mount a component currently hangs on (open, without end).
#[derive(Debug, Serialize, ToSchema)]
pub struct CurrentMount {
    pub id: Uuid,
    pub parent_id: Uuid,
    #[schema(example = "bearing_left")]
    pub slot: String,
    pub mounted_at: Timestamp,
    /// Since when the part was on the same bike before `mounted_at` already,
    /// e.g. a cassette that is older than its wheel. What it hung on then is
    /// unknown: that time is a mount of its own, directly on the bike and
    /// without a slot. `null` if there is none.
    pub on_bike_since: Option<Timestamp>,
}

/// A component with its current mount and usage.
#[derive(Debug, Serialize, ToSchema)]
pub struct Component {
    pub id: Uuid,
    /// See `/v1/component-types`.
    pub r#type: ComponentType,
    #[schema(example = "Chain A")]
    pub name: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    /// Model from the parts catalog.
    pub catalog_item_id: Option<Uuid>,
    /// Finer kind within the type, from the catalog subtypes
    /// (`/v1/catalog/types`), e.g. `rigid` for a fork.
    pub subtype: Option<Subtype>,
    /// Whether the part gets maintenance: service rules, templates,
    /// services other than `replace` and a marker on the bike drawing.
    /// Derived from type and subtype (a rigid fork is not serviceable).
    pub serviceable: bool,
    pub purchased_at: Option<Day>,
    /// Decimal string, e.g. `"49.99"`.
    #[schema(example = "49.99")]
    pub price: Option<String>,
    /// Metres ridden before the first recorded activity.
    pub initial_distance: i64,
    /// Seconds ridden before the first recorded activity.
    pub initial_moving_time: i64,
    pub retired_at: Option<Timestamp>,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    /// Total usage including the initial values.
    pub usage: Usage,
    /// `null` if the component is not mounted.
    pub mount: Option<CurrentMount>,
}

/// Columns for [`ComponentRow`], to be used with [`COMPONENT_FROM`].
pub(crate) const COMPONENT_COLUMNS: &str = "c.id, c.type, c.name, c.brand, c.model, \
     c.catalog_item_id, c.subtype, c.purchased_at, c.price::text AS price, c.initial_distance, \
     c.initial_moving_time, c.retired_at, c.notes, c.created_at, \
     m.id AS mount_id, m.parent_id AS mount_parent_id, m.slot AS mount_slot, \
     m.mounted_at AS mount_mounted_at, \
     (SELECT e.since FROM earlier_mount e WHERE e.mount_id = m.id) AS mount_on_bike_since";

/// Components joined with their open mount, if any.
pub(crate) const COMPONENT_FROM: &str =
    "component c LEFT JOIN mount m ON m.child_id = c.id AND m.unmounted_at IS NULL";

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct ComponentRow {
    pub id: Uuid,
    pub r#type: ComponentType,
    pub name: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub catalog_item_id: Option<Uuid>,
    pub subtype: Option<Subtype>,
    pub purchased_at: Option<Date>,
    pub price: Option<String>,
    pub initial_distance: i64,
    pub initial_moving_time: i64,
    pub retired_at: Option<OffsetDateTime>,
    pub notes: Option<String>,
    pub created_at: OffsetDateTime,
    pub mount_id: Option<Uuid>,
    pub mount_parent_id: Option<Uuid>,
    pub mount_slot: Option<String>,
    pub mount_mounted_at: Option<OffsetDateTime>,
    pub mount_on_bike_since: Option<OffsetDateTime>,
}

impl ComponentRow {
    pub fn into_component(self, usage: Usage) -> Component {
        let mount = match (
            self.mount_id,
            self.mount_parent_id,
            self.mount_slot,
            self.mount_mounted_at,
        ) {
            (Some(id), Some(parent_id), Some(slot), Some(mounted_at)) => Some(CurrentMount {
                id,
                parent_id,
                slot,
                mounted_at: mounted_at.into(),
                on_bike_since: self.mount_on_bike_since.map(Timestamp),
            }),
            _ => None,
        };
        let serviceable = serviceable(self.r#type, self.subtype);
        Component {
            id: self.id,
            r#type: self.r#type,
            name: self.name,
            brand: self.brand,
            model: self.model,
            catalog_item_id: self.catalog_item_id,
            serviceable,
            subtype: self.subtype,
            purchased_at: self.purchased_at.map(Day),
            price: self.price,
            initial_distance: self.initial_distance,
            initial_moving_time: self.initial_moving_time,
            retired_at: self.retired_at.map(Timestamp),
            notes: self.notes,
            created_at: self.created_at.into(),
            usage,
            mount,
        }
    }
}

/// A mounted component with everything that hangs on it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ComponentNode {
    #[serde(flatten)]
    pub component: Component,
    /// Components currently mounted on this one.
    #[schema(no_recursion)]
    pub components: Vec<ComponentNode>,
}

/// The tree of components currently mounted on `root`, with usage.
pub(crate) async fn mounted_tree(
    db: &mut PgConnection,
    user_id: Uuid,
    root: Uuid,
) -> Result<Vec<ComponentNode>, ApiError> {
    let sql = format!(
        "SELECT {COMPONENT_COLUMNS} FROM {COMPONENT_FROM}
         JOIN component p ON p.id = m.parent_id
         LEFT JOIN slot s ON s.parent_type = p.type AND s.key = m.slot
         WHERE c.user_id = $1
         ORDER BY s.position, c.id"
    );
    let rows: Vec<ComponentRow> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(user_id)
        .fetch_all(&mut *db)
        .await?;
    let mut by_parent: HashMap<Uuid, Vec<ComponentRow>> = HashMap::new();
    for row in rows {
        if let Some(parent) = row.mount_parent_id {
            by_parent.entry(parent).or_default().push(row);
        }
    }

    // Usage only of what hangs on `root`, not of the user's other bikes.
    let mut ids = Vec::new();
    let mut parents = vec![root];
    while let Some(parent) = parents.pop() {
        for row in by_parent.get(&parent).into_iter().flatten() {
            // Each part hangs on one parent, so only a cycle repeats it.
            if row.id != root {
                ids.push(row.id);
                parents.push(row.id);
            }
        }
    }
    let usage = usage::for_components(&mut *db, &ids).await?;

    // The mount tree has no cycles (checked when mounting); the depth limit
    // only guards against corrupt data.
    fn build(
        parent: Uuid,
        by_parent: &mut HashMap<Uuid, Vec<ComponentRow>>,
        usage: &HashMap<Uuid, Usage>,
        depth: usize,
    ) -> Vec<ComponentNode> {
        if depth > 16 {
            return Vec::new();
        }
        by_parent
            .remove(&parent)
            .unwrap_or_default()
            .into_iter()
            .map(|row| {
                let id = row.id;
                let own = usage.get(&id).copied().unwrap_or_default();
                ComponentNode {
                    component: row.into_component(own),
                    components: build(id, by_parent, usage, depth + 1),
                }
            })
            .collect()
    }
    Ok(build(root, &mut by_parent, &usage, 0))
}

/// Which bikes or components to list.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Not retired.
    #[default]
    Active,
    Retired,
    All,
}

impl Status {
    /// SQL condition on `c.retired_at`.
    pub(crate) fn condition(self) -> &'static str {
        match self {
            Self::Active => "c.retired_at IS NULL",
            Self::Retired => "c.retired_at IS NOT NULL",
            Self::All => "true",
        }
    }
}

/// Loads a component (not a bike) of the user with usage and current mount.
pub(crate) async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Component, ApiError> {
    let row: ComponentRow = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COMPONENT_COLUMNS} FROM {COMPONENT_FROM}
         WHERE c.user_id = $1 AND c.id = $2 AND c.type <> 'bike'"
    )))
    .bind(user_id)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let usage = usage::for_component(&mut *db, id)
        .await?
        .unwrap_or_default();
    Ok(row.into_component(usage))
}

/// Type and subtype of a bike or component of the user.
pub(crate) async fn part_kind(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<PartKind>, ApiError> {
    Ok(
        sqlx::query_as("SELECT type, subtype FROM component WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .fetch_optional(db)
            .await?,
    )
}

/// Each component's name and the name of the bike it currently hangs on
/// (through any number of levels), if any.
pub(crate) async fn places(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> sqlx::Result<HashMap<Uuid, (String, Option<String>)>> {
    let rows: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "WITH RECURSIVE up (component_id, node_id, depth) AS (
             SELECT id, id, 0 FROM component WHERE id = ANY ($1)
           UNION ALL
             SELECT u.component_id, m.parent_id, u.depth + 1
             FROM up u
             JOIN mount m ON m.child_id = u.node_id AND m.unmounted_at IS NULL
             WHERE u.depth < 16
         )
         SELECT DISTINCT ON (u.component_id)
                u.component_id, c.name,
                CASE WHEN top.type = 'bike' AND top.id <> c.id THEN top.name END
         FROM up u
         JOIN component c ON c.id = u.component_id
         JOIN component top ON top.id = u.node_id
         ORDER BY u.component_id, u.depth DESC",
    )
    .bind(ids)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, bike)| (id, (name, bike)))
        .collect())
}

/// The subtype called `key`, if it is one of the component type's.
/// Parsed here, not by serde, so a name that no type has is
/// `unknown_subtype` like that of another type, not `invalid_body`.
async fn check_subtype(
    db: &mut PgConnection,
    r#type: ComponentType,
    key: &str,
) -> Result<Subtype, ApiError> {
    let subtype = Subtype::parse(key).ok_or(ApiError::invalid("unknown_subtype"))?;
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM catalog_subtype WHERE catalog_type = $1 AND key = $2)",
    )
    .bind(r#type)
    .bind(subtype)
    .fetch_one(db)
    .await?;
    if known {
        Ok(subtype)
    } else {
        Err(ApiError::invalid("unknown_subtype"))
    }
}

/// The subtype of a catalog entry, if any.
pub(crate) async fn catalog_subtype(
    db: &mut PgConnection,
    item: Option<Uuid>,
) -> Result<Option<Subtype>, ApiError> {
    let Some(item) = item else { return Ok(None) };
    Ok(
        sqlx::query_scalar("SELECT subtype FROM catalog_item WHERE id = $1")
            .bind(item)
            .fetch_one(db)
            .await?,
    )
}

/// Checks that a catalog entry exists and describes this component type.
pub(crate) async fn check_catalog_item(
    db: &mut PgConnection,
    item: Option<Uuid>,
    r#type: ComponentType,
) -> Result<(), ApiError> {
    let Some(item) = item else { return Ok(()) };
    let item_type: Option<Option<ComponentType>> = sqlx::query_scalar(
        "SELECT ct.component_type FROM catalog_item ci
         JOIN catalog_type ct ON ct.key = ci.type WHERE ci.id = $1",
    )
    .bind(item)
    .fetch_optional(db)
    .await?;
    match item_type {
        None => Err(ApiError::invalid("unknown_catalog_item")),
        Some(Some(t)) if t == r#type => Ok(()),
        Some(_) => Err(ApiError::invalid("catalog_item_mismatch")),
    }
}

/// The user's components (not bikes) in creation order, those after the id
/// `after`, at most `limit`.
pub async fn list(
    db: &mut PgConnection,
    user_id: Uuid,
    r#type: Option<ComponentType>,
    status: Status,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Component>, ApiError> {
    let rows: Vec<ComponentRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COMPONENT_COLUMNS} FROM {COMPONENT_FROM}
         WHERE c.user_id = $1 AND c.type <> 'bike' AND {}
           AND ($2::text IS NULL OR c.type = $2)
           AND ($3::uuid IS NULL OR c.id > $3)
         ORDER BY c.id LIMIT $4",
        status.condition()
    )))
    .bind(user_id)
    .bind(r#type)
    .bind(after)
    .bind(limit)
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let usage = usage::for_components(&mut *db, &ids).await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let u = usage.get(&row.id).copied().unwrap_or_default();
            row.into_component(u)
        })
        .collect())
}

/// `404` unless the bike or component belongs to the user.
pub(crate) async fn check_owned(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<(), ApiError> {
    match part_kind(db, user_id, id).await? {
        Some(_) => Ok(()),
        None => Err(ApiError::not_found()),
    }
}

/// Adds a component. Without a `subtype` it gets the catalog entry's.
pub async fn create(
    db: &mut PgConnection,
    user_id: Uuid,
    r#type: ComponentType,
    fields: &Fields,
    catalog_item_id: Option<Uuid>,
    subtype: Option<String>,
) -> Result<Uuid, ApiError> {
    check_catalog_item(&mut *db, catalog_item_id, r#type).await?;
    let subtype = match subtype {
        Some(subtype) => Some(check_subtype(&mut *db, r#type, &subtype).await?),
        None => catalog_subtype(&mut *db, catalog_item_id).await?,
    };
    let id = fields
        .insert(&mut *db, user_id, r#type, catalog_item_id)
        .await?;
    store_subtype(db, id, subtype).await?;
    Ok(id)
}

async fn store_subtype(
    db: &mut PgConnection,
    id: Uuid,
    subtype: Option<Subtype>,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE component SET subtype = $2 WHERE id = $1")
        .bind(id)
        .bind(subtype)
        .execute(db)
        .await?;
    Ok(())
}

/// Changes or clears the subtype. One that is not serviceable is refused
/// (`409 rules_exist`) while the component has rules.
pub async fn set_subtype(
    db: &mut PgConnection,
    id: Uuid,
    r#type: ComponentType,
    subtype: Option<String>,
) -> Result<(), ApiError> {
    let subtype = match subtype {
        Some(s) => Some(check_subtype(&mut *db, r#type, &s).await?),
        None => None,
    };
    if !serviceable(r#type, subtype) {
        let has_rules: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM service_rule WHERE component_id = $1)",
        )
        .bind(id)
        .fetch_one(&mut *db)
        .await?;
        if has_rules {
            return Err(ApiError::conflict("rules_exist"));
        }
    }
    store_subtype(db, id, subtype).await?;
    Ok(())
}

/// Changes or clears the catalog entry, which must be of the same type.
pub async fn set_catalog_item(
    db: &mut PgConnection,
    id: Uuid,
    r#type: ComponentType,
    item: Option<Uuid>,
) -> Result<(), ApiError> {
    check_catalog_item(&mut *db, item, r#type).await?;
    sqlx::query("UPDATE component SET catalog_item_id = $2 WHERE id = $1")
        .bind(id)
        .bind(item)
        .execute(db)
        .await?;
    Ok(())
}

/// Deletes a bike (`bike`) or another component of the user; `404` if there
/// is none.
pub async fn delete(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    id: Uuid,
    bike: bool,
) -> Result<(), ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM component WHERE id = $1 AND user_id = $2 AND (type = 'bike') = $3",
    )
    .bind(id)
    .bind(user_id)
    .bind(bike)
    .execute(db)
    .await?
    .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    Ok(())
}
