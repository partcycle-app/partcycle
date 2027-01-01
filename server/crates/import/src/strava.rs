//! Strava bulk export: the ZIP from "Download your account data".
//!
//! `activities.csv` lists every activity with its gear; `bikes.csv` the bikes;
//! `activities/` holds the original files. Headers and activity types follow
//! the account language, so columns are found by their English or German
//! names and, failing that, by their position in the current layout, which is
//! the same in every language. Dates in the CSV are UTC. Where an original
//! file is present it supplies the start point and the exact start time.

use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
};

use csv::ByteRecord;
use rayon::prelude::*;
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time};
use zip::ZipArchive;

use crate::{MAX_FILE_BYTES, Point, RideType, Summary, type_from_text};

/// Most rides read from one export; a daily commuter has some 500 a year.
pub const MAX_RIDES: usize = 50_000;

/// Most bikes read from one export.
pub const MAX_BIKES: usize = 1000;

/// Most bytes read from the original files of one export, unpacked.
pub const MAX_UNPACKED_BYTES: u64 = 20 * 1024 * 1024 * 1024;

/// Most bytes read to list the contents of the archive: some 100,000 files.
/// The list is held in memory once per thread.
const MAX_LISTING_BYTES: u64 = 16 * 1024 * 1024;

/// A bike as named in the export.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExportBike {
    /// The gear name the activities refer to.
    pub key: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    /// Strava's numeric gear id, if an activity carried it.
    pub gear_id: Option<String>,
}

/// One ride of the export, ready to be stored.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExportRide {
    /// Strava activity id.
    pub external_id: String,
    /// `ExportBike::key`, `None` if the ride had no gear.
    pub gear: Option<String>,
    pub r#type: RideType,
    pub name: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    pub distance: f64,
    pub moving_time: f64,
    /// Seconds, pauses included.
    #[serde(default)]
    pub elapsed_time: f64,
    /// Metres climbed.
    pub elevation_gain: Option<f64>,
    /// Metres descended.
    pub elevation_loss: Option<f64>,
    pub start: Option<Point>,
}

#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Export {
    pub bikes: Vec<ExportBike>,
    pub rides: Vec<ExportRide>,
    /// Activities of other sports.
    pub not_rides: usize,
    /// Rows without a readable date or id.
    pub unreadable: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportError {
    /// Not a ZIP archive.
    NotAZip,
    /// The archive has no `activities.csv`.
    NoActivities,
    /// `activities.csv` has columns we cannot place.
    UnknownLayout,
    /// More than [`MAX_RIDES`], [`MAX_BIKES`] or [`MAX_UNPACKED_BYTES`],
    /// or far too many files.
    TooLarge,
    /// [`Progress::stop`] was called.
    Stopped,
}

impl ExportError {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotAZip => "not_a_zip",
            Self::NoActivities => "no_activities_csv",
            Self::UnknownLayout => "unknown_csv_layout",
            Self::TooLarge => "export_too_large",
            Self::Stopped => "stopped",
        }
    }
}

/// How far reading an export has come: original files parsed of those to
/// parse. Updated from the worker threads; read it from anywhere.
#[derive(Debug, Default)]
pub struct Progress {
    pub total: AtomicUsize,
    pub done: AtomicUsize,
    unpacked: AtomicU64,
    stopped: AtomicBool,
}

impl Progress {
    /// Makes the reader give up before the next original file.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    fn unpacked(&self, bytes: u64) {
        self.unpacked.fetch_add(bytes, Ordering::Relaxed);
    }

    fn check(&self, max_unpacked: u64) -> Result<(), ExportError> {
        if self.stopped.load(Ordering::Relaxed) {
            Err(ExportError::Stopped)
        } else if self.unpacked.load(Ordering::Relaxed) > max_unpacked {
            Err(ExportError::TooLarge)
        } else {
            Ok(())
        }
    }
}

/// A source that can be read up to a limit, until the limit is lifted.
struct Limited<R> {
    source: R,
    left: Arc<AtomicU64>,
}

impl<R: Read> Read for Limited<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.left.load(Ordering::Relaxed);
        if left == 0 {
            return Err(std::io::ErrorKind::QuotaExceeded.into());
        }
        let n = self.source.read(buf)?;
        self.left
            .store(left.saturating_sub(n as u64), Ordering::Relaxed);
        Ok(n)
    }
}

