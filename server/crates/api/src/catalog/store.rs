//! Reading the catalog from the database.

use std::collections::HashMap;

use domain::{
    measurement::MeasurementKind,
    part::{CatalogCategory, ComponentType, InterfaceKind},
};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::ApiError;

/// A kind of catalog entry with its subtypes.
#[derive(Debug, Serialize, ToSchema)]
pub struct CatalogType {
    #[schema(example = "bearing")]
    pub key: String,
    /// The component type that entries of this kind describe; `null` for
    /// consumables such as lubricants.
    pub component_type: Option<ComponentType>,
    /// Finer kinds in display order, e.g. `cartridge` and `cup_and_cone`.
    pub subtypes: Vec<String>,
}

/// Every catalog type with its subtypes, by key.
pub async fn types(db: &mut PgConnection) -> sqlx::Result<Vec<CatalogType>> {
    let rows: Vec<(String, Option<ComponentType>, Option<String>)> = sqlx::query_as(
        "SELECT t.key, t.component_type, s.key
         FROM catalog_type t LEFT JOIN catalog_subtype s ON s.catalog_type = t.key
         ORDER BY t.key, s.position",
    )
    .fetch_all(db)
    .await?;
    let mut types: Vec<CatalogType> = Vec::new();
    for (key, component_type, subtype) in rows {
        if types.last().is_none_or(|t| t.key != key) {
            types.push(CatalogType {
                key,
                component_type,
                subtypes: Vec::new(),
            });
        }
        if let (Some(t), Some(s)) = (types.last_mut(), subtype) {
            t.subtypes.push(s);
        }
    }
    Ok(types)
}

