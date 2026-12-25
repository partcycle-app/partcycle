//! Suggested rules per component type, with intervals from maker guidance.
//! Catalog entries can refine the intervals for one component.

use domain::{part::ComponentType, service::ServiceKind};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{components::store::part_kind, error::ApiError};

/// A suggested rule for a component type, from maker guidance.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
pub struct RuleTemplate {
    /// Pass as `template` when creating a rule.
    #[schema(example = "chain_wax")]
    pub key: String,
    pub component_type: ComponentType,
    pub kind: ServiceKind,
    /// Metres.
    pub interval_distance: Option<i64>,
    /// Seconds.
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    /// Where the interval comes from, e.g. the maker's service guide.
    pub source_url: String,
    /// The catalog entry whose maker intervals replace the template's for
    /// this component: the product of its latest service of this kind
    /// (e.g. the drip wax used) or else the component's own model. Only
    /// with `component_id`.
    pub based_on: Option<Uuid>,
}

pub async fn load(
    db: &mut PgConnection,
    component_type: Option<ComponentType>,
) -> sqlx::Result<Vec<RuleTemplate>> {
    sqlx::query_as(
        "SELECT key, component_type, kind, interval_distance, interval_moving_time,
                interval_days, source_url, NULL::uuid AS based_on
         FROM service_rule_template
         WHERE $1::text IS NULL OR component_type = $1
         ORDER BY component_type, position, key",
    )
    .bind(component_type)
    .fetch_all(db)
    .await
}

/// The templates for one component, with intervals from the catalog where
/// it has some: the product of the latest service of the template's kind
/// wins over the component's own catalog entry, which wins over the template.
pub async fn for_component(
    db: &mut PgConnection,
    component_id: Uuid,
) -> sqlx::Result<Vec<RuleTemplate>> {
    sqlx::query_as(
        "SELECT t.key, t.component_type, t.kind,
                CASE WHEN o.catalog_item_id IS NULL THEN t.interval_distance
                     ELSE o.interval_distance END AS interval_distance,
                CASE WHEN o.catalog_item_id IS NULL THEN t.interval_moving_time
                     ELSE o.interval_moving_time END AS interval_moving_time,
                CASE WHEN o.catalog_item_id IS NULL THEN t.interval_days
                     ELSE o.interval_days END AS interval_days,
                COALESCE(o.source_url, t.source_url) AS source_url,
                o.catalog_item_id AS based_on
         FROM component c
         JOIN service_rule_template t ON t.component_type = c.type
         LEFT JOIN LATERAL (
             SELECT * FROM (
                 SELECT i.*, 1 AS rank
                 FROM catalog_item_interval i
                 JOIN LATERAL (
                     SELECT e.product_id FROM service_event e
                     WHERE e.component_id = c.id AND e.kind = t.kind
                     ORDER BY e.performed_at DESC, e.id DESC LIMIT 1
                 ) latest ON latest.product_id = i.catalog_item_id
                 WHERE i.template = t.key
                 UNION ALL
                 SELECT i.*, 2 AS rank
                 FROM catalog_item_interval i
                 WHERE i.catalog_item_id = c.catalog_item_id AND i.template = t.key
             ) candidates
             ORDER BY rank LIMIT 1
         ) o ON true
         WHERE c.id = $1
         ORDER BY t.position, t.key",
    )
    .bind(component_id)
    .fetch_all(db)
    .await
}

/// The template `key` for a component; `unknown_template` if there is no
/// such template, `template_mismatch` if it is for other components.
pub(crate) async fn find(
    db: &mut PgConnection,
    component_id: Uuid,
    key: &str,
) -> Result<RuleTemplate, ApiError> {
    let known: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM service_rule_template WHERE key = $1)")
            .bind(key)
            .fetch_one(&mut *db)
            .await?;
    if !known {
        return Err(ApiError::invalid("unknown_template"));
    }
    for_component(&mut *db, component_id)
        .await?
        .into_iter()
        .find(|t| t.key == key)
        .ok_or(ApiError::invalid("template_mismatch"))
}

/// Keys of the templates that fit a bike or part: its type, and a kind its
/// subtype takes (none for a rigid fork).
pub(crate) async fn keys_for(
    db: &mut PgConnection,
    user_id: Uuid,
    component_id: Uuid,
) -> Result<Vec<String>, ApiError> {
    let Some(part) = part_kind(db, user_id, component_id).await? else {
        return Ok(Vec::new());
    };
    Ok(for_component(db, component_id)
        .await?
        .into_iter()
        .filter(|t| t.kind.check_allowed(&part).is_ok())
        .map(|t| t.key)
        .collect())
}