impl<R: Seek> Seek for Limited<R> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.source.seek(pos)
    }
}

type Archive<R> = ZipArchive<BufReader<Limited<R>>>;

/// Opens an archive whose list of contents takes up to `max_listing` bytes.
fn open<R: Read + Seek>(
    source: std::io::Result<R>,
    max_listing: u64,
) -> Result<Archive<R>, ExportError> {
    let source = source.map_err(|_| ExportError::NotAZip)?;
    let left = Arc::new(AtomicU64::new(max_listing));
    let reader = BufReader::new(Limited {
        source,
        left: left.clone(),
    });
    let zip = ZipArchive::new(reader);
    // Used up counts as too large, whatever the ZIP reader made of the error.
    if left.swap(u64::MAX, Ordering::Relaxed) == 0 {
        return Err(ExportError::TooLarge);
    }
    zip.map_err(|_| ExportError::NotAZip)
}

/// Reads an export archive from a file, see [`read_archive`].
pub fn read_zip(path: &Path, progress: &Progress) -> Result<Export, ExportError> {
    read_archive(|| File::open(path), progress)
}

/// Reads an export archive from wherever it is: `source` gives a new handle
/// on its bytes, at the start, each time it is called. Only the parts that
/// are needed are read. The original files of the rides are parsed on all
/// cores (in WebAssembly there is one), each thread with its own handle.
pub fn read_archive<R: Read + Seek>(
    source: impl Fn() -> std::io::Result<R> + Sync + Send,
    progress: &Progress,
) -> Result<Export, ExportError> {
    let mut zip = open(source(), MAX_LISTING_BYTES)?;
    // Unpacked and re-zipped exports may sit in a folder: take the
    // shallowest activities.csv and resolve everything relative to it.
    let csv_path = zip
        .file_names()
        .filter_map(Result::ok)
        .filter(|n| n == "activities.csv" || n.ends_with("/activities.csv"))
        .min_by_key(|n| n.matches('/').count())
        .map(std::borrow::Cow::into_owned)
        .ok_or(ExportError::NoActivities)?;
    let base = csv_path
        .strip_suffix("activities.csv")
        .ok_or(ExportError::NoActivities)?
        .to_owned();

    let activities = entry(&mut zip, &csv_path, progress).ok_or(ExportError::NoActivities)?;
    let bikes = entry(&mut zip, &format!("{base}bikes.csv"), progress);
    drop(zip);
    read(
        &activities,
        bikes.as_deref(),
        || open(source(), MAX_LISTING_BYTES).ok(),
        |zip, file| entry(zip.as_mut()?, &format!("{base}{file}"), progress),
        progress,
    )
}

/// One entry of the archive, if present and not too big. Notes in `progress`
/// how much was unpacked, also of an entry that is too big or broken.
fn entry<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    name: &str,
    progress: &Progress,
) -> Option<Vec<u8>> {
    let mut file = zip.by_name(name).ok()?;
    let mut out = Vec::with_capacity(file.size().min(MAX_FILE_BYTES) as usize);
    let read = file.by_ref().take(MAX_FILE_BYTES + 1).read_to_end(&mut out);
    progress.unpacked(out.len() as u64);
    read.ok()?;
    (out.len() as u64 <= MAX_FILE_BYTES).then_some(out)
}

/// Column positions in `activities.csv`.
#[derive(Debug)]
struct Columns {
    id: usize,
    date: usize,
    name: Option<usize>,
    r#type: usize,
    gear: Option<usize>,
    gear_id: Option<usize>,
    filename: Option<usize>,
    moving_time: usize,
    elapsed_time: Option<usize>,
    distance: usize,
    /// Whether `distance` is in kilometres (older exports) instead of metres.
    distance_km: bool,
    elevation_gain: Option<usize>,
    elevation_loss: Option<usize>,
}

/// Current layout, the same in every language.
const LAYOUT_MIN_COLUMNS: usize = 21;

