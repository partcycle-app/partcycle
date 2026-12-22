//! Loading and changing measurements in the database.

use domain::{
    measurement::{MeasurementKind, MeasurementUnit},
    part::ComponentType,
    timestamp::Timestamp,
};
use serde::Serialize;
use sqlx::{AssertSqlSafe, PgConnection, PgExecutor, Postgres, Transaction};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    components::store::part_kind,
    error::ApiError,
    fields::{self, MAX_NOTES_LEN},
    maintenance::wear_alerts,
};

/// Longest measuring tool key.
const MAX_KEY_LEN: usize = 50;

/// A tool key: lowercase snake case such as `checker_tool`.
fn key(raw: &str, code: &'static str) -> Result<String, ApiError> {
    let valid = raw.len() <= MAX_KEY_LEN
        && raw.starts_with(|c: char| c.is_ascii_lowercase())
        && raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if valid {
        Ok(raw.to_owned())
    } else {
        Err(ApiError::invalid(code))
    }
}

/// A measured wear value.
#[derive(Debug, Serialize, ToSchema)]
pub struct Measurement {
    pub id: Uuid,
    pub component_id: Uuid,
    /// The service it was taken at, if any.
    pub service_id: Option<Uuid>,
    pub kind: MeasurementKind,
    /// In `unit`, e.g. `0.35` percent.
    #[schema(example = 0.35)]
    pub value: f64,
    /// Fixed per kind.
    pub unit: MeasurementUnit,
    /// How it was measured, e.g. `checker_tool`, `reference_chain` or `caliper`.
    #[schema(example = "reference_chain")]
    pub tool: Option<String>,
    pub notes: Option<String>,
    pub measured_at: Timestamp,
    pub created_at: Timestamp,
}

const MEASUREMENT_COLUMNS: &str = "m.id, m.component_id, m.service_event_id, m.kind, \
     m.value::float8 AS value, m.tool, m.notes, m.measured_at, m.created_at";

#[derive(sqlx::FromRow)]
struct MeasurementRow {
    id: Uuid,
    component_id: Uuid,
    service_event_id: Option<Uuid>,
    kind: MeasurementKind,
    value: f64,
    tool: Option<String>,
    notes: Option<String>,
    measured_at: OffsetDateTime,
    created_at: OffsetDateTime,
}

impl MeasurementRow {
    fn into_measurement(self) -> Measurement {
        Measurement {
            id: self.id,
            component_id: self.component_id,
            service_id: self.service_event_id,
            kind: self.kind,
            value: self.value,
            unit: self.kind.unit(),
            tool: self.tool,
            notes: self.notes,
            measured_at: self.measured_at.into(),
            created_at: self.created_at.into(),
        }
    }
}

/// Measurements by id, in the order of `ids`; ids that do not exist are
/// left out. The caller checks ownership.
pub(crate) async fn load_many(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> Result<Vec<Measurement>, ApiError> {
    let rows: Vec<MeasurementRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {MEASUREMENT_COLUMNS} FROM measurement m
         JOIN unnest($1::uuid[]) WITH ORDINALITY AS i (id, n) ON i.id = m.id
         ORDER BY i.n"
    )))
    .bind(ids)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(MeasurementRow::into_measurement)
        .collect())
}

/// A measurement to record.
#[derive(Debug, Clone)]
pub struct NewMeasurement {
    pub kind: MeasurementKind,
    /// In the kind's unit.
    pub value: f64,
    pub tool: Option<String>,
    pub notes: Option<String>,
}

impl NewMeasurement {
    /// Checks that it fits the component's type and tidies the values.
    pub(crate) fn check(self, component_type: ComponentType) -> Result<Self, ApiError> {
        if self.kind.component_type() != component_type {
            return Err(ApiError::invalid("measurement_kind_mismatch"));
        }
        Ok(Self {
            kind: self.kind,
            value: check_value(self.kind, self.value)?,
            tool: check_tool(self.tool)?,
            notes: fields::optional_text(self.notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?,
        })
    }

    /// Stores it; it must have been checked.
    pub(crate) async fn insert(
        &self,
        db: &mut PgConnection,
        component_id: Uuid,
        service_id: Option<Uuid>,
        at: OffsetDateTime,
    ) -> Result<Uuid, ApiError> {
        Ok(sqlx::query_scalar(
            "INSERT INTO measurement (component_id, service_event_id, measured_at, kind,
                                      value, tool, notes)
             VALUES ($1, $2, $3, $4, round($5::float8::numeric, 3), $6, $7)
             RETURNING id",
        )
        .bind(component_id)
        .bind(service_id)
        .bind(at)
        .bind(self.kind)
        .bind(self.value)
        .bind(&self.tool)
        .bind(&self.notes)
        .fetch_one(db)
        .await?)
    }
}

