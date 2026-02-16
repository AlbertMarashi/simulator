//! Physical material properties — conductivity model + parasitic capacitance.

use super::conductivity::Conductivity;

/// Physical properties of a conductor material.
///
/// Combines a conductivity model (constant or field-dependent) with
/// parasitic capacitance. The geometry of the wire (length from node
/// positions, cross-section area) combined with the material determines
/// resistance and capacitance.
#[derive(Clone, Copy, Debug)]
pub struct Material {
    /// How resistivity depends on electric field.
    pub conductivity: Conductivity,
    /// Parasitic capacitance per unit length in F/m.
    pub capacitance_per_meter: f64,
}

impl Material {
    /// Copper: ρ = 1.68e-8 Ω·m, ~0.2 fF/μm parasitic capacitance.
    pub fn copper() -> Self {
        Material {
            conductivity: Conductivity::constant(1.68e-8),
            capacitance_per_meter: 2e-10,
        }
    }

    /// Aluminum: ρ = 2.65e-8 Ω·m, ~0.2 fF/μm parasitic capacitance.
    pub fn aluminum() -> Self {
        Material {
            conductivity: Conductivity::constant(2.65e-8),
            capacitance_per_meter: 2e-10,
        }
    }

    /// Returns the resistivity at the given conditions.
    pub fn resistivity(&self, electric_field: f64, control_voltage: f64) -> f64 {
        self.conductivity.resistivity(electric_field, control_voltage)
    }

    /// Returns the base resistivity (at zero field, zero control voltage).
    ///
    /// For constant materials, this is the fixed resistivity.
    /// For field-dependent materials, this is `ρ_0` (the off-state resistivity).
    pub fn base_resistivity(&self) -> f64 {
        self.conductivity.resistivity(0.0, 0.0)
    }
}
