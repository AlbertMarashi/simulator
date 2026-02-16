//! Wires — physical connections with geometry-derived electrical properties.

use super::cross_section::CrossSection;
use super::material::Material;
use super::node::NodeId;

/// A stable handle to a wire in the circuit.
///
/// Backed by a [`slot_map::Key`] — remains valid across insertions and
/// deletions of other wires. A stale `WireId` (from a removed wire) will
/// fail lookups rather than silently referring to a different wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WireId(pub(crate) slot_map::Key);

/// A physical wire connecting two nodes.
///
/// The wire's length is not stored — it is derived from the Euclidean
/// distance between its endpoint nodes in the circuit. Only the material
/// and cross-section geometry are intrinsic to the wire itself.
///
/// Resistance: `R = ρ × length / cross_section.area()`
/// Capacitance: `C = capacitance_per_meter × length`
#[derive(Clone, Debug)]
pub(crate) struct Wire {
    pub(crate) node_a: NodeId,
    pub(crate) node_b: NodeId,
    pub(crate) cross_section: CrossSection,
    pub(crate) material: Material,
    /// Optional control node for voltage-controlled materials.
    /// The control voltage is measured relative to node_a (source).
    pub(crate) control_node: Option<NodeId>,
    /// Cached Euclidean distance between endpoints (meters).
    /// Computed once at wire creation; does not change during simulation.
    pub(crate) length: f64,
}

impl Wire {
    /// Computes resistance given length, voltage difference, and control voltage.
    ///
    /// - `voltage_diff`: Va - Vb across the wire (for longitudinal field)
    /// - `control_voltage`: gate-source voltage (for voltage-controlled channels)
    pub(crate) fn resistance(
        &self,
        length: f64,
        voltage_diff: f64,
        control_voltage: f64,
    ) -> f64 {
        let field = voltage_diff.abs() / length;
        self.material.resistivity(field, control_voltage) * length
            / self.cross_section.area().square_meters()
    }

    /// Computes parasitic capacitance given a length in meters: C = c_per_m × L.
    pub(crate) fn capacitance(&self, length: f64) -> f64 {
        self.material.capacitance_per_meter * length
    }
}
