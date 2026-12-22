//! Passwordless login with a one-time code sent by email.
//!
//! 1. `POST /v1/login-codes {email}` creates a 6-digit code, stores its hash
//!    and mails the code. The response is the same whether or not an account
//!    exists, so the endpoint does not reveal registered addresses.
//! 2. `POST /v1/sessions {login_code_id, code}` checks the code. On success the
//!    account is created if needed and a session is created. The session token
//!    is returned in the body (for apps) and as an HttpOnly cookie (for the web).
//! 3. `DELETE /v1/sessions/current` logs out, `GET /v1/users/me` returns the
//!    user and `PATCH /v1/users/me` changes their settings (unit system).
//!
//! Requests carry the token as `Authorization: Bearer <token>` or in the cookie.
//! The database only stores SHA-256 hashes of codes and tokens.

mod hash;
mod http;
mod session;
mod store;
mod user;

pub use hash::token_hash;
pub use http::router;
pub use session::{CurrentUser, SESSION_COOKIE};
pub use user::{UnitSystem, User};

/// How long a login code is valid.
pub const CODE_TTL_MINUTES: i32 = 10;
/// Wrong guesses allowed per code before it is burnt.
pub const MAX_CODE_ATTEMPTS: i32 = 5;
/// Codes that can be requested per email address and hour.
pub const MAX_CODES_PER_HOUR: i64 = 5;
/// Session lifetime; extended on use, so active devices stay logged in.
pub const SESSION_TTL_DAYS: i32 = 30;
