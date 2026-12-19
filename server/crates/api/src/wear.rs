//! Telling users when a measurement shows a part is worn out, e.g. brake
//! pads at 0.5 mm of pad material or a chain at 0.5 % elongation.
//!
//! Each measurement kind has a limit: the component's own (`wear_limit`
//! with metric `measurement`) or else the maker default
//! ([`MeasurementKind::default_limit`]). When a new measurement is the
//! latest of its kind and reaches the limit for the first time on that
//! part, a `part_worn` notification is created in the same transaction.
//! Measuring again while still worn sends nothing more; "remind me later"
//! brings it back while the part is still in use and worn.

use serde::Serialize;
use sqlx::{PgConnection, Postgres, Transaction};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    fields::Timestamp,
    notifications::{Notification, Notifier, PartWorn, part_worn::WornItem},
    reminders::places,
    services::MeasurementKind,
};

/// The limit for `kind` on `component_id`.
async fn limit(
    db: &mut PgConnection,
    component_id: Uuid,
    kind: MeasurementKind,
) -> sqlx::Result<Option<f64>> {
    let own: Option<f64> = sqlx::query_scalar(
        "SELECT threshold::float8 FROM wear_limit
         WHERE component_id = $1 AND metric = 'measurement' AND measurement_kind = $2",
    )
    .bind(component_id)
    .bind(kind.as_str())
    .fetch_optional(db)
    .await?;
    Ok(own.or(kind.default_limit()))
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
    .bind(kind.as_str())
    .fetch_all(db)
    .await
}

/// The worn item for `kind` on `component_id` if its latest measurement is
/// at the limit; with `first_only`, only if no earlier one was.
async fn worn(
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

/// Notifies `user_id` if measurements of `kinds` just taken on
/// `component_id` show it worn out for the first time. Retired parts are
/// left alone.
pub async fn check(
    tx: &mut Transaction<'_, Postgres>,
    jobs: &riverqueue::Client,
    user_id: Uuid,
    component_id: Uuid,
    kinds: &[MeasurementKind],
) -> anyhow::Result<()> {
    let retired: bool =
        sqlx::query_scalar("SELECT retired_at IS NOT NULL FROM component WHERE id = $1")
            .bind(component_id)
            .fetch_one(&mut **tx)
            .await?;
    if retired {
        return Ok(());
    }
    let mut found = Vec::new();
    for &kind in kinds {
        if let Some((value, limit)) = worn(tx, component_id, kind, true).await? {
            found.push((component_id, kind, value, limit));
        }
    }
    if found.is_empty() {
        return Ok(());
    }
    let items = items(tx, &found).await?;
    Notifier::create(
        tx,
        jobs,
        user_id,
        &Notification::PartWorn(PartWorn { items }),
    )
    .await?;
    Ok(())
}

async fn items(
    db: &mut PgConnection,
    found: &[(Uuid, MeasurementKind, f64, f64)],
) -> sqlx::Result<Vec<WornItem>> {
    let ids: Vec<Uuid> = found.iter().map(|f| f.0).collect();
    let names = places(db, &ids).await?;
    Ok(found
        .iter()
        .map(|&(component_id, kind, value, limit)| {
            let (component, bike) = names.get(&component_id).cloned().unwrap_or_default();
            WornItem {
                component_id,
                component,
                bike,
                measurement: kind.as_str().to_owned(),
                value,
                limit,
                unit: kind.unit().to_owned(),
            }
        })
        .collect())
}

/// A snoozed `part_worn` as it would be now: the parts (only those in
/// `only`, if given) still in use whose latest measurement is still at the
/// limit. `None` if none is (replaced, retired or measured fine since).
pub async fn still_worn(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    worn_parts: &PartWorn,
    only: Option<&[Uuid]>,
) -> sqlx::Result<Option<PartWorn>> {
    let mut found = Vec::new();
    for item in &worn_parts.items {
        if only.is_some_and(|only| !only.contains(&item.component_id)) {
            continue;
        }
        let Some(kind) = MeasurementKind::parse(&item.measurement) else {
            continue;
        };
        let in_use: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM component
                            WHERE id = $1 AND user_id = $2 AND retired_at IS NULL)",
        )
        .bind(item.component_id)
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await?;
        if !in_use {
            continue;
        }
        if let Some((value, limit)) = worn(tx, item.component_id, kind, false).await? {
            found.push((item.component_id, kind, value, limit));
        }
    }
    if found.is_empty() {
        return Ok(None);
    }
    Ok(Some(PartWorn {
        items: items(tx, &found).await?,
    }))
}

/// Which way a measured value moves as the part wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum WearDirection {
    /// Chain elongation: new is 0, worn at or above the limit.
    Grows,
    /// Tread, pad and rotor thickness: worn at or below the limit.
    Shrinks,
}

impl MeasurementKind {
    pub fn direction(self) -> WearDirection {
        match self {
            Self::ChainElongation => WearDirection::Grows,
            Self::TreadDepth | Self::PadThickness | Self::RotorThickness => WearDirection::Shrinks,
        }
    }

    /// The value of a new part where it is the same for every part
    /// (a new chain has no elongation); `None` where it depends on the
    /// product (thicknesses).
    pub fn new_value(self) -> Option<f64> {
        match self {
            Self::ChainElongation => Some(0.0),
            Self::TreadDepth | Self::PadThickness | Self::RotorThickness => None,
        }
    }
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
    /// `percent` or `mm`.
    #[schema(example = "percent")]
    pub unit: String,
    pub direction: WearDirection,
    /// Value of a new part where it is fixed (`0` for chain elongation),
    /// else `null`: then `first` is the best start of the bar.
    pub new_value: Option<f64>,
    /// The part's own limit, else the maker default; `null` if there is
    /// none (tyres without an own limit).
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
    component_type: &str,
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
        .bind(kind.as_str())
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
            unit: kind.unit().to_owned(),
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
