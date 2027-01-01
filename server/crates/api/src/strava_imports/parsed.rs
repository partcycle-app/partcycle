//! An export that the client has read itself, as it sends it.

use std::collections::HashSet;

use domain::activity::ActivityType;
use import::{
    Point, RideType,
    strava::{Export, ExportBike, ExportRide, MAX_BIKES, MAX_RIDES},
};
use serde::Deserialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::error::ApiError;

/// What an export holds: the output of the server's own reader, which the web
/// app runs in the browser.
#[derive(Debug, Deserialize, ToSchema)]
pub(super) struct ParsedExport {
    /// The bikes, at most 1,000.
    bikes: Vec<ParsedBike>,
    /// The rides, at most 50,000. Those with impossible values are counted
    /// as `implausible` and left out.
    rides: Vec<ParsedRide>,
    /// Activities of other sports, which are not sent.
    #[serde(default)]
    not_rides: u32,
    /// Rows that could not be read.
    #[serde(default)]
    unreadable: u32,
}

#[derive(Debug, Deserialize, ToSchema)]
struct ParsedBike {
    /// Gear name in the export, which the rides refer to.
    #[schema(example = "2021 Cannondale Synapse")]
    key: String,
    brand: Option<String>,
    model: Option<String>,
    /// Strava's gear id, if the export has it.
    gear_id: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
struct ParsedRide {
    /// Strava's activity id.
    external_id: String,
    /// `key` of the bike; `null` for a ride without one.
    gear: Option<String>,
    #[schema(value_type = ActivityType)]
    r#type: RideType,
    name: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    started_at: OffsetDateTime,
    /// Metres.
    distance: f64,
    /// Seconds in motion.
    moving_time: f64,
    /// Seconds from start to end, pauses included.
    elapsed_time: f64,
    /// Metres climbed.
    elevation_gain: Option<f64>,
    /// Metres descended.
    elevation_loss: Option<f64>,
    /// First recorded position.
    #[schema(value_type = Option<crate::activities::store::Point>)]
    start: Option<Point>,
}

impl ParsedExport {
    /// The export, if it is one our own reader could have returned.
    pub(super) fn checked(self) -> Result<Export, ApiError> {
        if self.rides.len() > MAX_RIDES || self.bikes.len() > MAX_BIKES {
            return Err(ApiError::invalid("export_too_large"));
        }
        // PostgreSQL cannot store a NUL.
        let texts = self
            .bikes
            .iter()
            .flat_map(|b| {
                [
                    Some(&b.key),
                    b.brand.as_ref(),
                    b.model.as_ref(),
                    b.gear_id.as_ref(),
                ]
            })
            .chain(
                self.rides
                    .iter()
                    .flat_map(|r| [Some(&r.external_id), r.name.as_ref()]),
            );
        if texts.flatten().any(|text| text.contains('\0')) {
            return Err(ApiError::invalid("invalid_body"));
        }
        let mut keys = HashSet::new();
        if !self.bikes.iter().all(|b| keys.insert(b.key.as_str())) {
            return Err(ApiError::invalid("duplicate_bike_key"));
        }
        if self
            .rides
            .iter()
            .filter_map(|r| r.gear.as_deref())
            .any(|gear| !keys.contains(gear))
        {
            return Err(ApiError::invalid("unknown_bike_key"));
        }
        Ok(Export {
            bikes: self.bikes.into_iter().map(Into::into).collect(),
            rides: self.rides.into_iter().map(Into::into).collect(),
            not_rides: self.not_rides as usize,
            unreadable: self.unreadable as usize,
        })
    }
}

impl From<ParsedBike> for ExportBike {
    fn from(bike: ParsedBike) -> Self {
        Self {
            key: bike.key,
            brand: bike.brand,
            model: bike.model,
            gear_id: bike.gear_id,
        }
    }
}

impl From<ParsedRide> for ExportRide {
    fn from(ride: ParsedRide) -> Self {
        Self {
            external_id: ride.external_id,
            gear: ride.gear,
            r#type: ride.r#type,
            name: ride.name,
            started_at: ride.started_at,
            distance: ride.distance,
            moving_time: ride.moving_time,
            elapsed_time: ride.elapsed_time,
            elevation_gain: ride.elevation_gain,
            elevation_loss: ride.elevation_loss,
            start: ride.start,
        }
    }
}
