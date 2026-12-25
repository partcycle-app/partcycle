//! Parts a measurement shows worn out (see [`crate::components::wear`]). Only what
//! happened; each channel shapes its own text from it.

use domain::measurement::{MeasurementKind, MeasurementUnit};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One or more parts of a user that reached their wear limit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PartWorn {
    pub items: Vec<WornItem>,
}

/// One worn part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct WornItem {
    pub component_id: Uuid,
    pub component: String,
    /// The bike the part hangs on, if any.
    pub bike: Option<String>,
    /// What was measured.
    pub measurement: MeasurementKind,
    /// The measured value, in `unit`.
    pub value: f64,
    /// The wear limit it reached, in `unit`.
    pub limit: f64,
    pub unit: MeasurementUnit,
}

// Values come from validated measurements, never NaN.
impl Eq for PartWorn {}
