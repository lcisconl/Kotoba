//! DTOs of docs/api.md (server repo) as serde + UniFFI types.
//!
//! - JSON is camelCase and matches the server byte-for-byte on round trip: nullable response
//!   fields are written as `null`; the few fields the server omits when null (`RubySegment.r`,
//!   `AnalyzedToken.parts`/`boxes`, `Analysis.image`) and every optional request field are
//!   skipped when `None`.
//! - Unknown JSON fields are ignored; absent optional fields read as `None` / empty.
//! - Timestamps are `i64` Unix milliseconds in Rust (and over FFI); on the wire they are
//!   ISO-8601 UTC with 3 fractional digits (see [`time`]).
//! - Text offsets (`start`, `end`, [`Span`]) stay UTF-16 code units as delivered; the `text` and
//!   `reader` modules convert them.
//! - Ids are `i64`, counters `i32`. Generic `Paged<T>` becomes one record per item type
//!   (`PagedWord`, ...), because UniFFI has no generics.
//! - PATCH bodies use `Option<Nullable*>` for fields where `null` means "clear".
//! - `*Query` records describe query strings; `query_pairs()` renders them like the Expo client.

mod admin;
mod analysis;
mod common;
mod dict;
mod enums;
mod grammar;
mod levels;
pub mod limits;
mod misc;
mod query;
mod review;
pub mod time;
mod user;
mod word;
mod work;

pub use admin::*;
pub use analysis::*;
pub use common::{
    LevelCounts, NullableJlptLevel, NullableString, NullableVerbClass, Point, Quad, Span,
};
pub use dict::*;
pub use enums::*;
pub use grammar::*;
pub use levels::*;
pub use misc::*;
pub use review::*;
pub use user::*;
pub use word::*;
pub use work::*;
