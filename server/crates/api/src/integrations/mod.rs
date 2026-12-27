//! Links to accounts at other services that rides come from automatically.
//!
//! Intervals.icu is the first provider; Garmin, Wahoo or COROS may follow.
//! What every provider shares lives here: the endpoints under
//! `/v1/integrations`, sealed credentials, the OAuth flow with PKCE, the
//! link's state and syncing. A provider only implements
//! [`Service`](provider::Service) in its own module.
//!
//! Linking normally goes through OAuth:
//!
//! 1. `POST /v1/integrations/{provider}/authorizations` returns the
//!    provider's URL to send the user to (with `state` and a PKCE challenge).
//! 2. The provider redirects to our web app with `code` and `state`, which
//!    passes them to `PUT /v1/integrations/{provider}`. We trade the code
//!    for an access token and keep it sealed (see [`crate::crypto`]).
//!
//! Self-hosted servers can allow linking with a personal API key instead
//! where the provider has them (`INTERVALS_ALLOW_API_KEY`); Intervals' API
//! terms reserve those for personal use, so a shared server must use OAuth.

mod http;
pub mod intervals;
mod link;
pub mod provider;
mod registry;
mod setup;
mod store;
pub mod sync;

pub use http::router;
pub(crate) use link::{access_tokens, revoke};
pub use registry::Integrations;
