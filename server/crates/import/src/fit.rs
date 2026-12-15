//! FIT files (Garmin, Wahoo, COROS, Hammerhead, ...): one summary per
//! session message, so multisport files yield their cycling legs.

use fitparser::{FitDataRecord, Value, profile::MesgNum};
use time::OffsetDateTime;

use crate::{FileError, Summary};
use crate::{Point, RideType};

/// A FIT file has `.FIT` at bytes 8..12 of its header.
pub fn is_fit(bytes: &[u8]) -> bool {
    bytes.get(8..12) == Some(b".FIT")
}

fn number(v: &Value) -> Option<f64> {
    v.clone().try_into().ok().filter(|n: &f64| n.is_finite())
}

fn timestamp(v: &Value) -> Option<OffsetDateTime> {
    match v {
        Value::Timestamp(t) => {
            let nanos =
                i128::from(t.timestamp()) * 1_000_000_000 + i128::from(t.timestamp_subsec_nanos());
            OffsetDateTime::from_unix_timestamp_nanos(nanos).ok()
        }
        _ => None,
    }
}

fn text(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => Some(s),
        _ => None,
    }
}

/// Semicircles (2^31 = 180°) to degrees.
fn degrees(semicircles: f64) -> f64 {
    semicircles * (180.0 / 2_147_483_648.0)
}

fn point(lat: Option<f64>, lon: Option<f64>) -> Option<Point> {
    let p = Point {
        lat: degrees(lat?),
        lon: degrees(lon?),
    };
    // 0/0 is what some devices write before they have a fix.
    let valid = (-90.0..=90.0).contains(&p.lat)
        && (-180.0..=180.0).contains(&p.lon)
        && (p.lat != 0.0 || p.lon != 0.0);
    valid.then_some(p)
}

/// Maps FIT `sport` and `sub_sport` names to an activity type, `None` for
/// anything that is not ridden on a bike.
pub fn activity_type(sport: Option<&str>, sub_sport: Option<&str>) -> Option<RideType> {
    let sub = sub_sport.unwrap_or("");
    let indoor = matches!(sub, "indoor_cycling" | "virtual_activity" | "spin");
    match sport {
        None => Some(RideType::Ride),
        Some("cycling") => Some(match sub {
            "mountain" | "downhill" => RideType::MtbRide,
            "gravel_cycling" | "cyclocross" => RideType::GravelRide,
            "e_bike_mountain" | "e_bike_enduro" => RideType::EMtbRide,
            "e_bike_fitness" => RideType::EBikeRide,
            _ if indoor => RideType::VirtualRide,
            _ => RideType::Ride,
        }),
        Some("e_biking") => Some(match sub {
            "e_bike_mountain" | "e_bike_enduro" | "mountain" => RideType::EMtbRide,
            _ => RideType::EBikeRide,
        }),
        Some("training" | "fitness_equipment") if indoor => Some(RideType::VirtualRide),
        Some(_) => None,
    }
}

#[derive(Default)]
struct Session {
    start: Option<OffsetDateTime>,
    distance: Option<f64>,
    timer_time: Option<f64>,
    elapsed_time: Option<f64>,
    moving_time: Option<f64>,
    ascent: Option<f64>,
    lat: Option<f64>,
    lon: Option<f64>,
    sport: Option<String>,
    sub_sport: Option<String>,
}

impl Session {
    fn from_record(record: &FitDataRecord) -> Self {
        let mut s = Self::default();
        for field in record.fields() {
            let v = field.value();
            match field.name() {
                "start_time" => s.start = timestamp(v),
                "total_distance" => s.distance = number(v),
                "total_timer_time" => s.timer_time = number(v),
                "total_elapsed_time" => s.elapsed_time = number(v),
                "total_moving_time" => s.moving_time = number(v),
                "total_ascent" => s.ascent = number(v),
                "start_position_lat" => s.lat = number(v),
                "start_position_long" => s.lon = number(v),
                "sport" => s.sport = text(v).map(str::to_owned),
                "sub_sport" => s.sub_sport = text(v).map(str::to_owned),
                _ => {}
            }
        }
        s
    }
}

pub fn parse(bytes: &[u8]) -> Result<Vec<Summary>, FileError> {
    let records = fitparser::from_bytes(bytes).map_err(|_| FileError::Invalid)?;

    let mut sessions = Vec::new();
    // Timestamped positions of the track, for sessions without a start position.
    let mut positions: Vec<(OffsetDateTime, Point)> = Vec::new();
    for record in &records {
        match record.kind() {
            MesgNum::Session => sessions.push(Session::from_record(record)),
            MesgNum::Record => {
                let (mut at, mut lat, mut lon) = (None, None, None);
                for field in record.fields() {
                    match field.name() {
                        "timestamp" => at = timestamp(field.value()),
                        "position_lat" => lat = number(field.value()),
                        "position_long" => lon = number(field.value()),
                        _ => {}
                    }
                }
                if let (Some(at), Some(p)) = (at, point(lat, lon)) {
                    positions.push((at, p));
                }
            }
            _ => {}
        }
    }
    if sessions.is_empty() {
        return Err(FileError::Invalid);
    }

    sessions
        .into_iter()
        .map(|s| {
            let started_at = s.start.ok_or(FileError::NoTimestamps)?;
            let start = point(s.lat, s.lon).or_else(|| {
                positions
                    .iter()
                    .find(|(at, _)| *at >= started_at)
                    .map(|(_, p)| *p)
            });
            Ok(Summary {
                started_at,
                elapsed_time: s.elapsed_time.or(s.timer_time).unwrap_or(0.0),
                distance: s.distance.unwrap_or(0.0),
                moving_time: s
                    .moving_time
                    .or(s.timer_time)
                    .or(s.elapsed_time)
                    .unwrap_or(0.0),
                elevation: s.ascent,
                start,
                r#type: activity_type(s.sport.as_deref(), s.sub_sport.as_deref()),
                name: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sports() {
        let t = |sport, sub| activity_type(sport, sub);
        assert_eq!(t(Some("cycling"), Some("road")), Some(RideType::Ride));
        assert_eq!(t(Some("cycling"), None), Some(RideType::Ride));
        assert_eq!(
            t(Some("cycling"), Some("gravel_cycling")),
            Some(RideType::GravelRide)
        );
        assert_eq!(
            t(Some("cycling"), Some("mountain")),
            Some(RideType::MtbRide)
        );
        assert_eq!(
            t(Some("cycling"), Some("virtual_activity")),
            Some(RideType::VirtualRide)
        );
        assert_eq!(
            t(Some("training"), Some("indoor_cycling")),
            Some(RideType::VirtualRide)
        );
        assert_eq!(
            t(Some("e_biking"), Some("e_bike_mountain")),
            Some(RideType::EMtbRide)
        );
        assert_eq!(t(Some("e_biking"), None), Some(RideType::EBikeRide));
        assert_eq!(t(Some("running"), Some("trail")), None);
        assert_eq!(t(Some("training"), Some("strength_training")), None);
        assert_eq!(t(None, None), Some(RideType::Ride));
    }

    #[test]
    fn semicircles() {
        let p = point(Some(572_662_306.0), Some(93_206_755.0)).unwrap();
        assert!((p.lat - 48.0).abs() < 1e-6, "{p:?}");
        assert!((p.lon - 7.8125).abs() < 1e-3, "{p:?}");
        assert_eq!(point(Some(0.0), Some(0.0)), None);
        assert_eq!(point(None, Some(1.0)), None);
    }
}
