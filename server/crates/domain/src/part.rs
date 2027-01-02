//! What parts and bikes are: the fixed vocabularies of types and standards.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// What a component is. A fixed vocabulary, since code decides by it
/// (service kinds, measurements, serviceable); table `component_type`
/// holds the same keys for foreign keys and the data that stays data
/// (counted activity types, slots), and a test compares the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ComponentType {
    /// A whole bike, the root of a part tree. Created via `/v1/bikes`.
    Bike,
    Chain,
    Cassette,
    Tire,
    /// Brake rotor.
    Rotor,
    /// Brake pads (one pair).
    Pads,
    /// Front or rear brake: caliper, hose and lever, without pads and rotor.
    Brake,
    FrontWheel,
    RearWheel,
    /// Freehub body.
    Freehub,
    /// A single cartridge or cup-and-cone bearing, e.g. in a hub.
    Bearing,
    BottomBracket,
    Headset,
    /// Suspension or rigid fork.
    Fork,
    RearShock,
}

impl ComponentType {
    pub const ALL: [Self; 15] = [
        Self::Bike,
        Self::Chain,
        Self::Cassette,
        Self::Tire,
        Self::Rotor,
        Self::Pads,
        Self::Brake,
        Self::FrontWheel,
        Self::RearWheel,
        Self::Freehub,
        Self::Bearing,
        Self::BottomBracket,
        Self::Headset,
        Self::Fork,
        Self::RearShock,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bike => "bike",
            Self::Chain => "chain",
            Self::Cassette => "cassette",
            Self::Tire => "tire",
            Self::Rotor => "rotor",
            Self::Pads => "pads",
            Self::Brake => "brake",
            Self::FrontWheel => "front_wheel",
            Self::RearWheel => "rear_wheel",
            Self::Freehub => "freehub",
            Self::Bearing => "bearing",
            Self::BottomBracket => "bottom_bracket",
            Self::Headset => "headset",
            Self::Fork => "fork",
            Self::RearShock => "rear_shock",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }
}

/// The finer kind within a part's or consumable's type. A fixed vocabulary
/// like [`ComponentType`]; table `catalog_subtype` holds the same keys with
/// the types each one belongs to, and a test compares the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Subtype {
    // Bearings
    Cartridge,
    AngularContact,
    CupAndCone,
    // Tires
    Tubeless,
    Clincher,
    Tubular,
    // Brake pads
    Organic,
    Sintered,
    SemiMetallic,
    // Rotors
    OnePiece,
    TwoPiece,
    // Freehubs
    Pawl,
    Ratchet,
    // Bottom brackets
    Threaded,
    PressFit,
    // Lubricants
    HotWax,
    DripWax,
    Dry,
    Wet,
    // Forks and rear shocks
    Air,
    Coil,
    /// A fork without suspension.
    Rigid,
}

impl Subtype {
    pub const ALL: [Self; 22] = [
        Self::Cartridge,
        Self::AngularContact,
        Self::CupAndCone,
        Self::Tubeless,
        Self::Clincher,
        Self::Tubular,
        Self::Organic,
        Self::Sintered,
        Self::SemiMetallic,
        Self::OnePiece,
        Self::TwoPiece,
        Self::Pawl,
        Self::Ratchet,
        Self::Threaded,
        Self::PressFit,
        Self::HotWax,
        Self::DripWax,
        Self::Dry,
        Self::Wet,
        Self::Air,
        Self::Coil,
        Self::Rigid,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cartridge => "cartridge",
            Self::AngularContact => "angular_contact",
            Self::CupAndCone => "cup_and_cone",
            Self::Tubeless => "tubeless",
            Self::Clincher => "clincher",
            Self::Tubular => "tubular",
            Self::Organic => "organic",
            Self::Sintered => "sintered",
            Self::SemiMetallic => "semi_metallic",
            Self::OnePiece => "one_piece",
            Self::TwoPiece => "two_piece",
            Self::Pawl => "pawl",
            Self::Ratchet => "ratchet",
            Self::Threaded => "threaded",
            Self::PressFit => "press_fit",
            Self::HotWax => "hot_wax",
            Self::DripWax => "drip_wax",
            Self::Dry => "dry",
            Self::Wet => "wet",
            Self::Air => "air",
            Self::Coil => "coil",
            Self::Rigid => "rigid",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }
}

