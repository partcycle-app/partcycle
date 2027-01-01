//! Loading and changing services in the database.

use domain::{
    error::Violation,
    measurement::MeasurementKind,
    service::{ChainCondition, ServiceKind},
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
    maintenance::{
        measurements::store::{self as measurements, Measurement, NewMeasurement},
        wear_alerts,
    },
};

/// Maintenance done on a component.
#[derive(Debug, Serialize, ToSchema)]
pub struct Service {
    pub id: Uuid,
    pub component_id: Uuid,
    /// What was done. Service rules of the same kind count from here.
    pub kind: ServiceKind,
    pub performed_at: Timestamp,
    /// The consumable used, e.g. the wax (a catalog entry).
    pub product_id: Option<Uuid>,
    /// How the chain was before this waxing, so how the one before it had
    /// lasted. `null` if the user did not say, and for other kinds.
    pub condition_before: Option<ChainCondition>,
    /// The chain was ridden in the wet since the waxing before.
    pub wet_before: bool,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    /// Measurements taken at this service.
    pub measurements: Vec<Measurement>,
}

const SERVICE_COLUMNS: &str = "s.id, s.component_id, s.kind, s.performed_at, s.product_id,
     s.condition_before, s.wet_before, s.notes, s.created_at";

#[derive(sqlx::FromRow)]
struct ServiceRow {
    id: Uuid,
    component_id: Uuid,
    kind: ServiceKind,
    performed_at: OffsetDateTime,
    product_id: Option<Uuid>,
    condition_before: Option<ChainCondition>,
    wet_before: bool,
    notes: Option<String>,
    created_at: OffsetDateTime,
}

/// Adds the measurements to services, in one query.
async fn with_measurements(
    db: &mut PgConnection,
    rows: Vec<ServiceRow>,
) -> Result<Vec<Service>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let measurements = measurements::at_services(&mut *db, &ids).await?;
    let mut services: Vec<Service> = rows
        .into_iter()
        .map(|r| Service {
            id: r.id,
            component_id: r.component_id,
            kind: r.kind,
            performed_at: r.performed_at.into(),
            product_id: r.product_id,
            condition_before: r.condition_before,
            wet_before: r.wet_before,
            notes: r.notes,
            created_at: r.created_at.into(),
            measurements: Vec::new(),
        })
        .collect();
    for m in measurements {
        let Some(service) = services.iter_mut().find(|s| Some(s.id) == m.service_id) else {
            continue;
        };
        service.measurements.push(m);
    }
    Ok(services)
}

/// Services by id with their measurements, in the order of `ids`; ids that
/// do not exist are left out. The caller checks ownership.
pub(crate) async fn load_many(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> Result<Vec<Service>, ApiError> {
    let rows: Vec<ServiceRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {SERVICE_COLUMNS} FROM service_event s
         JOIN unnest($1::uuid[]) WITH ORDINALITY AS i (id, n) ON i.id = s.id
         ORDER BY i.n"
    )))
    .bind(ids)
    .fetch_all(&mut *db)
    .await?;
    with_measurements(db, rows).await
}

/// Loads a service of the user's components; `lock` locks its row.
pub async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    lock: bool,
) -> Result<Service, ApiError> {
    let row: ServiceRow = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {SERVICE_COLUMNS} FROM service_event s
         JOIN component c ON c.id = s.component_id
         WHERE s.id = $1 AND c.user_id = $2 {}",
        if lock { "FOR UPDATE OF s" } else { "" }
    )))
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(ApiError::not_found)?;
    Ok(with_measurements(db, vec![row]).await?.remove(0))
}

/// Checks that a product is a consumable from the catalog (wax, sealant ...).
pub(crate) async fn check_product(
    db: &mut PgConnection,
    product: Option<Uuid>,
) -> Result<(), ApiError> {
    let Some(product) = product else {
        return Ok(());
    };
    let consumable: Option<bool> = sqlx::query_scalar(
        "SELECT ct.component_type IS NULL FROM catalog_item ci
         JOIN catalog_type ct ON ct.key = ci.type WHERE ci.id = $1",
    )
    .bind(product)
    .fetch_optional(db)
    .await?;
    match consumable {
        None => Err(ApiError::invalid("unknown_product")),
        Some(false) => Err(ApiError::invalid("product_not_consumable")),
        Some(true) => Ok(()),
    }
}