impl Columns {
    fn find(header: &csv::StringRecord) -> Result<Self, ExportError> {
        let names: Vec<&str> = header.iter().map(str::trim).collect();
        let all = |candidates: &[&str]| -> Vec<usize> {
            names
                .iter()
                .enumerate()
                .filter(|(_, n)| candidates.iter().any(|c| n.eq_ignore_ascii_case(c)))
                .map(|(i, _)| i)
                .collect()
        };
        let first = |candidates: &[&str]| all(candidates).first().copied();
        let layout = names.len() >= LAYOUT_MIN_COLUMNS;
        let positional = |i: usize| layout.then_some(i);

        // The first "Distance" is kilometres for display; the second is metres.
        let distances = all(&["Distance", "Distanz"]);
        let (distance, distance_km) = match distances.as_slice() {
            [.., last] if distances.len() >= 2 => (Some(*last), false),
            [only] => (Some(*only), true),
            _ => match first(&["Distance in Kilometers"]) {
                Some(i) => (Some(i), true),
                None => (positional(17), false),
            },
        };
        let moving = all(&["Moving Time", "Bewegungszeit"]);
        // The second "Elapsed Time" is the raw one; both are seconds.
        let elapsed = all(&["Elapsed Time", "Verstrichene Zeit"]);

        Ok(Self {
            id: first(&["Activity ID", "Aktivitäts-ID"])
                .or(positional(0))
                .ok_or(ExportError::UnknownLayout)?,
            date: first(&["Activity Date", "Aktivitätsdatum"])
                .or(positional(1))
                .ok_or(ExportError::UnknownLayout)?,
            name: first(&["Activity Name", "Name der Aktivität"]).or(positional(2)),
            r#type: first(&["Activity Type", "Aktivitätsart"])
                .or(positional(3))
                .ok_or(ExportError::UnknownLayout)?,
            gear: first(&["Activity Gear", "Aktivitätsausrüstung"]).or(positional(11)),
            gear_id: first(&["Bike", "Fahrrad"]),
            filename: first(&["Filename", "Dateiname"]).or(positional(12)),
            moving_time: moving
                .last()
                .copied()
                .or(positional(16))
                .ok_or(ExportError::UnknownLayout)?,
            elapsed_time: elapsed.last().copied().or(positional(15)),
            distance: distance.ok_or(ExportError::UnknownLayout)?,
            distance_km,
            elevation_gain: first(&["Elevation Gain", "Höhenzunahme", "Höhenmeter"])
                .or(positional(20)),
            elevation_loss: first(&["Elevation Loss", "Höhenabnahme"]).or(positional(21)),
        })
    }
}

/// A number as Strava writes it: `4551.3198`, `1,000` (thousands), or a
/// decimal comma in some locales.
fn number(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let normalized = match (raw.contains('.'), raw.contains(',')) {
        (true, true) => raw.replace(',', ""),
        (false, true) if raw.split(',').next_back().is_some_and(|f| f.len() == 3) => {
            raw.replace(',', "")
        }
        (false, true) => raw.replace(',', "."),
        _ => raw.to_owned(),
    };
    normalized.parse().ok().filter(|n: &f64| n.is_finite())
}

/// `Aug 24, 2024, 10:47:26 AM` (English) or `04.09.2019, 15:39:30`
/// (German and other day-first locales), as UTC.
pub fn parse_date(raw: &str) -> Option<OffsetDateTime> {
    let raw = raw.trim();
    let (date, time) = raw.rsplit_once(", ")?;
    let time = parse_clock(time)?;
    let date = if let Some((day, rest)) = date.split_once('.') {
        let (month, year) = rest.split_once('.')?;
        Date::from_calendar_date(
            year.trim().parse().ok()?,
            Month::try_from(month.trim().parse::<u8>().ok()?).ok()?,
            day.trim().parse().ok()?,
        )
        .ok()?
    } else {
        let (month_day, year) = date.split_once(", ")?;
        let (month, day) = month_day.split_once(' ')?;
        let month = match month.to_ascii_lowercase().as_str() {
            "jan" => Month::January,
            "feb" => Month::February,
            "mar" => Month::March,
            "apr" => Month::April,
            "may" => Month::May,
            "jun" => Month::June,
            "jul" => Month::July,
            "aug" => Month::August,
            "sep" | "sept" => Month::September,
            "oct" => Month::October,
            "nov" => Month::November,
            "dec" => Month::December,
            _ => return None,
        };
        Date::from_calendar_date(year.trim().parse().ok()?, month, day.trim().parse().ok()?).ok()?
    };
    Some(PrimitiveDateTime::new(date, time).assume_utc())
}

