//! Wire cross-section geometry.
//!
//! Determines the cross-sectional area used in resistance calculations
//! (`R = ρ × L / A`) and will inform future EM-level effects like skin
//! depth that depend on geometry, not just area.

use crate::units::{Area, Length};

/// The cross-sectional geometry of a wire.
///
/// All variants can compute their area, which is what the current RC
/// simulation needs. The geometry itself is preserved for future
/// rendering and EM simulation.
///
/// # Examples
/// ```
/// use sim_core::units::Length;
/// use sim_core::CrossSection;
///
/// let circular = CrossSection::circular(Length::um(0.5));
/// let rectangular = CrossSection::rectangular(Length::um(1.0), Length::nm(200.0));
///
/// // Both produce an Area that can be used in resistance calculations.
/// let _ = circular.area();
/// let _ = rectangular.area();
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CrossSection {
    /// A circular cross-section (e.g. bonding wire, via).
    Circular {
        /// Radius of the wire.
        radius: Length,
    },
    /// A rectangular cross-section (e.g. on-chip metal trace, PCB trace).
    Rectangular {
        /// Width of the trace.
        width: Length,
        /// Height (thickness) of the trace.
        height: Length,
    },
}

impl CrossSection {
    /// Creates a circular cross-section with the given radius.
    pub fn circular(radius: Length) -> Self {
        CrossSection::Circular { radius }
    }

    /// Creates a rectangular cross-section with the given width and height.
    pub fn rectangular(width: Length, height: Length) -> Self {
        CrossSection::Rectangular { width, height }
    }

    /// Computes the cross-sectional area.
    ///
    /// - Circular: `A = π × r²`
    /// - Rectangular: `A = width × height`
    pub fn area(&self) -> Area {
        match self {
            CrossSection::Circular { radius } => {
                let r = radius.meters();
                Area::m2(std::f64::consts::PI * r * r)
            }
            CrossSection::Rectangular { width, height } => *width * *height,
        }
    }
}
