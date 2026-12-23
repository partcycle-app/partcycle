//! The FIT decoder against an encoder that uses the less common parts of
//! the format, and cross-checked against `fitparser` on its sample files.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "encodes small, known test values"
)]
#![allow(clippy::float_cmp, reason = "tests compare values that decode exactly")]

use fitparser::{Value, profile::MesgNum};
use import::{FileError, MAX_RIDES_PER_FILE, RideType, Summary, fit};
use time::OffsetDateTime;

const FIT_EPOCH: i64 = 631_065_600;
const START: i64 = 1_803_896_400; // 2027-03-01T10:20:00Z

const CRC_TABLE: [u16; 16] = [
    0x0000, 0xCC01, 0xD801, 0x1400, 0xF001, 0x3C00, 0x2800, 0xE401, 0xA001, 0x6C00, 0x7800, 0xB401,
    0x5000, 0x9C01, 0x8801, 0x4400,
];

fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |mut crc, &b| {
        for nibble in [b & 0xf, b >> 4] {
            let tmp = CRC_TABLE[(crc & 0xf) as usize];
            crc = (crc >> 4) & 0x0fff;
            crc = crc ^ tmp ^ CRC_TABLE[nibble as usize];
        }
        crc
    })
}

/// Builds the data records of a FIT file.
struct Writer {
    data: Vec<u8>,
    big_endian: bool,
}

/// A field: number, base type, value. Sizes follow from the base type.
#[derive(Clone, Copy)]
enum V {
    U8(u8, u8),
    U16(u8, u16),
    U32(u8, u32),
    I32(u8, i32),
}

impl V {
    fn def(self) -> [u8; 3] {
        match self {
            V::U8(n, _) => [n, 1, 0x00],
            V::U16(n, _) => [n, 2, 0x84],
            V::U32(n, _) => [n, 4, 0x86],
            V::I32(n, _) => [n, 4, 0x85],
        }
    }
}

impl Writer {
    fn new(big_endian: bool) -> Self {
        Self {
            data: Vec::new(),
            big_endian,
        }
    }

    /// A definition, optionally with developer fields of the given sizes.
    fn define(&mut self, local: u8, global: u16, fields: &[V], developer: &[u8]) {
        let dev = if developer.is_empty() { 0 } else { 0x20 };
        self.data.push(0x40 | dev | local);
        self.data.push(0);
        self.data.push(u8::from(self.big_endian));
        if self.big_endian {
            self.data.extend(global.to_be_bytes());
        } else {
            self.data.extend(global.to_le_bytes());
        }
        self.data.push(fields.len() as u8);
        for f in fields {
            self.data.extend(f.def());
        }
        if !developer.is_empty() {
            self.data.push(developer.len() as u8);
            for (i, size) in developer.iter().enumerate() {
                self.data.extend([i as u8, *size, 0]);
            }
        }
    }

    fn values(&mut self, fields: &[V], developer: &[u8]) {
        for f in fields {
            let be = self.big_endian;
            match *f {
                V::U8(_, v) => self.data.push(v),
                V::U16(_, v) => {
                    self.data
                        .extend(if be { v.to_be_bytes() } else { v.to_le_bytes() });
                }
                V::U32(_, v) => {
                    self.data
                        .extend(if be { v.to_be_bytes() } else { v.to_le_bytes() });
                }
                V::I32(_, v) => {
                    self.data
                        .extend(if be { v.to_be_bytes() } else { v.to_le_bytes() });
                }
            }
        }
        for size in developer {
            self.data
                .extend(std::iter::repeat_n(0xAB, usize::from(*size)));
        }
    }

    fn message(&mut self, local: u8, fields: &[V], developer: &[u8]) {
        self.data.push(local);
        self.values(fields, developer);
    }

    /// A data message with a compressed timestamp header.
    fn compressed(&mut self, local: u8, offset: u8, fields: &[V]) {
        self.data.push(0x80 | (local << 5) | (offset & 0x1F));
        self.values(fields, &[]);
    }

