//! Passwordless login with a one-time code sent by email.
//!
//! 1. `POST /v1/login-codes {email}` creates a 6-digit code, stores its hash
//!    and mails the code. The response is the same whether or not an account
//!    exists, so the endpoint does not reveal registered addresses.
//! 2. `POST /v1/sessions {login_code_id, code}` checks the code. On success the
//!    account is created if needed and a session is created. The session token
//!    is returned in the body (for apps) or, with `token_in: cookie`, set as an
//!    HttpOnly cookie that scripts cannot read (for the web).
//! 3. `DELETE /v1/sessions/current` logs out, `DELETE /v1/sessions` does so on
//!    all devices. `GET /v1/users/me` returns the
//!    user and `PATCH /v1/users/me` changes their settings (unit system).
//!
//! Requests carry the token as `Authorization: Bearer <token>` or in the cookie.
//! The database only stores SHA-256 hashes of codes and tokens.

mod allowed;
mod client;
mod hash;
mod http;
mod session;
mod store;
mod user;

pub use allowed::AllowedEmails;
pub(crate) use client::ClientAddr;
pub use hash::token_hash;
pub use http::router;
pub(crate) use session::cleared_cookie;
pub use session::{CurrentUser, cookie_name};
pub(crate) use store::{delete_expired_sessions, delete_old_codes, delete_user};
pub use user::{UnitSystem, User};

/// How long a login code is valid.
pub const CODE_TTL_MINUTES: i32 = 10;
/// Wrong guesses allowed per code before it is burnt.
pub const MAX_CODE_ATTEMPTS: i32 = 5;
/// Codes that can be requested per hour for one email address by one client.
pub const MAX_CODES_PER_HOUR: i64 = 5;
/// The same by all clients together, so that one client cannot use up the
/// codes of somebody else's address.
pub const MAX_CODES_PER_ADDRESS: i64 = 15;
/// Codes one client can request per hour, for any address. Some clients are
/// many people: a company, a campsite, a mobile network.
pub const MAX_CODES_PER_CLIENT: i64 = 30;
/// Codes the server mails per hour altogether.
pub const MAX_CODES_TOTAL: i64 = 500;
/// Session lifetime; extended on use, so active devices stay logged in.
pub const SESSION_TTL_DAYS: i32 = 30;
/// How often the use of a session is noted at most.
pub const SESSION_SEEN_EVERY_MINUTES: i32 = 5;