/// `10:47:26 AM`, `9:05:09 PM` or `15:39:30`.
fn parse_clock(raw: &str) -> Option<Time> {
    let raw = raw.trim();
    let (clock, pm) = match raw.rsplit_once(' ') {
        Some((clock, "AM" | "am")) => (clock, Some(false)),
        Some((clock, "PM" | "pm")) => (clock, Some(true)),
        Some(_) => return None,
        None => (raw, None),
    };
    let mut parts = clock.split(':').map(|p| p.parse::<u8>().ok());
    let (h, m, s) = (parts.next()??, parts.next()??, parts.next()??);
    let h = match pm {
        Some(true) if h < 12 => h.checked_add(12)?,
        Some(false) if h == 12 => 0,
        _ => h,
    };
    Time::from_hms(h, m, s).ok()
}

/// What an activity type text in the export says.
enum Kind {
    Ride(RideType),
    NotARide,
    /// A language we do not know; the original file decides.
    Unknown,
}

fn kind(raw: &str) -> Kind {
    let t = raw.to_lowercase();
    let cycling = [
        "rad", "ride", "bike", "cycl", "velo", "gravel", "mountain", "fahrt",
    ];
    match type_from_text(raw) {
        None => Kind::NotARide,
        Some(r#type) if cycling.iter().any(|w| t.contains(w)) => Kind::Ride(r#type),
        Some(_) => Kind::Unknown,
    }
}

/// A field as trimmed text, `None` if empty, not UTF-8 or with a NUL, which
/// PostgreSQL cannot store.
fn field(record: &ByteRecord, i: Option<usize>) -> Option<&str> {
    let t = std::str::from_utf8(record.get(i?)?).ok()?.trim();
    (!t.is_empty() && !t.contains('\0')).then_some(t)
}

/// What a row of `activities.csv` says, before its original file is read.
struct Row {
    id: String,
    kind: Kind,
    date: Option<OffsetDateTime>,
    name: Option<String>,
    gear: Option<String>,
    gear_id: Option<String>,
    filename: Option<String>,
    distance: Option<f64>,
    moving_time: Option<f64>,
    elapsed_time: Option<f64>,
    elevation_gain: Option<f64>,
    elevation_loss: Option<f64>,
}

fn csv_reader(bytes: &[u8]) -> csv::Reader<&[u8]> {
    csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
}

/// Parses the CSVs of an export. `original` returns the bytes of a file
/// named in the `Filename` column, if the archive has it; it runs on
/// several threads, each with its own state from `init` (an archive handle).
/// A file is read once: only the first row that names it gets its data.
pub fn read<S>(
    activities: &[u8],
    bikes: Option<&[u8]>,
    init: impl Fn() -> S + Sync + Send,
    original: impl Fn(&mut S, &str) -> Option<Vec<u8>> + Sync + Send,
    progress: &Progress,
) -> Result<Export, ExportError> {
    let mut reader = csv_reader(activities);
    let cols = Columns::find(reader.headers().map_err(|_| ExportError::UnknownLayout)?)?;

    // 1. The rows, in one pass with one reused record.
    let mut export = Export::default();
    let mut rows = Vec::new();
    let mut filenames = HashSet::new();
    let mut record = ByteRecord::new();
    loop {
        match reader.read_byte_record(&mut record) {
            Ok(true) => {}
            Ok(false) => break,
            Err(_) => {
                export.unreadable = export.unreadable.saturating_add(1);
                continue;
            }
        }
        let kind = kind(field(&record, Some(cols.r#type)).unwrap_or(""));
        if matches!(kind, Kind::NotARide) {
            export.not_rides = export.not_rides.saturating_add(1);
            continue;
        }
        let Some(id) = field(&record, Some(cols.id)) else {
            export.unreadable = export.unreadable.saturating_add(1);
            continue;
        };
        if rows.len() >= MAX_RIDES {
            return Err(ExportError::TooLarge);
        }
        let num = |i: Option<usize>| field(&record, i).and_then(number);
        rows.push(Row {
            id: id.to_owned(),
            kind,
            date: field(&record, Some(cols.date)).and_then(parse_date),
            name: field(&record, cols.name).map(str::to_owned),
            gear: field(&record, cols.gear).map(str::to_owned),
            gear_id: num(cols.gear_id)
                .filter(|g| *g > 0.0)
                .map(|g| format!("{g:.0}")),
            filename: field(&record, cols.filename)
                .map(str::to_owned)
                .filter(|name| filenames.insert(name.clone())),
            distance: num(Some(cols.distance)).map(
                |d| {
                    if cols.distance_km { d * 1000.0 } else { d }
                },
            ),
            moving_time: num(Some(cols.moving_time)),
            elapsed_time: num(cols.elapsed_time),
            elevation_gain: num(cols.elevation_gain),
            elevation_loss: num(cols.elevation_loss),
        });
    }

    // 2. The original files, in parallel: they supply the start point and
    //    the exact start time, and the sport where the CSV's language is
    //    unknown. Parsing them is most of the work.
    progress.total.store(
        rows.iter().filter(|r| r.filename.is_some()).count(),
        Ordering::Relaxed,
    );
    let files: Vec<Option<Summary>> = rows
        .par_iter()
        .map_init(&init, |state, row| {
            let Some(name) = row.filename.as_deref() else {
                return Ok(None);
            };
            progress.check(MAX_UNPACKED_BYTES)?;
            let summary = original(state, name)
                .and_then(|bytes| {
                    // The packed size of a gzipped file is counted already.
                    let size = |size: u64| {
                        progress.unpacked(size.saturating_sub(bytes.len() as u64));
                    };
                    crate::parse_counted(&bytes, size).ok()
                })
                .and_then(|parsed| parsed.activities.into_iter().next());
            progress.done.fetch_add(1, Ordering::Relaxed);
            Ok(summary)
        })
        .collect::<Result<_, _>>()?;

    // 3. Rides from both.
    let mut gear_ids: HashMap<&str, &str> = HashMap::new();
    for (row, file) in rows.iter().zip(files) {
        let r#type = match (&row.kind, &file) {
            (Kind::Ride(t), _)
            | (
                _,
                Some(Summary {
                    r#type: Some(t), ..
                }),
            ) => *t,
            // A file of another sport, or an unknown language and no file:
            // better left out than a run on a bike.
            _ => {
                export.not_rides = export.not_rides.saturating_add(1);
                continue;
            }
        };
        let Some(started_at) = file.as_ref().map(|f| f.started_at).or(row.date) else {
            export.unreadable = export.unreadable.saturating_add(1);
            continue;
        };
        let moving_time = row
            .moving_time
            .or(file.as_ref().map(|f| f.moving_time))
            .unwrap_or(0.0);
        let gear = row.gear.clone().or_else(|| row.gear_id.clone());
        if let (Some(gear), Some(gear_id)) = (row.gear.as_deref(), row.gear_id.as_deref()) {
            gear_ids.entry(gear).or_insert(gear_id);
        }
        export.rides.push(ExportRide {
            external_id: row.id.clone(),
            gear,
            r#type,
            name: row.name.clone(),
            started_at,
            distance: row
                .distance
                .or(file.as_ref().map(|f| f.distance))
                .unwrap_or(0.0),
            moving_time,
            elapsed_time: row
                .elapsed_time
                .or(file.as_ref().map(|f| f.elapsed_time))
                .unwrap_or(0.0)
                .max(moving_time),
            elevation_gain: row
                .elevation_gain
                .or(file.as_ref().and_then(|f| f.elevation_gain)),
            elevation_loss: row
                .elevation_loss
                .or(file.as_ref().and_then(|f| f.elevation_loss)),
            start: file.and_then(|f| f.start),
        });
    }

    // Bikes from bikes.csv (name, brand, model), then gear only seen on rides.
    let mut keys = HashSet::new();
    if let Some(bikes) = bikes {
        let mut reader = csv_reader(bikes);
        while reader.read_byte_record(&mut record).unwrap_or(false) {
            let Some(key) = field(&record, Some(0)) else {
                continue;
            };
            if !keys.insert(key.to_owned()) {
                continue;
            }
            if keys.len() > MAX_BIKES {
                return Err(ExportError::TooLarge);
            }
            export.bikes.push(ExportBike {
                gear_id: gear_ids.get(key).map(|g| (*g).to_owned()),
                brand: field(&record, Some(1)).map(str::to_owned),
                model: field(&record, Some(2)).map(str::to_owned),
                key: key.to_owned(),
            });
        }
    }
    for ride in &export.rides {
        if let Some(gear) = &ride.gear
            && !keys.contains(gear)
        {
            keys.insert(gear.clone());
            if keys.len() > MAX_BIKES {
                return Err(ExportError::TooLarge);
            }
            export.bikes.push(ExportBike {
                key: gear.clone(),
                brand: None,
                model: None,
                gear_id: gear_ids.get(gear.as_str()).map(|g| (*g).to_owned()),
            });
        }
    }
    Ok(export)
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn dates() {
        assert_eq!(
            parse_date("Aug 24, 2024, 10:47:26 AM"),
            Some(datetime!(2024-08-24 10:47:26 UTC))
        );
        assert_eq!(
            parse_date("Jul 29, 2020, 9:43:11 PM"),
            Some(datetime!(2020-07-29 21:43:11 UTC))
        );
        assert_eq!(
            parse_date("Jan 1, 2025, 12:05:00 AM"),
            Some(datetime!(2025-01-01 00:05:00 UTC))
        );
        assert_eq!(
            parse_date("04.09.2019, 15:39:30"),
            Some(datetime!(2019-09-04 15:39:30 UTC))
        );
        assert_eq!(parse_date("not a date"), None);
        assert_eq!(parse_date("Foo 1, 2020, 1:00:00 AM"), None);
    }

    #[test]
    fn numbers() {
        assert_eq!(number("4551.31982421875"), Some(4_551.319_824_218_75));
        assert_eq!(number("1,000"), Some(1000.0));
        assert_eq!(number("12,5"), Some(12.5));
        assert_eq!(number("1,234.5"), Some(1234.5));
        assert_eq!(number(""), None);
    }

    #[test]
    fn kinds() {
        assert!(matches!(kind("Ride"), Kind::Ride(RideType::Ride)));
        assert!(matches!(
            kind("Gravel Ride"),
            Kind::Ride(RideType::GravelRide)
        ));
        assert!(matches!(
            kind("Mountainbike-Fahrt"),
            Kind::Ride(RideType::MtbRide)
        ));
        assert!(matches!(
            kind("Virtuelle Radfahrt"),
            Kind::Ride(RideType::VirtualRide)
        ));
        assert!(matches!(kind("Run"), Kind::NotARide));
        assert!(matches!(kind("Weight Training"), Kind::NotARide));
        assert!(matches!(kind("Cyclisme"), Kind::Ride(_)));
        assert!(matches!(kind("Course à pied"), Kind::Unknown));
    }

    const EN: &str = "Activity ID,Activity Date,Activity Name,Activity Type,Activity Description,Elapsed Time,Distance,Max Heart Rate,Relative Effort,Commute,Activity Private Note,Activity Gear,Filename,Athlete Weight,Bike Weight,Elapsed Time,Moving Time,Distance,Max Speed,Average Speed,Elevation Gain,Elevation Loss,Bike,Gear
12288940553,\"Aug 28, 2024, 5:54:52 AM\",Dynamo Challenge,Ride,\"Cut short,
by storms\",23198,93.13,182.0,111,false,,2021 Cannondale Synapse,,,8.6,23198.0,16590.0,93131.53125,16.8,5.6,820.0,857.0,10734313.0,
12315055573,\"Sep 9, 2024, 10:23:12 AM\",Lunch Swim,Swim,,1697,\"1,000\",158.0,55,false,,,,,,1697.0,1692.0,1000.0,0.69,0.59,0.0,0.0,,
12315055574,\"Sep 10, 2024, 6:00:00 PM\",Trails,Mountain Bike Ride,,3600,20.5,,,false,,Old MTB,activities/1.gpx,,,3600.0,3000.0,20500.0,,,450.0,,,
12315055575,\"Sep 11, 2024, 6:00:00 PM\",Commute,Ride,,600,3.1,,,false,,,,,,600.0,580.0,3100.0,,,10.0,,,
";

    #[test]
    fn english_export() {
        let gpx = br#"<gpx><trk><trkseg><trkpt lat="46.5" lon="11.3"><time>2024-09-10T18:00:03Z</time></trkpt></trkseg></trk></gpx>"#;
        let bikes = "Bike Name,Bike Brand,Bike Model,Bike Default Sport Types\n2021 Cannondale Synapse,Cannondale,Synapse,\nOld MTB,Cube,AMS,\nSold Bike,,,\n";
        let export = read(
            EN.as_bytes(),
            Some(bikes.as_bytes()),
            || (),
            |(), name| (name == "activities/1.gpx").then(|| gpx.to_vec()),
            &Progress::default(),
        )
        .unwrap();

        assert_eq!(export.not_rides, 1);
        assert_eq!(export.unreadable, 0);
        assert_eq!(export.rides.len(), 3);
        let road = &export.rides[0];
        assert_eq!(road.external_id, "12288940553");
        assert_eq!(road.started_at, datetime!(2024-08-28 05:54:52 UTC));
        assert_eq!(road.distance, 93131.53125);
        assert_eq!(road.moving_time, 16590.0);
        assert_eq!(road.elapsed_time, 23198.0);
        assert_eq!(road.elevation_gain, Some(820.0));
        assert_eq!(road.elevation_loss, Some(857.0));
        assert_eq!(road.gear.as_deref(), Some("2021 Cannondale Synapse"));
        assert_eq!(road.start, None);

        let mtb = &export.rides[1];
        assert_eq!(mtb.r#type, RideType::MtbRide);
        // The original file is more precise than the CSV and has the position.
        assert_eq!(mtb.started_at, datetime!(2024-09-10 18:00:03 UTC));
        assert_eq!(
            mtb.start,
            Some(Point {
                lat: 46.5,
                lon: 11.3
            })
        );
        assert_eq!(mtb.distance, 20500.0);

        assert_eq!(export.rides[2].gear, None);

        let keys: Vec<_> = export.bikes.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(keys, ["2021 Cannondale Synapse", "Old MTB", "Sold Bike"]);
        assert_eq!(export.bikes[0].gear_id.as_deref(), Some("10734313"));
        assert_eq!(export.bikes[1].brand.as_deref(), Some("Cube"));
    }

    #[test]
    fn german_export_and_positions() {
        let de = "Aktivitäts-ID,Aktivitätsdatum,Name der Aktivität,Aktivitätsart,Aktivitätsbeschreibung,Verstrichene Zeit,Distanz,Max. Herzfrequenz,Relative Leistung,Pendeln,Hinweis zur Privatsphäre für Aktivitäten,Aktivitätsausrüstung,Dateiname,Sportlergewicht,Fahrradgewicht,Verstrichene Zeit,Bewegungszeit,Distanz,Höchstgeschw.,Durchschnittsgeschw.,X20,X21
1,\"04.09.2019, 15:39:30\",Runde,Radfahrt,,4000,\"30,5\",,,false,,Renner,,,,4000.0,3800.0,30500.0,,,310.0,
2,\"05.09.2019, 07:00:00\",Lauf,Lauf,,1000,\"5,0\",,,false,,,,,,1000.0,990.0,5000.0,,,20.0,
";
        let export = read(
            de.as_bytes(),
            None,
            || (),
            |(), _| None,
            &Progress::default(),
        )
        .unwrap();
        assert_eq!(export.not_rides, 1);
        let ride = &export.rides[0];
        assert_eq!(ride.started_at, datetime!(2019-09-04 15:39:30 UTC));
        assert_eq!(ride.distance, 30500.0);
        assert_eq!(ride.moving_time, 3800.0);
        // Elevation gain found by position in the current layout.
        assert_eq!(ride.elevation_gain, Some(310.0));
        assert_eq!(export.bikes[0].key, "Renner");
    }

    #[test]
    fn old_layout_in_kilometres() {
        let old = "Activity ID,Activity Date,Activity Name,Activity Type,Activity Description,Elapsed Time,Distance in Kilometers,Relative Effort,Commute,Activity Gear,Filename,Athlete Weight,Bike Weight,Moving Time,Max Speed,Average Speed,Elevation Gain
3835484095,\"Jul 29, 2020, 9:43:11 PM\",Afternoon Ride,Ride,,1284,5.06,,FALSE,,activities/3835484095.gpx,,,1284,10.2,3.9,41.03
";
        let export = read(
            old.as_bytes(),
            None,
            || (),
            |(), _| None,
            &Progress::default(),
        )
        .unwrap();
        let ride = &export.rides[0];
        assert_eq!(ride.distance, 5060.0);
        assert_eq!(ride.moving_time, 1284.0);
        assert_eq!(ride.elevation_gain, Some(41.03));
        assert_eq!(ride.elevation_loss, None);
    }

    #[test]
    fn limits_and_stop() {
        let gpx = br#"<gpx><trk><trkseg><trkpt lat="46.5" lon="11.3"><time>2024-09-10T18:00:03Z</time></trkpt></trkseg></trk></gpx>"#;
        let csv = |rows: usize, gear: fn(usize) -> usize| {
            let mut csv = "Activity ID,Activity Date,Activity Type,Activity Gear,Filename,Moving Time,Distance\n".to_owned();
            for i in 0..rows {
                csv += &format!(
                    "{i},\"Sep 10, 2024, 6:00:00 PM\",Ride,g{},1.gpx,1,1\n",
                    gear(i)
                );
            }
            csv
        };
        let reads = AtomicUsize::new(0);
        let read = |csv: String, progress: &Progress| {
            let original = |(): &mut (), _: &str| {
                reads.fetch_add(1, Ordering::Relaxed);
                Some(gpx.to_vec())
            };
            read(csv.as_bytes(), None, || (), original, progress)
        };

        // Rows that name the same file read it once.
        let export = read(csv(3, |_| 0), &Progress::default()).unwrap();
        assert_eq!(export.rides.len(), 3);
        assert_eq!(reads.load(Ordering::Relaxed), 1);
        assert!(export.rides[0].start.is_some());
        assert_eq!(export.rides[1].start, None);

        let too_large = Err(ExportError::TooLarge);
        assert_eq!(
            read(csv(MAX_RIDES + 1, |_| 0), &Progress::default()),
            too_large
        );
        assert_eq!(
            read(csv(MAX_BIKES + 1, |i| i), &Progress::default()),
            too_large
        );
        assert!(read(csv(MAX_BIKES, |i| i), &Progress::default()).is_ok());
        let progress = Progress::default();
        progress.unpacked(MAX_UNPACKED_BYTES + 1);
        assert_eq!(read(csv(1, |_| 0), &progress), too_large);

        let progress = Progress::default();
        progress.stop();
        assert_eq!(read(csv(1, |_| 0), &progress), Err(ExportError::Stopped));
    }

    #[test]
    fn limits_the_list_of_files() {
        let mut zip = zip::ZipWriter::new(tempfile::NamedTempFile::new().unwrap());
        for i in 0..1000 {
            zip.start_file(format!("{i}"), zip::write::SimpleFileOptions::default())
                .unwrap();
        }
        let file = zip.finish().unwrap();
        assert_eq!(open(File::open(file.path()), 200_000).unwrap().len(), 1000);
        let error = open(File::open(file.path()), 20_000).err();
        assert_eq!(error, Some(ExportError::TooLarge));
    }

    /// Riders may delete the media folder from an export that is too large.
    #[test]
    fn needs_no_media_folder() {
        let csv = "Activity ID,Activity Date,Activity Name,Activity Type,Activity Description,Elapsed Time,Distance,Activity Gear,Filename,Moving Time,Distance,Media\n\
             1,\"Sep 1, 2024, 8:00:00 AM\",Loop,Ride,,3600,20.00,Synapse,,3500,20000,media/a.jpg|media/b.mp4\n";
        let export = |media: bool| {
            let mut zip = zip::ZipWriter::new(tempfile::NamedTempFile::new().unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            for (name, content) in [("activities.csv", csv), ("media/a.jpg", "photo")] {
                if media || !name.starts_with("media/") {
                    zip.start_file(name, opts).unwrap();
                    std::io::Write::write_all(&mut zip, content.as_bytes()).unwrap();
                }
            }
            let file = zip.finish().unwrap();
            read_zip(file.path(), &Progress::default()).unwrap()
        };
        let without = export(false);
        assert_eq!(without.rides.len(), 1);
        assert_eq!(without.unreadable, 0);
        assert_eq!(without, export(true));
    }

    #[test]
    fn unknown_layout() {
        assert_eq!(
            read(
                b"a,b,c\n1,2,3\n",
                None,
                || (),
                |(), _| None,
                &Progress::default()
            )
            .unwrap_err(),
            ExportError::UnknownLayout
        );
    }
}
