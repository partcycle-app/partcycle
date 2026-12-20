//! The shared parts catalog: models and consumables with their subtype,
//! manufacturer part number, interface standards and default service
//! intervals, plus generic entries such as "Generic 6902 cartridge bearing".
//!
//! Read-only for now. Interfaces are recorded so a compatibility check can
//! follow; nothing compares them yet.

use std::collections::HashMap;

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    components::ComponentType,
    error::{ApiError, IdPath, Problem, QueryParams},
    pagination::{Page, PageParams},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_catalog_types))
        .routes(routes!(list_interface_kinds))
        .routes(routes!(list_catalog_items))
        .routes(routes!(get_catalog_item))
}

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

/// List catalog types and their subtypes.
///
/// A small fixed list, always on one page.
#[utoipa::path(
    get,
    path = "/catalog/types",
    tag = "catalog",
    responses((status = 200, description = "All catalog types", body = Page<CatalogType>)),
)]
async fn list_catalog_types(
    State(state): State<AppState>,
    _auth: CurrentUser,
) -> Result<Json<Page<CatalogType>>, ApiError> {
    let rows: Vec<(String, Option<ComponentType>, Option<String>)> = sqlx::query_as(
        "SELECT t.key, t.component_type, s.key
         FROM catalog_type t LEFT JOIN catalog_subtype s ON s.catalog_type = t.key
         ORDER BY t.key, s.position",
    )
    .fetch_all(&state.db)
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
    Ok(Json(Page::single(types)))
}

/// A kind of interface between parts. Fixed in code: the compatibility
/// check will match on it. The standards of each kind are data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceKind {
    /// ISO radial bearing designation, e.g. `6902`.
    BearingSize,
    /// Hub axle standard, e.g. `12x142` or `qr_9x100`.
    Axle,
    /// ETRTO bead seat diameter, e.g. `622`.
    WheelSize,
    /// Freehub body the cassette fits, e.g. `xd`.
    FreehubBody,
    /// Number of sprockets the chain and cassette are made for.
    ChainSpeed,
    /// How the rotor mounts to the hub: `six_bolt` or `center_lock`.
    RotorMount,
    /// Rotor diameter in mm.
    RotorSize,
    /// Bottom bracket shell, e.g. `bsa` or `bb86`.
    BbShell,
    /// Upper headset cup by SHIS, e.g. `zs44_28.6`.
    HeadsetUpper,
    /// Lower headset cup by SHIS, e.g. `zs56_40`.
    HeadsetLower,
}

