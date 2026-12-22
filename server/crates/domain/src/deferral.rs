//! Pushing a service rule's due point back after the part was inspected.

use time::OffsetDateTime;

use crate::{
    error::Violation,
    rule::{
        DeferralPolicy, Interval, Intervals, MAX_DAYS, MAX_DISTANCE, MAX_MOVING_TIME, RuleStatus,
    },
};

/// How far to push a rule back, as the user asked for it: fixed amounts
/// in the units of the rule's intervals. Intervals left out move by the
/// largest share of the given ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Requested {
    pub distance: Option<i64>,
    pub moving_time: Option<i64>,
    pub days: Option<i64>,
}

impl Requested {
    fn get(self, unit: Interval) -> Option<i64> {
        match unit {
            Interval::Distance => self.distance,
            Interval::MovingTime => self.moving_time,
            Interval::Days => self.days,
        }
    }

    /// Checks that nothing but an amount in `unit`, the one the rule is
    /// pushed back in, was asked for. Nothing at all is left to
    /// [`Extension::compute`].
    pub fn check_unit(self, unit: Interval) -> Result<(), Violation> {
        let other = Interval::ALL
            .into_iter()
            .any(|u| u != unit && self.get(u).is_some());
        if other {
            Err(Violation::WrongUnit)
        } else {
            Ok(())
        }
    }
}

/// What a deferral adds to each interval of a rule.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Extension {
    pub distance: Option<i64>,
    pub moving_time: Option<i64>,
    pub days: Option<i64>,
}

/// The full product, which an `i64` may not hold.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "the product of two i64 always fits an i128"
)]
fn product(a: i64, b: i64) -> i128 {
    i128::from(a) * i128::from(b)
}

/// `value * num / den`, rounded up, for non-negative values.
fn mul_div_ceil(value: i64, num: i64, den: i64) -> i64 {
    let den = i128::from(den);
    product(value, num)
        .saturating_add(den.saturating_sub(1))
        .checked_div(den)
        .and_then(|v| i64::try_from(v).ok())
        .unwrap_or(i64::MAX)
}

/// Seconds per day.
const DAY: i64 = 86_400;

impl Extension {
    /// The extension for `requested` on a rule with `intervals` in the
    /// state `status` at `now`. Every interval of the rule moves, and an
    /// overdue one first catches up to `now`, so the rule is no longer due
    /// afterwards.
    pub fn compute(
        intervals: Intervals,
        status: &RuleStatus,
        requested: Requested,
        now: OffsetDateTime,
    ) -> Result<Self, Violation> {
        let base = [
            intervals.distance,
            intervals.moving_time.map(i64::from),
            intervals.days.map(i64::from),
        ];
        let given = [requested.distance, requested.moving_time, requested.days];
        if given.iter().all(Option::is_none) {
            return Err(Violation::NoExtension);
        }
        // The largest share of its interval among the given amounts, as a
        // fraction amount / interval.
        let mut share: Option<(i64, i64)> = None;
        for (amount, interval) in given.into_iter().zip(base) {
            let Some(amount) = amount else { continue };
            let Some(interval) = interval else {
                return Err(Violation::IntervalNotOnRule);
            };
            if amount < 1 {
                return Err(Violation::InvalidExtension);
            }
            let larger = share.is_none_or(|(a, i)| product(amount, i) > product(a, interval));
            if larger {
                share = Some((amount, interval));
            }
        }
        let (num, den) = share.unwrap_or((0, 1));
        let mut added = [None; 3];
        for ((slot, amount), interval) in added.iter_mut().zip(given).zip(base) {
            *slot = interval.map(|b| amount.unwrap_or_else(|| mul_div_ceil(b, num, den)));
        }
        let overdue_days = status.due_by.map_or(0, |by| {
            let late = (now - by.0).whole_seconds();
            late.max(0).saturating_add(DAY - 1) / DAY
        });
        let overdue = [
            status
                .remaining_distance
                .map_or(0, |r| r.saturating_neg().max(0)),
            status
                .remaining_moving_time
                .map_or(0, |r| r.saturating_neg().max(0)),
            overdue_days,
        ];
        let [distance, moving_time, days] =
            [0, 1, 2].map(|i| added[i].map(|a| a.max(1).saturating_add(overdue[i])));
        Ok(Self {
            distance,
            moving_time,
            days,
        })
    }

