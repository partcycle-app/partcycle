//! Intervals.icu, the first provider: it collects rides straight from
//! Garmin, Wahoo, COROS and others, and we read them from there.
//!
//! Linking itself is shared (see [`crate::integrations`]); this module only
//! knows how to talk to Intervals.

pub mod client;

use axum::http::StatusCode;
use domain::activity::{ActivityType, Source};
use serde::Deserialize;
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};

use super::provider::{
    Account, Grant, Linked, Remote, RemoteBike, Service, UpstreamError, same_secret,
};
use crate::{
    activities::store::NewActivity,
    error::ApiError,
    fields::{MAX_NAME_LEN, saturating_i64},
};
use client::{Client, Credentials, OAuthApp};

pub const DEFAULT_BASE_URL: &str = "https://intervals.icu";

/// What the server knows to talk to Intervals.icu. No `Debug`, as it holds
/// secrets.
#[derive(Clone)]
pub struct Intervals {
    pub client: Client,
    /// Our registered OAuth app; `None`: OAuth linking is off.
    pub oauth: Option<OAuthApp>,
    /// Whether users may link with a personal API key (self-hosting).
    pub allow_api_key: bool,
    /// Shared secret of the webhooks from our OAuth app; `None`: webhooks
    /// off, syncing only on schedule.
    pub webhook_secret: Option<String>,
}

impl Intervals {
    /// Linking switched off (no OAuth app, no API keys).
    pub fn disabled() -> Self {
        Self {
            client: Client::new(DEFAULT_BASE_URL.parse().expect("valid URL"))
                .expect("HTTP client builds"),
            oauth: None,
            allow_api_key: false,
            webhook_secret: None,
        }
    }
}

impl From<client::Athlete> for Account {
    fn from(a: client::Athlete) -> Self {
        Self {
            id: a.id,
            name: a.name,
        }
    }
}

impl Service for Intervals {
    fn oauth_enabled(&self) -> bool {
        self.oauth.is_some()
    }

    fn api_key_allowed(&self) -> bool {
        self.allow_api_key
    }

    fn authorize_url(&self, state: &str, code_challenge: &str) -> Option<String> {
        let app = self.oauth.as_ref()?;
        Some(self.client.authorize_url(app, state, code_challenge).into())
    }

    async fn exchange_code(&self, code: &str, verifier: &str) -> Result<Grant, UpstreamError> {
        let app = self
            .oauth
            .as_ref()
            .ok_or_else(|| UpstreamError::Other(anyhow::anyhow!("OAuth is off")))?;
        let token = self.client.exchange_code(app, code, verifier).await?;
        Ok(Grant {
            access_token: token.access_token,
            scope: token.scope,
            account: token.athlete.into(),
        })
    }

    async fn check_api_key(&self, key: &str) -> Result<Account, UpstreamError> {
        // Athlete id 0 is "whoever the key belongs to".
        let athlete = self
            .client
            .athlete(&Credentials::ApiKey(key.to_owned()), "0")
            .await?;
        Ok(athlete.into())
    }

    async fn revoke(&self, token: &str) -> Result<(), UpstreamError> {
        self.client.disconnect(token).await
    }

    async fn gear(&self, linked: &Linked) -> Result<Vec<RemoteBike>, UpstreamError> {
        let gear = self
            .client
            .gear(&linked.credentials, &linked.account_id)
            .await?;
        Ok(gear
            .into_iter()
            .filter(client::Gear::is_bike)
            .map(|g| RemoteBike {
                id: g.id,
                name: g.name,
                retired: g.retired.is_some(),
                distance: g.distance,
            })
            .collect())
    }

    /// Intervals filters by the athlete's local date, so a day of margin on
    /// both ends covers every time zone.
    async fn activities(
        &self,
        linked: &Linked,
        from: Option<time::Date>,
    ) -> Result<Vec<Remote>, UpstreamError> {
        let today = OffsetDateTime::now_utc().date();
        let oldest = from
            .map(|d| d - Duration::days(1))
            .unwrap_or(time::macros::date!(1970 - 01 - 01));
        let newest = today + Duration::days(1);
        let list = self
            .client
            .activities(
                &linked.credentials,
                &linked.account_id,
                &oldest.to_string(),
                &newest.to_string(),
            )
            .await?;
        Ok(list.into_iter().map(remote).collect())
    }

