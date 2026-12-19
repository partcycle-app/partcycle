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

use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use crate::{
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