    fn file(&self) -> Vec<u8> {
        let mut out = vec![14, 0x20];
        out.extend(2132u16.to_le_bytes());
        out.extend((self.data.len() as u32).to_le_bytes());
        out.extend(b".FIT");
        let header_crc = crc(&out);
        out.extend(header_crc.to_le_bytes());
        out.extend(&self.data);
        let file_crc = crc(&out);
        out.extend(file_crc.to_le_bytes());
        out
    }
}

fn fit_ts(unix: i64) -> u32 {
    (unix - FIT_EPOCH) as u32
}

fn semicircles(deg: f64) -> i32 {
    (deg * 2_147_483_648.0 / 180.0).round() as i32
}

/// A session with the given start, sport and optional start position.
fn session(start: i64, sport: u8, sub: u8, pos: Option<(f64, f64)>) -> Vec<V> {
    let mut f = vec![
        V::U32(253, fit_ts(start) + 3600),
        V::U32(2, fit_ts(start)),
        V::U32(7, 3_700_000),
        V::U32(8, 3_600_000),
        V::U32(9, 3_012_345),
        V::U16(22, 420),
        V::U16(23, 410),
        V::U8(5, sport),
        V::U8(6, sub),
    ];
    if let Some((lat, lon)) = pos {
        f.push(V::I32(3, semicircles(lat)));
        f.push(V::I32(4, semicircles(lon)));
    }
    f
}

fn record_fields(ts: Option<u32>, lat: f64, lon: f64) -> Vec<V> {
    let mut f = Vec::new();
    if let Some(ts) = ts {
        f.push(V::U32(253, ts));
    }
    f.push(V::I32(0, semicircles(lat)));
    f.push(V::I32(1, semicircles(lon)));
    f.push(V::U16(2, 2500 + 1200)); // altitude, not read
    f
}

fn at(unix: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(unix).unwrap()
}

