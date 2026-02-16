//! Physical unit types for type-safe dimensional quantities.
//!
//! All types store their value in SI base units internally (meters, m², etc.)
//! and provide scale-specific constructors for ergonomic use.

pub mod area;
pub mod length;

pub use area::Area;
pub use length::Length;
