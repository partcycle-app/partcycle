//! A minimal FIT encoder for tests: file id, one session and a few
//! track records, little endian, with valid CRCs.

#![allow(dead_code, reason = "each test crate uses only some helpers")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "encodes small, known test values"
)]

/// Seconds between the Unix epoch and the FIT epoch (1989-12-31T00:00:00Z).
const FIT_EPOCH: i64 = 631_065_600;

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

/// Field: number, size, base type, little-endian value bytes.
type Field = (u8, u8, u8, Vec<u8>);

fn message(out: &mut Vec<u8>, local: u8, global: u16, fields: &[Field]) {
    out.push(0x40 | local);
    out.extend([0, 0]);
    out.extend(global.to_le_bytes());
    out.push(fields.len() as u8);
    for (num, size, base, _) in fields {
        out.extend([*num, *size, *base]);
    }
    out.push(local);
    for (_, _, _, value) in fields {
        out.extend(value);
    }
}

fn u32f(num: u8, v: u32) -> Field {
    (num, 4, 0x86, v.to_le_bytes().to_vec())
}

fn i32f(num: u8, v: i32) -> Field {
    (num, 4, 0x85, v.to_le_bytes().to_vec())
}

fn semicircles(deg: f64) -> i32 {
    (deg * 2_147_483_648.0 / 180.0).round() as i32
}

pub struct Ride {
    /// Unix seconds.
    pub start: i64,
    pub distance_m: f64,
    pub timer_s: f64,
    pub ascent_m: u16,
    pub descent_m: u16,
    /// FIT enums: cycling = 2, running = 1, e_biking = 21.
    pub sport: u8,
    /// gravel_cycling = 46, mountain = 8, road = 7, virtual_activity = 58.
    pub sub_sport: u8,
    pub start_point: Option<(f64, f64)>,
}

impl Default for Ride {
    fn default() -> Self {
        Self {
            start: 1_803_896_400, // 2027-03-01T10:20:00Z
            distance_m: 42_195.5,
            timer_s: 5_400.0,
            ascent_m: 650,
            descent_m: 640,
            sport: 2,
            sub_sport: 46,
            start_point: Some((47.99, 7.85)),
        }
    }
}

pub fn encode(rides: &[Ride]) -> Vec<u8> {
    let first = rides.first().map_or(0, |r| r.start);
    let mut data = Vec::new();
    message(
        &mut data,
        0,
        0,
        &[(0, 1, 0x00, vec![4]), u32f(4, (first - FIT_EPOCH) as u32)],
    );
    for ride in rides {
        let ts = (ride.start - FIT_EPOCH) as u32;
        if let Some((lat, lon)) = ride.start_point {
            // Records only, the session has no start position: the parser
            // has to take the first track point.
            message(
                &mut data,
                1,
                20,
                &[
                    u32f(253, ts + 1),
                    i32f(0, semicircles(lat)),
                    i32f(1, semicircles(lon)),
                ],
            );
        }
        message(
            &mut data,
            2,
            18,
            &[
                u32f(253, ts + ride.timer_s as u32),
                u32f(2, ts),
                u32f(8, (ride.timer_s * 1000.0) as u32),
                u32f(9, (ride.distance_m * 100.0) as u32),
                (22, 2, 0x84, ride.ascent_m.to_le_bytes().to_vec()),
                (23, 2, 0x84, ride.descent_m.to_le_bytes().to_vec()),
                (5, 1, 0x00, vec![ride.sport]),
                (6, 1, 0x00, vec![ride.sub_sport]),
            ],
        );
    }
    let mut out = vec![14, 0x20];
    out.extend(2132u16.to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(b".FIT");
    let header_crc = crc(&out);
    out.extend(header_crc.to_le_bytes());
    out.extend(&data);
    let file_crc = crc(&out);
    out.extend(file_crc.to_le_bytes());
    out
}
