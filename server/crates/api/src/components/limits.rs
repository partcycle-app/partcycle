//! When a part counts as worn: the limit its maker gives, our recommendation
//! or the user's own.
//!
//! The maker's is that for the catalog model (`catalog_item_wear_limit`), else
//! the one for all its parts of the kind (`brand_wear_limit`). Ours is in
//! [`MeasurementKind::recommended_limit`]. What the user chose, and their own
//! value, is in `component_wear_limit`.

use domain::{
    guidance::GuidanceScope,
    measurement::{LimitSource, MeasurementKind, SpeedRange},
    timestamp::Timestamp,
};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::store::part_kind;
use crate::error::ApiError;

/// A limit a part can use.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LimitOption {
    pub source: LimitSource,
    /// Whose limit it is, only with source `manufacturer`.
    #[schema(example = "SRAM")]
    pub maker: Option<String>,
    /// In the kind's unit: percent for chain elongation, else millimetres.
    #[schema(example = 0.8)]
    pub threshold: f64,
    /// The maker's guidance, or what our recommendation is based on; `null`
    /// for the user's own.
    pub source_url: Option<String>,
    /// It only holds when measured with a tool the maker approves, listed at
    /// `source_url`.
    pub approved_tool: bool,
    /// The chains our recommendation is for, by their speeds; `null` for
    /// other parts and while the speeds are not known.
    pub speeds: Option<SpeedRange>,
    /// What the limit holds for, `null` for the user's own.
    pub scope: Option<GuidanceScope>,
    /// When the user set it, only with source `own`.
    pub set_at: Option<Timestamp>,
}

/// The limits of a part for one measurement kind.
#[derive(Debug)]
pub(crate) struct Limits {
    /// Manufacturer, ours, own; at most one of each.
    pub options: Vec<LimitOption>,
    /// The source that counts, `None` without any limit.
    pub active: Option<LimitSource>,
}

impl Limits {
    fn has(&self, source: LimitSource) -> bool {
        self.options.iter().any(|o| o.source == source)
    }

    /// The active limit.
    pub fn threshold(&self) -> Option<f64> {
        self.options
            .iter()
            .find(|o| Some(o.source) == self.active)
            .map(|o| o.threshold)
    }
}

#[derive(sqlx::FromRow)]
struct LimitRow {
    chosen: Option<LimitSource>,
    own: Option<f64>,
    set_at: Option<OffsetDateTime>,
    maker: Option<String>,
    maker_threshold: Option<f64>,
    maker_url: Option<String>,
    approved_tool: Option<bool>,
    maker_scope: Option<GuidanceScope>,
    speeds: Option<i32>,
}

/// The limits for `kind` on `component_id`.
pub(crate) async fn load(
    db: &mut PgConnection,
    component_id: Uuid,
    kind: MeasurementKind,
) -> sqlx::Result<Limits> {
    let row: LimitRow = sqlx::query_as(
        "SELECT chosen.source AS chosen, chosen.threshold::float8 AS own, chosen.set_at,
                maker.brand AS maker, maker.threshold::float8 AS maker_threshold,
                maker.source_url AS maker_url, maker.approved_tool,
                maker.scope AS maker_scope,
                (SELECT max(s.standard::int) FROM catalog_item_interface s
                 WHERE s.catalog_item_id = c.catalog_item_id
                   AND s.slot IS NULL AND s.kind = 'chain_speed') AS speeds
         FROM component c
         LEFT JOIN component_wear_limit chosen ON chosen.component_id = c.id AND chosen.kind = $2
         LEFT JOIN catalog_item i ON i.id = c.catalog_item_id
         LEFT JOIN LATERAL (
             SELECT 1 AS rank, 'model' AS scope, i.brand, l.threshold, l.source_url,
                    l.approved_tool
             FROM catalog_item_wear_limit l
             WHERE l.catalog_item_id = i.id AND l.kind = $2
           UNION ALL
             SELECT 2, 'brand', b.brand, b.threshold, b.source_url, false
             FROM brand_wear_limit b
             WHERE b.kind = $2
               AND b.brand = component_brand(c.catalog_item_id, c.brand, c.model)
             ORDER BY rank LIMIT 1
         ) maker ON true
         WHERE c.id = $1",
    )
    .bind(component_id)
    .bind(kind)
    .fetch_one(db)
    .await?;

    let maker = row.maker_threshold.map(|threshold| LimitOption {
        source: LimitSource::Manufacturer,
        maker: row.maker,
        threshold,
        source_url: row.maker_url,
        approved_tool: row.approved_tool.unwrap_or(false),
        speeds: None,
        scope: row.maker_scope,
        set_at: None,
    });
    let ours = kind.recommended_limit(row.speeds).map(|limit| LimitOption {
        source: LimitSource::Partcycle,
        maker: None,
        threshold: limit.threshold,
        source_url: Some(limit.source_url.to_owned()),
        approved_tool: false,
        speeds: limit.speeds,
        scope: Some(GuidanceScope::General),
        set_at: None,
    });
    let own = row.own.map(|threshold| LimitOption {
        source: LimitSource::Own,
        maker: None,
        threshold,
        source_url: None,
        approved_tool: false,
        speeds: None,
        scope: None,
        set_at: row.set_at.map(Timestamp),
    });
    let mut limits = Limits {
        options: [maker, ours, own].into_iter().flatten().collect(),
        active: None,
    };
    limits.active = LimitSource::active(row.chosen, |source| limits.has(source));
    Ok(limits)
}

