//! Telling users when a measurement shows a part is worn out.
//!
//! When a new measurement is the latest of its kind and reaches the limit
//! (see [`crate::components::wear`]) for the first time on that part, a `part_worn`
//! notification is created in the same transaction. Measuring again while
//! still worn sends nothing more; "remind me later" brings it back while the
//! part is still in use and worn ([`still_worn`]).

use domain::measurement::MeasurementKind;
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    components::{store::places, wear::worn},
    notifications::{Notification, Notifier, PartWorn, part_worn::WornItem},
};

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
                measurement: kind,
                value,
                limit,
                unit: kind.unit(),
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
        let kind = item.measurement;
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
