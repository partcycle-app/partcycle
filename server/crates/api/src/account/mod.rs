//! The account as a whole: taking all of its data along and deleting it.
//!
//! Both reach into every area, so this sits on top of them, and both have to
//! learn about each new table with data of users: `tests/account.rs` fails
//! until it is exported or listed there with the reason why not.

mod delete;
mod export;
mod http;

pub use http::router;
