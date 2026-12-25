//! What a notification says, whichever channel it goes out on.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    activity_conflicts::ActivityConflicts, import_finished::ImportFinished, part_worn::PartWorn,
    service_due::ServiceDue,
};

/// How a notification reaches the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Channel {
    Email,
}

impl Channel {
    /// Every channel, in the order settings list them.
    pub const ALL: [Self; 1] = [Self::Email];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
        }
    }
}

/// What a notification is about; users turn kinds on and off per channel.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[schema(as = NotificationKind)]
pub enum Kind {
    /// Service rules that became due.
    ServiceDue,
    /// A measurement shows a part is worn out.
    PartWorn,
    /// Imported rides overlap others and wait for the user to resolve them.
    ActivityConflicts,
    /// A long-running import (e.g. a Strava export) finished.
    ImportFinished,
}

impl Kind {
    /// Every kind, in the order settings list them.
    pub const ALL: [Self; 4] = [
        Self::ServiceDue,
        Self::PartWorn,
        Self::ActivityConflicts,
        Self::ImportFinished,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ServiceDue => "service_due",
            Self::PartWorn => "part_worn",
            Self::ActivityConflicts => "activity_conflicts",
            Self::ImportFinished => "import_finished",
        }
    }

    /// Whether the user can put it off until later ("remind me later"):
    /// things to act on can, mere news cannot.
    pub fn snoozable(self) -> bool {
        match self {
            Self::ServiceDue | Self::PartWorn | Self::ActivityConflicts => true,
            Self::ImportFinished => false,
        }
    }

    /// Whether the kind is on, on every channel, until the user changes it.
    /// Things the user has to act on are; mere news is not.
    pub fn on_by_default(self) -> bool {
        match self {
            Self::ServiceDue | Self::PartWorn | Self::ActivityConflicts => true,
            Self::ImportFinished => false,
        }
    }
}

/// What happened, without any channel in mind. Stored as JSON, tagged
/// by kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Notification {
    /// Service rules that became due.
    ServiceDue(ServiceDue),
    /// Parts a measurement shows worn out.
    PartWorn(PartWorn),
    /// Rides a background import parked because they overlap others.
    ActivityConflicts(ActivityConflicts),
    /// An import finished reading.
    ImportFinished(ImportFinished),
}

impl Notification {
    pub fn kind(&self) -> Kind {
        match self {
            Self::ServiceDue(_) => Kind::ServiceDue,
            Self::PartWorn(_) => Kind::PartWorn,
            Self::ActivityConflicts(_) => Kind::ActivityConflicts,
            Self::ImportFinished(_) => Kind::ImportFinished,
        }
    }

    /// The ids of the things it lists, which the user can snooze one by
    /// one (for `service_due`: the rules).
    pub fn item_ids(&self) -> Vec<Uuid> {
        match self {
            Self::ServiceDue(due) => due.items.iter().map(|i| i.rule_id).collect(),
            Self::PartWorn(worn) => worn.items.iter().map(|i| i.component_id).collect(),
            Self::ActivityConflicts(c) => c.items.iter().map(|i| i.conflict_id).collect(),
            Self::ImportFinished(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_tagged_by_kind() {
        let n = Notification::ServiceDue(ServiceDue { items: vec![] });
        let json = serde_json::to_value(&n).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "service_due", "items": []})
        );
        assert_eq!(serde_json::from_value::<Notification>(json).unwrap(), n);
        assert_eq!(n.kind().as_str(), "service_due");
    }
}