impl InterfaceKind {
    pub const ALL: [Self; 10] = [
        Self::BearingSize,
        Self::Axle,
        Self::WheelSize,
        Self::FreehubBody,
        Self::ChainSpeed,
        Self::RotorMount,
        Self::RotorSize,
        Self::BbShell,
        Self::HeadsetUpper,
        Self::HeadsetLower,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::BearingSize => "bearing_size",
            Self::Axle => "axle",
            Self::WheelSize => "wheel_size",
            Self::FreehubBody => "freehub_body",
            Self::ChainSpeed => "chain_speed",
            Self::RotorMount => "rotor_mount",
            Self::RotorSize => "rotor_size",
            Self::BbShell => "bb_shell",
            Self::HeadsetUpper => "headset_upper",
            Self::HeadsetLower => "headset_lower",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// For values read from the database, where a foreign key keeps them
    /// in the `interface_kind` table, which a test compares with `ALL`.
    pub fn from_db(s: &str) -> Result<Self, ApiError> {
        Self::parse(s).ok_or_else(|| {
            ApiError::Internal(anyhow::anyhow!(
                "interface kind {s:?} in the database is unknown to the code"
            ))
        })
    }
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

/// List interface kinds and their standards.
///
/// The vocabulary of catalog `interfaces`, e.g. bearing sizes, axles and
/// freehub bodies. A small fixed list, always on one page.
#[utoipa::path(
    get,
    path = "/catalog/interface-kinds",
    tag = "catalog",
    responses((status = 200, description = "All interface kinds", body = Page<InterfaceKindEntry>)),
)]
async fn list_interface_kinds(
    State(state): State<AppState>,
    _auth: CurrentUser,
) -> Result<Json<Page<InterfaceKindEntry>>, ApiError> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT k.key, s.key, s.label
         FROM interface_kind k JOIN interface_standard s ON s.kind = k.key
         ORDER BY k.position, s.position",
    )
    .fetch_all(&state.db)
    .await?;
    let mut kinds: Vec<InterfaceKindEntry> = Vec::new();
    for (kind, key, label) in rows {
        let kind = InterfaceKind::from_db(&kind)?;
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
    Ok(Json(Page::single(kinds)))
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
    /// Default service intervals from the maker. They replace the template's
    /// when a rule is created from it for a component of this model, or for
    /// one last serviced with this product.
    pub service_intervals: Vec<ServiceInterval>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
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

#[derive(sqlx::FromRow)]
struct ItemRow {
    id: Uuid,
    r#type: String,
    subtype: Option<String>,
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

const ITEM_COLUMNS: &str = "ci.id, ci.type, ci.subtype, ci.brand, ci.model, ci.mpn, ci.generic, \
                            ci.verified, ci.specs";

/// Entries a user sees: verified ones and their own suggestions.
const VISIBLE: &str = "(ci.verified OR ci.suggested_by = $1)";

/// Adds interfaces and intervals to the rows, keeping their order.
async fn complete(db: &mut PgConnection, rows: Vec<ItemRow>) -> Result<Vec<CatalogItem>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let interfaces: Vec<(Uuid, Option<String>, String, String)> = sqlx::query_as(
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

    let mut by_item: HashMap<Uuid, (Vec<Interface>, Vec<ServiceInterval>)> = HashMap::new();
    for (id, slot, kind, standard) in interfaces {
        by_item.entry(id).or_default().0.push(Interface {
            slot,
            kind: InterfaceKind::from_db(&kind)?,
            standard,
        });
    }
    for row in intervals {
        by_item
            .entry(row.catalog_item_id)
            .or_default()
            .1
            .push(row.interval);
    }
    Ok(rows
        .into_iter()
        .map(|r| {
            let (interfaces, service_intervals) = by_item.remove(&r.id).unwrap_or_default();
            CatalogItem {
                id: r.id,
                r#type: r.r#type,
                subtype: r.subtype,
                brand: r.brand,
                model: r.model,
                mpn: r.mpn,
                generic: r.generic,
                verified: r.verified,
                specs: r.specs,
                interfaces,
                service_intervals,
            }
        })
        .collect())
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListItemsParams {
    /// Only entries of this catalog type, e.g. `bearing`.
    r#type: Option<String>,
    /// Only entries of this subtype, e.g. `cartridge`.
    subtype: Option<String>,
    /// Search in brand and model, or an exact manufacturer part number.
    q: Option<String>,
    /// Only entries whose own interface has this standard, as
    /// `kind:standard`, e.g. `bearing_size:6902`.
    interface: Option<String>,
    /// Only generic entries (`true`) or only real products (`false`).
    generic: Option<bool>,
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

/// List or search catalog entries.
///
/// Sorted by brand and model. Used for autocomplete when a part is added:
/// `?type=bearing&q=6902`.
#[utoipa::path(
    get,
    path = "/catalog/items",
    tag = "catalog",
    params(ListItemsParams, PageParams),
    responses(
        (status = 200, description = "Matching entries by brand and model", body = Page<CatalogItem>),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_catalog_items(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(filter): QueryParams<ListItemsParams>,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<CatalogItem>>, ApiError> {
    let limit = page.limit()?;
    let after = page
        .cursor()?
        .map(|c| {
            c.parse::<Uuid>()
                .map_err(|_| ApiError::invalid("invalid_cursor"))
        })
        .transpose()?;
    let (kind, standard) = match filter.interface.as_deref() {
        None => (None, None),
        Some(i) => {
            let (k, s) = i
                .split_once(':')
                .ok_or(ApiError::invalid("invalid_query"))?;
            let k = InterfaceKind::parse(k).ok_or(ApiError::invalid("invalid_query"))?;
            (Some(k.as_str()), Some(s))
        }
    };
    let q = filter.q.as_deref().map(str::trim).filter(|q| !q.is_empty());

    let mut db = state.db.acquire().await?;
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
         ORDER BY lower(ci.brand), lower(ci.model), ci.id
         LIMIT $10"
    )))
    .bind(auth.user_id)
    .bind(&filter.r#type)
    .bind(&filter.subtype)
    .bind(q)
    .bind(q.map(like_pattern))
    .bind(kind)
    .bind(standard)
    .bind(filter.generic)
    .bind(after)
    .bind(i64::from(limit) + 1)
    .fetch_all(&mut *db)
    .await?;
    let items = complete(&mut db, rows).await?;
    Ok(Json(Page::new(items, limit, |i: &CatalogItem| {
        i.id.to_string()
    })))
}

/// Get a catalog entry.
#[utoipa::path(
    get,
    path = "/catalog/items/{id}",
    tag = "catalog",
    params(("id" = Uuid, Path, description = "Catalog entry id")),
    responses(
        (status = 200, description = "The entry", body = CatalogItem),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_catalog_item(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<CatalogItem>, ApiError> {
    let mut db = state.db.acquire().await?;
    let row: Option<ItemRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {ITEM_COLUMNS} FROM catalog_item ci WHERE {VISIBLE} AND ci.id = $2"
    )))
    .bind(auth.user_id)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?;
    let row = row.ok_or(ApiError::not_found())?;
    let item = complete(&mut db, vec![row])
        .await?
        .pop()
        .ok_or(ApiError::not_found())?;
    Ok(Json(item))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interface_kinds_round_trip() {
        for k in InterfaceKind::ALL {
            assert_eq!(InterfaceKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(InterfaceKind::parse("nope"), None);
    }

    #[test]
    fn search_text_matches_literally() {
        assert_eq!(like_pattern("6902"), "%6902%");
        assert_eq!(like_pattern("50%_a\\"), "%50\\%\\_a\\\\%");
    }
}
