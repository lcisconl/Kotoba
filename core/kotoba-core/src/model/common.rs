//! Small shared value types and serde helpers: image geometry ([`Point`], [`Quad`]), text spans
//! ([`Span`]), per-level counters ([`LevelCounts`]), explicit-null patch values
//! ([`NullableString`] & co.).

use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::{SerializeTuple, Serializer};
use serde::{Deserialize, Serialize};
use std::fmt;

use super::enums::{JlptLevel, VerbClass};

// ---------------------------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------------------------

/// A point in image pixels. JSON: `[x, y]`.
#[derive(Debug, Clone, Copy, PartialEq, Default, uniffi::Record)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Serialize for Point {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut t = s.serialize_tuple(2)?;
        t.serialize_element(&self.x)?;
        t.serialize_element(&self.y)?;
        t.end()
    }
}

impl<'de> Deserialize<'de> for Point {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Vec::<f64>::deserialize(d)?;
        match v.as_slice() {
            [x, y] => Ok(Point { x: *x, y: *y }),
            _ => Err(de::Error::invalid_length(v.len(), &"a point [x, y]")),
        }
    }
}

/// Four image-pixel corners, clockwise from top-left (an OCR line or a token box).
/// JSON: `[[x,y],[x,y],[x,y],[x,y]]`.
#[derive(Debug, Clone, Copy, PartialEq, Default, uniffi::Record)]
pub struct Quad {
    pub top_left: Point,
    pub top_right: Point,
    pub bottom_right: Point,
    pub bottom_left: Point,
}

impl Quad {
    /// The corners in wire order (clockwise from top-left).
    pub fn points(&self) -> [Point; 4] {
        [self.top_left, self.top_right, self.bottom_right, self.bottom_left]
    }
}

impl Serialize for Quad {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.points().serialize(s)
    }
}

impl<'de> Deserialize<'de> for Quad {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Vec::<Point>::deserialize(d)?;
        match v.as_slice() {
            [a, b, c, e] => Ok(Quad { top_left: *a, top_right: *b, bottom_right: *c, bottom_left: *e }),
            _ => Err(de::Error::invalid_length(v.len(), &"a quad of 4 points")),
        }
    }
}

/// A half-open `[start, end)` range of **UTF-16 code-unit** offsets, as delivered by the server.
/// JSON: `[start, end]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, uniffi::Record)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(start: u32, end: u32) -> Self {
        Span { start, end }
    }
}

impl Serialize for Span {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut t = s.serialize_tuple(2)?;
        t.serialize_element(&self.start)?;
        t.serialize_element(&self.end)?;
        t.end()
    }
}

impl<'de> Deserialize<'de> for Span {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Span;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a span [start, end]")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Span, A::Error> {
                let start: u32 = seq.next_element()?.ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let end: u32 = seq.next_element()?.ok_or_else(|| de::Error::invalid_length(1, &self))?;
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::invalid_length(3, &self));
                }
                Ok(Span { start, end })
            }
        }
        d.deserialize_seq(V)
    }
}

// ---------------------------------------------------------------------------------------------
// Per-level counters
// ---------------------------------------------------------------------------------------------

/// `Record<JlptLevel, number>`: one counter per level, JSON keys `N5`..`N1`, `beyond`.
/// Missing keys read as 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct LevelCounts {
    #[serde(rename = "N5", default)]
    pub n5: i32,
    #[serde(rename = "N4", default)]
    pub n4: i32,
    #[serde(rename = "N3", default)]
    pub n3: i32,
    #[serde(rename = "N2", default)]
    pub n2: i32,
    #[serde(rename = "N1", default)]
    pub n1: i32,
    #[serde(default)]
    pub beyond: i32,
}

impl LevelCounts {
    /// Counter of one level.
    pub fn get(&self, level: JlptLevel) -> i32 {
        match level {
            JlptLevel::N5 => self.n5,
            JlptLevel::N4 => self.n4,
            JlptLevel::N3 => self.n3,
            JlptLevel::N2 => self.n2,
            JlptLevel::N1 => self.n1,
            JlptLevel::Beyond => self.beyond,
        }
    }

