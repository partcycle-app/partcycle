//! All data of a user as a ZIP: one JSON document for programs, and the same
//! tables as CSV files for spreadsheets.
//!
//! Postgres writes both formats itself (`COPY ... TO STDOUT`), so rows go
//! straight into the ZIP and only the packed result is held in memory.

use std::io::{Cursor, Write};

use futures_util::TryStreamExt;
use sqlx::{PgConnection, PgPool};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;
use zip::{DateTime, ZipWriter, write::SimpleFileOptions};

use crate::{components::usage, error::ApiError};

type Zip = ZipWriter<Cursor<Vec<u8>>>;

/// Changes when a table or column is renamed or removed, or means something
/// else; not when one is added.
const FORMAT: u32 = 1;

const README: &str = include_str!("README.txt");

/// Everything stored about the user, as a ZIP.
pub(super) async fn export(
    db: &PgPool,
    user_id: Uuid,
    now: OffsetDateTime,
) -> Result<Vec<u8>, ApiError> {
    let mut tx = db.begin().await?;
    // All tables as of the same moment, so that no id leads nowhere.
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    sqlx::query("SET LOCAL TimeZone = 'UTC'")
        .execute(&mut *tx)
        .await?;

    let tables = tables(user_id);
    let mut zip = Zip::new(Cursor::default());
    let options = SimpleFileOptions::default().last_modified_time(zip_time(now)?);

    zip.start_file("README.txt", options)?;
    zip.write_all(README.as_bytes())?;

    zip.start_file("partcycle.json", options)?;
    let exported_at = now.replace_nanosecond(0)?.format(&Rfc3339)?;
    write!(
        zip,
        "{{\"format\":{FORMAT},\"exported_at\":\"{exported_at}\""
    )?;
    for (name, select) in &tables {
        write!(zip, ",\n\"{name}\":")?;
        copy(&mut tx, select, "FORMAT json, FORCE_ARRAY", &mut zip).await?;
    }
    zip.write_all(b"}\n")?;

    for (name, select) in &tables {
        zip.start_file(format!("csv/{name}.csv"), options)?;
        // Without a byte order mark, Excel does not read the file as UTF-8.
        zip.write_all("\u{feff}".as_bytes())?;
        copy(&mut tx, select, "FORMAT csv, HEADER", &mut zip).await?;
    }
    Ok(zip.finish()?.into_inner())
}

/// The time of the files. ZIPs know no time zones, so this is UTC like the
/// times in them.
fn zip_time(now: OffsetDateTime) -> Result<DateTime, ApiError> {
    let year = u16::try_from(now.year())?;
    let (hour, minute, second) = now.to_hms();
    Ok(DateTime::from_date_and_time(
        year,
        now.month().into(),
        now.day(),
        hour,
        minute,
        second,
    )?)
}

/// Writes the rows of `select` to `out`.
async fn copy(
    db: &mut PgConnection,
    select: &str,
    format: &str,
    out: &mut impl Write,
) -> Result<(), ApiError> {
    let mut rows = db
        .copy_out_raw(&format!("COPY ({select}) TO STDOUT ({format})"))
        .await?;
    while let Some(chunk) = rows.try_next().await? {
        out.write_all(&chunk)?;
    }
    Ok(())
}