pub(crate) fn check_value(kind: MeasurementKind, value: f64) -> Result<f64, ApiError> {
    kind.check_value(value).map_err(ApiError::violation)
}

pub(crate) fn check_tool(tool: Option<String>) -> Result<Option<String>, ApiError> {
    tool.map(|t| key(&t, "invalid_tool")).transpose()
}

/// Loads a measurement of the user's components, with `lock` locking it.
pub async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    lock: bool,
) -> Result<Measurement, ApiError> {
    let row: MeasurementRow = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {MEASUREMENT_COLUMNS} FROM measurement m
         JOIN component c ON c.id = m.component_id
         WHERE m.id = $1 AND c.user_id = $2
         {}",
        if lock { "FOR UPDATE OF m" } else { "" }
    )))
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(ApiError::not_found)?;
    Ok(row.into_measurement())
}

/// Records a measurement without a service, and tells the user if it shows
/// the part worn out.
pub async fn create(
    tx: &mut Transaction<'_, Postgres>,
    jobs: &riverqueue::Client,
    user_id: Uuid,
    component_id: Uuid,
    at: OffsetDateTime,
    new: NewMeasurement,
) -> Result<Measurement, ApiError> {
    let part = part_kind(&mut *tx, user_id, component_id)
        .await?
        .ok_or(ApiError::invalid("unknown_component"))?;
    let new = new.check(part.r#type)?;
    let id = new.insert(&mut *tx, component_id, None, at).await?;
    wear_alerts::check(tx, jobs, user_id, component_id, &[new.kind]).await?;
    load(tx, user_id, id, true).await
}

/// Writes the changed fields of `m`.
pub async fn update(db: &mut PgConnection, m: &Measurement) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE measurement
         SET value = round($2::float8::numeric, 3), measured_at = $3, tool = $4, notes = $5
         WHERE id = $1",
    )
    .bind(m.id)
    .bind(m.value)
    .bind(m.measured_at.0)
    .bind(&m.tool)
    .bind(&m.notes)
    .execute(db)
    .await?;
    Ok(())
}

/// Deletes a measurement of the user's components; `404` if there is none.
pub async fn delete(db: impl PgExecutor<'_>, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM measurement m USING component c
         WHERE m.id = $1 AND c.id = m.component_id AND c.user_id = $2",
    )
    .bind(id)
    .bind(user_id)
    .execute(db)
    .await?
    .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    Ok(())
}

/// The measurements of a component (only of `kind`, if given), newest
/// first, those after `after` (time and id), at most `limit`.
pub async fn history(
    db: &mut PgConnection,
    component_id: Uuid,
    kind: Option<MeasurementKind>,
    after: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> Result<Vec<Measurement>, ApiError> {
    let rows: Vec<MeasurementRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {MEASUREMENT_COLUMNS} FROM measurement m
         WHERE m.component_id = $1
           AND ($2::text IS NULL OR m.kind = $2)
           AND ($3::timestamptz IS NULL OR (m.measured_at, m.id) < ($3, $4))
         ORDER BY m.measured_at DESC, m.id DESC
         LIMIT $5"
    )))
    .bind(component_id)
    .bind(kind)
    .bind(after.map(|(at, _)| at))
    .bind(after.map(|(_, id)| id))
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(MeasurementRow::into_measurement)
        .collect())
}

/// The measurements taken at the given services, by kind and time.
pub(crate) async fn at_services(
    db: &mut PgConnection,
    services: &[Uuid],
) -> sqlx::Result<Vec<Measurement>> {
    let rows: Vec<MeasurementRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {MEASUREMENT_COLUMNS} FROM measurement m
         WHERE m.service_event_id = ANY ($1)
         ORDER BY m.kind, m.measured_at, m.id"
    )))
    .bind(services)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(MeasurementRow::into_measurement)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(key("sealant_refresh", "x").unwrap(), "sealant_refresh");
        for bad in ["", "Wax", "1wax", "wax-on", "wa x", &"a".repeat(51)] {
            assert!(key(bad, "x").is_err(), "{bad}");
        }
    }
}
