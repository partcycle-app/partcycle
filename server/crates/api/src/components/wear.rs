//! How far a part has worn, from its measurements, e.g. brake pads at 0.5 mm
//! of pad material or a chain at 0.5 % elongation.
//!
//! Each measurement kind has a limit: the component's own
//! (`component_wear_limit`), else the one the maker gives for its catalog
//! model (`catalog_item_wear_limit`), else the general default
//! ([`MeasurementKind::default_limit`]). [`crate::maintenance::wear_alerts`] tells the
//! user when a part reaches it.

use domain::{
    measurement::{MeasurementKind, MeasurementUnit, WearDirection},
    part::ComponentType,
    timestamp::Timestamp,
};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// The limit for `kind` on `component_id`: its own, else the one of its
/// catalog model, else the general default (for chains by the speeds of the
/// model).
async fn limit(
    db: &mut PgConnection,
    component_id: Uuid,
    kind: MeasurementKind,
) -> sqlx::Result<Option<f64>> {
    let (set, speeds): (Option<f64>, Option<i32>) = sqlx::query_as(
        "SELECT coalesce(
                    (SELECT threshold FROM component_wear_limit
                     WHERE component_id = c.id AND kind = $2),
                    (SELECT threshold FROM catalog_item_wear_limit
                     WHERE catalog_item_id = c.catalog_item_id AND kind = $2)
                )::float8,
                (SELECT max(i.standard::int) FROM catalog_item_interface i
                 WHERE i.catalog_item_id = c.catalog_item_id
                   AND i.slot IS NULL AND i.kind = 'chain_speed')
         FROM component c WHERE c.id = $1",
    )
    .bind(component_id)
    .bind(kind)
    .fetch_one(db)
    .await?;
    Ok(set.or(kind.default_limit(speeds)))
}

/// The measurements of `kind` on `component_id`, newest first.
async fn values(
    db: &mut PgConnection,
    component_id: Uuid,
    kind: MeasurementKind,
) -> sqlx::Result<Vec<f64>> {
    sqlx::query_scalar(
        "SELECT value::float8 FROM measurement
         WHERE component_id = $1 AND kind = $2
         ORDER BY measured_at DESC, id DESC",
    )
    .bind(component_id)
    .bind(kind)
    .fetch_all(db)
    .await
}

/// The latest value and the limit for `kind` on `component_id` if its latest measurement is
/// at the limit; with `first_only`, only if no earlier one was.
pub(crate) async fn worn(
    db: &mut PgConnection,
    component_id: Uuid,
    kind: MeasurementKind,
    first_only: bool,
) -> sqlx::Result<Option<(f64, f64)>> {
    let Some(limit) = limit(db, component_id, kind).await? else {
        return Ok(None);
    };
    let values = values(db, component_id, kind).await?;
    let Some((&latest, earlier)) = values.split_first() else {
        return Ok(None);
    };
    if !kind.worn(latest, limit) {
        return Ok(None);
    }
    if first_only && earlier.iter().any(|&v| kind.worn(v, limit)) {
        return Ok(None);
    }
    Ok(Some((latest, limit)))
}

/// One measured value with its time.
#[derive(Debug, Serialize, ToSchema)]
pub struct WearValue {
    #[schema(example = 0.35)]
    pub value: f64,
    pub measured_at: Timestamp,
}

/// How far a part has worn by one measurement kind, for a bar from new to
/// the limit.
#[derive(Debug, Serialize, ToSchema)]
pub struct Wear {
    pub kind: MeasurementKind,
    pub unit: MeasurementUnit,
    pub direction: WearDirection,
    /// Value of a new part where it is fixed (`0` for chain elongation),
    /// else `null`: then `first` is the best start of the bar.
    pub new_value: Option<f64>,
    /// The part's own limit, else the maker's for its catalog model, else the
    /// general default; `null` if there is none (tyres without an own limit).
    pub limit: Option<f64>,
    /// The earliest measurement, `null` if never measured.
    pub first: Option<WearValue>,
    /// The latest measurement, `null` if never measured.
    pub latest: Option<WearValue>,
    /// Whether the latest measurement is at or past the limit.
    pub worn: bool,
}

/// Wear of `component_id` (of type `component_type`) for every measurement
/// kind of that type that has a measurement or a limit.
pub(crate) async fn summary(
    db: &mut PgConnection,
    component_id: Uuid,
    component_type: ComponentType,
) -> sqlx::Result<Vec<Wear>> {
    let mut out = Vec::new();
    for kind in MeasurementKind::ALL {
        if kind.component_type() != component_type {
            continue;
        }
        let limit = limit(db, component_id, kind).await?;
        let ends: Vec<(f64, OffsetDateTime)> = sqlx::query_as(
            "(SELECT value::float8, measured_at FROM measurement
              WHERE component_id = $1 AND kind = $2 ORDER BY measured_at, id LIMIT 1)
             UNION ALL
             (SELECT value::float8, measured_at FROM measurement
              WHERE component_id = $1 AND kind = $2
              ORDER BY measured_at DESC, id DESC LIMIT 1)",
        )
        .bind(component_id)
        .bind(kind)
        .fetch_all(&mut *db)
        .await?;
        let value = |(value, at): (f64, OffsetDateTime)| WearValue {
            value,
            measured_at: at.into(),
        };
        let mut ends = ends.into_iter();
        let first = ends.next().map(value);
        let latest = ends.next().map(value);
        if first.is_none() && limit.is_none() {
            continue;
        }
        let worn = matches!((&latest, limit), (Some(l), Some(lim)) if kind.worn(l.value, lim));
        out.push(Wear {
            kind,
            unit: kind.unit(),
            direction: kind.direction(),
            new_value: kind.new_value(),
            limit,
            first,
            latest,
            worn,
        });
    }
    Ok(out)
}
