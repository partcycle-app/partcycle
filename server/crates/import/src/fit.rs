//! FIT files (Garmin, Wahoo, COROS, Hammerhead, ...): one summary per
//! session message, so multisport files yield their cycling legs.
//!
//! A lean decoder of its own: it walks the records in place, reads only the
//! few fields of `session` messages (and, if a session has no start
//! position, of `record` messages) and skips everything else by size. It
//! allocates only for message definitions, which are few. CRCs are not
//! checked; every read is bounds-checked, and a file cut short still
//! yields the sessions before the cut.
//!
//! Field and enum numbers come from the FIT profile (Garmin FIT SDK).

use time::OffsetDateTime;

use crate::{FileError, Point, RideType, Summary};

/// A FIT file has `.FIT` at bytes 8..12 of its header.
pub fn is_fit(bytes: &[u8]) -> bool {
    bytes.get(8..12) == Some(b".FIT")
}

/// Seconds between the Unix epoch and the FIT epoch (1989-12-31T00:00:00Z).
const FIT_EPOCH: i64 = 631_065_600;

/// Global message numbers.
const SESSION: u16 = 18;
const RECORD: u16 = 20;

/// Field number of `timestamp` in every message.
const TIMESTAMP: u8 = 253;

/// Session fields.
mod session {
    pub const START_TIME: u8 = 2;
    pub const START_LAT: u8 = 3;
    pub const START_LON: u8 = 4;
    pub const SPORT: u8 = 5;
    pub const SUB_SPORT: u8 = 6;
    /// Seconds × 1000.
    pub const ELAPSED_TIME: u8 = 7;
    /// Seconds × 1000.
    pub const TIMER_TIME: u8 = 8;
    /// Metres × 100.
    pub const DISTANCE: u8 = 9;
    /// Metres.
    pub const ASCENT: u8 = 22;
    /// Metres.
    pub const DESCENT: u8 = 23;
    /// Seconds × 1000.
    pub const MOVING_TIME: u8 = 59;
}

/// Record fields.
mod record {
    pub const LAT: u8 = 0;
    pub const LON: u8 = 1;
}

/// `sport` enum values.
mod sport {
    pub const CYCLING: u8 = 2;
    pub const FITNESS_EQUIPMENT: u8 = 4;
    pub const TRAINING: u8 = 10;
    pub const E_BIKING: u8 = 21;
}

/// `sub_sport` enum values.
mod sub_sport {
    pub const SPIN: u8 = 5;
    pub const INDOOR_CYCLING: u8 = 6;
    pub const MOUNTAIN: u8 = 8;
    pub const DOWNHILL: u8 = 9;
    pub const CYCLOCROSS: u8 = 11;
    pub const E_BIKE_FITNESS: u8 = 28;
    pub const GRAVEL_CYCLING: u8 = 46;
    pub const E_BIKE_MOUNTAIN: u8 = 47;
    pub const VIRTUAL_ACTIVITY: u8 = 58;
    pub const E_BIKE_ENDURO: u8 = 127;
}

/// Maps FIT `sport` and `sub_sport` to an activity type, `None` for
/// anything that is not ridden on a bike. A missing sport counts as a ride.
pub fn activity_type(sport: Option<u8>, sub: Option<u8>) -> Option<RideType> {
    use sub_sport::{
        CYCLOCROSS, DOWNHILL, E_BIKE_ENDURO, E_BIKE_FITNESS, E_BIKE_MOUNTAIN, GRAVEL_CYCLING,
        INDOOR_CYCLING, MOUNTAIN, SPIN, VIRTUAL_ACTIVITY,
    };
    let indoor = matches!(sub, Some(INDOOR_CYCLING | VIRTUAL_ACTIVITY | SPIN));
    match sport {
        None => Some(RideType::Ride),
        Some(sport::CYCLING) => Some(match sub {
            Some(MOUNTAIN | DOWNHILL) => RideType::MtbRide,
            Some(GRAVEL_CYCLING | CYCLOCROSS) => RideType::GravelRide,
            Some(E_BIKE_MOUNTAIN | E_BIKE_ENDURO) => RideType::EMtbRide,
            Some(E_BIKE_FITNESS) => RideType::EBikeRide,
            _ if indoor => RideType::VirtualRide,
            _ => RideType::Ride,
        }),
        Some(sport::E_BIKING) => Some(match sub {
            Some(E_BIKE_MOUNTAIN | E_BIKE_ENDURO | MOUNTAIN) => RideType::EMtbRide,
            _ => RideType::EBikeRide,
        }),
        Some(sport::TRAINING | sport::FITNESS_EQUIPMENT) if indoor => Some(RideType::VirtualRide),
        Some(_) => None,
    }
}