/// An interface kind with its standards.
#[derive(Debug, Serialize, ToSchema)]
pub struct InterfaceKindEntry {
    pub key: InterfaceKind,
    /// In display order.
    pub standards: Vec<InterfaceStandard>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InterfaceStandard {
    #[schema(example = "6902")]
    pub key: String,
    #[schema(example = "6902 (15 × 28 × 7)")]
    pub label: String,
}

/// Every interface kind with its standards, in display order.
pub async fn interface_kinds(db: &mut PgConnection) -> sqlx::Result<Vec<InterfaceKindEntry>> {
    let rows: Vec<(InterfaceKind, String, String)> = sqlx::query_as(
        "SELECT k.key, s.key, s.label
         FROM interface_kind k JOIN interface_standard s ON s.kind = k.key
         ORDER BY k.position, s.position",
    )
    .fetch_all(db)
    .await?;
    let mut kinds: Vec<InterfaceKindEntry> = Vec::new();
    for (kind, key, label) in rows {
        if kinds.last().is_none_or(|k| k.key != kind) {
            kinds.push(InterfaceKindEntry {
                key: kind,
                standards: Vec::new(),
            });
        }
        if let Some(k) = kinds.last_mut() {
            k.standards.push(InterfaceStandard { key, label });
        }
    }
    Ok(kinds)
}

/// A model or consumable in the catalog.
#[derive(Debug, Serialize, ToSchema)]
pub struct CatalogItem {
    pub id: Uuid,
    /// Catalog type, see `/v1/catalog/types`.
    #[schema(example = "bearing")]
    pub r#type: String,
    #[schema(example = "cartridge")]
    pub subtype: Option<String>,
    /// The riding it is made for; `null` where that makes no difference, as
    /// for a chain, and for generic entries.
    pub category: Option<CatalogCategory>,
    #[schema(example = "Generic")]
    pub brand: String,
    #[schema(example = "6902 cartridge bearing")]
    pub model: String,
    /// Manufacturer part number.
    pub mpn: Option<String>,
    /// A stand-in for any part of this kind rather than one maker's product.
    pub generic: bool,
    /// Checked by us; unverified entries are suggestions by users.
    pub verified: bool,
    /// Further type specific data, e.g. `{"bore_mm": 15}`.
    #[schema(value_type = Object)]
    pub specs: serde_json::Value,
    /// Interface standards: the part's own (`slot` is `null`) and those it
    /// offers to parts mounted in its slots. Several of one kind mean "any of".
    pub interfaces: Vec<Interface>,
    /// The maker's service intervals. In rules and templates they take the
    /// place of what the brand says in general for a component of this
    /// model, or for one last serviced with this product.
    pub service_intervals: Vec<ServiceInterval>,
    /// The maker's own wear limits. They take the place of the general limit
    /// for a component of this model; empty where the maker gives none.
    pub wear_limits: Vec<WearLimit>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct Interface {
    /// `null` for the part itself, else a slot of its component type.
    #[schema(example = json!(null))]
    pub slot: Option<String>,
    pub kind: InterfaceKind,
    #[schema(example = "6902")]
    pub standard: String,
}

#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
pub struct ServiceInterval {
    /// The service rule template it refines, e.g. `chain_wax`.
    #[schema(example = "chain_wax")]
    pub template: String,
    /// Metres.
    pub interval_distance: Option<i64>,
    /// Seconds.
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    pub source_url: String,
}

/// When the maker says a model is worn out.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
pub struct WearLimit {
    pub kind: MeasurementKind,
    /// In the kind's unit: percent for chain elongation, else millimetres.
    #[schema(example = 0.8)]
    pub threshold: f64,
    pub source_url: String,
    /// It only holds when measured with a tool the maker approves, listed at
    /// `source_url`.
    pub approved_tool: bool,
}

#[derive(sqlx::FromRow)]
struct ItemRow {
    id: Uuid,
    r#type: String,
    subtype: Option<String>,
    category: Option<CatalogCategory>,
    brand: String,
    model: String,
    mpn: Option<String>,
    generic: bool,
    verified: bool,
    specs: serde_json::Value,
}

#[derive(sqlx::FromRow)]
struct IntervalRow {
    catalog_item_id: Uuid,
    #[sqlx(flatten)]
    interval: ServiceInterval,
}

#[derive(sqlx::FromRow)]
struct WearLimitRow {
    catalog_item_id: Uuid,
    #[sqlx(flatten)]
    limit: WearLimit,
}

const ITEM_COLUMNS: &str = "ci.id, ci.type, ci.subtype, ci.category, ci.brand, ci.model, ci.mpn, \
                            ci.generic, ci.verified, ci.specs";

/// Entries a user sees: verified ones and their own suggestions.
const VISIBLE: &str = "(ci.verified OR ci.suggested_by = $1)";

/// An interface with the item that has it.
#[derive(sqlx::FromRow)]
struct InterfaceRow {
    catalog_item_id: Uuid,
    #[sqlx(flatten)]
    interface: Interface,
}

/// What belongs to an item but is stored in tables of its own.
#[derive(Default)]
struct Extras {
    interfaces: Vec<Interface>,
    service_intervals: Vec<ServiceInterval>,
    wear_limits: Vec<WearLimit>,
}

/// Adds interfaces, intervals and wear limits to the rows, keeping their order.
async fn complete(db: &mut PgConnection, rows: Vec<ItemRow>) -> Result<Vec<CatalogItem>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let interfaces: Vec<InterfaceRow> = sqlx::query_as(
        "SELECT i.catalog_item_id, i.slot, i.kind, i.standard
         FROM catalog_item_interface i
         JOIN interface_kind k ON k.key = i.kind
         JOIN interface_standard s ON s.kind = i.kind AND s.key = i.standard
         WHERE i.catalog_item_id = ANY($1)
         ORDER BY i.slot NULLS FIRST, k.position, s.position",
    )
    .bind(&ids)
    .fetch_all(&mut *db)
    .await?;
    let intervals: Vec<IntervalRow> = sqlx::query_as(
        "SELECT catalog_item_id, template, interval_distance, interval_moving_time,
                    interval_days, source_url
             FROM catalog_item_interval WHERE catalog_item_id = ANY($1)
             ORDER BY template",
    )
    .bind(&ids)
    .fetch_all(&mut *db)
    .await?;

    let limits: Vec<WearLimitRow> = sqlx::query_as(
        "SELECT catalog_item_id, kind, threshold::float8 AS threshold, source_url,
                approved_tool
         FROM catalog_item_wear_limit WHERE catalog_item_id = ANY($1)
         ORDER BY kind",
    )
    .bind(&ids)
    .fetch_all(&mut *db)
    .await?;

