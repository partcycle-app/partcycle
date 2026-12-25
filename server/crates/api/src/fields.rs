//! Wire types and validation shared by the resource endpoints.

use std::borrow::Cow;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use time::{Date, macros::format_description};
use utoipa::{
    PartialSchema, ToSchema,
    openapi::{KnownFormat, ObjectBuilder, RefOr, Schema, SchemaFormat, Type},
};

use crate::error::ApiError;

/// Converts metres or seconds from a file or a provider to a whole number,
/// truncating toward zero. `as` saturates at the `i64` bounds and turns NaN
/// into 0, which is what we want for such values; round first where needed.
#[expect(
    clippy::cast_possible_truncation,
    reason = "saturating float to integer conversion is intended"
)]
pub fn saturating_i64(x: f64) -> i64 {
    x as i64
}

/// A calendar day, `YYYY-MM-DD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day(pub Date);

const DAY_FORMAT: &[time::format_description::BorrowedFormatItem<'_>] =
    format_description!("[year]-[month]-[day]");

impl Serialize for Day {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(
            &self
                .0
                .format(DAY_FORMAT)
                .map_err(serde::ser::Error::custom)?,
        )
    }
}

impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Cow::<str>::deserialize(d)?;
        Date::parse(&raw, DAY_FORMAT)
            .map(Self)
            .map_err(D::Error::custom)
    }
}

impl PartialSchema for Day {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::String)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::Date)))
            .examples([serde_json::json!("2027-03-01")])
            .into()
    }
}

impl ToSchema for Day {}

/// For merge-patch fields: absent -> `None`, `null` -> `Some(None)`,
/// a value -> `Some(Some(value))`. Use with `#[serde(default)]`.
pub fn nullable<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// Longest name, brand or model we accept.
pub const MAX_NAME_LEN: usize = 200;
/// Longest note we accept.
pub const MAX_NOTES_LEN: usize = 10_000;

/// A required, trimmed, non-empty name.
pub fn name(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_LEN {
        return Err(ApiError::invalid("invalid_name"));
    }
    Ok(name.to_owned())
}

/// An optional text: trimmed, empty becomes `None`.
pub fn optional_text(
    raw: Option<&str>,
    max: usize,
    code: &'static str,
) -> Result<Option<String>, ApiError> {
    match raw.map(str::trim) {
        None | Some("") => Ok(None),
        Some(text) if text.chars().count() > max => Err(ApiError::invalid(code)),
        Some(text) => Ok(Some(text.to_owned())),
    }
}

/// A price as a decimal string with up to 8 integer and 2 fractional digits,
/// e.g. `"49.99"`. Stored as `numeric(10, 2)`.
pub fn price(raw: Option<&str>) -> Result<Option<String>, ApiError> {
    let Some(raw) = raw.map(str::trim) else {
        return Ok(None);
    };
    let (int, frac) = raw.split_once('.').unwrap_or((raw, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let valid = (1..=8).contains(&int.len())
        && digits(int)
        && (!raw.contains('.') || (1..=2).contains(&frac.len()))
        && digits(frac);
    if valid {
        Ok(Some(raw.to_owned()))
    } else {
        Err(ApiError::invalid("invalid_price"))
    }
}

/// Usage a part had before it was entered here, in metres or seconds: not
/// negative and at most `max`, so sums over it stay in range.
pub fn initial_usage(value: i64, max: i64, code: &'static str) -> Result<i64, ApiError> {
    if (0..=max).contains(&value) {
        Ok(value)
    } else {
        Err(ApiError::invalid(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices() {
        assert_eq!(price(Some("49.99")).unwrap().as_deref(), Some("49.99"));
        assert_eq!(price(Some("120")).unwrap().as_deref(), Some("120"));
        assert_eq!(price(Some("0.5")).unwrap().as_deref(), Some("0.5"));
        assert_eq!(price(None).unwrap(), None);
        for bad in ["", ".5", "5.", "1.234", "-3", "1e3", "123456789", "4,99"] {
            assert!(price(Some(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn names_and_texts() {
        assert_eq!(name("  Chain A ").unwrap(), "Chain A");
        assert!(name("   ").is_err());
        assert!(name(&"x".repeat(MAX_NAME_LEN + 1)).is_err());
        assert_eq!(optional_text(Some("  "), 10, "x").unwrap(), None);
        assert!(optional_text(Some("too long"), 3, "x").is_err());
    }

    #[test]
    fn wire_formats() {
        let day: Day = serde_json::from_str("\"2027-03-01\"").unwrap();
        assert_eq!(serde_json::to_string(&day).unwrap(), "\"2027-03-01\"");
        assert!(serde_json::from_str::<Day>("\"01.03.2027\"").is_err());
    }
}
