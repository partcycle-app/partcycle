//! A user's stored rides in memory, to compare many new ones with them.

use std::collections::{BTreeMap, HashSet};

use domain::{activity::Source, ride::RideSpan};
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use super::store::NewActivity;
use crate::error::ApiError;

/// How a ride relates to those of a [`Timeline`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// Nothing overlaps.
    Free,
    /// The same ride is already there.
    Duplicate,
    /// Overlaps others without being the same ride.
    Overlap,
}

/// The rides of one user, compared by the rule of
/// [`find_clash`](super::store::find_clash) but without a query per ride: a
/// Strava export has thousands of them.
#[derive(Debug)]
pub struct Timeline {
    source: Source,
    /// Ids of the stored rides that came from `source`.
    external_ids: HashSet<String>,
    /// By start time. Stored rides never overlap, so they are sorted by
    /// their end, too. Those without duration are left out: nothing can
    /// overlap them.
    spans: BTreeMap<OffsetDateTime, RideSpan>,
}

#[derive(sqlx::FromRow)]
struct Stored {
    #[sqlx(flatten)]
    span: RideSpan,
    /// Only for rides of the timeline's source.
    external_id: Option<String>,
}

impl Timeline {
    /// Loads the user's rides to compare rides of `source` with. Run
    /// [`lock_user`](super::store::lock_user) first if rides are stored
    /// based on the answer.
    pub async fn load(
        db: &mut PgConnection,
        user_id: Uuid,
        source: Source,
    ) -> Result<Self, ApiError> {
        let stored: Vec<Stored> = sqlx::query_as(
            "SELECT started_at, ended_at, distance,
                    CASE WHEN source = $2 THEN external_id END AS external_id
             FROM activity WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(source)
        .fetch_all(db)
        .await?;
        let mut timeline = Self {
            source,
            external_ids: HashSet::new(),
            spans: BTreeMap::new(),
        };
        for ride in stored {
            timeline.insert(ride.span, ride.external_id);
        }
        Ok(timeline)
    }

    pub fn place(&self, new: &NewActivity) -> Placement {
        debug_assert_eq!(new.source, self.source);
        if let Some(id) = &new.external_id
            && self.external_ids.contains(id)
        {
            return Placement::Duplicate;
        }
        let span = new.span();
        // Rides that only touch do not overlap, but one without duration
        // must not sit at the start of another one either.
        let mut overlapping = self
            .spans
            .range(..=span.ended_at)
            .rev()
            .map(|(_, other)| other)
            .skip_while(|other| {
                other.started_at == span.ended_at && span.started_at < span.ended_at
            })
            .take_while(|other| other.ended_at > span.started_at);
        match (overlapping.next(), overlapping.next()) {
            (None, _) => Placement::Free,
            (Some(other), None) if other.same_ride(span) => Placement::Duplicate,
            _ => Placement::Overlap,
        }
    }

    /// Adds a ride that is [`Free`](Placement::Free).
    pub fn add(&mut self, new: &NewActivity) {
        self.insert(new.span(), new.external_id.clone());
    }

    fn insert(&mut self, span: RideSpan, external_id: Option<String>) {
        self.external_ids.extend(external_id);
        if span.started_at < span.ended_at {
            self.spans.insert(span.started_at, span);
        }
    }
}
