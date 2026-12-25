//! The intervals a rule can choose from: the manufacturer's and PartCycle's.
//! The user's own are stored with the rule.

use std::collections::HashMap;

use domain::{
    rule::{IntervalSource, Intervals},
    service::ServiceKind,
};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

/// An interval a rule can use.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
pub struct IntervalOption {
    pub source: IntervalSource,
    /// Whose guidance it is, only with source `manufacturer`.
    #[schema(example = "Silca")]
    pub maker: Option<String>,
    /// Metres.
    pub interval_distance: Option<i64>,
    /// Seconds.
    pub interval_moving_time: Option<i32>,
    pub interval_days: Option<i32>,
    /// The maker's guidance, or what our recommendation is based on; `null`
    /// for the user's own.
    pub source_url: Option<String>,
    /// The catalog entry the maker's interval belongs to: the product of the
    /// component's latest service of this kind (e.g. the drip wax used) or
    /// else its own model. `null` for general guidance.
    pub based_on: Option<Uuid>,
}

impl IntervalOption {
    pub fn own(intervals: Intervals) -> Self {
        Self {
            source: IntervalSource::Own,
            maker: None,
            interval_distance: intervals.distance,
            interval_moving_time: intervals.moving_time,
            interval_days: intervals.days,
            source_url: None,
            based_on: None,
        }
    }

    pub fn intervals(&self) -> Intervals {
        Intervals {
            distance: self.interval_distance,
            moving_time: self.interval_moving_time,
            days: self.interval_days,
        }
    }
}

/// The option of `source`, if there is one.
pub(crate) fn of_source(
    options: &[IntervalOption],
    source: IntervalSource,
) -> Option<&IntervalOption> {
    options.iter().find(|o| o.source == source)
}

/// The option a new rule of `kind` starts with.
pub(crate) fn default_for(
    options: &[IntervalOption],
    kind: ServiceKind,
) -> Option<&IntervalOption> {
    let source = IntervalSource::default_for(kind, |s| {
        of_source(options, s).map(IntervalOption::intervals)
    })?;
    of_source(options, source)
}

/// Options by the component and the service kind they are for.
pub(crate) type Offered = HashMap<(Uuid, ServiceKind), Vec<IntervalOption>>;

#[derive(sqlx::FromRow)]
struct OfferedRow {
    component_id: Uuid,
    kind: ServiceKind,
    #[sqlx(flatten)]
    option: IntervalOption,
}

/// What the manufacturer and PartCycle offer for `component_ids`,
/// manufacturer first. The maker's interval comes from the catalog where it
/// has one: the product of the latest service of the kind wins over the
/// component's own model, which wins over the template.
pub(crate) async fn offered(
    db: &mut PgConnection,
    component_ids: &[Uuid],
) -> sqlx::Result<Offered> {
    let rows: Vec<OfferedRow> = sqlx::query_as(
        "WITH fitting AS (
             SELECT c.id AS component_id, c.catalog_item_id, t.key, t.kind
             FROM component c
             JOIN service_rule_template t ON t.component_type = c.type
             WHERE c.id = ANY ($1)
         ),
         refined AS (
             SELECT DISTINCT ON (f.component_id, f.key)
                    f.component_id, f.key, f.kind, ci.brand, i.*
             FROM fitting f
             LEFT JOIN LATERAL (
                 SELECT e.product_id FROM service_event e
                 WHERE e.component_id = f.component_id AND e.kind = f.kind
                 ORDER BY e.performed_at DESC, e.id DESC LIMIT 1
             ) latest ON true
             JOIN catalog_item_interval i
               ON i.template = f.key
              AND i.catalog_item_id IN (latest.product_id, f.catalog_item_id)
             JOIN catalog_item ci ON ci.id = i.catalog_item_id
             ORDER BY f.component_id, f.key,
                      (i.catalog_item_id IS NOT DISTINCT FROM latest.product_id) DESC
         )
         SELECT r.component_id, r.kind, 'manufacturer' AS source, r.brand AS maker,
                r.interval_distance, r.interval_moving_time, r.interval_days,
                r.source_url, r.catalog_item_id AS based_on
         FROM refined r
         UNION ALL
         SELECT f.component_id, f.kind, i.source, i.maker, i.interval_distance,
                i.interval_moving_time, i.interval_days, i.source_url, NULL
         FROM fitting f
         JOIN service_rule_template_interval i ON i.template = f.key
         WHERE i.source <> 'manufacturer'
            OR NOT EXISTS (SELECT 1 FROM refined r
                           WHERE r.component_id = f.component_id AND r.key = f.key)
         ORDER BY component_id, kind, source",
    )
    .bind(component_ids)
    .fetch_all(db)
    .await?;
    let mut offered = Offered::new();
    for row in rows {
        offered
            .entry((row.component_id, row.kind))
            .or_default()
            .push(row.option);
    }
    Ok(offered)
}