/// A field this decoder reads, located inside a data message.
#[derive(Clone, Copy)]
struct Field {
    num: u8,
    offset: u16,
    size: u8,
    /// Base type number (low five bits of the base type byte).
    base: u8,
}

/// A message definition, reduced to what the decoder needs.
#[derive(Default)]
struct Definition {
    global: u16,
    big_endian: bool,
    /// Size of a data message's content, developer fields included.
    size: usize,
    /// Only the fields this decoder reads; usually none or one.
    fields: Vec<Field>,
}

impl Definition {
    fn field(&self, num: u8) -> Option<Field> {
        self.fields.iter().copied().find(|f| f.num == num)
    }

    /// A number with the base type's "invalid" value filtered out.
    fn number(&self, data: &[u8], num: u8) -> Option<f64> {
        let f = self.field(num)?;
        let raw = data
            .get(usize::from(f.offset)..)?
            .get(..usize::from(f.size))?;
        read_number(raw, f.base, self.big_endian)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "integers up to 32 bits are exact in an f64, and `as` saturates"
    )]
    fn uint(&self, data: &[u8], num: u8) -> Option<u32> {
        self.number(data, num).map(|n| n as u32)
    }
}

/// Whether a field of a message is read at all.
fn wanted(global: u16, num: u8) -> bool {
    use session::{
        ASCENT, DESCENT, DISTANCE, ELAPSED_TIME, MOVING_TIME, SPORT, START_LAT, START_LON,
        START_TIME, SUB_SPORT, TIMER_TIME,
    };
    num == TIMESTAMP
        || match global {
            SESSION => matches!(
                num,
                START_TIME
                    | START_LAT
                    | START_LON
                    | SPORT
                    | SUB_SPORT
                    | ELAPSED_TIME
                    | TIMER_TIME
                    | DISTANCE
                    | ASCENT
                    | DESCENT
                    | MOVING_TIME
            ),
            RECORD => matches!(num, record::LAT | record::LON),
            _ => false,
        }
}

/// Reads the first element of a field; `None` for the type's invalid value,
/// strings, byte arrays and fields too short for their type.
fn read_number(raw: &[u8], base: u8, big_endian: bool) -> Option<f64> {
    macro_rules! read {
        ($t:ty) => {{
            let bytes = raw.get(..size_of::<$t>())?.try_into().ok()?;
            if big_endian {
                <$t>::from_be_bytes(bytes)
            } else {
                <$t>::from_le_bytes(bytes)
            }
        }};
    }
    let n = match base {
        0x00 | 0x02 => Some(read!(u8)).filter(|&v| v != u8::MAX).map(f64::from),
        0x01 => Some(read!(i8)).filter(|&v| v != i8::MAX).map(f64::from),
        0x03 => Some(read!(i16)).filter(|&v| v != i16::MAX).map(f64::from),
        0x04 => Some(read!(u16)).filter(|&v| v != u16::MAX).map(f64::from),
        0x05 => Some(read!(i32)).filter(|&v| v != i32::MAX).map(f64::from),
        0x06 => Some(read!(u32)).filter(|&v| v != u32::MAX).map(f64::from),
        0x08 => Some(f64::from(read!(f32))),
        0x09 => Some(read!(f64)),
        0x0A => Some(read!(u8)).filter(|&v| v != 0).map(f64::from),
        0x0B => Some(read!(u16)).filter(|&v| v != 0).map(f64::from),
        0x0C => Some(read!(u32)).filter(|&v| v != 0).map(f64::from),
        0x0E => Some(read!(i64))
            .filter(|&v| v != i64::MAX)
            .map(|v| v as f64),
        0x0F => Some(read!(u64))
            .filter(|&v| v != u64::MAX)
            .map(|v| v as f64),
        0x10 => Some(read!(u64)).filter(|&v| v != 0).map(|v| v as f64),
        _ => None,
    }?;
    // Float fields mark "invalid" with all bits set, which is a NaN.
    n.is_finite().then_some(n)
}

