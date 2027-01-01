//! What a request can get wrong about the rules of this crate.

/// A broken rule. Deliberately not a [`std::error::Error`]: the API turns
/// any such error into a 500 on `?`, while these are the client's to fix and
/// have to be mapped to a status on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The service kind does not fit the part.
    KindNotAllowed,
    /// What the chain was like was said about a service other than waxing.
    ConditionNotAllowed,
    /// The measured value is not plausible for its kind.
    InvalidValue,
    /// The wear limit is not plausible for its kind.
    InvalidLimit,
    /// A rule without any interval.
    NoInterval,
    /// An interval is not positive or too long.
    InvalidInterval,
    /// No interval in a unit that the rule's service kind counts in.
    UnitIntervalMissing,
    /// An interval was chosen from a source that has none for the rule.
    SourceWithoutInterval,
    /// Intervals were sent along with a source other than the user's own.
    IntervalsNotOwn,
    /// A deferral without an amount.
    NoExtension,
    /// A deferral in another unit than the rule is pushed back in.
    WrongUnit,
    /// The amount is not positive or too large.
    InvalidExtension,
    /// An amount for an interval the rule does not have.
    IntervalNotOnRule,
    /// A safety-relevant rule cannot move further in this cycle.
    DeferralLimit,
}

impl Violation {
    /// The stable code that clients branch on.
    pub fn code(self) -> &'static str {
        match self {
            Self::KindNotAllowed => "kind_not_allowed",
            Self::ConditionNotAllowed => "condition_not_allowed",
            Self::InvalidValue => "invalid_value",
            Self::InvalidLimit => "invalid_limit",
            Self::NoInterval => "no_interval",
            Self::InvalidInterval => "invalid_interval",
            Self::UnitIntervalMissing => "unit_interval_missing",
            Self::SourceWithoutInterval => "source_without_interval",
            Self::IntervalsNotOwn => "intervals_not_own",
            Self::NoExtension => "no_extension",
            Self::WrongUnit => "wrong_unit",
            Self::InvalidExtension => "invalid_extension",
            Self::IntervalNotOnRule => "interval_not_on_rule",
            Self::DeferralLimit => "deferral_limit",
        }
    }
}
