//! `/v1/catalog`.

use axum::{Json, extract::State};
use domain::part::{BikeType, CatalogCategory, InterfaceKind};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    builds::{self, CatalogBuild},
    store::{self, CatalogItem, CatalogType, InterfaceKindEntry, ItemFilter},
};
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, Problem, QueryParams},
    pagination::{Page, PageParams, parse_id},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_catalog_types))
        .routes(routes!(list_interface_kinds))
        .routes(routes!(list_catalog_items))
        .routes(routes!(get_catalog_item))
        .routes(routes!(list_builds))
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
    let mut db = state.db.acquire().await?;
    Ok(Json(Page::single(store::types(&mut db).await?)))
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
    let mut db = state.db.acquire().await?;
    Ok(Json(Page::single(store::interface_kinds(&mut db).await?)))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListItemsParams {
    /// Only entries of this catalog type, e.g. `bearing`.
    r#type: Option<String>,
    /// Only entries of this subtype, e.g. `cartridge`.
    subtype: Option<String>,
    /// Only entries made for this riding, e.g. gravel tires.
    category: Option<CatalogCategory>,
    /// Search in brand and model, or an exact manufacturer part number.
    q: Option<String>,
    /// Only entries whose own interface has this standard, as
    /// `kind:standard`, e.g. `bearing_size:6902`.
    interface: Option<String>,
    /// Only generic entries (`true`) or only real products (`false`).
    generic: Option<bool>,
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
    let after = parse_id(&page)?;
    let interface = match filter.interface.as_deref() {
        None => None,
        Some(i) => {
            let (kind, standard) = i
                .split_once(':')
                .ok_or(ApiError::invalid("invalid_query"))?;
            let kind = InterfaceKind::parse(kind).ok_or(ApiError::invalid("invalid_query"))?;
            Some((kind, standard))
        }
    };
    let filter = ItemFilter {
        r#type: filter.r#type.as_deref(),
        subtype: filter.subtype.as_deref(),
        category: filter.category,
        q: filter.q.as_deref().map(str::trim).filter(|q| !q.is_empty()),
        interface,
        generic: filter.generic,
    };
    let mut db = state.db.acquire().await?;
    let items = store::items(&mut db, auth.user_id, filter, after, i64::from(limit) + 1).await?;
    Ok(Json(Page::new(items, limit, |i| i.id.to_string())))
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
    Ok(Json(store::item(&mut db, auth.user_id, id).await?))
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
        (status = 422, description = "`invalid_query`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_builds(
    State(state): State<AppState>,
    _auth: CurrentUser,
    QueryParams(filter): QueryParams<ListBuildsParams>,
) -> Result<Json<Page<CatalogBuild>>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(Page::single(
        builds::list(&mut db, filter.bike_type).await?,
    )))
}
