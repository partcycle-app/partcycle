//! GPX and TCX: XML track formats. Distance, moving time, elevation gain and loss
//! are summed up while reading the track points, which are not kept; TCX lap
//! totals win where present.

use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::Point;
use crate::{FileError, MAX_RIDES_PER_FILE, Summary, haversine, type_from_text};

/// Slower than this between two points counts as standing (m/s, 3.6 km/h).
const MIN_MOVING_SPEED: f64 = 1.0;
/// Elevation changes smaller than this are treated as noise (metres).
const ELEVATION_HYSTERESIS: f64 = 3.0;
/// Elements nested deeper than this are not a track file.
const MAX_DEPTH: usize = 64;
/// Attributes looked at per element.
const MAX_ATTRIBUTES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Gpx,
    Tcx,
}

/// Looks at the root element in the first few kilobytes.
pub fn detect(text: &str) -> Option<Format> {
    let head = text.get(..text.floor_char_boundary(4096)).unwrap_or(text);
    if head.contains("<gpx") {
        Some(Format::Gpx)
    } else if head.contains("<TrainingCenterDatabase") {
        Some(Format::Tcx)
    } else {
        None
    }
}

fn parse_time(raw: &str) -> Option<OffsetDateTime> {
    let raw = raw.trim();
    OffsetDateTime::parse(raw, &Rfc3339)
        .or_else(|_| OffsetDateTime::parse(&format!("{raw}Z"), &Rfc3339))
        .ok()
}

#[derive(Debug, Default, Clone, Copy)]
struct TrackPoint {
    pos: Option<Point>,
    ele: Option<f64>,
    time: Option<OffsetDateTime>,
}

/// Totals over track segments; points of different segments are not joined.
/// Each point is counted and dropped once the next one starts.
#[derive(Debug, Default)]
struct Track {
    /// The point being read.
    current: Option<TrackPoint>,
    any_point: bool,
    /// The last point with a position in this segment, and its time.
    previous: Option<(Point, Option<OffsetDateTime>)>,
    /// The elevation the next climb or descent in this segment counts from.
    reference: Option<f64>,
    first_time: Option<OffsetDateTime>,
    last_time: Option<OffsetDateTime>,
    start: Option<Point>,
    /// Metres.
    distance: f64,
    /// Seconds.
    moving_time: f64,
    /// Metres climbed and descended, if any point has an elevation.
    elevation: Option<(f64, f64)>,
}

impl Track {
    fn new_segment(&mut self) {
        self.finish_point();
        self.previous = None;
        self.reference = None;
    }

    fn push(&mut self, p: TrackPoint) {
        self.finish_point();
        self.any_point = true;
        self.current = Some(p);
    }

    fn last_mut(&mut self) -> Option<&mut TrackPoint> {
        self.current.as_mut()
    }

    /// Counts the point being read; nothing changes it any more.
    fn finish_point(&mut self) {
        let Some(p) = self.current.take() else { return };
        if let Some(time) = p.time {
            self.first_time = Some(self.first_time.map_or(time, |t| t.min(time)));
            self.last_time = Some(self.last_time.map_or(time, |t| t.max(time)));
        }
        if let Some(pos) = p.pos {
            self.start.get_or_insert(pos);
            if let Some((from, since)) = self.previous.replace((pos, p.time)) {
                self.count_leg(haversine(from, pos), since, p.time);
            }
        }
        if let Some(ele) = p.ele {
            self.count_elevation(ele);
        }
    }

    /// Adds the way between two points of a segment.
    fn count_leg(&mut self, d: f64, from: Option<OffsetDateTime>, to: Option<OffsetDateTime>) {
        self.distance += d;
        if let (Some(from), Some(to)) = (from, to) {
            let dt = (to - from).as_seconds_f64();
            if dt > 0.0 && d / dt >= MIN_MOVING_SPEED {
                self.moving_time += dt;
            }
        }
    }

    /// Adds to the climbs or descents, ignoring wiggles below
    /// [`ELEVATION_HYSTERESIS`].
    fn count_elevation(&mut self, ele: f64) {
        let (gain, loss) = self.elevation.get_or_insert_default();
        match self.reference {
            Some(r) if ele >= r + ELEVATION_HYSTERESIS => *gain += ele - r,
            Some(r) if ele <= r - ELEVATION_HYSTERESIS => *loss += r - ele,
            Some(_) => return,
            None => {}
        }
        self.reference = Some(ele);
    }
}

