//! Maintenance records (services) and measurements of components.
//!
//! A service is maintenance done on a component at a point in time, e.g.
//! waxing a chain. Service rules count from the latest service of their kind
//! (see [`crate::service_rules`]). A measurement is a measured wear value,
//! e.g. chain elongation; one taken while servicing can be recorded with the
//! service in the same request.

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, PgConnection};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    components::ComponentType,
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::{self, MAX_NOTES_LEN, Timestamp, nullable},
    pagination::{Page, PageParams, parse_time_id, time_id_key},
    service_rules::Interval,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_service))
        .routes(routes!(get_service, update_service, delete_service))
        .routes(routes!(list_component_services))
        .routes(routes!(create_measurement))
        .routes(routes!(
            get_measurement,
            update_measurement,
            delete_measurement
        ))
        .routes(routes!(list_component_measurements))
}

/// Longest measuring tool key.
const MAX_KEY_LEN: usize = 50;

/// A tool key: lowercase snake case such as `checker_tool`.
pub(crate) fn key(raw: &str, code: &'static str) -> Result<String, ApiError> {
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

/// What was done in a service, and what a service rule waits for. A fixed
/// vocabulary, so a service always resets the rules it should; table
/// `service_kind` holds the same keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ServiceKind {
    /// Waxing a chain (hot or drip wax).
    Wax,
    /// Oiling a chain.
    Lube,
    Clean,
    /// Topping up or replacing tubeless sealant.
    SealantRefresh,
    /// Bleeding hydraulic brakes.
    BrakeBleed,
    /// Looking at the brake pads, with a `pad_thickness` measurement where
    /// measured.
    PadCheck,
    /// Any other inspection.
    Check,
    /// Replacing the part.
    Replace,
    /// Checking spoke tension and truing a wheel.
    Truing,
    /// Servicing a wheel's hub (bearings, seals, grease).
    HubService,
    /// Servicing a freehub body (pawls or ratchets, grease).
    FreehubService,
    /// A full service, e.g. of the whole bike.
    Overhaul,
    /// Fork lower legs off: seals and foam rings cleaned, bath oil changed
    /// (makers' "lower leg service").
    LowerLegService,
    /// Rear shock air can off: seals cleaned and greased.
    AirCanService,
    /// Full service of a fork or shock: damper and spring rebuilt, damper
    /// oil changed.
    DamperService,
}