/// Switches the limit for `kind` on a part of the user to `source`, sets
/// their own (`threshold`), or removes it (`Some(None)`).
pub(crate) async fn choose(
    db: &mut PgConnection,
    user_id: Uuid,
    component_id: Uuid,
    kind: MeasurementKind,
    source: Option<LimitSource>,
    threshold: Option<Option<f64>>,
) -> Result<(), ApiError> {
    let part = part_kind(&mut *db, user_id, component_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if part.r#type != kind.component_type() {
        return Err(ApiError::invalid("measurement_kind_mismatch"));
    }
    match (source, threshold) {
        (None, None) => return Ok(()),
        (Some(LimitSource::Manufacturer | LimitSource::Partcycle), Some(Some(_))) => {
            return Err(ApiError::invalid("limit_not_own"));
        }
        (_, Some(Some(value))) => {
            let value = kind.check_limit(value).map_err(ApiError::violation)?;
            sqlx::query(
                "INSERT INTO component_wear_limit (component_id, kind, source, threshold, set_at)
                 VALUES ($1, $2, 'own', $3::float8::numeric, now())
                 ON CONFLICT (component_id, kind) DO UPDATE
                 SET source = 'own', threshold = excluded.threshold, set_at = excluded.set_at",
            )
            .bind(component_id)
            .bind(kind)
            .bind(value)
            .execute(&mut *db)
            .await?;
            return Ok(());
        }
        (_, Some(None)) => {
            // Without it nothing is chosen any more, unless it was only kept.
            sqlx::query(
                "DELETE FROM component_wear_limit
                 WHERE component_id = $1 AND kind = $2 AND source = 'own'",
            )
            .bind(component_id)
            .bind(kind)
            .execute(&mut *db)
            .await?;
            sqlx::query(
                "UPDATE component_wear_limit SET threshold = NULL, set_at = NULL
                 WHERE component_id = $1 AND kind = $2",
            )
            .bind(component_id)
            .bind(kind)
            .execute(&mut *db)
            .await?;
        }
        (Some(_), None) => {}
    }
    if let Some(source) = source {
        if !load(&mut *db, component_id, kind).await?.has(source) {
            return Err(ApiError::invalid("source_without_limit"));
        }
        let sql = if source == LimitSource::Own {
            // There is a row with the value, and one without breaks a check.
            "UPDATE component_wear_limit SET source = $3 WHERE component_id = $1 AND kind = $2"
        } else {
            "INSERT INTO component_wear_limit (component_id, kind, source) VALUES ($1, $2, $3)
             ON CONFLICT (component_id, kind) DO UPDATE SET source = excluded.source"
        };
        sqlx::query(sql)
            .bind(component_id)
            .bind(kind)
            .bind(source)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}