/// Calls `visit` for every data message of the given global types, with
/// its definition, its content and its timestamp (explicit or from a
/// compressed timestamp header). Chained FIT files are walked one after
/// the other.
fn walk(
    bytes: &[u8],
    globals: &[u16],
    mut visit: impl FnMut(&Definition, &[u8], Option<u32>),
) -> Result<(), FileError> {
    let mut rest = bytes;
    while is_fit(rest) {
        let Some(&[header_size, _, _, _, s0, s1, s2, s3]) = rest.first_chunk::<8>() else {
            break;
        };
        let header_size = usize::from(header_size);
        let data_size = u32::from_le_bytes([s0, s1, s2, s3]);
        if header_size < 12 {
            return Err(FileError::Invalid);
        }
        let end = header_size.saturating_add(data_size as usize);
        let data = rest
            .get(header_size..end.min(rest.len()))
            .ok_or(FileError::Invalid)?;
        walk_records(data, globals, &mut visit)?;
        // Skip the file CRC to the next chained file, if any.
        rest = rest.get(end.saturating_add(2)..).unwrap_or_default();
    }
    Ok(())
}

fn walk_records(
    mut data: &[u8],
    globals: &[u16],
    visit: &mut impl FnMut(&Definition, &[u8], Option<u32>),
) -> Result<(), FileError> {
    // Local message types 0..15, each redefinable at any point.
    let mut defs: [Option<Definition>; 16] = Default::default();
    let mut last_timestamp: Option<u32> = None;

    while let Some((&header, tail)) = data.split_first() {
        data = tail;
        if header & 0x80 != 0 {
            // Compressed timestamp header: a data message with a 5-bit
            // offset to the last full timestamp.
            let local = usize::from((header >> 5) & 0x03);
            let offset = u32::from(header & 0x1F);
            let ts = last_timestamp.map(|last| {
                let mut ts = (last & !0x1F) | offset;
                if offset < last & 0x1F {
                    ts = ts.wrapping_add(0x20);
                }
                ts
            });
            last_timestamp = ts.or(last_timestamp);
            let def = defs
                .get(local)
                .and_then(Option::as_ref)
                .ok_or(FileError::Invalid)?;
            let Some((content, tail)) = data.split_at_checked(def.size) else {
                break; // cut short
            };
            data = tail;
            if globals.contains(&def.global) {
                visit(def, content, ts);
            }
        } else if header & 0x40 != 0 {
            // Definition message.
            let local = usize::from(header & 0x0F);
            let developer = header & 0x20 != 0;
            let Some((&[_, architecture, g0, g1, count], tail)) = data.split_first_chunk::<5>()
            else {
                break;
            };
            let big_endian = architecture == 1;
            let global = if big_endian {
                u16::from_be_bytes([g0, g1])
            } else {
                u16::from_le_bytes([g0, g1])
            };
            let count = usize::from(count);
            let Some((field_defs, mut tail)) = tail.split_at_checked(count * 3) else {
                break;
            };
            let mut def = Definition {
                global,
                big_endian,
                ..Definition::default()
            };
            for &[num, size, base] in field_defs.as_chunks::<3>().0 {
                let base = base & 0x1F;
                if wanted(global, num) {
                    def.fields.push(Field {
                        num,
                        offset: u16::try_from(def.size).map_err(|_| FileError::Invalid)?,
                        size,
                        base,
                    });
                }
                def.size = def.size.saturating_add(usize::from(size));
            }
            if developer {
                let Some((&count, rest)) = tail.split_first() else {
                    break;
                };
                let Some((dev_defs, rest)) = rest.split_at_checked(usize::from(count) * 3) else {
                    break;
                };
                def.size = dev_defs
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .fold(def.size, |size, &[_, field_size, _]| {
                        size.saturating_add(usize::from(field_size))
                    });
                tail = rest;
            }
            data = tail;
            if let Some(slot) = defs.get_mut(local) {
                *slot = Some(def);
            }
        } else {
            // Data message with a normal header.
            let local = usize::from(header & 0x0F);
            let def = defs
                .get(local)
                .and_then(Option::as_ref)
                .ok_or(FileError::Invalid)?;
            let Some((content, tail)) = data.split_at_checked(def.size) else {
                break;
            };
            data = tail;
            let ts = def.uint(content, TIMESTAMP);
            if ts.is_some() {
                last_timestamp = ts;
            }
            if globals.contains(&def.global) {
                visit(def, content, ts);
            }
        }
    }
    Ok(())
}

