//! A physical area quantity, stored internally in square meters.

use std::ops::{Add, Mul};

/// An area in square meters. Construct using scale helpers like `Area::um2(1.0)`.
///
/// Internally stores m². The constructors multiply by the appropriate
/// squared power of ten.
///
/// # Examples
/// ```
/// use sim_core::units::Area;
///
/// let cross_section = Area::um2(1.0);
/// assert!((cross_section.square_meters() - 1e-12).abs() < 1e-24);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Area(f64);

impl Area {
    /// Creates an area from square nanometers.
    pub fn nm2(val: f64) -> Self {
        Area(val * 1e-18)
    }

    /// Creates an area from square micrometers.
    pub fn um2(val: f64) -> Self {
        Area(val * 1e-12)
    }

    /// Creates an area from square millimeters.
    pub fn mm2(val: f64) -> Self {
        Area(val * 1e-6)
    }

    /// Creates an area from square meters.
    pub fn m2(val: f64) -> Self {
        Area(val)
    }

    /// Creates an area directly from a value in square meters.
    /// Used internally by `Length × Length`.
    pub(crate) fn from_square_meters(val: f64) -> Self {
        Area(val)
    }

    /// Returns the raw value in square meters (SI).
    pub fn square_meters(&self) -> f64 {
        self.0
    }
}

impl Add for Area {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Area(self.0 + rhs.0)
    }
}

/// Area × scalar = Area
impl Mul<f64> for Area {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self {
        Area(self.0 * rhs)
    }
}

/// scalar × Area = Area
impl Mul<Area> for f64 {
    type Output = Area;

    fn mul(self, rhs: Area) -> Area {
        Area(self * rhs.0)
    }
}