impl ServiceKind {
    pub const ALL: [Self; 15] = [
        Self::Wax,
        Self::Lube,
        Self::Clean,
        Self::SealantRefresh,
        Self::BrakeBleed,
        Self::PadCheck,
        Self::Check,
        Self::Replace,
        Self::Truing,
        Self::HubService,
        Self::FreehubService,
        Self::Overhaul,
        Self::LowerLegService,
        Self::AirCanService,
        Self::DamperService,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wax => "wax",
            Self::Lube => "lube",
            Self::Clean => "clean",
            Self::SealantRefresh => "sealant_refresh",
            Self::BrakeBleed => "brake_bleed",
            Self::PadCheck => "pad_check",
            Self::Check => "check",
            Self::Replace => "replace",
            Self::Truing => "truing",
            Self::HubService => "hub_service",
            Self::FreehubService => "freehub_service",
            Self::Overhaul => "overhaul",
            Self::LowerLegService => "lower_leg_service",
            Self::AirCanService => "air_can_service",
            Self::DamperService => "damper_service",
        }
    }

    /// Whether the kind looks at wear (an inspection or a replacement), so
    /// a measurement can stand in for it.
    pub fn inspects_wear(self) -> bool {
        matches!(self, Self::Replace | Self::Check | Self::PadCheck)
    }

    /// The service kinds that fit a component type, most common first.
    /// Services and rules of other kinds are refused (`422
    /// kind_not_allowed`), so a rotor is never waxed. `replace` fits every
    /// part, not the bike itself.
    pub fn allowed_on(component_type: ComponentType) -> &'static [Self] {
        use ServiceKind::{
            AirCanService, BrakeBleed, Check, Clean, DamperService, FreehubService, HubService,
            LowerLegService, Lube, Overhaul, PadCheck, Replace, SealantRefresh, Truing, Wax,
        };
        match component_type {
            ComponentType::Bike => &[Clean, BrakeBleed, Check, Overhaul],
            ComponentType::Chain => &[Wax, Lube, Clean, Replace],
            ComponentType::Cassette | ComponentType::Rotor => &[Clean, Check, Replace],
            ComponentType::Tire => &[SealantRefresh, Check, Replace],
            ComponentType::Pads => &[PadCheck, Replace],
            ComponentType::FrontWheel | ComponentType::RearWheel => {
                &[Truing, HubService, Check, Replace]
            }
            ComponentType::Freehub => &[FreehubService, Clean, Replace],
            ComponentType::Bearing | ComponentType::BottomBracket | ComponentType::Headset => {
                &[Check, Overhaul, Replace]
            }
            ComponentType::Fork => &[LowerLegService, DamperService, Check, Replace],
            ComponentType::RearShock => &[AirCanService, DamperService, Check, Replace],
        }
    }

    /// The service kinds that fit a part of this type and subtype. A part
    /// that is not [serviceable] can only be replaced.
    pub fn allowed_on_part(
        component_type: ComponentType,
        subtype: Option<&str>,
    ) -> &'static [Self] {
        if serviceable(component_type, subtype) {
            Self::allowed_on(component_type)
        } else {
            &[Self::Replace]
        }
    }

    /// Refuses a kind that does not fit the part.
    pub(crate) fn check_allowed(self, part: &PartKind) -> Result<(), ApiError> {
        if Self::allowed_on_part(part.r#type, part.subtype.as_deref()).contains(&self) {
            Ok(())
        } else {
            Err(ApiError::invalid("kind_not_allowed"))
        }
    }

    /// The units a rule of this kind may count in and is pushed back in,
    /// the main one first: distance for wear from riding, calendar days
    /// where time alone ages it (sealant dries, brake fluid takes up
    /// water), moving time for suspension (makers give ride hours, plus
    /// "or yearly", so days are allowed too). Wheel work counts km but may
    /// follow a maker's time interval instead. A rule needs an interval in
    /// one of these units.
    pub fn push_back_units(self) -> &'static [Interval] {
        match self {
            Self::SealantRefresh | Self::BrakeBleed => &[Interval::Days],
            Self::Truing | Self::HubService | Self::FreehubService => {
                &[Interval::Distance, Interval::Days]
            }
            Self::LowerLegService | Self::AirCanService | Self::DamperService => {
                &[Interval::MovingTime, Interval::Days]
            }
            Self::Wax
            | Self::Lube
            | Self::Clean
            | Self::PadCheck
            | Self::Check
            | Self::Replace
            | Self::Overhaul => &[Interval::Distance],
        }
    }
}

/// A component's type and subtype, which decide the service kinds and
/// rules that fit it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PartKind {
    pub r#type: ComponentType,
    pub subtype: Option<String>,
}

impl PartKind {
    /// See [`serviceable`].
    pub fn serviceable(&self) -> bool {
        serviceable(self.r#type, self.subtype.as_deref())
    }
}

/// Whether parts of this type and subtype get maintenance: service rules,
/// rule templates, services other than `replace`, and a marker on the bike
/// drawing. Derived from type and subtype, never stored, so it cannot
/// disagree with them. A rigid fork is tracked (distance, swaps, history)
/// but has nothing to service.
pub fn serviceable(component_type: ComponentType, subtype: Option<&str>) -> bool {
    !matches!(
        (component_type, subtype),
        (ComponentType::Fork, Some("rigid"))
    )
}

/// What is measured. Each kind belongs to one component type and has a
/// fixed unit. Table `measurement_kind` holds the same keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum MeasurementKind {
    /// Chain elongation in percent, from a checker or by comparing with a
    /// new chain over the full length. Chains only.
    ChainElongation,
    /// Remaining tread depth of a tyre in millimetres.
    TreadDepth,
    /// Brake pad friction material in millimetres, without the backing
    /// plate (pad with plate minus plate alone), since plates differ.
    PadThickness,
    /// Brake rotor thickness in millimetres.
    RotorThickness,
}

