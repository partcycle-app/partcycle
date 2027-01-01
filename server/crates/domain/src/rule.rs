//! Service rules: when recurring maintenance is due, and whether its due
//! point may be pushed back.

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::Violation, measurement::MeasurementKind, part::ComponentType, service::ServiceKind,
    timestamp::Timestamp,
};

/// Longest interval we accept: about ten years, or 1,000,000 km.
pub const MAX_DAYS: i32 = 3_660;
pub const MAX_DISTANCE: i64 = 1_000_000_000;
pub const MAX_MOVING_TIME: i32 = 100_000 * 3_600;

/// Whether a rule's due point may be pushed back after an inspection.
/// Decided by the kind of rule (component type and service kind), not per
/// component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeferralPolicy {
    /// Any number of times.
    Allowed,
    /// Safety-relevant (e.g. bleeding brakes): in total at most half of
    /// each interval per cycle.
    Limited,
    /// Wear can only be told with a tool (chain checker, calliper on a
    /// rotor): record a measurement instead, with a service of the rule's
    /// kind where the rule is a check.
    MeasureInstead,
}

impl DeferralPolicy {
    /// The policy for rules of `kind` on components of `component_type`,
    /// and the measurement that tells whether the part is still fine.
    /// Wear that only a tool shows, and tyre tread, is settled by
    /// measuring; pads can be judged by eye, so the user may defer or
    /// measure.
    pub fn of(component_type: ComponentType, kind: ServiceKind) -> (Self, Option<MeasurementKind>) {
        if kind.inspects_wear()
            && let Some(m) = MeasurementKind::ALL
                .into_iter()
                .find(|m| m.component_type() == component_type)
        {
            let policy = if m.visible() {
                Self::Allowed
            } else {
                Self::MeasureInstead
            };
            return (policy, Some(m));
        }
        match kind {
            ServiceKind::BrakeBleed => (Self::Limited, None),
            _ => (Self::Allowed, None),
        }
    }
}

/// How far deferrals pushed a rule's due point back in its current cycle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct Deferred {
    /// Number of deferrals since `counted_from`.
    pub count: i64,
    /// Metres added to the distance interval.
    pub distance: i64,
    /// Seconds added to the moving time interval.
    pub moving_time: i64,
    /// Days added to the days interval.
    pub days: i64,
}

/// The usage of a rule's current cycle.
#[derive(Debug, Clone, Copy)]
pub struct Cycle {
    /// The latest service of the rule's kind. Without one `starts_at`, or if
    /// that is `null` the first mount (of a bike: its first ride or part).
    pub counted_from: OffsetDateTime,
    pub last_service_id: Option<Uuid>,
    /// Metres ridden since `counted_from`.
    pub distance: i64,
    /// Seconds ridden since `counted_from`.
    pub moving_time: i64,
    pub deferred: Deferred,
}

/// The user noted that the chain sounds dry, before its next waxing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct NotedDry {
    /// Id of the note, to delete it.
    pub id: Uuid,
    pub noted_at: Timestamp,
    /// Metres ridden in the cycle by then.
    pub distance: i64,
    /// Seconds ridden in the cycle by then.
    pub moving_time: i64,
}

/// How far a rule is towards being due.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RuleStatus {
    /// The latest service of the rule's kind. Without one `starts_at`, or if
    /// that is `null` the first mount (of a bike: its first ride or part).
    pub counted_from: Timestamp,
    /// That service, `null` before the first one.
    pub last_service_id: Option<Uuid>,
    /// Metres ridden since `counted_from`. Without a service and `starts_at`
    /// also what the component had ridden before.
    pub distance: i64,
    /// Seconds ridden, the same way.
    pub moving_time: i64,
    /// Pushed back by deferrals in this cycle; added to the intervals below.
    pub deferred: Deferred,
    /// Metres left until due, negative when overdue; `null` without a
    /// distance interval.
    pub remaining_distance: Option<i64>,
    /// Seconds left until due, negative when overdue; `null` without a
    /// moving time interval.
    pub remaining_moving_time: Option<i64>,
    /// When the days interval runs out; `null` without one.
    pub due_by: Option<Timestamp>,
    /// The interval closest to due (largest share used up). Clients offer
    /// deferral presets in its unit: kilometres, hours or weeks.
    pub limiting: Interval,
    /// The largest share of an interval used up: `0.8` is 80 %, `1.0` and
    /// more means due.
    #[schema(example = 0.8)]
    pub progress: f64,
    /// An interval is used up, or the chain was noted as dry.
    pub due: bool,
    /// The user heard that the chain needs wax, whatever the interval says;
    /// `null` if not in this cycle.
    pub noted_dry: Option<NotedDry>,
}

