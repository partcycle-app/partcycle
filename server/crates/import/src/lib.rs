//! Reading rides from activity files: FIT, GPX and TCX, plain or gzipped.
//!
//! A file becomes one summary per ride; nothing of the track is kept. Parsing
//! is pure, synchronous and independent of the HTTP layer, so callers decide
//! where it runs (blocking pool, worker threads, a job).

// This crate parses files that users upload, so a panic or a silent overflow
// on malformed input is a bug: index with `get`, use checked arithmetic.
#![cfg_attr(
    not(test),
    warn(
        clippy::arithmetic_side_effects,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::string_slice
    )
)]
#![cfg_attr(
    test,
    allow(clippy::float_cmp, reason = "tests compare values that parse exactly")
)]

pub mod fit;
pub mod strava;
pub mod track;

use std::{
    io::Read,
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

/// Kind of ride, as far as a file or export tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RideType {
    Ride,
    GravelRide,
    MtbRide,
    EBikeRide,
    EMtbRide,
    /// Indoor on a trainer.
    VirtualRide,
}

/// A position in WGS 84 degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
}

/// File format, detected from the content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Fit,
    Gpx,
    Tcx,
}

/// Largest file we parse after decompression. Long multi-day FIT files stay
/// well below this; it guards against gzip bombs.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Most rides read from one file. Usually there is one, a few in multisport
/// files.
pub const MAX_RIDES_PER_FILE: usize = 100;

/// Most bytes parsed for one call of [`parse_many`], after decompression.
pub const MAX_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// What a file says about one ride.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub started_at: OffsetDateTime,
    /// Metres.
    pub distance: f64,
    /// Seconds in motion.
    pub moving_time: f64,
    /// Seconds from start to end, pauses included.
    pub elapsed_time: f64,
    /// Metres climbed, if the file has elevation data.
    pub elevation_gain: Option<f64>,
    /// Metres descended, if the file has elevation data.
    pub elevation_loss: Option<f64>,
    pub start: Option<Point>,
    /// `None` if the activity is not a ride (a run, a swim, ...).
    pub r#type: Option<RideType>,
    pub name: Option<String>,
}

/// A parsed file: its format, a stable id derived from its content and the
/// rides in it (usually one).
#[derive(Debug)]
pub struct ParsedFile {
    pub format: Format,
    /// SHA-256 of the (decompressed) content, hex.
    pub content_hash: String,
    pub activities: Vec<Summary>,
}

impl ParsedFile {
    /// The external id of the `n`-th activity: the content hash, with a
    /// suffix for every activity after the first (multisport files).
    pub fn external_id(&self, n: usize) -> String {
        if n == 0 {
            self.content_hash.clone()
        } else {
            format!("{}#{n}", self.content_hash)
        }
    }
}

/// Why a file could not be imported. The code goes to the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileError {
    /// Neither FIT, GPX nor TCX (plain or gzip).
    Unsupported,
    /// Recognised, but broken or without a summary.
    Invalid,
    /// No time stamps, so the ride cannot be placed in time.
    NoTimestamps,
    /// Larger than [`MAX_FILE_BYTES`] after decompression, or more rides than
    /// [`MAX_RIDES_PER_FILE`].
    TooLarge,
}

impl FileError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported_file",
            Self::Invalid => "invalid_file",
            Self::NoTimestamps => "no_timestamps",
            Self::TooLarge => "file_too_large",
        }
    }
}

/// The files together hold more than [`MAX_TOTAL_BYTES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooMuch;

/// Detects the format by content (names lie) and parses the file.
pub fn parse(bytes: &[u8]) -> Result<ParsedFile, FileError> {
    parse_counted(bytes, |_| {})
}

/// [`parse`], telling `size` how many bytes it had to look at, decompressed.
fn parse_counted(bytes: &[u8], size: impl FnOnce(u64)) -> Result<ParsedFile, FileError> {
    let mut decompressed = Vec::new();
    let bytes = if bytes.starts_with(&[0x1f, 0x8b]) {
        let result = gunzip(bytes, &mut decompressed);
        size(decompressed.len() as u64);
        result?;
        &decompressed[..]
    } else if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(FileError::TooLarge);
    } else {
        size(bytes.len() as u64);
        bytes
    };
    let content_hash = hex::encode(Sha256::digest(bytes));

    let (format, activities) = if fit::is_fit(bytes) {
        (Format::Fit, fit::parse(bytes)?)
    } else {
        let text = std::str::from_utf8(bytes).map_err(|_| FileError::Unsupported)?;
        let text = text.trim_start_matches('\u{feff}');
        match track::detect(text) {
            Some(track::Format::Gpx) => (Format::Gpx, vec![track::parse_gpx(text)?]),
            Some(track::Format::Tcx) => (Format::Tcx, track::parse_tcx(text)?),
            None => return Err(FileError::Unsupported),
        }
    };
    if activities.is_empty() {
        return Err(FileError::Invalid);
    }
    Ok(ParsedFile {
        format,
        content_hash,
        activities,
    })
}

/// A file's key and what came of it.
pub type Keyed<K> = (K, Result<ParsedFile, FileError>);

/// Parses many files on all cores, keeping their order and whatever key
/// the caller gives each file (a name, an index). Gives up once the files
/// exceed [`MAX_TOTAL_BYTES`] together.
pub fn parse_many<K, B>(files: Vec<(K, B)>) -> Result<Vec<Keyed<K>>, TooMuch>
where
    K: Send,
    B: AsRef<[u8]> + Send,
{
    parse_up_to(MAX_TOTAL_BYTES, files)
}

