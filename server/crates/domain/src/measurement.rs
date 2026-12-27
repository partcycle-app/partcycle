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

    /// Our recommendation when to replace the part, for any maker's; `None`
    /// where there is no general value (tyres: judge by wear indicators and
    /// cuts). `chain_speeds` is the chain's speed count if known (from its
    /// catalog model).
    pub fn recommended_limit(self, chain_speeds: Option<i32>) -> Option<RecommendedLimit> {
        // The one maker that gives values for both.
        let shimano = |threshold| RecommendedLimit {
            threshold,
            source_url: "https://si.shimano.com/en/pdfs/um/8KZ0A/UM-8KZ0A-005-ENG.pdf",
            speeds: None,
        };
        // 0.5 % for 11-speed and more, 0.75 % for 10 and fewer; the stricter
        // value when the speeds are not known.
        let park_tool = |threshold, speeds| RecommendedLimit {
            threshold,
            source_url: "https://www.parktool.com/en-int/blog/repair-help/when-to-replace-a-chain-on-a-bicycle",
            speeds,
        };
        match self {
            Self::ChainElongation => Some(match chain_speeds {
                Some(..=10) => park_tool(0.75, Some(SpeedRange::UpTo10)),
                Some(_) => park_tool(0.5, Some(SpeedRange::From11)),
                None => park_tool(0.5, None),
            }),
            Self::PadThickness => Some(shimano(0.5)),
            Self::RotorThickness => Some(shimano(1.5)),
            Self::TreadDepth => None,
        }
    }

    /// Checks a limit the user sets: a plausible value, and not the one of a
    /// new chain.
    pub fn check_limit(self, value: f64) -> Result<f64, Violation> {
        self.check_value(value)
            .ok()
            .filter(|&v| v > 0.0)
            .ok_or(Violation::InvalidLimit)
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

/// Where a part's wear limit comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum LimitSource {
    /// The part's maker, for this model or all its parts of the kind.
    Manufacturer,
    /// Our recommendation.
    Partcycle,
    /// Set by the user.
    Own,
}

impl LimitSource {
    /// The source that counts: the one the user chose while it has a limit,
    /// else the manufacturer, else ours.
    pub fn active(chosen: Option<Self>, has_limit: impl Fn(Self) -> bool) -> Option<Self> {
        chosen
            .into_iter()
            .chain([Self::Manufacturer, Self::Partcycle])
            .find(|&source| has_limit(source))
    }
}

/// Our recommendation when to replace a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecommendedLimit {
    pub threshold: f64,
    /// What it is based on.
    pub source_url: &'static str,
    /// The chains it is for; `None` if the speeds don't matter or are not
    /// known.
    pub speeds: Option<SpeedRange>,
}

/// Chains by their speeds, as far as it matters for the wear limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub enum SpeedRange {
    #[serde(rename = "up_to_10")]
    UpTo10,
    #[serde(rename = "from_11")]
    From11,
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

    #[test]
    fn limits_of_the_user() {
        let k = MeasurementKind::ChainElongation;
        assert_eq!(k.check_limit(0.65), Ok(0.65));
        for value in [0.0, -0.5, 50.0, f64::NAN] {
            assert_eq!(k.check_limit(value), Err(Violation::InvalidLimit));
        }
    }

    #[test]
    fn active_limit() {
        use LimitSource::{Manufacturer, Own, Partcycle};
        let active = |chosen, offered: &[LimitSource]| {
            LimitSource::active(chosen, |source| offered.contains(&source))
        };
        assert_eq!(active(None, &[Partcycle, Manufacturer]), Some(Manufacturer));
        assert_eq!(active(None, &[Partcycle, Own]), Some(Partcycle));
        assert_eq!(active(Some(Own), &[Partcycle, Own]), Some(Own));
        // Chosen, but the part is another model by now.
        assert_eq!(active(Some(Manufacturer), &[Partcycle]), Some(Partcycle));
        assert_eq!(active(None, &[]), None);
    }
}
