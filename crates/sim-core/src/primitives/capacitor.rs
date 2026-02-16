//! Capacitors — capacitive coupling between two nodes.
//!
//! A capacitor conducts displacement current proportional to the rate
//! of change of the voltage difference across it:
//!
//! ```text
//! I = C × d(Va - Vb) / dt
//! ```
//!
//! Unlike a wire, a capacitor has no resistive path — it blocks DC
//! and only passes transient (changing) signals.

use super::node::NodeId;

/// A capacitor connecting two nodes with a fixed capacitance.
///
/// Tracks the previous endpoint voltages to compute displacement
/// current via finite difference: `I = C × (Δ(Va-Vb)) / dt`.
#[derive(Clone, Debug)]
pub(crate) struct Capacitor {
    pub(crate) node_a: NodeId,
    pub(crate) node_b: NodeId,
    /// Capacitance in farads.
    pub(crate) capacitance: f64,
    /// Previous voltage at node A (from last timestep).
    pub(crate) prev_va: f64,
    /// Previous voltage at node B (from last timestep).
    pub(crate) prev_vb: f64,
}

impl Capacitor {
    /// Creates a new capacitor between two nodes with the given capacitance.
    pub(crate) fn new(
        node_a: NodeId,
        node_b: NodeId,
        capacitance: f64,
        initial_va: f64,
        initial_vb: f64,
    ) -> Self {
        Capacitor {
            node_a,
            node_b,
            capacitance,
            prev_va: initial_va,
            prev_vb: initial_vb,
        }
    }
}
