//! Telling whether two recordings are the same ride.

use time::OffsetDateTime;

/// Two overlapping rides are the same one if their time spans share at
/// least this fraction (intersection over union) ...
const MIN_OVERLAP: f64 = 0.9;
/// ... and their distances differ by at most this fraction ...
const MAX_DISTANCE_DIFF: f64 = 0.05;
/// ... or by at most this many metres (short rides, GPS noise).
const MAX_DISTANCE_DIFF_M: f64 = 200.0;

/// When a ride took place and how far it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct RideSpan {
    pub started_at: OffsetDateTime,
    pub ended_at: OffsetDateTime,
    /// Metres.
    pub distance: i64,
}

impl RideSpan {
    /// Whether two rides are the same one, recorded twice.
    pub fn same_ride(self, other: Self) -> bool {
        let intersection = (self.ended_at.min(other.ended_at)
            - self.started_at.max(other.started_at))
        .as_seconds_f64();
        let union = (self.ended_at.max(other.ended_at) - self.started_at.min(other.started_at))
            .as_seconds_f64();
        let time_ok = union <= 0.0 || intersection / union >= MIN_OVERLAP;
        let allowed = (self.distance.max(other.distance) as f64 * MAX_DISTANCE_DIFF)
            .floor()
            .max(MAX_DISTANCE_DIFF_M);
        time_ok && self.distance.abs_diff(other.distance) as f64 <= allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::{Duration, macros::datetime};

    #[test]
    fn same_ride_needs_close_times_and_distances() {
        let t = datetime!(2027-03-01 10:00 UTC);
        let ride = |start_min: i64, minutes: i64, distance| {
            let started_at = t + Duration::minutes(start_min);
            RideSpan {
                started_at,
                ended_at: started_at + Duration::minutes(minutes),
                distance,
            }
        };
        assert!(ride(0, 60, 20_000).same_ride(ride(1, 60, 20_400)));
        assert!(ride(0, 60, 20_000).same_ride(ride(0, 58, 19_500)));
        // Too far apart in time or distance.
        assert!(!ride(0, 60, 20_000).same_ride(ride(10, 60, 20_000)));
        assert!(!ride(0, 60, 20_000).same_ride(ride(0, 60, 25_000)));
        // Short rides: 200 m slack.
        assert!(ride(0, 10, 1_000).same_ride(ride(0, 10, 1_150)));
    }
}
