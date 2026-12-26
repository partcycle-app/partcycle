//! Measured wear: what is measured, in which unit, and when a part is worn.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{error::Violation, part::ComponentType};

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

    /// The value at which the part is worn out and should be replaced, unless
    /// the maker of its catalog model gives another one (SRAM: 0.8 %);
    /// from general guidance; `None` where makers give none (tyres: judge by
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

    /// Largest plausible value, to catch typos such as a missing comma.
    fn max(self) -> f64 {
        match self {
            Self::ChainElongation => 5.0,
            Self::TreadDepth => 30.0,
            Self::PadThickness => 20.0,
            Self::RotorThickness => 10.0,
        }
    }

    pub fn check_value(self, value: f64) -> Result<f64, Violation> {
        if value.is_finite() && (0.0..=self.max()).contains(&value) {
            Ok(value)
        } else {
            Err(Violation::InvalidValue)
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

/// Which way a measured value moves as the part wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum WearDirection {
    /// Chain elongation: new is 0, worn at or above the limit.
    Grows,
    /// Tread, pad and rotor thickness: worn at or below the limit.
    Shrinks,
}

#[cfg(test)]
mod tests {
    use super::*;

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
