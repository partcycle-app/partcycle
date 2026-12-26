//! Suggested rules per component type, with the manufacturer's and our
//! intervals.
//! Catalog entries can refine the intervals for one component.

use std::collections::HashMap;

use domain::{part::ComponentType, rule::IntervalSource, service::ServiceKind};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use super::options::{self, IntervalOption};
use crate::{components::store::part_kind, error::ApiError};

/// A suggested rule for a component type. Its intervals are those a new rule
/// starts with, one of `options`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RuleTemplate {
    /// Pass as `template` when creating a rule.
    #[schema(example = "chain_wax")]
    pub key: String,
    pub component_type: ComponentType,
    pub kind: ServiceKind,
    /// Where the intervals below come from.
    pub interval_source: IntervalSource,
    /// Metres.
    pub interval_distance: Option<i64>,
    /// Seconds.
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    /// The maker's guidance, or what our recommendation is based on.
    pub source_url: Option<String>,
    /// The catalog entry the intervals belong to, only with `component_id`
    /// (see `based_on` of the options).
    pub based_on: Option<Uuid>,
    /// All intervals on offer, manufacturer first.
    pub options: Vec<IntervalOption>,
}

#[derive(sqlx::FromRow)]
struct TemplateRow {
    key: String,
    component_type: ComponentType,
    kind: ServiceKind,
}

impl TemplateRow {
    /// `None` for a template that offers no interval.
    fn with(self, options: Vec<IntervalOption>) -> Option<RuleTemplate> {
        let default = options::default_for(&options, self.kind)?.clone();
        Some(RuleTemplate {
            key: self.key,
            component_type: self.component_type,
            kind: self.kind,
            interval_source: default.source,
            interval_distance: default.interval_distance,
            interval_moving_time: default.interval_moving_time,
            interval_days: default.interval_days,
            source_url: default.source_url,
            based_on: default.based_on,
            options,
        })
    }
}

/// The templates with their general intervals.
pub async fn load(
    db: &mut PgConnection,
    component_type: Option<ComponentType>,
) -> sqlx::Result<Vec<RuleTemplate>> {
    #[derive(sqlx::FromRow)]
    struct OptionRow {
        template: String,
        #[sqlx(flatten)]
        option: IntervalOption,
    }

    let templates: Vec<TemplateRow> = sqlx::query_as(
        "SELECT key, component_type, kind
         FROM service_rule_template
         WHERE $1::text IS NULL OR component_type = $1
         ORDER BY component_type, position, key",
    )
    .bind(component_type)
    .fetch_all(&mut *db)
    .await?;
    let rows: Vec<OptionRow> = sqlx::query_as(
        "SELECT template, source, maker, interval_distance, interval_moving_time,
                interval_days, source_url, credit, product_subtype, NULL::uuid AS based_on
         FROM service_rule_template_interval
         WHERE product_subtype IS NULL
         ORDER BY template, source",
    )
    .fetch_all(db)
    .await?;
    let mut offered: HashMap<String, Vec<IntervalOption>> = HashMap::new();
    for row in rows {
        offered.entry(row.template).or_default().push(row.option);
    }
    Ok(templates
        .into_iter()
        .filter_map(|t| {
            let options = offered.remove(&t.key).unwrap_or_default();
            t.with(options)
        })
        .collect())
}

/// The templates for one component, with the maker's intervals from the
/// catalog where it has some (see `options::offered`). One that offers
/// nothing for the product used last falls back to another maker's.
pub async fn for_component(
    db: &mut PgConnection,
    component_id: Uuid,
) -> sqlx::Result<Vec<RuleTemplate>> {
    let templates: Vec<TemplateRow> = sqlx::query_as(
        "SELECT t.key, t.component_type, t.kind
         FROM component c
         JOIN service_rule_template t ON t.component_type = c.type
         WHERE c.id = $1
         ORDER BY t.position, t.key",
    )
    .bind(component_id)
    .fetch_all(&mut *db)
    .await?;
    let mut offered = options::offered(&mut *db, &[component_id]).await?;
    if templates
        .iter()
        .any(|t| !offered.contains_key(&(component_id, t.kind)))
    {
        for (key, found) in options::offered_by_any_maker(db, component_id).await? {
            offered.entry(key).or_insert(found);
        }
    }
    Ok(templates
        .into_iter()
        .filter_map(|t| {
            let options = offered.remove(&(component_id, t.kind)).unwrap_or_default();
            t.with(options)
        })
        .collect())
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

/// Keys of the templates that fit a bike or part and that it has no rule of
/// that kind for yet: its type, and a kind its subtype takes (none for a
/// rigid fork).
pub(crate) async fn new_keys_for(
    db: &mut PgConnection,
    user_id: Uuid,
    component_id: Uuid,
) -> Result<Vec<String>, ApiError> {
    let Some(part) = part_kind(db, user_id, component_id).await? else {
        return Ok(Vec::new());
    };
    let existing: Vec<ServiceKind> =
        sqlx::query_scalar("SELECT kind FROM service_rule WHERE component_id = $1")
            .bind(component_id)
            .fetch_all(&mut *db)
            .await?;
    Ok(for_component(db, component_id)
        .await?
        .into_iter()
        .filter(|t| t.kind.check_allowed(&part).is_ok() && !existing.contains(&t.kind))
        .map(|t| t.key)
        .collect())
}
