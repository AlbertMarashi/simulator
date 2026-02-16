//! A physical length quantity, stored internally in meters.

use std::ops::{Add, Mul, Sub};

use super::area::Area;

/// A length in meters. Construct using scale helpers like `Length::mm(1.0)`.
///
/// Internally stores the SI base unit (meters) so that all physics
/// calculations work without conversion. The constructors just multiply
/// by the appropriate power of ten.
///
/// # Examples
/// ```
/// use sim_core::units::Length;
///
/// let wire_length = Length::mm(1.5);
/// let gate_width = Length::nm(45.0);
/// let total = wire_length + Length::mm(0.5);
/// assert!((total.meters() - 2e-3).abs() < 1e-15);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Length(f64);

impl Length {
    /// Creates a length from nanometers.
    pub fn nm(val: f64) -> Self {
        Length(val * 1e-9)
    }

    /// Creates a length from micrometers (microns).
    pub fn um(val: f64) -> Self {
        Length(val * 1e-6)
    }

    /// Creates a length from millimeters.
    pub fn mm(val: f64) -> Self {
        Length(val * 1e-3)
    }

    /// Creates a length from centimeters.
    pub fn cm(val: f64) -> Self {
        Length(val * 1e-2)
    }

    /// Creates a length from meters.
    pub fn m(val: f64) -> Self {
        Length(val)
    }

    /// Returns the raw value in meters (SI base unit).
    pub fn meters(&self) -> f64 {
        self.0
    }
}

impl Add for Length {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Length(self.0 + rhs.0)
    }
}

impl Sub for Length {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Length(self.0 - rhs.0)
    }
}

/// Length × scalar = Length
impl Mul<f64> for Length {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self {
        Length(self.0 * rhs)
    }
}

/// scalar × Length = Length
impl Mul<Length> for f64 {
    type Output = Length;

    fn mul(self, rhs: Length) -> Length {
        Length(self * rhs.0)
    }
}

/// Length × Length = Area
impl Mul<Length> for Length {
    type Output = Area;

    fn mul(self, rhs: Length) -> Area {
        Area::from_square_meters(self.0 * rhs.0)
    }
}
