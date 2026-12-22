//! Points in time as clients send and receive them.

use std::borrow::Cow;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use time::{OffsetDateTime, format_description::well_known::Rfc3339, macros::datetime};
use utoipa::{
    PartialSchema, ToSchema,
    openapi::{KnownFormat, ObjectBuilder, RefOr, Schema, SchemaFormat, Type},
};

/// A point in time, RFC 3339 on the wire, normalised to UTC in responses.
/// Reading one refuses years outside of 1900 to 2199, which leaves room for
/// adding intervals later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(pub OffsetDateTime);

impl Timestamp {
    /// Whether `at` lies in the years we accept from clients and files.
    pub fn is_plausible(at: OffsetDateTime) -> bool {
        (datetime!(1900-01-01 0:00 UTC)..datetime!(2200-01-01 0:00 UTC)).contains(&at)
    }
}

impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let utc = self.0.to_offset(time::UtcOffset::UTC);
        s.serialize_str(&utc.format(&Rfc3339).map_err(serde::ser::Error::custom)?)
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Cow::<str>::deserialize(d)?;
        let at = OffsetDateTime::parse(&raw, &Rfc3339).map_err(D::Error::custom)?;
        if Self::is_plausible(at) {
            Ok(Self(at))
        } else {
            Err(D::Error::custom("year out of range"))
        }
    }
}

impl From<OffsetDateTime> for Timestamp {
    fn from(t: OffsetDateTime) -> Self {
        Self(t)
    }
}

impl PartialSchema for Timestamp {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::String)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::DateTime)))
            .examples([serde_json::json!("2027-03-01T10:00:00Z")])
            .into()
    }
}

impl ToSchema for Timestamp {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responses_are_in_utc() {
        let ts: Timestamp = serde_json::from_str("\"2027-03-01T12:00:00+02:00\"").unwrap();
        assert_eq!(
            serde_json::to_string(&ts).unwrap(),
            "\"2027-03-01T10:00:00Z\""
        );
    }

    #[test]
    fn only_plausible_years_are_read() {
        let read = |s: &str| serde_json::from_value::<Timestamp>(s.into());
        assert!(read("1900-01-01T00:00:00Z").is_ok());
        assert!(read("2199-12-31T23:59:59Z").is_ok());
        for bad in [
            "1899-12-31T23:59:59Z",
            "2200-01-01T00:00:00Z",
            "0001-01-01T00:00:00+14:00",
            "9999-12-31T23:59:59-12:00",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