    fn webhook_accounts(&self, body: &serde_json::Value) -> Result<Vec<String>, ApiError> {
        let Some(expected) = &self.webhook_secret else {
            return Err(ApiError::not_found());
        };
        // Plain data into a fixed struct: nothing in it picks types or runs code.
        let payload =
            WebhookPayload::deserialize(body).map_err(|_| ApiError::invalid("invalid_body"))?;
        if !same_secret(&payload.secret, expected) {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "invalid_webhook_secret",
            ));
        }
        Ok(payload
            .events
            .into_iter()
            .filter(|e| e.kind.starts_with("ACTIVITY_"))
            .map(|e| e.athlete_id)
            .collect())
    }
}

/// What Intervals posts to the webhook URL set on our app's page there.
#[derive(Debug, Deserialize)]
struct WebhookPayload {
    /// The secret from our app's page at Intervals.
    secret: String,
    #[serde(default)]
    events: Vec<WebhookEvent>,
}

#[derive(Debug, Deserialize)]
struct WebhookEvent {
    athlete_id: String,
    /// E.g. `ACTIVITY_UPLOADED`, `ACTIVITY_ANALYZED`, `ACTIVITY_UPDATED`.
    #[serde(rename = "type")]
    kind: String,
}

/// Our view of one entry of Intervals' activity list.
fn remote(a: client::Activity) -> Remote {
    if a.is_withheld() {
        return Remote::Withheld {
            started_on: local_day(&a),
            id: a.id,
            origin: a.source,
        };
    }
    let Some(r#type) = a
        .kind
        .as_deref()
        .and_then(|k| ride_type(k, a.trainer.unwrap_or(false)))
    else {
        return Remote::NotRide;
    };
    let Some(started_at) = a
        .start_date
        .as_deref()
        .and_then(|s| OffsetDateTime::parse(s, &Rfc3339).ok())
    else {
        return Remote::Invalid;
    };
    let moving_time = a.moving_time.unwrap_or(0).max(0);
    Remote::Ride(NewActivity {
        bike_id: None,
        r#type,
        name: a
            .name
            .as_deref()
            .map(|n| n.trim().chars().take(MAX_NAME_LEN).collect()),
        started_at,
        distance: saturating_i64(a.distance.unwrap_or(0.0).round()),
        moving_time,
        elapsed_time: a.elapsed_time.unwrap_or(moving_time).max(moving_time),
        elevation_gain: a
            .total_elevation_gain
            .map(|e| saturating_i64(e.round().max(0.0))),
        elevation_loss: a
            .total_elevation_loss
            .map(|e| saturating_i64(e.round().max(0.0))),
        start: None,
        source: Source::Intervals,
        external_id: Some(a.id),
        source_gear_id: a.gear.map(|g| g.id),
        origin: a.source,
        device_name: a
            .device_name
            .as_deref()
            .map(|d| d.trim().chars().take(MAX_NAME_LEN).collect()),
    })
}

/// Our activity type for an Intervals type; `None` for other sports.
pub fn ride_type(kind: &str, trainer: bool) -> Option<ActivityType> {
    let t = match kind {
        "VirtualRide" => ActivityType::VirtualRide,
        "Ride" | "TrackRide" | "Cyclocross" | "Velomobile" | "Handcycle" => ActivityType::Ride,
        "GravelRide" => ActivityType::GravelRide,
        "MountainBikeRide" => ActivityType::MtbRide,
        "EBikeRide" => ActivityType::EBikeRide,
        "EMountainBikeRide" => ActivityType::EMtbRide,
        _ => return None,
    };
    // On a trainer nothing but the drivetrain wears.
    Some(if trainer {
        ActivityType::VirtualRide
    } else {
        t
    })
}

fn local_day(a: &client::Activity) -> Option<time::Date> {
    a.start_date
        .as_deref()
        .and_then(|s| s.get(..10))
        .and_then(|d| {
            time::Date::parse(d, time::macros::format_description!("[year]-[month]-[day]")).ok()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ride_types() {
        assert_eq!(ride_type("Ride", false), Some(ActivityType::Ride));
        assert_eq!(ride_type("Ride", true), Some(ActivityType::VirtualRide));
        assert_eq!(
            ride_type("VirtualRide", false),
            Some(ActivityType::VirtualRide)
        );
        assert_eq!(
            ride_type("GravelRide", false),
            Some(ActivityType::GravelRide)
        );
        assert_eq!(
            ride_type("MountainBikeRide", false),
            Some(ActivityType::MtbRide)
        );
        assert_eq!(
            ride_type("EMountainBikeRide", false),
            Some(ActivityType::EMtbRide)
        );
        assert_eq!(ride_type("Run", false), None);
        assert_eq!(ride_type("Run", true), None);
    }
}
