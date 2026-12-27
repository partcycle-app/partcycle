//! Suggested rules per component type, with the manufacturer's and our
//! intervals.
//! Brand and model of a component decide which of them it is offered.

use std::collections::{BTreeMap, HashMap};

use domain::{part::ComponentType, rule::IntervalSource, service::ServiceKind};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use super::options::{self, IntervalOption};
use crate::error::ApiError;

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
    /// All intervals on offer, manufacturer first. Without `component_id`
    /// only what holds for every brand.
    pub options: Vec<IntervalOption>,
    /// What a part of one of these models or brands is offered instead, for
    /// a part still to be added. Empty with `component_id`, where `options`
    /// has it.
    pub specific: Vec<SpecificOptions>,
}

/// The intervals of a template for the parts of one brand or model.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SpecificOptions {
    /// As the catalog spells it. A part without a catalog entry is of this
    /// brand if its brand and model start with it, whatever the case, gaps
    /// and hyphens.
    #[schema(example = "RockShox")]
    pub brand: String,
    /// Only for this catalog entry; `null` for all other parts of the brand.
    pub catalog_item_id: Option<Uuid>,
    /// The one of `options` that a new rule starts with.
    pub interval_source: IntervalSource,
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
            specific: Vec::new(),
        })
    }
}

/// The templates with their general intervals and those of each brand and model.
pub async fn load(
    db: &mut PgConnection,
    component_type: Option<ComponentType>,
) -> sqlx::Result<Vec<RuleTemplate>> {
    #[derive(sqlx::FromRow)]
    struct OptionRow {
        template: String,
        /// `None`: for every brand.
        brand: Option<String>,
        catalog_item_id: Option<Uuid>,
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
    // Nothing was used on a new part yet, so no product's brand counts.
    let rows: Vec<OptionRow> = sqlx::query_as(
        "WITH per_item AS (
             SELECT 'manufacturer' AS source, i.catalog_item_id, i.template,
                    i.interval_distance, i.interval_moving_time, i.interval_days,
                    i.source_url, NULL AS credit
             FROM catalog_item_interval i
             UNION ALL
             SELECT 'partcycle', r.catalog_item_id, r.template,
                    r.interval_distance, r.interval_moving_time, r.interval_days,
                    r.source_url, r.credit
             FROM catalog_item_recommendation r
         )
         SELECT i.template, i.maker AS brand, NULL::uuid AS catalog_item_id, i.source,
                CASE WHEN i.source = 'manufacturer' THEN i.maker END AS maker,
                i.interval_distance, i.interval_moving_time, i.interval_days,
                i.source_url, i.credit, NULL AS product_subtype, NULL::uuid AS based_on,
                CASE WHEN i.maker IS NULL THEN 'general' ELSE 'brand' END AS scope
         FROM service_rule_template_interval i
         JOIN service_rule_template t ON t.key = i.template
         WHERE i.product_subtype IS NULL AND (i.maker IS NULL OR t.maker_of = 'part')
         UNION ALL
         SELECT i.template, ci.brand, ci.id, i.source,
                CASE WHEN i.source = 'manufacturer' THEN ci.brand END,
                i.interval_distance, i.interval_moving_time, i.interval_days,
                i.source_url, i.credit, NULL, ci.id, 'model'
         FROM per_item i
         JOIN catalog_item ci ON ci.id = i.catalog_item_id AND ci.verified
         JOIN catalog_type ct ON ct.key = ci.type
         JOIN service_rule_template t ON t.key = i.template AND t.component_type = ct.component_type",
    )
    .fetch_all(db)
    .await?;
    let mut general: HashMap<String, Vec<IntervalOption>> = HashMap::new();
    let mut specific: HashMap<String, BTreeMap<Maker, Vec<IntervalOption>>> = HashMap::new();
    for row in rows {
        match row.brand {
            None => general.entry(row.template).or_default(),
            Some(brand) => specific
                .entry(row.template)
                .or_default()
                .entry((brand, row.catalog_item_id))
                .or_default(),
        }
        .push(row.option);
    }
    Ok(templates
        .into_iter()
        .filter_map(|t| {
            let options = general.remove(&t.key).unwrap_or_default();
            let specific = specific.remove(&t.key).unwrap_or_default();
            let specific = for_each(&specific, &options, t.kind);
            Some(RuleTemplate {
                specific,
                ..t.with(options)?
            })
        })
        .collect())
}

/// A brand, and one of its models or `None` for all others it makes.
type Maker = (String, Option<Uuid>);

/// What each brand and model is offered: its own, else for a model that of
/// its brand, else the general one, for each source.
fn for_each(
    specific: &BTreeMap<Maker, Vec<IntervalOption>>,
    general: &[IntervalOption],
    kind: ServiceKind,
) -> Vec<SpecificOptions> {
    specific
        .iter()
        .filter_map(|((brand, catalog_item_id), own)| {
            let whole_brand = specific
                .get(&(brand.clone(), None))
                .map_or(&[][..], Vec::as_slice);
            let options: Vec<IntervalOption> =
                [IntervalSource::Manufacturer, IntervalSource::Partcycle]
                    .into_iter()
                    .filter_map(|source| {
                        [own, whole_brand, general]
                            .into_iter()
                            .find_map(|from| options::of_source(from, source))
                    })
                    .cloned()
                    .collect();
            let interval_source = options::default_for(&options, kind)?.source;
            Some(SpecificOptions {
                brand: brand.clone(),
                catalog_item_id: *catalog_item_id,
                interval_source,
                options,
            })
        })
        .collect()
}

/// The templates for one component, with the intervals for its brand and
/// model (see `options::offered`).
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
    let mut offered = options::offered(db, &[component_id]).await?;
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
