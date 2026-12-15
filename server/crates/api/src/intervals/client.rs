//! A small client for the parts of the Intervals.icu API we use: the OAuth
//! code exchange, the athlete, gear and the activity list.
//!
//! Field names follow Intervals' OpenAPI description
//! (`https://intervals.icu/api/v1/docs`). Unknown fields are ignored, and
//! the activity list asks only for the fields we keep.

use std::{sync::Arc, time::Duration};

use reqwest::{StatusCode, Url, header};
use serde::{Deserialize, Serialize};

/// How we authenticate as an athlete.
#[derive(Clone)]
pub enum Credentials {
    /// Access token from the OAuth flow (`Authorization: Bearer`).
    Token(String),
    /// The athlete's personal API key (basic auth, user `API_KEY`).
    ApiKey(String),
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Token(_) => "Token(..)",
            Self::ApiKey(_) => "ApiKey(..)",
        })
    }
}

#[derive(Debug)]
pub enum Error {
    /// 401/403: the token or key no longer works (revoked, deleted app).
    Unauthorized,
    /// 404 for the athlete or a resource.
    NotFound,
    /// 429: retry after this many seconds.
    RateLimited(u64),
    /// Anything else: network trouble, 5xx, a body we can't read.
    Other(anyhow::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("Intervals.icu rejected the credentials"),
            Self::NotFound => f.write_str("not found on Intervals.icu"),
            Self::RateLimited(s) => write!(f, "rate limited by Intervals.icu, retry in {s} s"),
            Self::Other(err) => write!(f, "Intervals.icu request failed: {err:#}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(err: reqwest::Error) -> Self {
        Self::Other(err.into())
    }
}

/// The athlete behind a token or key.
#[derive(Debug, Clone, Deserialize)]
pub struct Athlete {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
}

/// Answer of the token endpoint.
#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    #[serde(default)]
    pub scope: Option<String>,
    pub athlete: Athlete,
}

/// A piece of gear. Components (`component: true`) and non-bikes are of no
/// interest to us; we only map bikes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gear {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub component: bool,
    /// Retirement date (`YYYY-MM-DD`), if retired.
    #[serde(default)]
    pub retired: Option<String>,
    /// Metres.
    #[serde(default)]
    pub distance: Option<f64>,
    #[serde(default)]
    pub activities: Option<i64>,
}

impl Gear {
    pub fn is_bike(&self) -> bool {
        self.kind.as_deref() == Some("Bike") && !self.component
    }
}

/// Gear as it appears on an activity.
#[derive(Debug, Clone, Deserialize)]
pub struct ActivityGear {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
}

/// One entry of the activity list. Strava-synced activities come as stubs
/// with only `id`, `start_date_local`, `source` and `_note`: Strava's terms
/// do not let Intervals pass them on.
#[derive(Debug, Clone, Deserialize)]
pub struct Activity {
    pub id: String,
    /// UTC, e.g. `2026-12-01T08:15:00Z`.
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    /// Metres.
    #[serde(default)]
    pub distance: Option<f64>,
    /// Seconds.
    #[serde(default)]
    pub moving_time: Option<i64>,
    #[serde(default)]
    pub elapsed_time: Option<i64>,
    /// Metres.
    #[serde(default)]
    pub total_elevation_gain: Option<f64>,
    #[serde(default)]
    pub trainer: Option<bool>,
    #[serde(default)]
    pub gear: Option<ActivityGear>,
    /// Where Intervals got it: `GARMIN_CONNECT`, `WAHOO`, `UPLOAD`, `STRAVA` …
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub device_name: Option<String>,
    /// Set on stubs, e.g. "STRAVA activities are not available via the API".
    #[serde(default, rename = "_note")]
    pub note: Option<String>,
}

impl Activity {
    /// A stub Intervals may not pass on (Strava, maybe Garmin later): it has
    /// a note and none of the numbers.
    pub fn is_withheld(&self) -> bool {
        self.note.as_deref().is_some_and(|n| !n.is_empty())
            || self
                .source
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case("strava"))
                && self.start_date.is_none()
    }
}

/// The fields we ask for in activity lists: less to send and to parse.
pub const ACTIVITY_FIELDS: &str = "id,start_date,type,name,distance,moving_time,elapsed_time,\
total_elevation_gain,trainer,gear,source,device_name,_note";

/// OAuth app registered with Intervals.icu.
#[derive(Debug, Clone)]
pub struct OAuthApp {
    pub client_id: String,
    pub client_secret: String,
    /// Where Intervals sends the user back to: a page of our web app, which
    /// passes `code` and `state` on to the API.
    pub redirect_uri: String,
}

/// Scopes we ask for: reading activities (gear comes with them).
pub const SCOPE: &str = "ACTIVITY:READ";

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base: Arc<Url>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base", &self.base.as_str())
            .finish()
    }
}

