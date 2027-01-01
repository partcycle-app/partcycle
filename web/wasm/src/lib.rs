//! Reading a Strava export in the browser, compiled to WebAssembly.
//!
//! Only connects the crate `import` to JavaScript: the web app runs this in
//! a worker (`web/src/lib/imports/strava.worker.ts`) and sends the server
//! the rides instead of the archive. What another platform needs as well
//! belongs into `import`.

use std::{
    cell::{Cell, RefCell},
    io::{Error, ErrorKind, Read, Result as IoResult, Seek, SeekFrom},
    sync::{Arc, atomic::Ordering},
};

use import::strava::{self, Export, ExportRide, Progress};
use js_sys::{Function, Uint8Array};
use wasm_bindgen::prelude::*;

/// Reads the export of `size` bytes and returns its content as JSON, the
/// body of `POST /v1/strava-imports/parsed`.
///
/// `read(offset, length)` returns that part of the archive as a
/// `Uint8Array`. `on_progress(done, total)` hears how many original files
/// were read of those to read. Throws the code of an
/// [`ExportError`](strava::ExportError) as a string, or `file_read_failed` if
/// `read` threw.
#[wasm_bindgen(js_name = readExport)]
pub fn read_export(size: u64, read: Function, on_progress: Function) -> Result<String, JsValue> {
    let progress = Arc::new(Progress::default());
    BLOB.set(Some(Blob {
        size,
        read,
        on_progress,
        progress: progress.clone(),
        window: RefCell::default(),
        reported: Cell::new(0),
        failed: Cell::new(false),
    }));
    let export = strava::read_archive(|| Ok(Handle(0)), &progress);
    let failed = BLOB.take().is_some_and(|blob| blob.failed.get());
    if failed {
        // Else rides would silently miss what their files say.
        return Err("file_read_failed".into());
    }
    let export = export.map_err(|err| JsValue::from(err.code()))?;
    serde_json::to_string(&representable(export)).map_err(|err| err.to_string().into())
}

/// Leaves out rides that JSON has no form for, and counts them as unreadable.
fn representable(mut export: Export) -> Export {
    let all = export.rides.len();
    export.rides.retain(has_json);
    export.unreadable += all - export.rides.len();
    export
}

/// Whether the date fits RFC 3339 and all numbers are finite.
fn has_json(ride: &ExportRide) -> bool {
    let numbers = [ride.distance, ride.moving_time, ride.elapsed_time]
        .into_iter()
        .chain(ride.elevation_gain)
        .chain(ride.elevation_loss)
        .chain(ride.start.iter().flat_map(|start| [start.lat, start.lon]));
    (0..=9999).contains(&ride.started_at.year()) && numbers.into_iter().all(f64::is_finite)
}

/// Bytes read at once. Each call to JavaScript costs far more than the bytes
/// do, and `import` asks for some 10 KB at a time. About one original file.
const WINDOW: u64 = 256 * 1024;

/// The archive on the JavaScript side.
struct Blob {
    size: u64,
    read: Function,
    on_progress: Function,
    progress: Arc<Progress>,
    /// The part read last, and where it starts.
    window: RefCell<(u64, Vec<u8>)>,
    /// Files done when `on_progress` was last called.
    reported: Cell<usize>,
    /// Whether `read` ever threw.
    failed: Cell<bool>,
}

thread_local! {
    /// The archive being read. JavaScript values cannot move between threads,
    /// while `import` expects sources that can, so handles look it up here.
    static BLOB: RefCell<Option<Blob>> = const { RefCell::new(None) };
}

impl Blob {
    /// Copies what the window holds from `offset` on, after moving it there
    /// if need be. 0 at the end of the archive.
    fn read(&self, offset: u64, buf: &mut [u8]) -> IoResult<usize> {
        self.report();
        let mut window = self.window.borrow_mut();
        if held(&window, offset).is_empty() && offset < self.size {
            *window = (offset, self.fetch(offset)?);
        }
        held(&window, offset).read(buf)
    }

    /// Up to [`WINDOW`] bytes from JavaScript, fewer only at the end.
    fn fetch(&self, offset: u64) -> IoResult<Vec<u8>> {
        let length = self.size.saturating_sub(offset).min(WINDOW);
        self.read
            .call2(
                &JsValue::NULL,
                &(offset as f64).into(),
                &(length as f64).into(),
            )
            .ok()
            .and_then(|bytes| bytes.dyn_into::<Uint8Array>().ok())
            .map(|bytes| bytes.to_vec())
            .filter(|bytes| bytes.len() as u64 == length)
            .ok_or_else(|| {
                self.failed.set(true);
                Error::other("reading the file failed")
            })
    }

    fn report(&self) {
        let done = self.progress.done.load(Ordering::Relaxed);
        if self.reported.replace(done) != done {
            let total = self.progress.total.load(Ordering::Relaxed);
            // Showing it is not worth failing over.
            let _ignored = self
                .on_progress
                .call2(&JsValue::NULL, &done.into(), &total.into());
        }
    }
}

/// What a window holds from `offset` on, nothing if it is elsewhere.
fn held((start, bytes): &(u64, Vec<u8>), offset: u64) -> &[u8] {
    offset
        .checked_sub(*start)
        .and_then(|skip| bytes.get(usize::try_from(skip).ok()?..))
        .unwrap_or_default()
}

/// A position in the archive.
struct Handle(u64);

impl Read for Handle {
    fn read(&mut self, buf: &mut [u8]) -> IoResult<usize> {
        let n =
            BLOB.with_borrow(|blob| blob.as_ref().ok_or(ErrorKind::NotFound)?.read(self.0, buf))?;
        self.0 += n as u64;
        Ok(n)
    }
}

impl Seek for Handle {
    fn seek(&mut self, pos: SeekFrom) -> IoResult<u64> {
        let position = match pos {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.0.checked_add_signed(n),
            SeekFrom::End(n) => BLOB
                .with_borrow(|blob| blob.as_ref().map(|blob| blob.size))
                .and_then(|size| size.checked_add_signed(n)),
        };
        self.0 = position.ok_or(ErrorKind::InvalidInput)?;
        Ok(self.0)
    }
}

#[cfg(test)]
mod tests {
    use import::{Point, RideType};
    use time::macros::datetime;

    use super::*;

    #[test]
    fn window_holds_its_part_only() {
        let window = (10, vec![1, 2, 3]);
        assert_eq!(held(&window, 10), [1, 2, 3]);
        assert_eq!(held(&window, 12), [3]);
        assert_eq!(held(&window, 13), b"");
        assert_eq!(held(&window, 14), b"");
        assert_eq!(held(&window, 9), b"");
    }

    #[test]
    fn leaves_out_what_json_cannot_hold() {
        let ride = ExportRide {
            external_id: "1".to_owned(),
            gear: None,
            r#type: RideType::Ride,
            name: None,
            started_at: datetime!(2024-09-01 08:00 UTC),
            distance: 20_000.0,
            moving_time: 3600.0,
            elapsed_time: 3600.0,
            elevation_gain: None,
            elevation_loss: None,
            start: None,
        };
        let export = representable(Export {
            rides: vec![
                ride.clone(),
                ExportRide {
                    started_at: datetime!(-9999-12-31 08:00 UTC),
                    ..ride.clone()
                },
                ExportRide {
                    start: Some(Point {
                        lat: f64::NAN,
                        lon: 11.0,
                    }),
                    ..ride.clone()
                },
            ],
            unreadable: 1,
            ..Export::default()
        });
        assert_eq!(export.rides, [ride]);
        assert_eq!(export.unreadable, 3);
    }
}