#[test]
fn reads_session_totals_little_and_big_endian() {
    for big_endian in [false, true] {
        let mut w = Writer::new(big_endian);
        let s = session(START, 2, 46, Some((47.99, 7.85)));
        w.define(3, 18, &s, &[]);
        w.message(3, &s, &[]);
        let rides = fit::parse(&w.file()).unwrap();
        assert_eq!(rides.len(), 1, "big endian: {big_endian}");
        let r = &rides[0];
        assert_eq!(r.started_at, at(START));
        assert!((r.distance - 30_123.45).abs() < 1e-6);
        assert_eq!(r.moving_time, 3600.0);
        assert_eq!(r.elapsed_time, 3700.0);
        assert_eq!(r.elevation_gain, Some(420.0));
        assert_eq!(r.elevation_loss, Some(410.0));
        assert_eq!(r.r#type, Some(RideType::GravelRide));
        let p = r.start.unwrap();
        assert!((p.lat - 47.99).abs() < 1e-6 && (p.lon - 7.85).abs() < 1e-6);
    }
}

#[test]
fn skips_developer_fields_and_takes_start_from_compressed_records() {
    let mut w = Writer::new(false);
    // A full record sets the reference time, then compressed ones follow.
    let full = record_fields(Some(fit_ts(START) - 10), 0.0, 0.0);
    w.define(0, 20, &full, &[3, 1]);
    w.message(0, &full, &[3, 1]);
    let compressed = record_fields(None, 1.0, 1.0);
    w.define(1, 20, &compressed, &[2]);
    // Compressed headers carry only the low five bits of the time, so this
    // crosses a 32-second boundary on the way. Only points from START count.
    let base = fit_ts(START) - 10;
    for step in [3u32, 9, 15] {
        let ts = base + step;
        let lat = if ts >= fit_ts(START) { 48.5 } else { 1.0 };
        let f = record_fields(None, lat, 9.25 + f64::from(step));
        w.data.push(0x80 | (1 << 5) | (ts & 0x1F) as u8);
        w.values(&f, &[2]);
    }
    let s = session(START, 21, 47, None);
    w.define(2, 18, &s, &[]);
    w.message(2, &s, &[]);
    let rides = fit::parse(&w.file()).unwrap();
    assert_eq!(rides.len(), 1);
    assert_eq!(rides[0].r#type, Some(RideType::EMtbRide));
    let p = rides[0].start.expect("start from track");
    assert!((p.lat - 48.5).abs() < 1e-6, "{p:?}");
    // The first record at or after START is the one at base + 15.
    assert!((p.lon - (9.25 + 15.0)).abs() < 1e-6, "{p:?}");
}

#[test]
fn compressed_header_without_reference_time_has_no_timestamp() {
    let mut w = Writer::new(false);
    let f = record_fields(None, 48.0, 8.0);
    w.define(0, 20, &f, &[]);
    w.compressed(0, 5, &f);
    let s = session(START, 2, 7, None);
    w.define(1, 18, &s, &[]);
    w.message(1, &s, &[]);
    let rides = fit::parse(&w.file()).unwrap();
    assert_eq!(rides[0].start, None);
    assert_eq!(rides[0].r#type, Some(RideType::Ride));
}

#[test]
fn multisport_and_chained_files() {
    let mut a = Writer::new(false);
    let run = session(START, 1, 0, Some((48.0, 8.0)));
    a.define(0, 18, &run, &[]);
    a.message(0, &run, &[]);
    let mut b = Writer::new(true);
    let ride = session(START + 4000, 2, 58, Some((48.0, 8.0)));
    b.define(5, 18, &ride, &[]);
    b.message(5, &ride, &[]);
    let mut file = a.file();
    file.extend(b.file());
    let rides = fit::parse(&file).unwrap();
    assert_eq!(rides.len(), 2);
    assert_eq!(rides[0].r#type, None);
    assert_eq!(rides[1].r#type, Some(RideType::VirtualRide));
    assert_eq!(rides[1].started_at, at(START + 4000));
}

#[test]
fn limits_rides_per_file() {
    let file = |rides| {
        let mut w = Writer::new(false);
        let s = session(START, 2, 7, Some((48.0, 8.0)));
        w.define(0, 18, &s, &[]);
        for _ in 0..rides {
            w.message(0, &s, &[]);
        }
        w.file()
    };
    assert_eq!(fit::parse(&file(MAX_RIDES_PER_FILE)).unwrap().len(), 100);
    assert_eq!(
        fit::parse(&file(MAX_RIDES_PER_FILE + 1)).unwrap_err(),
        FileError::TooLarge
    );
    // Sessions without any field are refused at the first one.
    let mut w = Writer::new(false);
    w.define(0, 18, &[], &[]);
    for _ in 0..1000 {
        w.message(0, &[], &[]);
    }
    assert_eq!(fit::parse(&w.file()).unwrap_err(), FileError::NoTimestamps);
}

#[test]
fn ignores_a_bad_crc() {
    // Devices that crash or run out of battery sometimes leave a wrong CRC
    // on otherwise readable files; the structure is checked instead.
    let mut w = Writer::new(false);
    let s = session(START, 2, 7, None);
    w.define(0, 18, &s, &[]);
    w.message(0, &s, &[]);
    let mut file = w.file();
    let n = file.len();
    file[n - 1] ^= 0xff;
    assert_eq!(fit::parse(&file).unwrap().len(), 1);
}

#[test]
fn broken_files() {
    // Header only: no session.
    assert!(fit::parse(&Writer::new(false).file()).is_err());
    // Data message before its definition.
    let mut w = Writer::new(false);
    w.message(0, &[V::U8(0, 1)], &[]);
    assert!(fit::parse(&w.file()).is_err());
    // Cut short in the middle of a session: nothing to import.
    let mut w = Writer::new(false);
    let s = session(START, 2, 7, None);
    w.define(0, 18, &s, &[]);
    w.message(0, &s, &[]);
    let file = w.file();
    assert!(fit::parse(&file[..file.len() - 10]).is_err());
    // Session without a start time.
    let mut w = Writer::new(false);
    let s = [V::U32(9, 100)];
    w.define(0, 18, &s, &[]);
    w.message(0, &s, &[]);
    assert!(fit::parse(&w.file()).is_err());
}

// ---------------------------------------------------------------------------
// Cross-check against fitparser.

/// Start, distance, moving time, elapsed time, ascent, descent, start
/// position.
type Totals = (
    i64,
    f64,
    f64,
    f64,
    Option<f64>,
    Option<f64>,
    Option<(f64, f64)>,
);

/// Sessions as fitparser reads them, mapped the same way.
fn reference(bytes: &[u8]) -> Vec<Totals> {
    let num = |v: &Value| -> Option<f64> { v.clone().try_into().ok() };
    fitparser::from_bytes(bytes)
        .unwrap()
        .iter()
        .filter(|r| r.kind() == MesgNum::Session)
        .map(|r| {
            let (mut start, mut dist, mut timer, mut elapsed, mut moving, mut ascent) =
                (0, None, None, None, None, None);
            let (mut descent, mut lat, mut lon) = (None, None, None);
            for f in r.fields() {
                let v = f.value();
                match f.name() {
                    "start_time" => {
                        if let Value::Timestamp(t) = v {
                            start = t.timestamp();
                        }
                    }
                    "total_distance" => dist = num(v),
                    "total_timer_time" => timer = num(v),
                    "total_elapsed_time" => elapsed = num(v),
                    "total_moving_time" => moving = num(v),
                    "total_ascent" => ascent = num(v),
                    "total_descent" => descent = num(v),
                    "start_position_lat" => lat = num(v),
                    "start_position_long" => lon = num(v),
                    _ => {}
                }
            }
            let deg = |s: f64| s * 180.0 / 2_147_483_648.0;
            (
                start,
                dist.unwrap_or(0.0),
                moving.or(timer).or(elapsed).unwrap_or(0.0),
                elapsed.or(timer).unwrap_or(0.0),
                ascent,
                descent,
                lat.zip(lon).map(|(a, b)| (deg(a), deg(b))),
            )
        })
        .collect()
}

fn assert_same(name: &str, bytes: &[u8]) {
    let ours: Vec<Summary> = fit::parse(bytes).unwrap_or_default();
    let theirs = reference(bytes);
    assert_eq!(ours.len(), theirs.len(), "{name}: session count");
    for (o, t) in ours.iter().zip(&theirs) {
        assert_eq!(o.started_at.unix_timestamp(), t.0, "{name}: start");
        assert!((o.distance - t.1).abs() < 1e-6, "{name}: distance");
        assert!((o.moving_time - t.2).abs() < 1e-6, "{name}: moving");
        assert!((o.elapsed_time - t.3).abs() < 1e-6, "{name}: elapsed");
        assert_eq!(o.elevation_gain, t.4, "{name}: ascent");
        assert_eq!(o.elevation_loss, t.5, "{name}: descent");
        if let Some((lat, lon)) = t.6 {
            let p = o.start.expect("start position");
            assert!(
                (p.lat - lat).abs() < 1e-9 && (p.lon - lon).abs() < 1e-9,
                "{name}"
            );
        }
    }
}

#[test]
fn agrees_with_fitparser_on_generated_files() {
    let mut w = Writer::new(false);
    let s = session(START, 2, 46, Some((47.99, 7.85)));
    w.define(0, 18, &s, &[4]);
    w.message(0, &s, &[4]);
    assert_same("generated", &w.file());
}

/// fitparser's own sample files (activities from several devices, with
/// developer data and chained headers), if its sources are at hand.
#[test]
fn agrees_with_fitparser_on_its_sample_files() {
    let Some(dir) = fitparser_fixtures() else {
        eprintln!("fitparser sources not found, skipped");
        return;
    };
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("fit"))
        {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        if fitparser::from_bytes(&bytes).is_err() {
            continue;
        }
        assert_same(&path.display().to_string(), &bytes);
        checked += 1;
    }
    assert!(checked > 0);
}

fn fitparser_fixtures() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("CARGO_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".cargo")))?;
    for index in std::fs::read_dir(home.join("registry/src")).ok()? {
        for krate in std::fs::read_dir(index.ok()?.path()).ok()? {
            let path = krate.ok()?.path();
            let is_fitparser = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("fitparser-"));
            let dir = path.join("tests/fixtures");
            if is_fitparser && dir.is_dir() {
                return Some(dir);
            }
        }
    }
    None
}
