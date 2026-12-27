//! How far a part has worn, from its measurements, e.g. brake pads at 0.5 mm
//! of pad material or a chain at 0.5 % elongation.
//!
//! Each measurement kind has a limit from up to three sources, one of them
//! active (see [`super::limits`]). [`crate::maintenance::wear_alerts`] tells
//! the user when a part reaches it.

use domain::{
    measurement::{LimitSource, MeasurementKind, MeasurementUnit, WearDirection},
    part::ComponentType,
    timestamp::Timestamp,
};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    limits::{self, LimitOption},
    usage::{self, Span},
};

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
    let Some(limit) = limits::load(db, component_id, kind).await?.threshold() else {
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
    /// Metres the part had been ridden by then, with the initial distance.
    pub distance: i64,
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
    /// The active limit; `null` if there is none (tyres without an own limit).
    pub limit: Option<f64>,
    /// Where the active limit comes from: what the user chose, else the
    /// manufacturer, else our recommendation. `null` without a limit.
    pub limit_source: Option<LimitSource>,
    /// The limits to choose from, one per source at most: manufacturer, our
    /// recommendation, the user's own.
    pub limits: Vec<LimitOption>,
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
        let wear = of_kind(&mut *db, component_id, kind).await?;
        if wear.first.is_some() || !wear.limits.is_empty() {
            out.push(wear);
        }
    }
    Ok(out)
}

/// Wear of `component_id` by one measurement kind of its type.
pub(crate) async fn of_kind(
    db: &mut PgConnection,
    component_id: Uuid,
    kind: MeasurementKind,
) -> sqlx::Result<Wear> {
    let limits = limits::load(&mut *db, component_id, kind).await?;
    let limit = limits.threshold();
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
    let ever = Span {
        component_id,
        from: None,
    };
    let mut values = Vec::new();
    for (value, at) in ends {
        let usage = usage::within(&mut *db, &[ever], at).await?;
        values.push(WearValue {
            value,
            measured_at: at.into(),
            distance: usage.first().map_or(0, |u| u.distance),
        });
    }
    let mut values = values.into_iter();
    let first = values.next();
    let latest = values.next();
    let worn = matches!((&latest, limit), (Some(l), Some(lim)) if kind.worn(l.value, lim));
    Ok(Wear {
        kind,
        unit: kind.unit(),
        direction: kind.direction(),
        new_value: kind.new_value(),
        limit,
        limit_source: limits.active,
        limits: limits.options,
        first,
        latest,
        worn,
    })
}