impl RuleStatus {
    /// The state after the user noted that the chain sounds dry: due.
    #[must_use]
    pub fn noted_dry(self, note: NotedDry) -> Self {
        Self {
            due: true,
            noted_dry: Some(note),
            ..self
        }
    }
}

/// One of a rule's intervals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Interval {
    Distance,
    MovingTime,
    Days,
}

impl Interval {
    pub const ALL: [Self; 3] = [Self::Distance, Self::MovingTime, Self::Days];
}

/// Where a rule's interval comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum IntervalSource {
    /// A maker's guidance, for this product or in general.
    Manufacturer,
    /// Our recommendation.
    Partcycle,
    /// Set by the user.
    Own,
}

impl IntervalSource {
    /// What a new rule of `kind` starts with, given what each source
    /// offers: the manufacturer's interval, unless only ours counts in the
    /// kind's main unit (hubs wear by riding, but makers give months).
    pub fn default_for(
        kind: ServiceKind,
        offered: impl Fn(Self) -> Option<Intervals>,
    ) -> Option<Self> {
        let main = kind.push_back_units().first().copied();
        let sources = [Self::Manufacturer, Self::Partcycle];
        sources
            .into_iter()
            .find(|&s| offered(s).is_some_and(|i| i.push_back_unit(kind) == main))
            .or_else(|| sources.into_iter().find(|&s| offered(s).is_some()))
    }
}

/// Intervals of a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Intervals {
    pub distance: Option<i64>,
    pub moving_time: Option<i32>,
    pub days: Option<i32>,
}