fn datetime(fit_seconds: u32) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp(i64::from(fit_seconds).checked_add(FIT_EPOCH)?).ok()
}

/// Semicircles (2^31 = 180°) to degrees.
fn degrees(semicircles: f64) -> f64 {
    semicircles * (180.0 / 2_147_483_648.0)
}

fn point(lat: Option<f64>, lon: Option<f64>) -> Option<Point> {
    let p = Point {
        lat: degrees(lat?),
        lon: degrees(lon?),
    };
    // 0/0 is what some devices write before they have a fix.
    let valid = (-90.0..=90.0).contains(&p.lat)
        && (-180.0..=180.0).contains(&p.lon)
        && (p.lat != 0.0 || p.lon != 0.0);
    valid.then_some(p)
}

pub fn parse(bytes: &[u8]) -> Result<Vec<Summary>, FileError> {
    use session::{
        ASCENT, DESCENT, DISTANCE, ELAPSED_TIME, MOVING_TIME, SPORT, START_LAT, START_LON,
        START_TIME, SUB_SPORT, TIMER_TIME,
    };

    let mut summaries = Vec::new();
    let mut missing_start = false;
    walk(bytes, &[SESSION], |def, data, _| {
        let n = |num| def.number(data, num);
        let started_at = def.uint(data, START_TIME).and_then(datetime);
        let timer = n(TIMER_TIME).map(|t| t / 1000.0);
        let elapsed = n(ELAPSED_TIME).map(|t| t / 1000.0);
        let start = point(n(START_LAT), n(START_LON));
        missing_start |= start.is_none();
        summaries.push((
            started_at,
            Summary {
                // Placeholder until the start time is checked below.
                started_at: OffsetDateTime::UNIX_EPOCH,
                distance: n(DISTANCE).map_or(0.0, |d| d / 100.0),
                moving_time: n(MOVING_TIME)
                    .map(|t| t / 1000.0)
                    .or(timer)
                    .or(elapsed)
                    .unwrap_or(0.0),
                elapsed_time: elapsed.or(timer).unwrap_or(0.0),
                elevation_gain: n(ASCENT),
                elevation_loss: n(DESCENT),
                start,
                r#type: activity_type(
                    def.uint(data, SPORT).and_then(|s| u8::try_from(s).ok()),
                    def.uint(data, SUB_SPORT).and_then(|s| u8::try_from(s).ok()),
                ),
                name: None,
            },
        ));
    })?;
    if summaries.is_empty() {
        return Err(FileError::Invalid);
    }
    let mut summaries = summaries
        .into_iter()
        .map(|(started_at, s)| {
            Ok(Summary {
                started_at: started_at.ok_or(FileError::NoTimestamps)?,
                ..s
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    if missing_start {
        fill_start_from_track(bytes, &mut summaries)?;
    }
    Ok(summaries)
}

/// Second pass, only for sessions without a start position (rare): their
/// start is the first track point at or after the session start.
fn fill_start_from_track(bytes: &[u8], summaries: &mut [Summary]) -> Result<(), FileError> {
    let mut open: Vec<(i64, &mut Option<Point>)> = summaries
        .iter_mut()
        .filter(|s| s.start.is_none())
        .map(|s| {
            (
                s.started_at.unix_timestamp().saturating_sub(FIT_EPOCH),
                &mut s.start,
            )
        })
        .collect();
    walk(bytes, &[RECORD], |def, data, ts| {
        let Some(ts) = ts else { return };
        let Some(p) = point(def.number(data, record::LAT), def.number(data, record::LON)) else {
            return;
        };
        for (start, slot) in &mut open {
            if slot.is_none() && i64::from(ts) >= *start {
                **slot = Some(p);
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sports() {
        use sub_sport::*;
        let t = activity_type;
        let cycling = Some(sport::CYCLING);
        assert_eq!(t(cycling, Some(7)), Some(RideType::Ride)); // road
        assert_eq!(t(cycling, None), Some(RideType::Ride));
        assert_eq!(t(cycling, Some(GRAVEL_CYCLING)), Some(RideType::GravelRide));
        assert_eq!(t(cycling, Some(MOUNTAIN)), Some(RideType::MtbRide));
        assert_eq!(
            t(cycling, Some(VIRTUAL_ACTIVITY)),
            Some(RideType::VirtualRide)
        );
        assert_eq!(
            t(Some(sport::TRAINING), Some(INDOOR_CYCLING)),
            Some(RideType::VirtualRide)
        );
        assert_eq!(
            t(Some(sport::E_BIKING), Some(E_BIKE_MOUNTAIN)),
            Some(RideType::EMtbRide)
        );
        assert_eq!(t(Some(sport::E_BIKING), None), Some(RideType::EBikeRide));
        assert_eq!(t(Some(1), Some(3)), None); // running, trail
        assert_eq!(t(Some(sport::TRAINING), Some(20)), None); // strength_training
        assert_eq!(t(None, None), Some(RideType::Ride));
    }

    #[test]
    fn semicircles() {
        let p = point(Some(572_662_306.0), Some(93_206_755.0)).unwrap();
        assert!((p.lat - 48.0).abs() < 1e-6, "{p:?}");
        assert!((p.lon - 7.8125).abs() < 1e-3, "{p:?}");
        assert_eq!(point(Some(0.0), Some(0.0)), None);
        assert_eq!(point(None, Some(1.0)), None);
    }

    #[test]
    fn invalid_values() {
        assert_eq!(read_number(&[0xFF, 0xFF, 0xFF, 0xFF], 0x06, false), None);
        assert_eq!(read_number(&[0xFF, 0xFF, 0xFF, 0x7F], 0x05, false), None);
        assert_eq!(read_number(&[0x7F, 0xFF, 0xFF, 0xFF], 0x05, true), None);
        assert_eq!(read_number(&[1, 0], 0x84 & 0x1F, false), Some(1.0));
        assert_eq!(read_number(&[0, 1], 0x84 & 0x1F, true), Some(1.0));
        assert_eq!(read_number(&[0, 0], 0x0B, false), None); // uint16z
        assert_eq!(read_number(&[1], 0x06, false), None); // too short
        assert_eq!(read_number(b"abc", 0x07, false), None); // string
    }
}
