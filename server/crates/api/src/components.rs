//! Components: every part that can be mounted, including bikes and wheels.
//!
//! This module holds what bikes and other components share: the response
//! types, loading from the database, validation of the editable fields and the
//! component type catalog. Usage is never stored, see [`crate::usage`].

use std::collections::HashMap;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
// Dynamic SQL below only splices in constant fragments; values are bound.
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor, postgres::PgDatabaseError};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    bikes::BikeType,
    catalog::InterfaceKind,
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::{self, Day, MAX_NAME_LEN, MAX_NOTES_LEN, Timestamp, nullable},
    mounts,
    pagination::{Page, PageParams},
    services::{MeasurementKind, ServiceKind},
    usage::{self, Usage},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_component_types))
        .routes(routes!(list_components, create_component))
        .routes(routes!(get_component, update_component, delete_component))
}

/// What a component is. A fixed vocabulary, since code decides by it
/// (service kinds, measurements, serviceable); table `component_type`
/// holds the same keys for foreign keys and the data that stays data
/// (counted activity types, slots), and a test compares the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ComponentType {
    /// A whole bike, the root of a part tree. Created via `/v1/bikes`.
    Bike,
    Chain,
    Cassette,
    Tire,
    /// Brake rotor.
    Rotor,
    /// Brake pads (one pair).
    Pads,
    FrontWheel,
    RearWheel,
    /// Freehub body.
    Freehub,
    /// A single cartridge or cup-and-cone bearing, e.g. in a hub.
    Bearing,
    BottomBracket,
    Headset,
    /// Suspension or rigid fork; carries the front wheel.
    Fork,
    RearShock,
}

impl ComponentType {
    pub const ALL: [Self; 14] = [
        Self::Bike,
        Self::Chain,
        Self::Cassette,
        Self::Tire,
        Self::Rotor,
        Self::Pads,
        Self::FrontWheel,
        Self::RearWheel,
        Self::Freehub,
        Self::Bearing,
        Self::BottomBracket,
        Self::Headset,
        Self::Fork,
        Self::RearShock,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bike => "bike",
            Self::Chain => "chain",
            Self::Cassette => "cassette",
            Self::Tire => "tire",
            Self::Rotor => "rotor",
            Self::Pads => "pads",
            Self::FrontWheel => "front_wheel",
            Self::RearWheel => "rear_wheel",
            Self::Freehub => "freehub",
            Self::Bearing => "bearing",
            Self::BottomBracket => "bottom_bracket",
            Self::Headset => "headset",
            Self::Fork => "fork",
            Self::RearShock => "rear_shock",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }
}

/// A kind of component and where other components mount on it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ComponentTypeEntry {
    /// Stable identifier, e.g. `chain` or `rear_wheel`.
    pub key: ComponentType,
    /// Activity types that count towards usage.
    pub counted_activity_types: Vec<String>,
    /// Places on a component of this type where other components are
    /// mounted, in display order. Each holds one component at a time.
    pub slots: Vec<Slot>,
    /// Service kinds that fit this type, most common first. Services and
    /// service rules of other kinds are refused (`422 kind_not_allowed`).
    pub service_kinds: Vec<ServiceKind>,
    /// The wear measurement of this type, `null` if it has none.
    pub measurement: Option<MeasurementKind>,
    /// Whether clients offer to record `measurement` on its own ("Measure"
    /// on the service sheet). Pad thickness is taken at a pad check instead.
    pub measure_alone: bool,
    /// Whether parts of this type get maintenance (rules, templates,
    /// services other than `replace`, a marker on the bike drawing).
    pub serviceable: bool,
    /// Subtypes that differ from the type, e.g. a rigid fork: not
    /// serviceable, only `replace`.
    pub subtype_overrides: Vec<SubtypeOverride>,
}

/// A subtype whose maintenance differs from its type's.
#[derive(Debug, Serialize, ToSchema)]
pub struct SubtypeOverride {
    #[schema(example = "rigid")]
    pub subtype: String,
    pub serviceable: bool,
    pub service_kinds: Vec<ServiceKind>,
}