impl Client {
    /// A client for the API at `base` (`https://intervals.icu`, or a fake
    /// server in tests).
    pub fn new(base: Url) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .tls_backend_preconfigured(tls_config()?)
            .user_agent(concat!("flint/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            .build()?;
        Ok(Self {
            http,
            base: Arc::new(base),
        })
    }

    fn url(&self, path: &str) -> Url {
        self.base.join(path).expect("static API paths are valid")
    }

    /// Where to send the user to grant access.
    pub fn authorize_url(&self, app: &OAuthApp, state: &str, code_challenge: &str) -> Url {
        let mut url = self.url("/oauth/authorize");
        url.query_pairs_mut()
            .append_pair("client_id", &app.client_id)
            .append_pair("redirect_uri", &app.redirect_uri)
            .append_pair("scope", SCOPE)
            .append_pair("state", state)
            .append_pair("code_challenge", code_challenge)
            .append_pair("code_challenge_method", "S256");
        url
    }

    /// Trades the code from the redirect for an access token. Codes are
    /// valid for two minutes.
    pub async fn exchange_code(
        &self,
        app: &OAuthApp,
        code: &str,
        code_verifier: &str,
    ) -> Result<TokenResponse, Error> {
        let res = self
            .http
            .post(self.url("/api/oauth/token"))
            .form(&[
                ("client_id", app.client_id.as_str()),
                ("client_secret", app.client_secret.as_str()),
                ("code", code),
                ("code_verifier", code_verifier),
            ])
            .send()
            .await?;
        // A bad or expired code is a 4xx from the token endpoint.
        if res.status().is_client_error() && res.status() != StatusCode::TOO_MANY_REQUESTS {
            return Err(Error::Unauthorized);
        }
        Ok(check(res)?.json().await?)
    }

    fn get(&self, creds: &Credentials, path: &str) -> reqwest::RequestBuilder {
        let req = self.http.get(self.url(path));
        match creds {
            Credentials::Token(token) => req.bearer_auth(token),
            Credentials::ApiKey(key) => req.basic_auth("API_KEY", Some(key)),
        }
    }

    /// The athlete the credentials belong to. `athlete_id` is `0` for "me".
    pub async fn athlete(&self, creds: &Credentials, athlete_id: &str) -> Result<Athlete, Error> {
        let res = self
            .get(creds, &format!("/api/v1/athlete/{}", seg(athlete_id)))
            .send()
            .await?;
        Ok(check(res)?.json().await?)
    }

    /// All gear of the athlete, bikes and others, retired ones included.
    pub async fn gear(&self, creds: &Credentials, athlete_id: &str) -> Result<Vec<Gear>, Error> {
        let res = self
            .get(creds, &format!("/api/v1/athlete/{}/gear", seg(athlete_id)))
            .send()
            .await?;
        Ok(check(res)?.json().await?)
    }

    /// Activities that started between the two local dates (inclusive,
    /// `YYYY-MM-DD`), newest first.
    pub async fn activities(
        &self,
        creds: &Credentials,
        athlete_id: &str,
        oldest: &str,
        newest: &str,
    ) -> Result<Vec<Activity>, Error> {
        let res = self
            .get(
                creds,
                &format!("/api/v1/athlete/{}/activities", seg(athlete_id)),
            )
            .query(&[
                ("oldest", oldest),
                ("newest", newest),
                ("fields", ACTIVITY_FIELDS),
            ])
            .send()
            .await?;
        Ok(check(res)?.json().await?)
    }

    /// Revokes our app's access for the athlete (OAuth only). Also stops
    /// webhooks for them.
    pub async fn disconnect(&self, token: &str) -> Result<(), Error> {
        let res = self
            .http
            .delete(self.url("/api/v1/disconnect-app"))
            .bearer_auth(token)
            .send()
            .await?;
        check(res)?;
        Ok(())
    }
}

/// TLS for outgoing connections: aws-lc-rs, which offers the post-quantum
/// hybrid key exchange X25519MLKEM768 first, and the webpki root store.
fn tls_config() -> anyhow::Result<rustls::ClientConfig> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    Ok(rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(roots)
    .with_no_client_auth())
}

/// Athlete ids are short alphanumerics (`i12345`); anything else must not
/// change the path.
fn seg(id: &str) -> String {
    id.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}

fn check(res: reqwest::Response) -> Result<reqwest::Response, Error> {
    match res.status() {
        s if s.is_success() => Ok(res),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Error::Unauthorized),
        StatusCode::NOT_FOUND => Err(Error::NotFound),
        StatusCode::TOO_MANY_REQUESTS => {
            let retry_after = res
                .headers()
                .get(header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(60);
            Err(Error::RateLimited(retry_after))
        }
        s => Err(Error::Other(anyhow::anyhow!("unexpected status {s}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_is_withheld() {
        let stub: Activity = serde_json::from_str(
            r#"{"id":"i1","icu_athlete_id":"i9","start_date_local":"2026-12-01T09:00:00",
                "source":"STRAVA","_note":"STRAVA activities are not available via the API"}"#,
        )
        .unwrap();
        assert!(stub.is_withheld());
        let full: Activity = serde_json::from_str(
            r#"{"id":"i2","start_date":"2026-12-01T08:00:00Z","type":"Ride","distance":1000.5,
                "moving_time":300,"elapsed_time":320,"source":"GARMIN_CONNECT",
                "gear":{"id":"b1","name":"Gravel","distance":1}}"#,
        )
        .unwrap();
        assert!(!full.is_withheld());
        assert_eq!(full.gear.unwrap().id, "b1");
    }

    #[test]
    fn tls_prefers_post_quantum_key_exchange() {
        let config = tls_config().unwrap();
        let first = config.crypto_provider().kx_groups[0].name();
        assert_eq!(first, rustls::NamedGroup::X25519MLKEM768);
    }

    #[test]
    fn path_segment_is_sanitised() {
        assert_eq!(seg("i123"), "i123");
        assert_eq!(seg("0"), "0");
        assert_eq!(seg("../x?y"), "xy");
    }
}
