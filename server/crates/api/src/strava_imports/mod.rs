//! Importing a Strava bulk export in two steps.
//!
//! 1. `POST /v1/strava-imports` uploads the export ZIP. It waits in the
//!    spool folder or a bucket (`storage`) for a background job
//!    ([`ReadExportWorker`]), which reads and deletes it; the parsed ride summaries wait in
//!    `strava_import` for at most a day. One import per user runs at a time.
//!    Or the client reads the export itself and sends only what it holds to
//!    `POST /v1/strava-imports/parsed`, as the web app does in the browser.
//! 2. `GET /v1/strava-imports/{id}` shows the bikes found in the export with
//!    their rides and a suggested app bike, and
//!    `POST /v1/strava-imports/{id}/apply` stores the rides with the user's
//!    mapping: each Strava bike goes to an existing bike, a new bike or no
//!    bike. Rides already in the app are skipped, so a second export later
//!    only adds what is new.

mod apply;
mod bucket;
mod http;
mod parsed;
mod preview;
mod read;
mod spool;
mod storage;
mod store;

pub use bucket::Bucket;
pub use http::router;
pub use read::{ReadExport, ReadExportWorker};
pub(crate) use storage::{clean, remove as remove_export};
pub(crate) use store::{delete_expired, unread};