impl MeasurementKind {
    pub const ALL: [Self; 4] = [
        Self::ChainElongation,
        Self::TreadDepth,
        Self::PadThickness,
        Self::RotorThickness,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ChainElongation => "chain_elongation",
            Self::TreadDepth => "tread_depth",
            Self::PadThickness => "pad_thickness",
            Self::RotorThickness => "rotor_thickness",
        }
    }

    pub fn unit(self) -> MeasurementUnit {
        match self {
            Self::ChainElongation => MeasurementUnit::Percent,
            Self::TreadDepth | Self::PadThickness | Self::RotorThickness => MeasurementUnit::Mm,
        }
    }

    /// The component type it is measured on.
    pub fn component_type(self) -> ComponentType {
        match self {
            Self::ChainElongation => ComponentType::Chain,
            Self::TreadDepth => ComponentType::Tire,
            Self::PadThickness => ComponentType::Pads,
            Self::RotorThickness => ComponentType::Rotor,
        }
    }

    /// The value at which the part is worn out and should be replaced,
    /// from maker guidance; `None` where makers give none (tyres: judge by
    /// wear indicators and cuts). `chain_speeds` is the chain's speed count
    /// if known (from its catalog model). Users can set their own per
    /// component.
    pub fn default_limit(self, chain_speeds: Option<i32>) -> Option<f64> {
        match self {
            // Park Tool: 0.5 % for 11-speed and more, 0.75 % for 10 and
            // fewer; the stricter value when the speeds are not known.
            Self::ChainElongation => match chain_speeds {
                Some(speeds) if speeds <= 10 => Some(0.75),
                _ => Some(0.5),
            },
            // Shimano: 0.5 mm of pad material.
            Self::PadThickness => Some(0.5),
            Self::TreadDepth => None,
            // Shimano: replace at 1.5 mm.
            Self::RotorThickness => Some(1.5),
        }
    }

    /// Whether `value` is at or past `limit`: elongation grows with wear,
    /// thicknesses shrink.
    pub fn worn(self, value: f64, limit: f64) -> bool {
        match self {
            Self::ChainElongation => value >= limit,
            Self::TreadDepth | Self::PadThickness | Self::RotorThickness => value <= limit,
        }
    }

    /// Whether wear shows to the eye well enough to push a check back
    /// without measuring: pad material, by a pad check every few hundred
    /// km. Chain elongation and rotor thickness need a tool, and tyre tread
    /// is settled by measuring it against a limit, not by pushing back.
    pub fn visible(self) -> bool {
        matches!(self, Self::PadThickness)
    }

    /// Whether clients offer to record it on its own; pad thickness is
    /// taken at a pad check.
    pub fn measured_alone(self) -> bool {
        !matches!(self, Self::PadThickness)
    }

    /// Largest plausible value, to catch typos such as a missing comma.
    fn max(self) -> f64 {
        match self {
            Self::ChainElongation => 5.0,
            Self::TreadDepth => 30.0,
            Self::PadThickness => 20.0,
            Self::RotorThickness => 10.0,
        }
    }

    fn check_value(self, value: f64) -> Result<f64, ApiError> {
        if value.is_finite() && (0.0..=self.max()).contains(&value) {
            Ok(value)
        } else {
            Err(ApiError::invalid("invalid_value"))
        }
    }
}

/// The unit of a measurement kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementUnit {
    Percent,
    /// Millimetres.
    Mm,
}

impl MeasurementUnit {
    /// The symbol after a value, e.g. `%`.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Percent => "%",
            Self::Mm => "mm",
        }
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
    pub notes: Option<String>,
    pub created_at: Timestamp,
    /// Measurements taken at this service.
    pub measurements: Vec<Measurement>,
}

const SERVICE_COLUMNS: &str =
    "s.id, s.component_id, s.kind, s.performed_at, s.product_id, s.notes, s.created_at";