/// A place on a parent component that takes one component of one type.
#[derive(Debug, Serialize, ToSchema)]
pub struct Slot {
    /// Unique within the parent type, e.g. `bearing_left`.
    #[schema(example = "bearing_left")]
    pub key: String,
    /// The type of component that fits.
    pub component_type: ComponentType,
    /// Interface kinds that must match for a part to fit, e.g.
    /// `bearing_size`: the parent offers a standard for this slot, the
    /// part has one of its own (see `/v1/catalog/items`). Not checked yet.
    pub interface_kinds: Vec<InterfaceKind>,
    /// Bike slots only: the bike types that have this slot, e.g.
    /// `rear_shock` only on `full_suspension`. Absent = every bike type.
    /// A bike without a type has none of these slots.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bike_types: Option<Vec<BikeType>>,
}

/// A `slot` row: parent type, key, child type, interface kinds, bike types.
type SlotRow = (
    ComponentType,
    String,
    ComponentType,
    Vec<String>,
    Option<Vec<String>>,
);

/// List component types.
///
/// A small fixed catalog, always returned on a single page.
#[utoipa::path(
    get,
    path = "/component-types",
    tag = "component-types",
    responses((status = 200, description = "All component types", body = Page<ComponentTypeEntry>)),
)]
async fn list_component_types(
    State(state): State<AppState>,
    _auth: CurrentUser,
) -> Result<Json<Page<ComponentTypeEntry>>, ApiError> {
    let rows: Vec<(ComponentType, Vec<String>)> =
        sqlx::query_as("SELECT key, counted_activity_types FROM component_type ORDER BY key")
            .fetch_all(&state.db)
            .await?;
    let slots: Vec<SlotRow> = sqlx::query_as(
        "SELECT parent_type, key, child_type, interface_kinds, bike_types FROM slot
         ORDER BY parent_type, position",
    )
    .fetch_all(&state.db)
    .await?;
    // Subtypes of component types only; consumables have subtypes too.
    let subtypes: Vec<(ComponentType, String)> = sqlx::query_as(
        "SELECT s.catalog_type, s.key FROM catalog_subtype s
         JOIN component_type t ON t.key = s.catalog_type
         ORDER BY s.catalog_type, s.position",
    )
    .fetch_all(&state.db)
    .await?;
    let mut by_parent: HashMap<ComponentType, Vec<Slot>> = HashMap::new();
    for (parent, key, component_type, interface_kinds, bike_types) in slots {
        by_parent.entry(parent).or_default().push(Slot {
            key,
            component_type,
            interface_kinds: interface_kinds
                .iter()
                .map(|k| InterfaceKind::from_db(k))
                .collect::<Result<_, _>>()?,
            bike_types: bike_types
                .map(|types| {
                    types
                        .iter()
                        .map(|t| BikeType::from_db(t))
                        .collect::<Result<_, _>>()
                })
                .transpose()?,
        });
    }
    let types = rows
        .into_iter()
        .map(|(key, counted_activity_types)| {
            let measurement = MeasurementKind::ALL
                .into_iter()
                .find(|m| m.component_type() == key);
            let subtype_overrides = subtypes
                .iter()
                .filter(|(t, _)| *t == key)
                .filter_map(|(_, sub)| {
                    let kinds = ServiceKind::allowed_on_part(key, Some(sub));
                    let serviceable = crate::services::serviceable(key, Some(sub));
                    (kinds != ServiceKind::allowed_on(key) || !serviceable).then(|| {
                        SubtypeOverride {
                            subtype: sub.clone(),
                            serviceable,
                            service_kinds: kinds.to_vec(),
                        }
                    })
                })
                .collect();
            ComponentTypeEntry {
                serviceable: crate::services::serviceable(key, None),
                subtype_overrides,
                slots: by_parent.remove(&key).unwrap_or_default(),
                service_kinds: ServiceKind::allowed_on(key).to_vec(),
                measure_alone: measurement.is_some_and(MeasurementKind::measured_alone),
                measurement,
                key,
                counted_activity_types,
            }
        })
        .collect();
    Ok(Json(Page::single(types)))
}

