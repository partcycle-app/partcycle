//! Rides: what kind there are and where they come from.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Kind of ride. Decides which components count it, e.g. tyres ignore
/// `virtual_ride` (see `counted_activity_types` of the component types).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ActivityType {
    Ride,
    GravelRide,
    MtbRide,
    EBikeRide,
    EMtbRide,
    /// Indoor on a trainer, real or virtual course.
    VirtualRide,
}

impl ActivityType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ride => "ride",
            Self::GravelRide => "gravel_ride",
            Self::MtbRide => "mtb_ride",
            Self::EBikeRide => "e_bike_ride",
            Self::EMtbRide => "e_mtb_ride",
            Self::VirtualRide => "virtual_ride",
        }
    }
}

/// Where an activity came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Source {
    /// Entered by hand.
    Manual,
    Fit,
    Gpx,
    Tcx,
    /// Strava bulk export (`activities.csv`).
    Strava,
    Intervals,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Fit => "fit",
            Self::Gpx => "gpx",
            Self::Tcx => "tcx",
            Self::Strava => "strava",
            Self::Intervals => "intervals",
        }
    }
}

/// A service rides come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Provider {
    /// Intervals.icu, which collects rides from Garmin, Wahoo, COROS and others.
    Intervals,
}

impl Provider {
    pub const ALL: [Self; 1] = [Self::Intervals];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Intervals => "intervals",
        }
    }

    /// The provider whose rides carry `source`, if any.
    pub fn of_source(source: Source) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.source() == source)
    }

    /// What its rides carry as `source`.
    pub fn source(self) -> Source {
        match self {
            Self::Intervals => Source::Intervals,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_round_trip() {
        for t in [
            ActivityType::Ride,
            ActivityType::GravelRide,
            ActivityType::MtbRide,
            ActivityType::EBikeRide,
            ActivityType::EMtbRide,
            ActivityType::VirtualRide,
        ] {
            assert_eq!(serde_json::to_value(t).unwrap(), t.as_str());
        }
    }

    #[test]
    fn providers_have_their_own_source() {
        for p in Provider::ALL {
            assert_eq!(Provider::of_source(p.source()), Some(p));
            assert_eq!(p.as_str(), p.source().as_str());
        }
        assert_eq!(Provider::of_source(Source::Strava), None);
    }
}