/// What kind of bike it is; clients draw the matching outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum BikeType {
    Road,
    Gravel,
    /// Mountain bike with front suspension only.
    Hardtail,
    /// Mountain bike with front and rear suspension.
    FullSuspension,
}

impl BikeType {
    pub const ALL: [Self; 4] = [
        Self::Road,
        Self::Gravel,
        Self::Hardtail,
        Self::FullSuspension,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Road => "road",
            Self::Gravel => "gravel",
            Self::Hardtail => "hardtail",
            Self::FullSuspension => "full_suspension",
        }
    }
}

/// The riding a catalog entry is made for, as its maker sorts it. Coarser
/// than [`BikeType`]: a mountain bike tire fits both kinds of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum CatalogCategory {
    Road,
    Gravel,
    Mtb,
}

/// A component's type and subtype, which decide the service kinds and
/// rules that fit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct PartKind {
    pub r#type: ComponentType,
    pub subtype: Option<Subtype>,
}

impl PartKind {
    /// See [`serviceable`].
    pub fn serviceable(&self) -> bool {
        serviceable(self.r#type, self.subtype)
    }
}

/// Whether parts of this type and subtype get maintenance: service rules,
/// rule templates, services other than `replace`, and a marker on the bike
/// drawing. Derived from type and subtype, never stored, so it cannot
/// disagree with them. A rigid fork is tracked (distance, swaps, history)
/// but has nothing to service.
pub fn serviceable(component_type: ComponentType, subtype: Option<Subtype>) -> bool {
    !matches!(
        (component_type, subtype),
        (ComponentType::Fork, Some(Subtype::Rigid))
    )
}

/// A kind of interface between parts. Fixed in code: the compatibility
/// check will match on it. The standards of each kind are data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum InterfaceKind {
    /// ISO radial bearing designation, e.g. `6902`.
    BearingSize,
    /// Hub axle standard, e.g. `12x142` or `qr_9x100`.
    Axle,
    /// ETRTO bead seat diameter, e.g. `622`.
    WheelSize,
    /// Freehub body the cassette fits, e.g. `xd`.
    FreehubBody,
    /// Number of sprockets the chain and cassette are made for.
    ChainSpeed,
    /// How the rotor mounts to the hub: `six_bolt` or `center_lock`.
    RotorMount,
    /// Rotor diameter in mm.
    RotorSize,
    /// Bottom bracket shell, e.g. `bsa` or `bb86`.
    BbShell,
    /// Upper headset cup by SHIS, e.g. `zs44_28.6`.
    HeadsetUpper,
    /// Lower headset cup by SHIS, e.g. `zs56_40`.
    HeadsetLower,
}

impl InterfaceKind {
    pub const ALL: [Self; 10] = [
        Self::BearingSize,
        Self::Axle,
        Self::WheelSize,
        Self::FreehubBody,
        Self::ChainSpeed,
        Self::RotorMount,
        Self::RotorSize,
        Self::BbShell,
        Self::HeadsetUpper,
        Self::HeadsetLower,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::BearingSize => "bearing_size",
            Self::Axle => "axle",
            Self::WheelSize => "wheel_size",
            Self::FreehubBody => "freehub_body",
            Self::ChainSpeed => "chain_speed",
            Self::RotorMount => "rotor_mount",
            Self::RotorSize => "rotor_size",
            Self::BbShell => "bb_shell",
            Self::HeadsetUpper => "headset_upper",
            Self::HeadsetLower => "headset_lower",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_types_round_trip() {
        for t in ComponentType::ALL {
            assert_eq!(ComponentType::parse(t.as_str()), Some(t));
            // serde and sqlx derive their names; they must agree with as_str.
            assert_eq!(
                serde_json::to_value(t).expect("serializes"),
                serde_json::Value::from(t.as_str())
            );
        }
        assert_eq!(ComponentType::parse("rocket"), None);
    }

    #[test]
    fn subtypes_round_trip() {
        for s in Subtype::ALL {
            assert_eq!(Subtype::parse(s.as_str()), Some(s));
            assert_eq!(
                serde_json::to_value(s).expect("serializes"),
                serde_json::Value::from(s.as_str())
            );
        }
        assert_eq!(Subtype::parse("hardtail"), None);
    }

    #[test]
    fn interface_kinds_round_trip() {
        for k in InterfaceKind::ALL {
            assert_eq!(InterfaceKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(InterfaceKind::parse("nope"), None);
    }
}
