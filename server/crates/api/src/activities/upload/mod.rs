//! `POST /v1/activities/import`: upload FIT, GPX or TCX files (plain or
//! gzipped). Every file is parsed, its rides are stored as summaries and the
//! file is dropped. The bike choice applies to the whole upload.

mod http;
mod memory;
mod slots;
pub mod store;

pub(crate) use http::announced_size;
pub use http::{MAX_UPLOAD_BYTES, router};
pub use memory::UploadMemory;
pub use slots::UploadSlots;