/// The tables of the export: name and query. `COPY` takes no parameters, so
/// the id is part of the text; a [`Uuid`] holds nothing to escape.
///
/// Columns are listed one by one: a new one must not get out by accident,
/// e.g. a secret. Hashes and the access to other services stay here.
fn tables(user_id: Uuid) -> Vec<(&'static str, String)> {
    let usage = usage::sql(&format!(
        "ARRAY(SELECT id FROM component WHERE user_id = '{user_id}')"
    ));
    let own = format!("user_id = '{user_id}'");
    let of_own_part = format!("JOIN component c ON c.id = x.component_id AND c.{own}");
    vec![
        (
            "account",
            format!(
                "SELECT id, email, unit_system, default_bike_id, created_at
                 FROM app_user WHERE id = '{user_id}'"
            ),
        ),
        (
            "bikes",
            format!(
                "WITH usage AS ({usage})
                 SELECT c.id, c.name, p.bike_type, c.subtype, c.brand, c.model,
                        u.distance, u.moving_time, c.initial_distance, c.initial_moving_time,
                        c.purchased_at, c.price, c.retired_at, c.notes, c.catalog_item_id,
                        c.created_at
                 FROM component c
                 JOIN usage u ON u.id = c.id
                 LEFT JOIN bike_profile p ON p.component_id = c.id
                 WHERE c.{own} AND c.type = 'bike'
                 ORDER BY c.created_at, c.id"
            ),
        ),
        (
            "parts",
            format!(
                "WITH usage AS ({usage})
                 SELECT c.id, c.name, c.type, c.subtype, c.brand, c.model,
                        u.distance, u.moving_time, c.initial_distance, c.initial_moving_time,
                        c.purchased_at, c.price, c.retired_at, c.notes, c.catalog_item_id,
                        i.brand || ' ' || i.model AS catalog_item, c.created_at
                 FROM component c
                 JOIN usage u ON u.id = c.id
                 LEFT JOIN catalog_item i ON i.id = c.catalog_item_id
                 WHERE c.{own} AND c.type <> 'bike'
                 ORDER BY c.created_at, c.id"
            ),
        ),
        (
            "mounts",
            format!(
                "SELECT m.id, m.child_id AS component_id, c.name AS component,
                        m.parent_id, p.name AS parent, m.slot, m.mounted_at, m.unmounted_at
                 FROM mount m
                 JOIN component c ON c.id = m.child_id
                 JOIN component p ON p.id = m.parent_id
                 WHERE m.{own}
                 ORDER BY m.mounted_at, m.id"
            ),
        ),
        ("rides", rides("activity", &own)),
        ("ride_conflicts", rides("activity_conflict", &own)),
        (
            "services",
            format!(
                "SELECT x.id, x.component_id, c.name AS component, x.kind, x.performed_at,
                        x.product_id, i.brand || ' ' || i.model AS product, x.condition_before,
                        x.wet_before, x.notes, x.created_at
                 FROM service_event x
                 {of_own_part}
                 LEFT JOIN catalog_item i ON i.id = x.product_id
                 ORDER BY x.performed_at, x.id"
            ),
        ),
        (
            "measurements",
            format!(
                "SELECT x.id, x.component_id, c.name AS component, x.kind, x.value,
                        x.measured_at, x.tool, x.notes, x.service_event_id AS service_id,
                        x.created_at
                 FROM measurement x
                 {of_own_part}
                 ORDER BY x.measured_at, x.id"
            ),
        ),
        (
            "wear_limits",
            format!(
                "SELECT x.component_id, c.name AS component, x.kind, x.source,
                        x.threshold, x.set_at
                 FROM component_wear_limit x
                 {of_own_part}
                 ORDER BY x.component_id, x.kind"
            ),
        ),
        (
            "service_rules",
            format!(
                "SELECT x.id, x.component_id, c.name AS component, x.kind, x.interval_source,
                        x.interval_distance, x.interval_moving_time, x.interval_days,
                        x.own_interval_distance, x.own_interval_moving_time, x.own_interval_days,
                        x.notify, x.from_start, x.starts_at, x.reminded_from, x.created_at
                 FROM service_rule x
                 {of_own_part}
                 ORDER BY x.created_at, x.id"
            ),
        ),
        (
            "service_deferrals",
            format!(
                "SELECT x.id, x.component_id, c.name AS component, x.kind, x.inspected_at,
                        x.extend_distance, x.extend_moving_time, x.extend_days,
                        x.interval_distance, x.interval_moving_time, x.interval_days,
                        x.used_distance, x.used_moving_time, x.notes, x.created_at
                 FROM service_rule_deferral x
                 {of_own_part}
                 ORDER BY x.inspected_at, x.id"
            ),
        ),
        (
            "dry_notes",
            format!(
                "SELECT x.id, x.component_id, c.name AS component, x.kind, x.noted_at,
                        x.used_distance, x.used_moving_time, x.created_at
                 FROM dry_note x
                 {of_own_part}
                 ORDER BY x.noted_at, x.id"
            ),
        ),
        (
            "notifications",
            format!(
                "SELECT id, kind, content, created_at, snoozed_until, snoozed_items,
                        resurfaced_at, snoozed_from
                 FROM notification WHERE {own}
                 ORDER BY created_at, id"
            ),
        ),
        (
            "notification_deliveries",
            format!(
                "SELECT d.notification_id, d.channel, d.delivered_at, d.error
                 FROM notification_delivery d
                 JOIN notification n ON n.id = d.notification_id AND n.{own}
                 ORDER BY n.created_at, n.id, d.channel"
            ),
        ),
        (
            "notification_settings",
            // Without a kind: the channel as a whole.
            format!(
                "SELECT channel, NULL AS kind, enabled
                 FROM notification_channel_setting WHERE {own}
                 UNION ALL
                 SELECT channel, kind, enabled FROM notification_kind_setting WHERE {own}
                 ORDER BY channel, kind NULLS FIRST"
            ),
        ),
        (
            "integrations",
            format!(
                "SELECT provider, account_id, account_name, method, scope, connected_at, status,
                        history_from, without_gear_bike_id, gear, synced_at, sync_error
                 FROM integration WHERE {own}
                 ORDER BY provider"
            ),
        ),
        (
            "gear_mappings",
            format!(
                "SELECT source, gear_id, bike_id FROM gear_mapping WHERE {own}
                 ORDER BY source, gear_id"
            ),
        ),
        (
            "withheld_rides",
            format!(
                "SELECT provider, external_id, origin, started_on
                 FROM integration_withheld WHERE {own}
                 ORDER BY provider, external_id"
            ),
        ),
        (
            "dismissed_rides",
            format!(
                "SELECT provider, external_id, dismissed_at
                 FROM integration_dismissed WHERE {own}
                 ORDER BY dismissed_at, provider, external_id"
            ),
        ),
        (
            "sessions",
            format!(
                "SELECT id, user_agent, created_at, last_seen_at, expires_at
                 FROM session WHERE {own}
                 ORDER BY created_at, id"
            ),
        ),
    ]
}

/// The rides in `table`, which has the columns of `activity`.
fn rides(table: &str, own: &str) -> String {
    format!(
        "SELECT a.id, a.name, a.type, a.started_at, a.ended_at, a.moving_time, a.distance,
                a.elevation_gain, a.elevation_loss, a.start_lat, a.start_lon,
                a.bike_id, c.name AS bike, a.source, a.external_id, a.source_gear_id,
                a.origin, a.device_name, a.created_at
         FROM {table} a
         LEFT JOIN component c ON c.id = a.bike_id
         WHERE a.{own}
         ORDER BY a.started_at, a.id"
    )
}
