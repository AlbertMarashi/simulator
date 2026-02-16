//! Wires and materials — physical connections with geometry-derived electrical properties.

use super::node::NodeId;
use crate::units::Area;

/// Physical properties of a conductor material.
///
/// Everything from copper traces to carbon-film resistors can be
/// described by these properties. The geometry of the wire (length
/// from node positions, cross-section area) combined with the material
/// determines resistance and capacitance.
#[derive(Clone, Copy, Debug)]
pub struct Material {
    /// Electrical resistivity in Ω·m (e.g. copper ≈ 1.68e-8).
    pub resistivity: f64,
    /// Parasitic capacitance per unit length in F/m.
    pub capacitance_per_meter: f64,
}

impl Material {
    /// Copper: ρ = 1.68e-8 Ω·m, ~0.2 fF/μm parasitic capacitance.
    pub fn copper() -> Self {
        Material {
            resistivity: 1.68e-8,
            capacitance_per_meter: 2e-10,
        }
    }

    /// Aluminum: ρ = 2.65e-8 Ω·m, ~0.2 fF/μm parasitic capacitance.
    pub fn aluminum() -> Self {
        Material {
            resistivity: 2.65e-8,
            capacitance_per_meter: 2e-10,
        }
    }
}

/// A physical wire connecting two nodes.
///
/// The wire's length is not stored — it is derived from the Euclidean
/// distance between its endpoint nodes in the circuit. Only the material
/// and cross-section area are intrinsic to the wire itself.
///
/// Resistance: `R = ρ × length / cross_section_area`
/// Capacitance: `C = capacitance_per_meter × length`
#[derive(Clone, Debug)]
pub(crate) struct Wire {
    pub(crate) node_a: NodeId,
    pub(crate) node_b: NodeId,
    pub(crate) cross_section_area: Area,
    pub(crate) material: Material,
}

impl Wire {
    /// Computes resistance given a length in meters: R = ρ × L / A.
    pub(crate) fn resistance(&self, length: f64) -> f64 {
        self.material.resistivity * length / self.cross_section_area.square_meters()
    }

    /// Computes parasitic capacitance given a length in meters: C = c_per_m × L.
    pub(crate) fn capacitance(&self, length: f64) -> f64 {
        self.material.capacitance_per_meter * length
    }
}
