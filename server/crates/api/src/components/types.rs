//! The component type catalog: which kinds of parts there are, where other
//! parts mount on them and which maintenance fits them.

use std::collections::HashMap;

use domain::{
    activity::ActivityType,
    measurement::MeasurementKind,
    part::{BikeType, ComponentType, InterfaceKind, serviceable},
    rule::Interval,
    service::ServiceKind,
};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;

/// A kind of component and where other components mount on it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ComponentTypeEntry {
    /// Stable identifier, e.g. `chain` or `rear_wheel`.
    pub key: ComponentType,
    /// Activity types that count towards usage.
    pub counted_activity_types: Vec<ActivityType>,
    /// Places on a component of this type where other components are
    /// mounted, in display order. Each holds one component at a time.
    pub slots: Vec<Slot>,
    /// Service kinds that fit this type, most common first. Services and
    /// service rules of other kinds are refused (`422 kind_not_allowed`).
    pub service_kinds: Vec<ServiceKind>,
    /// The units a rule of each of `service_kinds` counts in.
    pub interval_units: Vec<KindUnits>,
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

/// The units that intervals of a service kind may have.
#[derive(Debug, Serialize, ToSchema)]
pub struct KindUnits {
    pub service_kind: ServiceKind,
    /// The main one first. A rule needs an interval in one of them.
    pub units: Vec<Interval>,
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
#[derive(Debug, Serialize, sqlx::FromRow, ToSchema)]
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

/// A slot with the component type that has it.
#[derive(sqlx::FromRow)]
struct SlotRow {
    parent_type: ComponentType,
    #[sqlx(flatten)]
    slot: Slot,
}

/// Every component type with its slots, by key.
pub async fn load_all(db: &mut PgConnection) -> sqlx::Result<Vec<ComponentTypeEntry>> {
    let rows: Vec<(ComponentType, Vec<ActivityType>)> =
        sqlx::query_as("SELECT key, counted_activity_types FROM component_type ORDER BY key")
            .fetch_all(&mut *db)
            .await?;
    let slots: Vec<SlotRow> = sqlx::query_as(
        "SELECT parent_type, key, child_type AS component_type, interface_kinds, bike_types FROM slot
         ORDER BY parent_type, position",
    )
    .fetch_all(&mut *db)
    .await?;
    // Subtypes of component types only; consumables have subtypes too.
    let subtypes: Vec<(ComponentType, String)> = sqlx::query_as(
        "SELECT s.catalog_type, s.key FROM catalog_subtype s
         JOIN component_type t ON t.key = s.catalog_type
         ORDER BY s.catalog_type, s.position",
    )
    .fetch_all(&mut *db)
    .await?;
    let mut by_parent: HashMap<ComponentType, Vec<Slot>> = HashMap::new();
    for row in slots {
        by_parent.entry(row.parent_type).or_default().push(row.slot);
    }
    Ok(rows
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
                    let serviceable = serviceable(key, Some(sub));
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
                serviceable: serviceable(key, None),
                subtype_overrides,
                slots: by_parent.remove(&key).unwrap_or_default(),
                service_kinds: ServiceKind::allowed_on(key).to_vec(),
                interval_units: ServiceKind::allowed_on(key)
                    .iter()
                    .map(|&service_kind| KindUnits {
                        service_kind,
                        units: service_kind.push_back_units().to_vec(),
                    })
                    .collect(),
                measure_alone: measurement.is_some_and(MeasurementKind::measured_alone),
                measurement,
                key,
                counted_activity_types,
            }
        })
        .collect())
}