fn parse_up_to<K, B>(max_bytes: u64, files: Vec<(K, B)>) -> Result<Vec<Keyed<K>>, TooMuch>
where
    K: Send,
    B: AsRef<[u8]> + Send,
{
    use rayon::prelude::*;
    let total = AtomicU64::new(0);
    files
        .into_par_iter()
        .map(|(key, bytes)| {
            if total.load(Ordering::Relaxed) > max_bytes {
                return Err(TooMuch);
            }
            let parsed = parse_counted(bytes.as_ref(), |size| {
                total.fetch_add(size, Ordering::Relaxed);
            });
            if total.load(Ordering::Relaxed) > max_bytes {
                return Err(TooMuch);
            }
            Ok((key, parsed))
        })
        .collect()
}

fn gunzip(bytes: &[u8], out: &mut Vec<u8>) -> Result<(), FileError> {
    flate2::read::MultiGzDecoder::new(bytes)
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(out)
        .map_err(|_| FileError::Invalid)?;
    if out.len() as u64 > MAX_FILE_BYTES {
        return Err(FileError::TooLarge);
    }
    Ok(())
}

/// Maps a free-text sport (GPX `<type>`, TCX `Sport`, Strava activity type)
/// to an activity type. Unknown texts count as a ride, since the user chose
/// to import them for a bike; known non-cycling sports give `None`.
pub fn type_from_text(raw: &str) -> Option<RideType> {
    let t = raw.trim().to_lowercase().replace(['-', ' '], "_");
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    // Checked first, so "Virtual Run" or "Crosstrainer" are not taken for rides.
    if has(&[
        "run",
        "walk",
        "hik",
        "swim",
        "ski",
        "row",
        "lauf",
        "wander",
        "spazier",
        "schwimm",
        "yoga",
        "workout",
        "krafttrain",
        "golf",
        "kayak",
        "kajak",
        "climb",
        "kletter",
        "skat",
        "elliptical",
        "crosstrainer",
        "weight",
        "strength",
    ]) {
        return None;
    }
    let ebike = has(&["e_bike", "ebike", "e_mountain", "emtb", "e_mtb"]);
    let mountain = has(&["mountain", "mtb", "downhill", "enduro"]);
    if ebike {
        return Some(if mountain {
            RideType::EMtbRide
        } else {
            RideType::EBikeRide
        });
    }
    if has(&["virtual", "indoor", "trainer", "spin", "zwift", "virtuell"]) {
        return Some(RideType::VirtualRide);
    }
    if mountain {
        return Some(RideType::MtbRide);
    }
    if t.contains("gravel") {
        return Some(RideType::GravelRide);
    }
    Some(RideType::Ride)
}

/// Great-circle distance in metres.
pub fn haversine(a: Point, b: Point) -> f64 {
    const EARTH_RADIUS: f64 = 6_371_008.8;
    let (lat1, lat2) = (a.lat.to_radians(), b.lat.to_radians());
    let dlat = lat2 - lat1;
    let dlon = (b.lon - a.lon).to_radians();
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS * h.sqrt().asin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sport_texts() {
        let cases = [
            ("cycling", Some(RideType::Ride)),
            ("Ride", Some(RideType::Ride)),
            ("Biking", Some(RideType::Ride)),
            ("Radfahrt", Some(RideType::Ride)),
            ("gravel_cycling", Some(RideType::GravelRide)),
            ("Gravel Ride", Some(RideType::GravelRide)),
            ("mountain_biking", Some(RideType::MtbRide)),
            ("Mountain Bike Ride", Some(RideType::MtbRide)),
            ("E-Bike Ride", Some(RideType::EBikeRide)),
            ("E-Mountain Bike Ride", Some(RideType::EMtbRide)),
            ("Virtual Ride", Some(RideType::VirtualRide)),
            ("Virtuelle Radfahrt", Some(RideType::VirtualRide)),
            ("indoor_cycling", Some(RideType::VirtualRide)),
            ("running", None),
            ("Run", None),
            ("Wanderung", None),
            ("Swim", None),
            ("Crosstrainer", None),
            ("Spaziergang", None),
            ("Virtual Run", None),
            ("", Some(RideType::Ride)),
            ("Other", Some(RideType::Ride)),
        ];
        for (raw, expected) in cases {
            assert_eq!(type_from_text(raw), expected, "{raw}");
        }
    }

    #[test]
    fn haversine_one_degree_latitude() {
        let d = haversine(Point { lat: 0.0, lon: 0.0 }, Point { lat: 1.0, lon: 0.0 });
        assert!((d - 111_195.0).abs() < 10.0, "{d}");
    }

    #[test]
    fn limits_all_files_together() {
        let gpx = br#"<gpx><trk><trkseg><trkpt lat="1" lon="1"><time>2027-03-01T10:00:00Z</time></trkpt></trkseg></trk></gpx>"#;
        let files = || vec![("a", gpx.as_slice()), ("b", b"hello"), ("c", gpx)];
        let size = files().iter().map(|(_, f)| f.len() as u64).sum();
        let parsed = parse_up_to(size, files()).unwrap();
        let keys: Vec<_> = parsed.iter().map(|(k, r)| (*k, r.is_ok())).collect();
        assert_eq!(keys, [("a", true), ("b", false), ("c", true)]);
        assert_eq!(parse_up_to(size - 1, files()).unwrap_err(), TooMuch);
    }

    #[test]
    fn rejects_unknown_content() {
        assert_eq!(parse(b"hello").unwrap_err(), FileError::Unsupported);
        assert_eq!(
            parse(&[0xff, 0xfe, 0x00]).unwrap_err(),
            FileError::Unsupported
        );
        assert_eq!(parse(&[0x1f, 0x8b, 0x00]).unwrap_err(), FileError::Invalid);
    }
}
