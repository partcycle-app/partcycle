//! Kinds of maintenance and which part gets which.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    error::Violation,
    part::{ComponentType, PartKind, Subtype, serviceable},
    rule::Interval,
};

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

/// How a chain was when it was waxed again: what the wax before was like at
/// its end. Said by ear, not measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ChainCondition {
    /// It could have gone longer.
    StillSmooth,
    /// Just in time.
    GettingDry,
    /// Too late.
    Noisy,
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
            ComponentType::Bike => &[Clean, Check, Overhaul],
            ComponentType::Chain => &[Wax, Lube, Clean, Replace],
            ComponentType::Cassette | ComponentType::Rotor => &[Clean, Check, Replace],
            ComponentType::Tire => &[SealantRefresh, Check, Replace],
            ComponentType::Pads => &[PadCheck, Replace],
            ComponentType::Brake => &[BrakeBleed, Check, Overhaul, Replace],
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
        subtype: Option<Subtype>,
    ) -> &'static [Self] {
        if serviceable(component_type, subtype) {
            Self::allowed_on(component_type)
        } else {
            &[Self::Replace]
        }
    }

    /// Refuses a kind that does not fit the part.
    pub fn check_allowed(self, part: &PartKind) -> Result<(), Violation> {
        if Self::allowed_on_part(part.r#type, part.subtype).contains(&self) {
            Ok(())
        } else {
            Err(Violation::KindNotAllowed)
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
