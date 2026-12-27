//! The intervals a rule can choose from: the manufacturer's and PartCycle's.
//! The user's own are stored with the rule.

use std::collections::HashMap;

use domain::{
    guidance::GuidanceScope,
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
    /// Whose tests or advice our recommendation is based on, only with source
    /// `partcycle`. Clients name it ("Based on ZFC") once the rule uses the
    /// interval, not while it is only on offer.
    #[schema(example = "ZFC")]
    pub credit: Option<String>,
    /// The form of the product the interval is for, a subtype of the catalog:
    /// a drip wax lasts far shorter than a hot wax. `null` if it does not
    /// depend on it, or no product was named at the latest service.
    #[schema(example = "drip_wax")]
    pub product_subtype: Option<String>,
    /// The catalog entry the interval belongs to: the product of the
    /// component's latest service of this kind (e.g. the drip wax used) or
    /// else its own model. `null` for guidance on a whole brand or on all
    /// parts.
    pub based_on: Option<Uuid>,
    /// What the interval holds for, `null` for the user's own. Clients say so
    /// at our recommendation: a general one is only a rough guide.
    pub scope: Option<GuidanceScope>,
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
            credit: None,
            product_subtype: None,
            based_on: None,
            scope: None,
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
/// manufacturer first. For each of the two the most specific wins: the
/// catalog entry of the product of the latest service of the kind, that of
/// the component's own model, the brand, and for ours the general one. A
/// maker's interval is only offered for its own brand (`maker_of` of the
/// template: that of the part, or of the product used on it). A brand's and
/// the general one may depend on the form of that product.
pub(crate) async fn offered(
    db: &mut PgConnection,
    component_ids: &[Uuid],
) -> sqlx::Result<Offered> {
    let rows: Vec<OfferedRow> = sqlx::query_as(
        "WITH brands AS (
             SELECT c.id AS component_id, component_brand(c.catalog_item_id, c.brand, c.model) AS brand
             FROM component c WHERE c.id = ANY ($1)
         ),
         fitting AS (
             SELECT c.id AS component_id, c.catalog_item_id, t.key, t.kind,
                    latest.product_id, latest.subtype AS product_subtype,
                    CASE t.maker_of WHEN 'product' THEN latest.brand
                         ELSE part.brand END AS brand
             FROM component c
             JOIN service_rule_template t ON t.component_type = c.type
             JOIN brands part ON part.component_id = c.id
             LEFT JOIN LATERAL (
                 SELECT e.product_id, p.subtype,
                        CASE WHEN NOT p.generic THEN p.brand END AS brand
                 FROM service_event e LEFT JOIN catalog_item p ON p.id = e.product_id
                 WHERE e.component_id = c.id AND e.kind = t.kind
                 ORDER BY e.performed_at DESC, e.id DESC LIMIT 1
             ) latest ON true
             WHERE c.id = ANY ($1)
         ),
         per_item AS (
             SELECT 'manufacturer' AS source, i.catalog_item_id, i.template,
                    i.interval_distance, i.interval_moving_time, i.interval_days,
                    i.source_url, NULL AS credit
             FROM catalog_item_interval i
             UNION ALL
             SELECT 'partcycle', r.catalog_item_id, r.template,
                    r.interval_distance, r.interval_moving_time, r.interval_days,
                    r.source_url, r.credit
             FROM catalog_item_recommendation r
         ),
         refined AS (
             SELECT DISTINCT ON (f.component_id, f.key, i.source)
                    f.component_id, f.key, f.kind,
                    CASE WHEN i.source = 'manufacturer' THEN ci.brand END AS maker,
                    CASE WHEN ci.id = f.product_id THEN ci.subtype END AS product_subtype, i.*
             FROM fitting f
             JOIN per_item i
               ON i.template = f.key
              AND i.catalog_item_id IN (f.product_id, f.catalog_item_id)
             JOIN catalog_item ci ON ci.id = i.catalog_item_id
             ORDER BY f.component_id, f.key, i.source,
                      (i.catalog_item_id IS NOT DISTINCT FROM f.product_id) DESC
         ),
         general AS (
             SELECT DISTINCT ON (f.component_id, f.key, i.source)
                    f.component_id, f.key, f.kind, i.*
             FROM fitting f
             JOIN service_rule_template_interval i
               ON i.template = f.key
              AND (i.product_subtype IS NULL OR i.product_subtype = f.product_subtype)
             WHERE i.maker IS NULL OR i.maker = f.brand
             ORDER BY f.component_id, f.key, i.source,
                      i.maker NULLS LAST, i.product_subtype NULLS LAST
         )
         SELECT r.component_id, r.kind, r.source, r.maker,
                r.interval_distance, r.interval_moving_time, r.interval_days,
                r.source_url, r.credit, r.product_subtype, r.catalog_item_id AS based_on,
                'model' AS scope
         FROM refined r
         UNION ALL
         SELECT g.component_id, g.kind, g.source,
                CASE WHEN g.source = 'manufacturer' THEN g.maker END, g.interval_distance,
                g.interval_moving_time, g.interval_days, g.source_url, g.credit,
                g.product_subtype, NULL,
                CASE WHEN g.maker IS NULL THEN 'general' ELSE 'brand' END
         FROM general g
         WHERE NOT EXISTS (SELECT 1 FROM refined r
                           WHERE r.component_id = g.component_id AND r.key = g.key
                             AND r.source = g.source)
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