/// The mount a component currently hangs on (open, without end).
#[derive(Debug, Serialize, ToSchema)]
pub struct CurrentMount {
    pub id: Uuid,
    pub parent_id: Uuid,
    #[schema(example = "bearing_left")]
    pub slot: String,
    pub mounted_at: Timestamp,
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
    #[schema(example = "air")]
    pub subtype: Option<String>,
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
     m.mounted_at AS mount_mounted_at";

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
    pub subtype: Option<String>,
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
            }),
            _ => None,
        };
        let serviceable = crate::services::serviceable(self.r#type, self.subtype.as_deref());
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
    let usage = crate::usage::for_user(&mut *db, user_id).await?;

    let mut by_parent: HashMap<Uuid, Vec<ComponentRow>> = HashMap::new();
    for row in rows {
        if let Some(parent) = row.mount_parent_id {
            by_parent.entry(parent).or_default().push(row);
        }
    }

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

/// Editable fields shared by bikes and components, as sent on create.
#[derive(Debug, Deserialize, ToSchema)]
pub struct NewFields {
    #[schema(example = "Chain A")]
    pub name: String,
    #[serde(default)]
    pub brand: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub purchased_at: Option<Day>,
    /// Decimal string with up to two decimals, e.g. `"49.99"`.
    #[serde(default)]
    #[schema(example = "49.99")]
    pub price: Option<String>,
    /// Metres ridden before the first recorded activity.
    #[serde(default)]
    #[schema(minimum = 0)]
    pub initial_distance: i64,
    /// Seconds ridden before the first recorded activity.
    #[serde(default)]
    #[schema(minimum = 0)]
    pub initial_moving_time: i64,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Merge patch of the shared fields: absent keeps, `null` clears.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct FieldsPatch {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    pub brand: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    pub model: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Day>)]
    pub purchased_at: Option<Option<Day>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>, example = "49.99")]
    pub price: Option<Option<String>>,
    #[schema(minimum = 0)]
    pub initial_distance: Option<i64>,
    #[schema(minimum = 0)]
    pub initial_moving_time: Option<i64>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    pub notes: Option<Option<String>>,
    /// Retiring closes the open mounts of the component and of everything
    /// mounted on it at this time. `null` reactivates it, without remounting.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Timestamp>)]
    pub retired_at: Option<Option<Timestamp>>,
}

/// Validated values of the shared fields, ready to be written.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct Fields {
    pub name: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub purchased_at: Option<Date>,
    pub price: Option<String>,
    pub initial_distance: i64,
    pub initial_moving_time: i64,
    pub notes: Option<String>,
    pub retired_at: Option<OffsetDateTime>,
}