/// Checks that a service of `kind` fits the component.
pub(crate) async fn check_kind(
    db: &mut PgConnection,
    user_id: Uuid,
    component_id: Uuid,
    kind: ServiceKind,
) -> Result<(), ApiError> {
    let part = part_kind(db, user_id, component_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    kind.check_allowed(&part).map_err(ApiError::violation)
}

/// Checks that only a waxing says what the chain was like before.
pub(crate) fn check_condition(
    kind: ServiceKind,
    condition: Option<ChainCondition>,
    wet: bool,
) -> Result<(), ApiError> {
    if kind != ServiceKind::Wax && (condition.is_some() || wet) {
        return Err(ApiError::violation(Violation::ConditionNotAllowed));
    }
    Ok(())
}

/// A service to record.
#[derive(Debug, Clone)]
pub struct NewService {
    pub component_id: Uuid,
    pub kind: ServiceKind,
    pub performed_at: OffsetDateTime,
    /// The consumable used (a catalog entry).
    pub product_id: Option<Uuid>,
    pub condition_before: Option<ChainCondition>,
    pub wet_before: bool,
    pub notes: Option<String>,
    /// Measurements taken at it, at the same time.
    pub measurements: Vec<NewMeasurement>,
}

/// Records that what a rule asks for was done at `at`, before the rule was
/// there. It counts from then.
pub(crate) async fn insert_for_rule(
    db: &mut PgConnection,
    rule_id: Uuid,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO service_event (component_id, performed_at, kind)
         SELECT component_id, $2, kind FROM service_rule WHERE id = $1",
    )
    .bind(rule_id)
    .bind(at)
    .execute(db)
    .await?;
    Ok(())
}

/// Records a service with its measurements, and tells the user if one shows
/// the part worn out.
pub async fn create(
    tx: &mut Transaction<'_, Postgres>,
    jobs: &riverqueue::Client,
    user_id: Uuid,
    new: NewService,
) -> Result<Service, ApiError> {
    let notes = fields::optional_text(new.notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?;
    let part = part_kind(&mut *tx, user_id, new.component_id)
        .await?
        .ok_or(ApiError::invalid("unknown_component"))?;
    new.kind.check_allowed(&part).map_err(ApiError::violation)?;
    check_product(&mut *tx, new.product_id).await?;
    check_condition(new.kind, new.condition_before, new.wet_before)?;
    let measurements = new
        .measurements
        .into_iter()
        .map(|m| m.check(part.r#type))
        .collect::<Result<Vec<_>, _>>()?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO service_event (component_id, performed_at, kind, product_id, notes,
                                    condition_before, wet_before)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(new.component_id)
    .bind(new.performed_at)
    .bind(new.kind)
    .bind(new.product_id)
    .bind(&notes)
    .bind(new.condition_before)
    .bind(new.wet_before)
    .fetch_one(&mut **tx)
    .await?;
    for m in &measurements {
        m.insert(&mut *tx, new.component_id, Some(id), new.performed_at)
            .await?;
    }
    let kinds: Vec<MeasurementKind> = measurements.iter().map(|m| m.kind).collect();
    wear_alerts::check(tx, jobs, user_id, new.component_id, &kinds).await?;
    load(tx, user_id, id, false).await
}

/// Writes the changed fields of `service`. What was measured at it moves to
/// its new time, unless it has been given a time of its own.
pub async fn update(db: &mut PgConnection, service: &mut Service) -> sqlx::Result<()> {
    let moved: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE measurement m SET measured_at = $2
         FROM service_event s
         WHERE s.id = $1 AND m.service_event_id = s.id AND m.measured_at = s.performed_at
         RETURNING m.id",
    )
    .bind(service.id)
    .bind(service.performed_at.0)
    .fetch_all(&mut *db)
    .await?;
    for m in &mut service.measurements {
        if moved.contains(&m.id) {
            m.measured_at = service.performed_at;
        }
    }
    sqlx::query(
        "UPDATE service_event SET kind = $2, performed_at = $3, product_id = $4, notes = $5,
                condition_before = $6, wet_before = $7
         WHERE id = $1",
    )
    .bind(service.id)
    .bind(service.kind)
    .bind(service.performed_at.0)
    .bind(service.product_id)
    .bind(&service.notes)
    .bind(service.condition_before)
    .bind(service.wet_before)
    .execute(db)
    .await?;
    Ok(())
}

/// Deletes a service of the user's components; `404` if there is none.
pub async fn delete(db: impl PgExecutor<'_>, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM service_event s USING component c
         WHERE s.id = $1 AND c.id = s.component_id AND c.user_id = $2",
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

/// The services of a component (only of `kind`, if given), newest first,
/// those after `after` (time and id), at most `limit`.
pub async fn history(
    db: &mut PgConnection,
    component_id: Uuid,
    kind: Option<ServiceKind>,
    after: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> Result<Vec<Service>, ApiError> {
    let rows: Vec<ServiceRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {SERVICE_COLUMNS} FROM service_event s
         WHERE s.component_id = $1
           AND ($2::text IS NULL OR s.kind = $2)
           AND ($3::timestamptz IS NULL OR (s.performed_at, s.id) < ($3, $4))
         ORDER BY s.performed_at DESC, s.id DESC
         LIMIT $5"
    )))
    .bind(component_id)
    .bind(kind)
    .bind(after.map(|(at, _)| at))
    .bind(after.map(|(_, id)| id))
    .bind(limit)
    .fetch_all(&mut *db)
    .await?;
    with_measurements(db, rows).await
}