    /// Mutable counter of one level.
    pub fn get_mut(&mut self, level: JlptLevel) -> &mut i32 {
        match level {
            JlptLevel::N5 => &mut self.n5,
            JlptLevel::N4 => &mut self.n4,
            JlptLevel::N3 => &mut self.n3,
            JlptLevel::N2 => &mut self.n2,
            JlptLevel::N1 => &mut self.n1,
            JlptLevel::Beyond => &mut self.beyond,
        }
    }

    /// Sum over all levels.
    pub fn total(&self) -> i32 {
        self.n5 + self.n4 + self.n3 + self.n2 + self.n1 + self.beyond
    }
}

// ---------------------------------------------------------------------------------------------
// Explicit-null patch values
// ---------------------------------------------------------------------------------------------
//
// PATCH bodies distinguish "absent" (leave unchanged) from `null` (clear). UniFFI has no
// `Option<Option<T>>` that survives Kotlin/Swift, so a patch field is `Option<NullableX>`:
// `None` = absent, `Some(NullableX { value: None })` = send `null`, `Some(.. Some(v))` = set.

/// A patch value that may be `null` on the wire (`Option<NullableString>` field = tri-state).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(transparent)]
pub struct NullableString {
    pub value: Option<String>,
}

/// A patch value that may be `null` on the wire (`Option<NullableJlptLevel>` field = tri-state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(transparent)]
pub struct NullableJlptLevel {
    pub value: Option<JlptLevel>,
}

/// A patch value that may be `null` on the wire (`Option<NullableVerbClass>` field = tri-state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(transparent)]
pub struct NullableVerbClass {
    pub value: Option<VerbClass>,
}

/// serde `deserialize_with` for `Option<NullableX>` fields: a present key (even `null`) is
/// `Some`, so explicit nulls survive. Pair with `#[serde(default)]` for the absent case.
pub(crate) fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(d).map(Some)
}

/// serde `deserialize_with`: `null` reads as `T::default()` (e.g. an empty list).
pub(crate) fn null_as_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn point_quad_span_wire_shape() {
        let q: Quad = serde_json::from_value(json!([[1, 2], [3.5, 4], [5, 6], [7, 8.25]])).unwrap();
        assert_eq!(q.top_right, Point { x: 3.5, y: 4.0 });
        assert_eq!(q.bottom_left, Point { x: 7.0, y: 8.25 });
        assert_eq!(serde_json::to_value(q).unwrap(), json!([[1.0, 2.0], [3.5, 4.0], [5.0, 6.0], [7.0, 8.25]]));
        assert!(serde_json::from_value::<Quad>(json!([[1, 2], [3, 4], [5, 6]])).is_err());
        assert!(serde_json::from_value::<Point>(json!([1])).is_err());

        let s: Vec<Span> = serde_json::from_value(json!([[5, 6], [23, 26]])).unwrap();
        assert_eq!(s, vec![Span::new(5, 6), Span::new(23, 26)]);
        assert_eq!(serde_json::to_string(&s).unwrap(), "[[5,6],[23,26]]");
        assert!(serde_json::from_value::<Span>(json!([1, 2, 3])).is_err());
        assert!(serde_json::from_value::<Span>(json!([1])).is_err());
        assert!(serde_json::from_value::<Span>(json!([-1, 2])).is_err());
    }

    #[test]
    fn level_counts_keys() {
        let c: LevelCounts = serde_json::from_value(json!({"N5": 17, "N4": 3, "N1": 1, "beyond": 2})).unwrap();
        assert_eq!(c.get(JlptLevel::N5), 17);
        assert_eq!(c.n3, 0);
        assert_eq!(c.total(), 23);
        assert_eq!(
            serde_json::to_value(c).unwrap(),
            json!({"N5": 17, "N4": 3, "N3": 0, "N2": 0, "N1": 1, "beyond": 2})
        );
    }
}