impl Fields {
    pub fn from_new(new: NewFields) -> Result<Self, ApiError> {
        Ok(Self {
            name: fields::name(&new.name)?,
            brand: fields::optional_text(new.brand.as_deref(), MAX_NAME_LEN, "invalid_brand")?,
            model: fields::optional_text(new.model.as_deref(), MAX_NAME_LEN, "invalid_model")?,
            purchased_at: new.purchased_at.map(|d| d.0),
            price: fields::price(new.price.as_deref())?,
            initial_distance: fields::non_negative(
                new.initial_distance,
                "invalid_initial_distance",
            )?,
            initial_moving_time: fields::non_negative(
                new.initial_moving_time,
                "invalid_initial_moving_time",
            )?,
            notes: fields::optional_text(new.notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?,
            retired_at: None,
        })
    }

    /// Applies a patch on top of the stored values.
    pub fn patched(mut self, patch: FieldsPatch) -> Result<Self, ApiError> {
        if let Some(name) = patch.name {
            self.name = fields::name(&name)?;
        }
        if let Some(brand) = patch.brand {
            self.brand = fields::optional_text(brand.as_deref(), MAX_NAME_LEN, "invalid_brand")?;
        }
        if let Some(model) = patch.model {
            self.model = fields::optional_text(model.as_deref(), MAX_NAME_LEN, "invalid_model")?;
        }
        if let Some(purchased_at) = patch.purchased_at {
            self.purchased_at = purchased_at.map(|d| d.0);
        }
        if let Some(price) = patch.price {
            self.price = fields::price(price.as_deref())?;
        }
        if let Some(distance) = patch.initial_distance {
            self.initial_distance = fields::non_negative(distance, "invalid_initial_distance")?;
        }
        if let Some(time) = patch.initial_moving_time {
            self.initial_moving_time = fields::non_negative(time, "invalid_initial_moving_time")?;
        }
        if let Some(notes) = patch.notes {
            self.notes = fields::optional_text(notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?;
        }
        if let Some(retired_at) = patch.retired_at {
            self.retired_at = retired_at.map(|t| t.0);
        }
        Ok(self)
    }

    /// Loads the stored fields of a component of the user and locks its row.
    pub async fn load_for_update(
        db: impl PgExecutor<'_>,
        user_id: Uuid,
        id: Uuid,
        bike: bool,
    ) -> Result<Self, ApiError> {
        sqlx::query_as(
            "SELECT name, brand, model, purchased_at, price::text AS price, initial_distance,
                    initial_moving_time, notes, retired_at
             FROM component
             WHERE id = $1 AND user_id = $2 AND (type = 'bike') = $3
             FOR UPDATE",
        )
        .bind(id)
        .bind(user_id)
        .bind(bike)
        .fetch_optional(db)
        .await?
        .ok_or_else(ApiError::not_found)
    }

    /// Writes the fields to an existing component.
    pub async fn update(&self, db: impl PgExecutor<'_>, id: Uuid) -> Result<(), ApiError> {
        sqlx::query(
            "UPDATE component
             SET name = $2, brand = $3, model = $4, purchased_at = $5, price = $6::numeric,
                 initial_distance = $7, initial_moving_time = $8, notes = $9, retired_at = $10
             WHERE id = $1",
        )
        .bind(id)
        .bind(&self.name)
        .bind(&self.brand)
        .bind(&self.model)
        .bind(self.purchased_at)
        .bind(&self.price)
        .bind(self.initial_distance)
        .bind(self.initial_moving_time)
        .bind(&self.notes)
        .bind(self.retired_at)
        .execute(db)
        .await?;
        Ok(())
    }

    /// Inserts a new component and returns its id.
    pub async fn insert(
        &self,
        db: impl PgExecutor<'_>,
        user_id: Uuid,
        r#type: ComponentType,
        catalog_item_id: Option<Uuid>,
    ) -> Result<Uuid, ApiError> {
        let id = sqlx::query_scalar(
            "INSERT INTO component (user_id, type, name, brand, model, purchased_at, price,
                                    initial_distance, initial_moving_time, notes, catalog_item_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7::numeric, $8, $9, $10, $11)
             RETURNING id",
        )
        .bind(user_id)
        .bind(r#type)
        .bind(&self.name)
        .bind(&self.brand)
        .bind(&self.model)
        .bind(self.purchased_at)
        .bind(&self.price)
        .bind(self.initial_distance)
        .bind(self.initial_moving_time)
        .bind(&self.notes)
        .bind(catalog_item_id)
        .fetch_one(db)
        .await?;
        Ok(id)
    }
}

/// Closes every open mount of the component, as child and as parent, at `at`.
pub(crate) async fn close_open_mounts(
    db: impl PgExecutor<'_>,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE mount SET unmounted_at = $2
         WHERE (child_id = $1 OR parent_id = $1) AND unmounted_at IS NULL",
    )
    .bind(id)
    .bind(at)
    .execute(db)
    .await
    .map_err(mount_error)?;
    Ok(())
}

/// Maps violations of the mount constraints to client errors.
pub(crate) fn mount_error(err: sqlx::Error) -> ApiError {
    if let Some(db) = err.as_database_error()
        && let Some(pg) = db.try_downcast_ref::<PgDatabaseError>()
    {
        match pg.constraint() {
            Some("mount_interval_valid") => return ApiError::invalid("invalid_interval"),
            Some("mount_child_no_overlap") => return ApiError::conflict("mount_overlap"),
            Some("mount_slot_no_overlap") => return ApiError::conflict("slot_occupied"),
            _ => {}
        }
    }
    err.into()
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
pub(crate) async fn load_component(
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

/// Checks that `subtype` is one of the component type's subtypes.
async fn check_subtype(
    db: &mut PgConnection,
    r#type: ComponentType,
    subtype: String,
) -> Result<String, ApiError> {
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM catalog_subtype WHERE catalog_type = $1 AND key = $2)",
    )
    .bind(r#type)
    .bind(&subtype)
    .fetch_one(db)
    .await?;
    if known {
        Ok(subtype)
    } else {
        Err(ApiError::invalid("unknown_subtype"))
    }
}

/// The subtype of a catalog entry, if any.
async fn catalog_subtype(
    db: &mut PgConnection,
    item: Option<Uuid>,
) -> Result<Option<String>, ApiError> {
    let Some(item) = item else { return Ok(None) };
    Ok(
        sqlx::query_scalar("SELECT subtype FROM catalog_item WHERE id = $1")
            .bind(item)
            .fetch_one(db)
            .await?,
    )
}

/// Checks that a catalog entry exists and describes this component type.
async fn check_catalog_item(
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

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListComponentsParams {
    /// Only components of this type, e.g. `chain`.
    r#type: Option<ComponentType>,
    /// `active` (default), `retired` or `all`.
    #[serde(default)]
    #[param(inline)]
    status: Status,
}

/// List components (everything except bikes).
#[utoipa::path(
    get,
    path = "/components",
    tag = "components",
    params(ListComponentsParams, PageParams),
    responses(
        (status = 200, description = "Components in creation order", body = Page<Component>),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_components(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(filter): QueryParams<ListComponentsParams>,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Component>>, ApiError> {
    let limit = page.limit()?;
    let after = page
        .cursor()?
        .map(|c| {
            c.parse::<Uuid>()
                .map_err(|_| ApiError::invalid("invalid_cursor"))
        })
        .transpose()?;

    let mut db = state.db.acquire().await?;
    let rows: Vec<ComponentRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COMPONENT_COLUMNS} FROM {COMPONENT_FROM}
         WHERE c.user_id = $1 AND c.type <> 'bike' AND {}
           AND ($2::text IS NULL OR c.type = $2)
           AND ($3::uuid IS NULL OR c.id > $3)
         ORDER BY c.id LIMIT $4",
        filter.status.condition()
    )))
    .bind(auth.user_id)
    .bind(filter.r#type)
    .bind(after)
    .bind(i64::from(limit) + 1)
    .fetch_all(&mut *db)
    .await?;
    let usage = usage::for_user(&mut *db, auth.user_id).await?;

    let components = rows
        .into_iter()
        .map(|row| {
            let u = usage.get(&row.id).copied().unwrap_or_default();
            row.into_component(u)
        })
        .collect();
    Ok(Json(Page::new(components, limit, |c: &Component| {
        c.id.to_string()
    })))
}

/// Where to mount a new component right away.
#[derive(Debug, Deserialize, ToSchema)]
struct InitialMount {
    parent_id: Uuid,
    /// A slot of the parent's type that takes this component's type.
    #[schema(example = "chain")]
    slot: String,
    mounted_at: Timestamp,
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateComponent {
    /// Any type but `bike` (bikes have their own endpoint); `unknown_type`
    /// otherwise.
    #[schema(value_type = ComponentType)]
    r#type: String,
    #[serde(flatten)]
    fields: NewFields,
    /// Model from the parts catalog; must be of the same type.
    #[serde(default)]
    catalog_item_id: Option<Uuid>,
    /// A subtype of the component type (`unknown_subtype` otherwise);
    /// defaults to the catalog entry's.
    #[serde(default)]
    subtype: Option<String>,
    /// Mount the new component in the same step.
    #[serde(default)]
    mount: Option<InitialMount>,
}

/// Create a component, optionally mounted right away.
#[utoipa::path(
    post,
    path = "/components",
    tag = "components",
    request_body = CreateComponent,
    responses(
        (status = 201, description = "Created", body = Component),
        (status = 409, description = "Mount rejected: `slot_occupied`, `mount_cycle` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `unknown_type`, `catalog_item_mismatch`, `unknown_subtype`, `invalid_slot`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateComponent>,
) -> Result<(StatusCode, Json<Component>), ApiError> {
    let fields = Fields::from_new(req.fields)?;
    // Parsed here, not by serde, so an unknown type is `unknown_type` like
    // `bike` rather than a generic `invalid_body`.
    let r#type = ComponentType::parse(&req.r#type)
        .filter(|t| *t != ComponentType::Bike)
        .ok_or(ApiError::invalid("unknown_type"))?;
    let mut tx = state.db.begin().await?;
    check_catalog_item(&mut tx, req.catalog_item_id, r#type).await?;
    let subtype = match req.subtype {
        Some(subtype) => Some(check_subtype(&mut tx, r#type, subtype).await?),
        None => catalog_subtype(&mut tx, req.catalog_item_id).await?,
    };
    let id = fields
        .insert(&mut *tx, auth.user_id, r#type, req.catalog_item_id)
        .await?;
    sqlx::query("UPDATE component SET subtype = $2 WHERE id = $1")
        .bind(id)
        .bind(&subtype)
        .execute(&mut *tx)
        .await?;
    if let Some(m) = req.mount {
        mounts::mount(
            &mut tx,
            auth.user_id,
            id,
            m.parent_id,
            m.slot,
            m.mounted_at.0,
        )
        .await?;
    }
    let component = load_component(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(component)))
}

/// Get a component with its usage and current mount.
#[utoipa::path(
    get,
    path = "/components/{id}",
    tag = "components",
    params(("id" = Uuid, Path, description = "Component id")),
    responses(
        (status = 200, description = "The component", body = ComponentDetail),
        (status = 404, description = "`not_found`, also for bikes (see `/v1/bikes/{id}`)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<ComponentDetail>, ApiError> {
    let mut db = state.db.acquire().await?;
    let component = load_component(&mut db, auth.user_id, id).await?;
    let wear = crate::wear::summary(&mut db, id, component.r#type).await?;
    Ok(Json(ComponentDetail { component, wear }))
}

/// A component with how far it has worn.
#[derive(Debug, Serialize, ToSchema)]
pub struct ComponentDetail {
    #[serde(flatten)]
    pub component: Component,
    /// One entry per measurement kind of the component's type that has a
    /// measurement or a limit, e.g. chain elongation for a chain. Empty
    /// for types without measurements.
    pub wear: Vec<crate::wear::Wear>,
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateComponent {
    #[serde(flatten)]
    fields: FieldsPatch,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Uuid>)]
    catalog_item_id: Option<Option<Uuid>>,
    /// `null` clears it. A subtype that is not serviceable (rigid fork) is
    /// refused while the component has rules (`409 rules_exist`).
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    subtype: Option<Option<String>>,
}

/// Update a component (JSON merge patch).
///
/// The type cannot change. Setting `retired_at` closes the open mounts of the
/// component and of everything mounted on it.
#[utoipa::path(
    patch,
    path = "/components/{id}",
    tag = "components",
    params(("id" = Uuid, Path, description = "Component id")),
    request_body = UpdateComponent,
    responses(
        (status = 200, description = "Updated", body = Component),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`rules_exist`: the new subtype is not serviceable (rigid fork); delete the rules first", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `catalog_item_mismatch`, `unknown_subtype` or `invalid_interval`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateComponent>,
) -> Result<Json<Component>, ApiError> {
    let mut tx = state.db.begin().await?;
    let stored = Fields::load_for_update(&mut *tx, auth.user_id, id, false).await?;
    let was_retired = stored.retired_at.is_some();
    let fields = stored.patched(req.fields)?;
    fields.update(&mut *tx, id).await?;
    let r#type: ComponentType = sqlx::query_scalar("SELECT type FROM component WHERE id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if let Some(subtype) = req.subtype {
        let subtype = match subtype {
            Some(s) => Some(check_subtype(&mut tx, r#type, s).await?),
            None => None,
        };
        if !crate::services::serviceable(r#type, subtype.as_deref()) {
            let has_rules: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM service_rule WHERE component_id = $1)",
            )
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
            if has_rules {
                return Err(ApiError::conflict("rules_exist"));
            }
        }
        sqlx::query("UPDATE component SET subtype = $2 WHERE id = $1")
            .bind(id)
            .bind(subtype)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(item) = req.catalog_item_id {
        check_catalog_item(&mut tx, item, r#type).await?;
        sqlx::query("UPDATE component SET catalog_item_id = $2 WHERE id = $1")
            .bind(id)
            .bind(item)
            .execute(&mut *tx)
            .await?;
    }
    if let (false, Some(at)) = (was_retired, fields.retired_at) {
        close_open_mounts(&mut *tx, id, at).await?;
    }
    let component = load_component(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(component))
}

/// Delete a component.
///
/// Its mount history goes with it, and so do the mounts of anything that hung
/// on it. To keep the history, retire it instead (`PATCH` with `retired_at`).
#[utoipa::path(
    delete,
    path = "/components/{id}",
    tag = "components",
    params(("id" = Uuid, Path, description = "Component id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    let deleted =
        sqlx::query("DELETE FROM component WHERE id = $1 AND user_id = $2 AND type <> 'bike'")
            .bind(id)
            .bind(auth.user_id)
            .execute(&state.db)
            .await?
            .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_types_round_trip() {
        for t in ComponentType::ALL {
            assert_eq!(ComponentType::parse(t.as_str()), Some(t));
            // serde and sqlx derive their names; they must agree with as_str.
            assert_eq!(
                serde_json::to_value(t).expect("serializes"),
                serde_json::Value::from(t.as_str())
            );
        }
        assert_eq!(ComponentType::parse("rocket"), None);
    }
}