    /// Checks the totals of the cycle with this extension added: within
    /// the limits of an interval, and for [`DeferralPolicy::Limited`] at
    /// most half of each interval.
    pub fn check(
        self,
        intervals: Intervals,
        status: &RuleStatus,
        policy: DeferralPolicy,
    ) -> Result<Self, Violation> {
        let rows = [
            (
                self.distance,
                status.deferred.distance,
                intervals.distance,
                MAX_DISTANCE,
            ),
            (
                self.moving_time,
                status.deferred.moving_time,
                intervals.moving_time.map(i64::from),
                i64::from(MAX_MOVING_TIME),
            ),
            (
                self.days,
                status.deferred.days,
                intervals.days.map(i64::from),
                i64::from(MAX_DAYS),
            ),
        ];
        for (added, before, interval, max) in rows {
            let (Some(added), Some(interval)) = (added, interval) else {
                continue;
            };
            let total = before.saturating_add(added);
            if added > max || total > max {
                return Err(Violation::InvalidExtension);
            }
            if policy == DeferralPolicy::Limited && total.saturating_mul(2) > interval {
                return Err(Violation::DeferralLimit);
            }
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule::{Cycle, Deferred};
    use time::{Duration, macros::datetime};

    const FROM: OffsetDateTime = datetime!(2027-03-01 10:00 UTC);

    fn rule(distance: Option<i64>, days: Option<i32>) -> Intervals {
        Intervals {
            distance,
            moving_time: None,
            days,
        }
    }

    fn status(
        intervals: Intervals,
        distance: i64,
        deferred: Deferred,
        now: OffsetDateTime,
    ) -> RuleStatus {
        intervals.status(
            &Cycle {
                counted_from: FROM,
                last_service_id: None,
                distance,
                moving_time: 0,
                deferred,
            },
            now,
        )
    }

    fn km(km: i64) -> Requested {
        Requested {
            distance: Some(km * 1000),
            moving_time: None,
            days: None,
        }
    }

    fn days(days: i64) -> Requested {
        Requested {
            distance: None,
            moving_time: None,
            days: Some(days),
        }
    }

    #[test]
    fn one_amount_moves_every_interval() {
        let r = rule(Some(3_000_000), Some(90));
        let now = FROM + Duration::days(20);
        let s = status(r, 2_500_000, Deferred::default(), now);
        let e = Extension::compute(r, &s, km(750), now).unwrap();
        assert_eq!(
            e,
            Extension {
                distance: Some(750_000),
                moving_time: None,
                days: Some(23), // 22.5 rounded up
            }
        );
    }

    #[test]
    fn overdue_intervals_catch_up_first() {
        let r = rule(Some(3_000_000), Some(90));
        // 400 km and 5.5 days over.
        let now = FROM + Duration::days(95) + Duration::hours(12);
        let s = status(r, 3_400_000, Deferred::default(), now);
        let e = Extension::compute(r, &s, km(300), now).unwrap();
        assert_eq!(e.distance, Some(400_000 + 300_000));
        assert_eq!(e.days, Some(6 + 9));
        let after = Deferred {
            count: 1,
            distance: e.distance.unwrap(),
            moving_time: 0,
            days: e.days.unwrap(),
        };
        let s = status(r, 3_400_000, after, now);
        assert!(!s.due);
        assert_eq!(s.remaining_distance, Some(300_000));
    }

    #[test]
    fn amounts_carry_their_share_to_the_other_intervals() {
        let r = rule(Some(3_000_000), Some(90));
        let now = FROM + Duration::days(10);
        let s = status(r, 1_000_000, Deferred::default(), now);
        let e = Extension::compute(
            r,
            &s,
            Requested {
                distance: Some(600_000),
                moving_time: None,
                days: None,
            },
            now,
        )
        .unwrap();
        // 600 of 3000 km is 20 %: 18 of 90 days.
        assert_eq!(e.days, Some(18));
        assert_eq!(e.distance, Some(600_000));

        let err = Extension::compute(
            r,
            &s,
            Requested {
                distance: None,
                moving_time: Some(3600),
                days: None,
            },
            now,
        )
        .unwrap_err();
        assert_eq!(err, Violation::IntervalNotOnRule);
    }

    #[test]
    fn safety_rules_move_at_most_half_an_interval() {
        let r = rule(None, Some(365));
        let now = FROM + Duration::days(300);
        let s = status(r, 0, Deferred::default(), now);
        let e = Extension::compute(r, &s, days(92), now).unwrap();
        assert_eq!(e.days, Some(92));
        assert!(e.check(r, &s, DeferralPolicy::Limited).is_ok());

        let before = Deferred {
            count: 1,
            distance: 0,
            moving_time: 0,
            days: 92,
        };
        let s = status(r, 0, before, now);
        let e = Extension::compute(r, &s, days(92), now).unwrap();
        let err = e.check(r, &s, DeferralPolicy::Limited).unwrap_err();
        assert_eq!(err, Violation::DeferralLimit);
        assert!(e.check(r, &s, DeferralPolicy::Allowed).is_ok());
    }

    #[test]
    fn rejects_bad_requests() {
        let r = rule(Some(3_000_000), None);
        let s = status(r, 0, Deferred::default(), FROM);
        for bad in [0, -5] {
            assert!(Extension::compute(r, &s, km(bad), FROM).is_err());
        }
        let none = Requested {
            distance: None,
            moving_time: None,
            days: None,
        };
        assert!(Extension::compute(r, &s, none, FROM).is_err());
        let huge = Extension::compute(
            r,
            &s,
            Requested {
                distance: Some(MAX_DISTANCE + 1),
                moving_time: None,
                days: None,
            },
            FROM,
        )
        .unwrap();
        assert!(huge.check(r, &s, DeferralPolicy::Allowed).is_err());
    }

    #[test]
    fn only_the_rules_unit() {
        assert!(km(1).check_unit(Interval::Distance).is_ok());
        assert_eq!(km(1).check_unit(Interval::Days), Err(Violation::WrongUnit));
        let both = Requested {
            days: Some(1),
            ..km(1)
        };
        assert_eq!(both.check_unit(Interval::Days), Err(Violation::WrongUnit));
    }

    #[test]
    fn rounds_up() {
        assert_eq!(mul_div_ceil(90, 25, 100), 23);
        assert_eq!(mul_div_ceil(100, 25, 100), 25);
        assert_eq!(mul_div_ceil(0, 25, 100), 0);
        assert_eq!(mul_div_ceil(i64::MAX, 100, 1), i64::MAX);
    }
}