#[derive(sqlx::FromRow)]
struct ServiceRow {
    id: Uuid,
    component_id: Uuid,
    kind: ServiceKind,
    performed_at: OffsetDateTime,
    product_id: Option<Uuid>,
    notes: Option<String>,
    created_at: OffsetDateTime,
}

/// Adds the measurements to services, in one query.
async fn with_measurements(
    db: &mut PgConnection,
    rows: Vec<ServiceRow>,
) -> Result<Vec<Service>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let measurements: Vec<MeasurementRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {MEASUREMENT_COLUMNS} FROM measurement m
         WHERE m.service_event_id = ANY ($1)
         ORDER BY m.kind, m.measured_at, m.id"
    )))
    .bind(&ids)
    .fetch_all(&mut *db)
    .await?;
    let mut services: Vec<Service> = rows
        .into_iter()
        .map(|r| Service {
            id: r.id,
            component_id: r.component_id,
            kind: r.kind,
            performed_at: r.performed_at.into(),
            product_id: r.product_id,
            notes: r.notes,
            created_at: r.created_at.into(),
            measurements: Vec::new(),
        })
        .collect();
    for m in measurements {
        let Some(service) = services
            .iter_mut()
            .find(|s| Some(s.id) == m.service_event_id)
        else {
            continue;
        };
        service.measurements.push(m.into_measurement());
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

/// Measurements by id, in the order of `ids`; ids that do not exist are
/// left out. The caller checks ownership.
pub(crate) async fn load_measurements(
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

/// Loads a service of the user's components; `lock` locks its row.
async fn load_service(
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

/// The type of a component of the user; `None` if there is no such component.
async fn component_type(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<ComponentType>, ApiError> {
    Ok(part_kind(db, user_id, id).await?.map(|p| p.r#type))
}

/// Type and subtype of a bike or component of the user.
pub(crate) async fn part_kind(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<PartKind>, ApiError> {
    Ok(
        sqlx::query_as("SELECT type, subtype FROM component WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .fetch_optional(db)
            .await?,
    )
}

/// Checks that a product is a consumable from the catalog (wax, sealant ...).
async fn check_product(db: &mut PgConnection, product: Option<Uuid>) -> Result<(), ApiError> {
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

/// A validated measurement, ready to be written.
struct NewMeasurementValues {
    kind: MeasurementKind,
    value: f64,
    tool: Option<String>,
    notes: Option<String>,
}

impl NewMeasurementValues {
    fn validate(
        kind: MeasurementKind,
        value: f64,
        tool: Option<&str>,
        notes: Option<&str>,
        component_type: ComponentType,
    ) -> Result<Self, ApiError> {
        if kind.component_type() != component_type {
            return Err(ApiError::invalid("measurement_kind_mismatch"));
        }
        Ok(Self {
            kind,
            value: kind.check_value(value)?,
            tool: tool.map(|t| key(t, "invalid_tool")).transpose()?,
            notes: fields::optional_text(notes, MAX_NOTES_LEN, "invalid_notes")?,
        })
    }

    async fn insert(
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
        .bind(self.kind.as_str())
        .bind(self.value)
        .bind(&self.tool)
        .bind(&self.notes)
        .fetch_one(db)
        .await?)
    }
}

/// A measurement taken at the service, at the service's time.
#[derive(Debug, Deserialize, ToSchema)]
struct ServiceMeasurement {
    kind: MeasurementKind,
    #[schema(example = 0.35)]
    value: f64,
    #[serde(default)]
    #[schema(example = "reference_chain")]
    tool: Option<String>,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateService {
    /// The bike or component that was serviced.
    component_id: Uuid,
    kind: ServiceKind,
    performed_at: Timestamp,
    /// A consumable from the catalog, e.g. the wax used.
    #[serde(default)]
    product_id: Option<Uuid>,
    #[serde(default)]
    notes: Option<String>,
    /// Measurements taken at the same time, e.g. chain elongation.
    #[serde(default)]
    measurements: Vec<ServiceMeasurement>,
}

/// Record a service, optionally with measurements.
///
/// Service rules of the same kind on the component count from the latest
/// service, so recording one resets them.
#[utoipa::path(
    post,
    path = "/services",
    tag = "services",
    request_body = CreateService,
    responses(
        (status = 201, description = "Recorded", body = Service),
        (status = 422, description = "Validation failed, e.g. `unknown_component`, `kind_not_allowed` (see `service_kinds` of the component types), `unknown_product`, `product_not_consumable`, `measurement_kind_mismatch`, `invalid_value`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_service(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateService>,
) -> Result<(StatusCode, Json<Service>), ApiError> {
    let kind = req.kind;
    let notes = fields::optional_text(req.notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?;
    let mut tx = state.db.begin().await?;
    let part = part_kind(&mut tx, auth.user_id, req.component_id)
        .await?
        .ok_or(ApiError::invalid("unknown_component"))?;
    kind.check_allowed(&part)?;
    check_product(&mut tx, req.product_id).await?;
    let measurements = req
        .measurements
        .iter()
        .map(|m| {
            NewMeasurementValues::validate(
                m.kind,
                m.value,
                m.tool.as_deref(),
                m.notes.as_deref(),
                part.r#type,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO service_event (component_id, performed_at, kind, product_id, notes)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(req.component_id)
    .bind(req.performed_at.0)
    .bind(kind)
    .bind(req.product_id)
    .bind(&notes)
    .fetch_one(&mut *tx)
    .await?;
    for m in &measurements {
        m.insert(&mut tx, req.component_id, Some(id), req.performed_at.0)
            .await?;
    }
    let kinds: Vec<MeasurementKind> = measurements.iter().map(|m| m.kind).collect();
    crate::wear::check(&mut tx, &state.jobs, auth.user_id, req.component_id, &kinds).await?;
    let service = load_service(&mut tx, auth.user_id, id, false).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(service)))
}

/// Get a service with the measurements taken at it.
#[utoipa::path(
    get,
    path = "/services/{id}",
    tag = "services",
    params(("id" = Uuid, Path, description = "Service id")),
    responses(
        (status = 200, description = "The service", body = Service),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_service(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<Service>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(load_service(&mut db, auth.user_id, id, false).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateService {
    kind: Option<ServiceKind>,
    /// Measurements taken at the service keep their own time.
    performed_at: Option<Timestamp>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Uuid>)]
    product_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    notes: Option<Option<String>>,
}

/// Correct a service (JSON merge patch).
#[utoipa::path(
    patch,
    path = "/services/{id}",
    tag = "services",
    params(("id" = Uuid, Path, description = "Service id")),
    request_body = UpdateService,
    responses(
        (status = 200, description = "Updated", body = Service),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `unknown_product`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_service(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateService>,
) -> Result<Json<Service>, ApiError> {
    let mut tx = state.db.begin().await?;
    let mut service = load_service(&mut tx, auth.user_id, id, true).await?;
    if let Some(kind) = req.kind {
        let part = part_kind(&mut tx, auth.user_id, service.component_id)
            .await?
            .ok_or_else(ApiError::not_found)?;
        kind.check_allowed(&part)?;
        service.kind = kind;
    }
    if let Some(at) = req.performed_at {
        service.performed_at = at;
    }
    if let Some(product) = req.product_id {
        check_product(&mut tx, product).await?;
        service.product_id = product;
    }
    if let Some(notes) = req.notes {
        service.notes = fields::optional_text(notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?;
    }
    sqlx::query(
        "UPDATE service_event SET kind = $2, performed_at = $3, product_id = $4, notes = $5
         WHERE id = $1",
    )
    .bind(id)
    .bind(service.kind)
    .bind(service.performed_at.0)
    .bind(service.product_id)
    .bind(&service.notes)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(service))
}

/// Delete a service.
///
/// Measurements taken at it stay, without the link.
#[utoipa::path(
    delete,
    path = "/services/{id}",
    tag = "services",
    params(("id" = Uuid, Path, description = "Service id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_service(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM service_event s USING component c
         WHERE s.id = $1 AND c.id = s.component_id AND c.user_id = $2",
    )
    .bind(id)
    .bind(auth.user_id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ServiceFilter {
    /// Only services of this kind, e.g. `wax`.
    kind: Option<ServiceKind>,
}

/// Checks that the component belongs to the user (`404` otherwise).
async fn owned(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    match component_type(db, user_id, id).await? {
        Some(_) => Ok(()),
        None => Err(ApiError::not_found()),
    }
}

/// Service history of a component.
#[utoipa::path(
    get,
    path = "/components/{id}/services",
    tag = "services",
    params(("id" = Uuid, Path, description = "Bike or component id"), ServiceFilter, PageParams),
    responses(
        (status = 200, description = "Services, newest first", body = Page<Service>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_component_services(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    QueryParams(filter): QueryParams<ServiceFilter>,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Service>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_time_id(&page)?;
    let mut db = state.db.acquire().await?;
    owned(&mut db, auth.user_id, id).await?;
    let rows: Vec<ServiceRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {SERVICE_COLUMNS} FROM service_event s
         WHERE s.component_id = $1
           AND ($2::text IS NULL OR s.kind = $2)
           AND ($3::timestamptz IS NULL OR (s.performed_at, s.id) < ($3, $4))
         ORDER BY s.performed_at DESC, s.id DESC
         LIMIT $5"
    )))
    .bind(id)
    .bind(filter.kind)
    .bind(after.map(|(at, _)| at))
    .bind(after.map(|(_, id)| id))
    .bind(i64::from(limit) + 1)
    .fetch_all(&mut *db)
    .await?;
    let services = with_measurements(&mut db, rows).await?;
    Ok(Json(Page::new(services, limit, |s| {
        time_id_key(s.performed_at.0, s.id)
    })))
}

/// Loads a measurement of the user's components, with `lock` locking it.
async fn load_measurement(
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

#[derive(Debug, Deserialize, ToSchema)]
struct CreateMeasurement {
    component_id: Uuid,
    kind: MeasurementKind,
    /// In the kind's unit: percent for chain elongation, else millimetres.
    #[schema(example = 0.35)]
    value: f64,
    measured_at: Timestamp,
    /// How it was measured, lowercase snake case, e.g. `checker_tool`,
    /// `reference_chain` or `caliper`.
    #[serde(default)]
    #[schema(example = "checker_tool")]
    tool: Option<String>,
    #[serde(default)]
    notes: Option<String>,
}

/// Record a measurement without a service.
#[utoipa::path(
    post,
    path = "/measurements",
    tag = "measurements",
    request_body = CreateMeasurement,
    responses(
        (status = 201, description = "Recorded", body = Measurement),
        (status = 422, description = "Validation failed, e.g. `unknown_component`, `measurement_kind_mismatch`, `invalid_value`, `invalid_tool`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_measurement(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateMeasurement>,
) -> Result<(StatusCode, Json<Measurement>), ApiError> {
    let mut tx = state.db.begin().await?;
    let r#type = component_type(&mut tx, auth.user_id, req.component_id)
        .await?
        .ok_or(ApiError::invalid("unknown_component"))?;
    let values = NewMeasurementValues::validate(
        req.kind,
        req.value,
        req.tool.as_deref(),
        req.notes.as_deref(),
        r#type,
    )?;
    let id = values
        .insert(&mut tx, req.component_id, None, req.measured_at.0)
        .await?;
    crate::wear::check(
        &mut tx,
        &state.jobs,
        auth.user_id,
        req.component_id,
        &[values.kind],
    )
    .await?;
    let measurement = load_measurement(&mut tx, auth.user_id, id, true).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(measurement)))
}

/// Get a measurement.
#[utoipa::path(
    get,
    path = "/measurements/{id}",
    tag = "measurements",
    params(("id" = Uuid, Path, description = "Measurement id")),
    responses(
        (status = 200, description = "The measurement", body = Measurement),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_measurement(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<Measurement>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(
        load_measurement(&mut db, auth.user_id, id, false).await?,
    ))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateMeasurement {
    #[schema(example = 0.4)]
    value: Option<f64>,
    measured_at: Option<Timestamp>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    tool: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    notes: Option<Option<String>>,
}

/// Correct a measurement (JSON merge patch). The kind cannot change.
#[utoipa::path(
    patch,
    path = "/measurements/{id}",
    tag = "measurements",
    params(("id" = Uuid, Path, description = "Measurement id")),
    request_body = UpdateMeasurement,
    responses(
        (status = 200, description = "Updated", body = Measurement),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_value`, `invalid_tool` or `invalid_notes`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_measurement(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateMeasurement>,
) -> Result<Json<Measurement>, ApiError> {
    let mut tx = state.db.begin().await?;
    let mut m = load_measurement(&mut tx, auth.user_id, id, true).await?;
    if let Some(value) = req.value {
        m.value = m.kind.check_value(value)?;
    }
    if let Some(at) = req.measured_at {
        m.measured_at = at;
    }
    if let Some(tool) = req.tool {
        m.tool = tool.map(|t| key(&t, "invalid_tool")).transpose()?;
    }
    if let Some(notes) = req.notes {
        m.notes = fields::optional_text(notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?;
    }
    sqlx::query(
        "UPDATE measurement
         SET value = round($2::float8::numeric, 3), measured_at = $3, tool = $4, notes = $5
         WHERE id = $1",
    )
    .bind(id)
    .bind(m.value)
    .bind(m.measured_at.0)
    .bind(&m.tool)
    .bind(&m.notes)
    .execute(&mut *tx)
    .await?;
    let m = load_measurement(&mut tx, auth.user_id, id, true).await?;
    tx.commit().await?;
    Ok(Json(m))
}

/// Delete a measurement.
#[utoipa::path(
    delete,
    path = "/measurements/{id}",
    tag = "measurements",
    params(("id" = Uuid, Path, description = "Measurement id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_measurement(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM measurement m USING component c
         WHERE m.id = $1 AND c.id = m.component_id AND c.user_id = $2",
    )
    .bind(id)
    .bind(auth.user_id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct MeasurementFilter {
    /// Only measurements of this kind.
    #[param(inline)]
    kind: Option<MeasurementKind>,
}

/// Measurements of a component.
#[utoipa::path(
    get,
    path = "/components/{id}/measurements",
    tag = "measurements",
    params(("id" = Uuid, Path, description = "Component id"), MeasurementFilter, PageParams),
    responses(
        (status = 200, description = "Measurements, newest first", body = Page<Measurement>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_component_measurements(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    QueryParams(filter): QueryParams<MeasurementFilter>,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Measurement>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_time_id(&page)?;
    let mut db = state.db.acquire().await?;
    owned(&mut db, auth.user_id, id).await?;
    let rows: Vec<MeasurementRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {MEASUREMENT_COLUMNS} FROM measurement m
         WHERE m.component_id = $1
           AND ($2::text IS NULL OR m.kind = $2)
           AND ($3::timestamptz IS NULL OR (m.measured_at, m.id) < ($3, $4))
         ORDER BY m.measured_at DESC, m.id DESC
         LIMIT $5"
    )))
    .bind(id)
    .bind(filter.kind.map(MeasurementKind::as_str))
    .bind(after.map(|(at, _)| at))
    .bind(after.map(|(_, id)| id))
    .bind(i64::from(limit) + 1)
    .fetch_all(&mut *db)
    .await?;
    let measurements = rows
        .into_iter()
        .map(MeasurementRow::into_measurement)
        .collect::<Vec<_>>();
    Ok(Json(Page::new(measurements, limit, |m| {
        time_id_key(m.measured_at.0, m.id)
    })))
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

    #[test]
    fn measurement_values() {
        let k = MeasurementKind::ChainElongation;
        assert_eq!(k.check_value(0.5).unwrap(), 0.5);
        assert!(k.check_value(-0.1).is_err());
        assert!(k.check_value(50.0).is_err());
        assert!(k.check_value(f64::NAN).is_err());
        for k in MeasurementKind::ALL {
            // serde and sqlx derive their names; they must agree with as_str.
            assert_eq!(
                serde_json::to_value(k).unwrap(),
                serde_json::Value::from(k.as_str())
            );
        }
    }
}