/// Element path and text of the element being read, on top of quick-xml.
struct Walker<'a> {
    reader: Reader<&'a [u8]>,
    path: Vec<String>,
    text: String,
    pop_next: bool,
    close_next: bool,
}

enum Step<'a> {
    /// An element opened; [`attr`] reads its attributes.
    Open(BytesStart<'a>),
    /// An element closed: `here()` still names it and `text` holds its text.
    Close,
    Eof,
}

impl<'a> Walker<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            reader: Reader::from_str(text),
            path: Vec::new(),
            text: String::new(),
            pop_next: false,
            close_next: false,
        }
    }

    /// The current element's local name and its parent's.
    fn here(&self) -> (&str, &str) {
        let name = self.path.last().map_or("", String::as_str);
        let parent = self
            .path
            .len()
            .checked_sub(2)
            .and_then(|i| self.path.get(i))
            .map_or("", String::as_str);
        (name, parent)
    }

    fn open(&mut self, e: BytesStart<'a>) -> Result<Step<'a>, FileError> {
        if self.path.len() >= MAX_DEPTH {
            return Err(FileError::Invalid);
        }
        self.path.push(e.local_name().as_ref().to_owned());
        self.text.clear();
        Ok(Step::Open(e))
    }

    fn next(&mut self) -> Result<Step<'a>, FileError> {
        if self.pop_next {
            self.path.pop();
            self.pop_next = false;
        }
        if self.close_next {
            self.close_next = false;
            self.pop_next = true;
            return Ok(Step::Close);
        }
        loop {
            match self.reader.read_event().map_err(|_| FileError::Invalid)? {
                Event::Start(e) => return self.open(e),
                Event::Empty(e) => {
                    self.close_next = true;
                    return self.open(e);
                }
                Event::Text(t) => self.text.push_str(&t.xml10_content()),
                Event::CData(t) => self.text.push_str(&t),
                Event::GeneralRef(r) => {
                    let resolved = match r.resolve_char_ref() {
                        Ok(Some(c)) => Some(c),
                        _ => match &*r {
                            "amp" => Some('&'),
                            "lt" => Some('<'),
                            "gt" => Some('>'),
                            "quot" => Some('"'),
                            "apos" => Some('\''),
                            _ => None,
                        },
                    };
                    self.text.extend(resolved);
                }
                Event::End(_) => {
                    self.pop_next = true;
                    return Ok(Step::Close);
                }
                Event::Eof => return Ok(Step::Eof),
                _ => {}
            }
        }
    }
}

/// The attribute with this local name among the first [`MAX_ATTRIBUTES`].
fn attr(e: &BytesStart<'_>, name: &str) -> Option<String> {
    e.attributes()
        .with_checks(false)
        .flatten()
        .take(MAX_ATTRIBUTES)
        .find(|a| a.key.local_name().as_ref() == name)
        .and_then(|a| a.normalized_value(XmlVersion::Implicit1_0).ok())
        .map(std::borrow::Cow::into_owned)
}

fn number(raw: &str) -> Option<f64> {
    raw.trim().parse().ok().filter(|n: &f64| n.is_finite())
}