    let mut by_item: HashMap<Uuid, Extras> = HashMap::new();
    for row in interfaces {
        let extras = by_item.entry(row.catalog_item_id).or_default();
        extras.interfaces.push(row.interface);
    }
    for row in intervals {
        let extras = by_item.entry(row.catalog_item_id).or_default();
        extras.service_intervals.push(row.interval);
    }
    for row in limits {
        let extras = by_item.entry(row.catalog_item_id).or_default();
        extras.wear_limits.push(row.limit);
    }
    Ok(rows
        .into_iter()
        .map(|r| {
            let extras = by_item.remove(&r.id).unwrap_or_default();
            CatalogItem {
                id: r.id,
                r#type: r.r#type,
                subtype: r.subtype,
                category: r.category,
                brand: r.brand,
                model: r.model,
                mpn: r.mpn,
                generic: r.generic,
                verified: r.verified,
                specs: r.specs,
                interfaces: extras.interfaces,
                service_intervals: extras.service_intervals,
                wear_limits: extras.wear_limits,
            }
        })
        .collect())
}

/// Escapes `LIKE` wildcards so the search text matches literally.
fn like_pattern(q: &str) -> String {
    let mut out = String::with_capacity(q.len() + 2);
    out.push('%');
    for c in q.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

/// Which entries to list; `None` does not filter.
#[derive(Debug, Default, Clone, Copy)]
pub struct ItemFilter<'a> {
    pub r#type: Option<&'a str>,
    pub subtype: Option<&'a str>,
    pub category: Option<CatalogCategory>,
    /// Part of brand and model, or an exact manufacturer part number.
    pub q: Option<&'a str>,
    /// An own interface: kind and standard.
    pub interface: Option<(InterfaceKind, &'a str)>,
    pub generic: Option<bool>,
}

/// Matching entries by brand and model, those after the entry `after`, at
/// most `limit`.
pub async fn items(
    db: &mut PgConnection,
    user_id: Uuid,
    filter: ItemFilter<'_>,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<CatalogItem>, ApiError> {
    let rows: Vec<ItemRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {ITEM_COLUMNS} FROM catalog_item ci
         WHERE {VISIBLE}
           AND ($2::text IS NULL OR ci.type = $2)
           AND ($3::text IS NULL OR ci.subtype = $3)
           AND ($4::text IS NULL OR ci.brand || ' ' || ci.model ILIKE $5 OR lower(ci.mpn) = lower($4))
           AND ($6::text IS NULL OR EXISTS (
                SELECT 1 FROM catalog_item_interface i
                WHERE i.catalog_item_id = ci.id AND i.slot IS NULL
                  AND i.kind = $6 AND i.standard = $7))
           AND ($8::boolean IS NULL OR ci.generic = $8)
           AND ($9::uuid IS NULL OR (lower(ci.brand), lower(ci.model), ci.id) >
                (SELECT lower(brand), lower(model), id FROM catalog_item WHERE id = $9))
           AND ($11::text IS NULL OR ci.category = $11)
         ORDER BY lower(ci.brand), lower(ci.model), ci.id
         LIMIT $10"
    )))
    .bind(user_id)
    .bind(filter.r#type)
    .bind(filter.subtype)
    .bind(filter.q)
    .bind(filter.q.map(like_pattern))
    .bind(filter.interface.map(|(kind, _)| kind))
    .bind(filter.interface.map(|(_, standard)| standard))
    .bind(filter.generic)
    .bind(after)
    .bind(limit)
    .bind(filter.category)
    .fetch_all(&mut *db)
    .await?;
    complete(db, rows).await
}

/// One entry, `404` if the user does not see it.
pub async fn item(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<CatalogItem, ApiError> {
    let row: Option<ItemRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {ITEM_COLUMNS} FROM catalog_item ci WHERE {VISIBLE} AND ci.id = $2"
    )))
    .bind(user_id)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?;
    let row = row.ok_or_else(ApiError::not_found)?;
    complete(db, vec![row])
        .await?
        .pop()
        .ok_or_else(ApiError::not_found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_text_matches_literally() {
        assert_eq!(like_pattern("6902"), "%6902%");
        assert_eq!(like_pattern("50%_a\\"), "%50\\%\\_a\\\\%");
    }
}