impl Intervals {
    pub const NONE: Self = Self {
        distance: None,
        moving_time: None,
        days: None,
    };

    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }

    /// The interval in `unit`, if the rule has one.
    pub fn get(self, unit: Interval) -> Option<i64> {
        match unit {
            Interval::Distance => self.distance,
            Interval::MovingTime => self.moving_time.map(i64::from),
            Interval::Days => self.days.map(i64::from),
        }
    }

    /// The unit a rule of `kind` with these intervals is pushed back in:
    /// the first of the kind's units the rule has an interval in.
    pub fn push_back_unit(self, kind: ServiceKind) -> Option<Interval> {
        kind.push_back_units()
            .iter()
            .copied()
            .find(|&u| self.get(u).is_some())
    }

    /// Checks the intervals of a rule of `kind`: valid, and one in a unit
    /// of the kind (`422 unit_interval_missing`), so the rule can always be
    /// pushed back.
    pub fn validate_for(self, kind: ServiceKind) -> Result<Self, Violation> {
        let valid = self.validate()?;
        if valid.push_back_unit(kind).is_none() {
            return Err(Violation::UnitIntervalMissing);
        }
        Ok(valid)
    }

    fn validate(self) -> Result<Self, Violation> {
        if self.is_empty() {
            return Err(Violation::NoInterval);
        }
        let ok = self
            .distance
            .is_none_or(|d| (1..=MAX_DISTANCE).contains(&d))
            && self
                .moving_time
                .is_none_or(|t| (1..=MAX_MOVING_TIME).contains(&t))
            && self.days.is_none_or(|d| (1..=MAX_DAYS).contains(&d));
        if ok {
            Ok(self)
        } else {
            Err(Violation::InvalidInterval)
        }
    }

    /// The intervals with the deferrals of the current cycle added.
    fn extended(self, deferred: Deferred) -> (Option<i64>, Option<i64>, Option<i64>) {
        (
            self.distance.map(|d| d.saturating_add(deferred.distance)),
            self.moving_time
                .map(|t| i64::from(t).saturating_add(deferred.moving_time)),
            self.days
                .map(|d| i64::from(d).saturating_add(deferred.days)),
        )
    }

    /// The state of `cycle` at `now`.
    pub fn status(self, cycle: &Cycle, now: OffsetDateTime) -> RuleStatus {
        let Cycle {
            counted_from,
            last_service_id,
            distance,
            moving_time,
            deferred,
        } = *cycle;
        let (eff_distance, eff_moving_time, eff_days) = self.extended(deferred);
        let mut progress: f64 = -1.0;
        let mut limiting = Interval::Days;
        let mut share = |which: Interval, used: f64, interval: f64| {
            let s = used / interval;
            if s > progress {
                progress = s;
                limiting = which;
            }
        };
        if let Some(d) = eff_distance {
            share(Interval::Distance, distance as f64, d as f64);
        }
        if let Some(t) = eff_moving_time {
            share(Interval::MovingTime, moving_time as f64, t as f64);
        }
        let due_by = eff_days.map(|d| counted_from.saturating_add(Duration::days(d)));
        if let Some(d) = eff_days {
            let elapsed = (now - counted_from).as_seconds_f64().max(0.0);
            share(Interval::Days, elapsed, d as f64 * 86_400.0);
        }
        let progress = progress.max(0.0);
        let due = eff_distance.is_some_and(|d| distance >= d)
            || eff_moving_time.is_some_and(|t| moving_time >= t)
            || due_by.is_some_and(|by| now >= by);
        RuleStatus {
            counted_from: counted_from.into(),
            last_service_id,
            distance,
            moving_time,
            deferred,
            remaining_distance: eff_distance.map(|d| d.saturating_sub(distance)),
            remaining_moving_time: eff_moving_time.map(|t| t.saturating_sub(moving_time)),
            due_by: due_by.map(Timestamp),
            limiting,
            progress: (progress * 1000.0).round() / 1000.0,
            due,
            noted_dry: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::{PartKind, Subtype};
    use time::macros::datetime;

    const FROM: OffsetDateTime = datetime!(2027-03-01 10:00 UTC);

    fn cycle(distance: i64, moving_time: i64) -> Cycle {
        Cycle {
            counted_from: FROM,
            last_service_id: None,
            distance,
            moving_time,
            deferred: Deferred::default(),
        }
    }

    #[test]
    fn due_at_whichever_interval_comes_first() {
        let rule = Intervals {
            distance: Some(500_000),
            moving_time: None,
            days: Some(30),
        };
        let s = rule.status(&cycle(400_000, 0), FROM + Duration::days(6));
        assert!(!s.due);
        assert_eq!(s.progress, 0.8);
        assert_eq!(s.remaining_distance, Some(100_000));
        assert_eq!(s.remaining_moving_time, None);
        assert_eq!(s.due_by, Some(Timestamp(FROM + Duration::days(30))));
        assert_eq!(s.limiting, Interval::Distance);

        let s = rule.status(&cycle(520_000, 0), FROM + Duration::days(6));
        assert!(s.due);
        assert_eq!(s.remaining_distance, Some(-20_000));
        assert_eq!(s.progress, 1.04);

        // Few rides, but the days ran out.
        let s = rule.status(&cycle(10_000, 0), FROM + Duration::days(30));
        assert!(s.due);
        assert_eq!(s.limiting, Interval::Days);
        assert_eq!(s.progress, 1.0);
    }

    #[test]
    fn extreme_values_do_not_overflow() {
        let rule = Intervals {
            distance: Some(1),
            moving_time: Some(1),
            days: Some(MAX_DAYS),
        };
        let from = datetime!(9999-12-31 0:00 UTC);
        let s = rule.status(
            &Cycle {
                counted_from: from,
                ..cycle(i64::MAX, i64::MAX)
            },
            FROM,
        );
        assert!(s.due_by.is_some_and(|by| by.0 > from));
        assert!(s.due);
    }

    #[test]
    fn moving_time_only() {
        let rule = Intervals {
            distance: None,
            moving_time: Some(50 * 3600),
            days: None,
        };
        let s = rule.status(&cycle(0, 25 * 3600), FROM + Duration::days(400));
        assert!(!s.due);
        assert_eq!(s.progress, 0.5);
        assert_eq!(s.due_by, None);
        assert_eq!(s.limiting, Interval::MovingTime);
    }

    #[test]
    fn deferrals_extend_the_intervals() {
        let rule = Intervals {
            distance: Some(500_000),
            moving_time: None,
            days: Some(30),
        };
        let deferred = Cycle {
            deferred: Deferred {
                count: 1,
                distance: 100_000,
                moving_time: 0,
                days: 6,
            },
            ..cycle(520_000, 0)
        };
        let s = rule.status(&deferred, FROM + Duration::days(31));
        assert!(!s.due);
        assert_eq!(s.remaining_distance, Some(80_000));
        assert_eq!(s.due_by, Some(Timestamp(FROM + Duration::days(36))));
        assert_eq!(s.progress, 0.867);
        assert!(rule.status(&deferred, FROM + Duration::days(36)).due);
    }

    #[test]
    fn policy_by_kind_of_rule() {
        assert_eq!(
            DeferralPolicy::of(ComponentType::Tire, ServiceKind::SealantRefresh),
            (DeferralPolicy::Allowed, None)
        );
        assert_eq!(
            DeferralPolicy::of(ComponentType::Brake, ServiceKind::BrakeBleed),
            (DeferralPolicy::Limited, None)
        );
        assert_eq!(
            DeferralPolicy::of(ComponentType::Chain, ServiceKind::Replace),
            (
                DeferralPolicy::MeasureInstead,
                Some(MeasurementKind::ChainElongation)
            )
        );
        assert_eq!(
            DeferralPolicy::of(ComponentType::Rotor, ServiceKind::Replace),
            (
                DeferralPolicy::MeasureInstead,
                Some(MeasurementKind::RotorThickness)
            )
        );
        // Pads can be judged by eye: defer or measure.
        assert_eq!(
            DeferralPolicy::of(ComponentType::Pads, ServiceKind::PadCheck),
            (DeferralPolicy::Allowed, Some(MeasurementKind::PadThickness))
        );
        // Tread is settled by measuring against a limit, never pushed back.
        assert_eq!(
            DeferralPolicy::of(ComponentType::Tire, ServiceKind::Replace),
            (
                DeferralPolicy::MeasureInstead,
                Some(MeasurementKind::TreadDepth)
            )
        );
        // Nothing to measure on a cassette: the user's judgement counts.
        assert_eq!(
            DeferralPolicy::of(ComponentType::Cassette, ServiceKind::Replace),
            (DeferralPolicy::Allowed, None)
        );
    }

    #[test]
    fn manufacturer_first_unless_only_ours_counts_in_the_main_unit() {
        let km = Intervals {
            distance: Some(10_000_000),
            ..Intervals::NONE
        };
        let days = Intervals {
            days: Some(365),
            ..Intervals::NONE
        };
        let pick = |kind, maker: Option<Intervals>, ours: Option<Intervals>| {
            IntervalSource::default_for(kind, |s| match s {
                IntervalSource::Manufacturer => maker,
                IntervalSource::Partcycle => ours,
                IntervalSource::Own => None,
            })
        };
        let (maker, ours) = (IntervalSource::Manufacturer, IntervalSource::Partcycle);
        assert_eq!(pick(ServiceKind::Wax, Some(km), Some(km)), Some(maker));
        assert_eq!(pick(ServiceKind::PadCheck, None, Some(km)), Some(ours));
        assert_eq!(
            pick(ServiceKind::HubService, Some(days), Some(km)),
            Some(ours)
        );
        assert_eq!(pick(ServiceKind::HubService, Some(days), None), Some(maker));
        assert_eq!(pick(ServiceKind::Replace, None, None), None);
    }

    #[test]
    fn push_back_unit_follows_the_kind() {
        let days_only = Intervals {
            distance: None,
            moving_time: None,
            days: Some(90),
        };
        let both = Intervals {
            distance: Some(5_000_000),
            ..days_only
        };
        assert_eq!(
            days_only.push_back_unit(ServiceKind::SealantRefresh),
            Some(Interval::Days)
        );
        // Wheel work: km first, a maker's time interval allowed.
        assert_eq!(
            days_only.push_back_unit(ServiceKind::HubService),
            Some(Interval::Days)
        );
        assert_eq!(
            both.push_back_unit(ServiceKind::HubService),
            Some(Interval::Distance)
        );
        assert_eq!(
            both.push_back_unit(ServiceKind::BrakeBleed),
            Some(Interval::Days)
        );
        // Suspension: ride hours first, a maker's "or yearly" allowed.
        let hours = Intervals {
            moving_time: Some(180_000),
            ..both
        };
        assert_eq!(
            hours.push_back_unit(ServiceKind::DamperService),
            Some(Interval::MovingTime)
        );
        assert_eq!(
            days_only.push_back_unit(ServiceKind::LowerLegService),
            Some(Interval::Days)
        );
        assert_eq!(
            both.push_back_unit(ServiceKind::AirCanService),
            Some(Interval::Days)
        );
        assert!(days_only.validate_for(ServiceKind::SealantRefresh).is_ok());
        assert_eq!(
            days_only.validate_for(ServiceKind::Wax).unwrap_err(),
            Violation::UnitIntervalMissing
        );
    }

    #[test]
    fn kinds_fit_their_component_type() {
        let part = |t: ComponentType, sub: Option<Subtype>| PartKind {
            r#type: t,
            subtype: sub,
        };
        assert!(
            ServiceKind::Wax
                .check_allowed(&part(ComponentType::Chain, None))
                .is_ok()
        );
        assert!(
            ServiceKind::Wax
                .check_allowed(&part(ComponentType::Rotor, None))
                .is_err()
        );
        assert!(
            ServiceKind::BrakeBleed
                .check_allowed(&part(ComponentType::Brake, None))
                .is_ok()
        );
        assert!(
            ServiceKind::BrakeBleed
                .check_allowed(&part(ComponentType::Bike, None))
                .is_err()
        );
        assert!(
            ServiceKind::Replace
                .check_allowed(&part(ComponentType::Bike, None))
                .is_err()
        );
        // A rigid fork is not serviceable: it can only be replaced.
        let rigid = part(ComponentType::Fork, Some(Subtype::Rigid));
        assert!(ServiceKind::LowerLegService.check_allowed(&rigid).is_err());
        assert!(ServiceKind::Check.check_allowed(&rigid).is_err());
        assert!(ServiceKind::Replace.check_allowed(&rigid).is_ok());
        assert!(!rigid.serviceable());
        assert!(part(ComponentType::Fork, Some(Subtype::Air)).serviceable());
        assert!(part(ComponentType::Fork, None).serviceable());
    }

    #[test]
    fn validates_intervals() {
        let none = Intervals {
            distance: None,
            moving_time: None,
            days: None,
        };
        assert_eq!(none.validate().unwrap_err(), Violation::NoInterval);
        for bad in [
            Intervals {
                distance: Some(0),
                ..none
            },
            Intervals {
                days: Some(-1),
                ..none
            },
            Intervals {
                days: Some(MAX_DAYS + 1),
                ..none
            },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }
}