fn non_empty(raw: &str) -> Option<String> {
    let t = raw.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

fn point(lat: Option<f64>, lon: Option<f64>) -> Option<Point> {
    let p = Point {
        lat: lat?,
        lon: lon?,
    };
    ((-90.0..=90.0).contains(&p.lat) && (-180.0..=180.0).contains(&p.lon)).then_some(p)
}

fn summary(
    track: &Track,
    fallback_start: Option<OffsetDateTime>,
    (distance, moving_time): (f64, f64),
    sport: Option<&str>,
    name: Option<String>,
) -> Result<Summary, FileError> {
    let started_at = track
        .first_time
        .or(fallback_start)
        .ok_or(FileError::NoTimestamps)?;
    let elapsed_time = track
        .last_time
        .map_or(0.0, |end| (end - started_at).as_seconds_f64())
        .max(moving_time);
    Ok(Summary {
        started_at,
        elapsed_time,
        distance,
        moving_time,
        elevation_gain: track.elevation.map(|(gain, _)| gain),
        elevation_loss: track.elevation.map(|(_, loss)| loss),
        start: track.start,
        r#type: type_from_text(sport.unwrap_or("")),
        name,
    })
}

/// A GPX file as one ride: all tracks and segments together.
pub fn parse_gpx(text: &str) -> Result<Summary, FileError> {
    let mut w = Walker::new(text);
    let mut track = Track::default();
    let (mut name, mut meta_name, mut sport, mut meta_time) = (None, None, None, None);
    let mut saw_root = false;
    loop {
        match w.next()? {
            Step::Open(e) => match w.here().0 {
                "gpx" => saw_root = true,
                "trkseg" => track.new_segment(),
                "trkpt" => track.push(TrackPoint {
                    pos: point(
                        attr(&e, "lat").as_deref().and_then(number),
                        attr(&e, "lon").as_deref().and_then(number),
                    ),
                    ..TrackPoint::default()
                }),
                _ => {}
            },
            Step::Close => match w.here() {
                ("ele", "trkpt") => {
                    let ele = number(&w.text);
                    if let Some(p) = track.last_mut() {
                        p.ele = ele;
                    }
                }
                ("time", "trkpt") => {
                    let time = parse_time(&w.text);
                    if let Some(p) = track.last_mut() {
                        p.time = time;
                    }
                }
                ("time", "metadata") => meta_time = parse_time(&w.text),
                ("name", "trk") if name.is_none() => name = non_empty(&w.text),
                ("name", "metadata") => meta_name = non_empty(&w.text),
                ("type", "trk") if sport.is_none() => sport = non_empty(&w.text),
                _ => {}
            },
            Step::Eof => break,
        }
    }
    track.finish_point();
    if !saw_root || !track.any_point {
        return Err(FileError::Invalid);
    }
    summary(
        &track,
        meta_time,
        (track.distance, track.moving_time),
        sport.as_deref(),
        name.or(meta_name),
    )
}

#[derive(Default)]
struct TcxActivity {
    sport: Option<String>,
    id_time: Option<OffsetDateTime>,
    lap_time: f64,
    lap_distance: f64,
    track: Track,
}

/// A TCX file: one ride per `<Activity>`.
pub fn parse_tcx(text: &str) -> Result<Vec<Summary>, FileError> {
    let mut w = Walker::new(text);
    let mut done = Vec::new();
    let mut current: Option<TcxActivity> = None;
    loop {
        match w.next()? {
            Step::Open(e) => match w.here().0 {
                "Activity" => {
                    current = Some(TcxActivity {
                        sport: attr(&e, "Sport"),
                        ..TcxActivity::default()
                    });
                }
                "Track" => {
                    if let Some(a) = &mut current {
                        a.track.new_segment();
                    }
                }
                "Trackpoint" => {
                    if let Some(a) = &mut current {
                        a.track.push(TrackPoint::default());
                    }
                }
                _ => {}
            },
            Step::Close => {
                let Some(a) = &mut current else { continue };
                let (name, parent) = w.here();
                match (name, parent) {
                    ("Id", "Activity") => a.id_time = parse_time(&w.text),
                    ("TotalTimeSeconds", "Lap") => a.lap_time += number(&w.text).unwrap_or(0.0),
                    ("DistanceMeters", "Lap") => a.lap_distance += number(&w.text).unwrap_or(0.0),
                    ("Time", "Trackpoint") => {
                        let time = parse_time(&w.text);
                        if let Some(p) = a.track.last_mut() {
                            p.time = time;
                        }
                    }
                    ("AltitudeMeters", "Trackpoint") => {
                        let ele = number(&w.text);
                        if let Some(p) = a.track.last_mut() {
                            p.ele = ele;
                        }
                    }
                    ("LatitudeDegrees", "Position") => {
                        let lat = number(&w.text);
                        if let Some(p) = a.track.last_mut() {
                            p.pos = Some(Point {
                                lat: lat.unwrap_or(f64::NAN),
                                lon: p.pos.map_or(f64::NAN, |p| p.lon),
                            });
                        }
                    }
                    ("LongitudeDegrees", "Position") => {
                        let lon = number(&w.text);
                        if let Some(p) = a.track.last_mut() {
                            p.pos = Some(Point {
                                lat: p.pos.map_or(f64::NAN, |p| p.lat),
                                lon: lon.unwrap_or(f64::NAN),
                            });
                        }
                    }
                    ("Trackpoint", _) => {
                        // Keep only complete, valid positions.
                        if let Some(p) = a.track.last_mut() {
                            p.pos = p.pos.and_then(|q| point(Some(q.lat), Some(q.lon)));
                        }
                    }
                    ("Activity", _) => {
                        let Some(mut a) = current.take() else {
                            continue;
                        };
                        if done.len() >= MAX_RIDES_PER_FILE {
                            return Err(FileError::TooLarge);
                        }
                        a.track.finish_point();
                        let totals = (
                            if a.lap_distance > 0.0 {
                                a.lap_distance
                            } else {
                                a.track.distance
                            },
                            if a.lap_time > 0.0 {
                                a.lap_time
                            } else {
                                a.track.moving_time
                            },
                        );
                        done.push(summary(
                            &a.track,
                            a.id_time,
                            totals,
                            a.sport.as_deref(),
                            None,
                        )?);
                    }
                    _ => {}
                }
            }
            Step::Eof => break,
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;
    use crate::RideType;

    /// Points 0.001° of latitude (about 111 m) apart, 20 s each, with a
    /// two-minute stop in the middle and some elevation noise.
    fn gpx() -> String {
        let mut pts = String::new();
        let eles = [300.0, 301.0, 299.5, 305.0, 312.0, 310.5, 320.0];
        let mut t = 0;
        for (i, ele) in eles.iter().enumerate() {
            if i == 4 {
                t += 120; // standing at the same spot
                pts.push_str(&format!(
                    r#"<trkpt lat="{lat}" lon="7.85"><ele>{ele}</ele><time>2027-03-01T10:{m:02}:{s:02}Z</time></trkpt>"#,
                    lat = 48.0 + 0.001 * (i - 1) as f64,
                    m = t / 60,
                    s = t % 60,
                ));
            }
            t += 20;
            pts.push_str(&format!(
                r#"<trkpt lat="{lat}" lon="7.85"><ele>{ele}</ele><time>2027-03-01T10:{m:02}:{s:02}Z</time></trkpt>"#,
                lat = 48.0 + 0.001 * i as f64,
                m = t / 60,
                s = t % 60,
            ));
        }
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<gpx version="1.1" creator="test" xmlns="http://www.topografix.com/GPX/1/1">
  <metadata><name>Meta</name><time>2027-03-01T09:00:00Z</time></metadata>
  <trk><name>Schauinsland &amp; zur&#252;ck</name><type>gravel_cycling</type>
    <trkseg>{pts}</trkseg>
  </trk>
</gpx>"#
        )
    }

    #[test]
    fn climbs_and_descents_ignore_noise() {
        let point = |ele: f64| TrackPoint {
            ele: Some(ele),
            ..TrackPoint::default()
        };
        let mut track = Track::default();
        for ele in [100.0, 110.0, 108.0, 95.0, 96.5, 90.0] {
            track.push(point(ele));
        }
        track.finish_point();
        // Up 10, down 20 (108 and 96.5 are noise).
        assert_eq!(track.elevation, Some((10.0, 20.0)));
        // A new segment does not continue the last one.
        track.new_segment();
        track.push(point(500.0));
        track.finish_point();
        assert_eq!(track.elevation, Some((10.0, 20.0)));
        assert_eq!(Track::default().elevation, None);
    }

    #[test]
    fn gpx_summary() {
        let s = parse_gpx(&gpx()).unwrap();
        assert_eq!(s.started_at, datetime!(2027-03-01 10:00:20 UTC));
        assert_eq!(s.name.as_deref(), Some("Schauinsland & zurück"));
        assert_eq!(s.r#type, Some(RideType::GravelRide));
        assert!((s.distance - 6.0 * 111.2).abs() < 2.0, "{}", s.distance);
        // Six moving legs of 20 s; the stop does not count.
        assert_eq!(s.moving_time, 120.0);
        assert_eq!(s.elapsed_time, 240.0);
        // 300 -> 305 -> 312 -> (310.5 is noise) -> 320
        assert_eq!(s.elevation_gain, Some(20.0));
        assert_eq!(s.elevation_loss, Some(0.0));
        assert_eq!(
            s.start,
            Some(Point {
                lat: 48.0,
                lon: 7.85
            })
        );
    }

    #[test]
    fn gpx_without_times_or_points() {
        let no_time = r#"<gpx><trk><trkseg><trkpt lat="1" lon="1"/><trkpt lat="1.001" lon="1"/></trkseg></trk></gpx>"#;
        assert_eq!(parse_gpx(no_time).unwrap_err(), FileError::NoTimestamps);
        let empty = r"<gpx><metadata><time>2027-03-01T09:00:00Z</time></metadata></gpx>";
        assert_eq!(parse_gpx(empty).unwrap_err(), FileError::Invalid);
        assert_eq!(parse_gpx("<gpx><trk>").unwrap_err(), FileError::Invalid);
    }

    #[test]
    fn gpx_running_is_not_a_ride() {
        let run = gpx().replace("gravel_cycling", "running");
        assert_eq!(parse_gpx(&run).unwrap().r#type, None);
    }

    #[test]
    fn tcx_uses_lap_totals() {
        let tcx = r#"<?xml version="1.0"?>
<TrainingCenterDatabase xmlns="http://www.garmin.com/xmlschemas/TrainingCenterDatabase/v2">
 <Activities>
  <Activity Sport="Biking">
   <Id>2027-03-01T10:00:00Z</Id>
   <Lap StartTime="2027-03-01T10:00:00Z">
    <TotalTimeSeconds>1800.5</TotalTimeSeconds><DistanceMeters>12000</DistanceMeters>
    <Track>
     <Trackpoint><Time>2027-03-01T10:00:00Z</Time>
      <Position><LatitudeDegrees>48.0</LatitudeDegrees><LongitudeDegrees>7.85</LongitudeDegrees></Position>
      <AltitudeMeters>300</AltitudeMeters><DistanceMeters>0</DistanceMeters></Trackpoint>
     <Trackpoint><Time>2027-03-01T10:00:10Z</Time><AltitudeMeters>310</AltitudeMeters></Trackpoint>
    </Track>
   </Lap>
   <Lap StartTime="2027-03-01T10:30:00Z">
    <TotalTimeSeconds>600</TotalTimeSeconds><DistanceMeters>4000</DistanceMeters>
   </Lap>
  </Activity>
  <Activity Sport="Running"><Id>2027-03-02T10:00:00Z</Id>
   <Lap StartTime="2027-03-02T10:00:00Z"><TotalTimeSeconds>60</TotalTimeSeconds><DistanceMeters>200</DistanceMeters></Lap>
  </Activity>
 </Activities>
</TrainingCenterDatabase>"#;
        let all = parse_tcx(tcx).unwrap();
        assert_eq!(all.len(), 2);
        let ride = &all[0];
        assert_eq!(ride.started_at, datetime!(2027-03-01 10:00:00 UTC));
        assert_eq!(ride.distance, 16_000.0);
        assert_eq!(ride.moving_time, 2_400.5);
        assert_eq!(ride.elevation_gain, Some(10.0));
        assert_eq!(ride.elevation_loss, Some(0.0));
        assert_eq!(
            ride.start,
            Some(Point {
                lat: 48.0,
                lon: 7.85
            })
        );
        assert_eq!(ride.r#type, Some(RideType::Ride));
        // No track points: the start comes from <Id>.
        assert_eq!(all[1].started_at, datetime!(2027-03-02 10:00:00 UTC));
        assert_eq!(all[1].r#type, None);
    }

    #[test]
    fn limits_rides_and_nesting() {
        let tcx = |n| {
            let ride = "<Activity><Id>2027-03-01T10:00:00Z</Id></Activity>".repeat(n);
            format!("<TrainingCenterDatabase>{ride}</TrainingCenterDatabase>")
        };
        assert_eq!(parse_tcx(&tcx(MAX_RIDES_PER_FILE)).unwrap().len(), 100);
        assert_eq!(
            parse_tcx(&tcx(MAX_RIDES_PER_FILE + 1)).unwrap_err(),
            FileError::TooLarge
        );
        let nested = format!("<gpx>{}{}</gpx>", "<a>".repeat(64), "</a>".repeat(64));
        assert_eq!(parse_gpx(&nested).unwrap_err(), FileError::Invalid);
    }

    #[test]
    fn detects_formats() {
        assert_eq!(detect("<?xml?><gpx>"), Some(Format::Gpx));
        assert_eq!(detect("<TrainingCenterDatabase>"), Some(Format::Tcx));
        assert_eq!(detect("<html>"), None);
    }
}
