//! The simulation engine — assembles nodes and wires into a circuit and runs
//! discrete-time RC analysis.

use super::node::{Node, NodeId};
use super::wire::{Material, Wire};
use crate::units::Area;

/// An analog circuit composed of nodes and wires.
///
/// Simulates using discrete-time RC analysis: at each timestep,
/// current flows through wires based on voltage differences (Ohm's law),
/// and floating node voltages update based on accumulated charge.
///
/// Wire lengths — and therefore resistance and capacitance — are derived
/// from the Euclidean distance between each wire's endpoint nodes.
pub struct Circuit {
    nodes: Vec<Node>,
    wires: Vec<Wire>,
}

impl Default for Circuit {
    fn default() -> Self {
        Self::new()
    }
}

impl Circuit {
    /// Creates an empty circuit.
    pub fn new() -> Self {
        Circuit {
            nodes: Vec::new(),
            wires: Vec::new(),
        }
    }

    /// Adds a node to the circuit and returns its handle.
    pub fn add_node(&mut self, node: Node) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    /// Computes the Euclidean distance between two nodes.
    fn wire_length(&self, a: NodeId, b: NodeId) -> f64 {
        let pos_a = self.nodes[a.0].position();
        let pos_b = self.nodes[b.0].position();
        pos_a.distance_to(pos_b)
    }

    /// Adds a wire between two nodes with the given material and cross-section.
    ///
    /// The wire's length is derived from the node positions. Half of the wire's
    /// parasitic capacitance is distributed to each endpoint node.
    pub fn add_wire(
        &mut self,
        a: NodeId,
        b: NodeId,
        material: Material,
        cross_section_area: Area,
    ) {
        let wire = Wire {
            node_a: a,
            node_b: b,
            cross_section_area,
            material,
        };

        // distribute parasitic capacitance to endpoints
        let length = self.wire_length(a, b);
        let half_cap = wire.capacitance(length) / 2.0;
        self.nodes[a.0].add_capacitance(half_cap);
        self.nodes[b.0].add_capacitance(half_cap);

        self.wires.push(wire);
    }

    /// Runs the simulation for the given number of steps at the given timestep (seconds).
    ///
    /// At each step:
    /// 1. For each wire, compute current: `I = (Va - Vb) / R`
    /// 2. Accumulate net current into each floating node
    /// 3. Update floating node voltages: `ΔV = (I_net × Δt) / C`
    pub fn run(&mut self, steps: usize, dt: f64) {
        for _ in 0..steps {
            self.step(dt);
        }
    }

    /// Advances the simulation by one timestep.
    fn step(&mut self, dt: f64) {
        let mut net_current = vec![0.0_f64; self.nodes.len()];

        for wire in &self.wires {
            let length = self.wire_length(wire.node_a, wire.node_b);
            let resistance = wire.resistance(length);

            let va = self.nodes[wire.node_a.0].voltage();
            let vb = self.nodes[wire.node_b.0].voltage();
            let current = (va - vb) / resistance;

            net_current[wire.node_a.0] -= current;
            net_current[wire.node_b.0] += current;
        }

        for (i, node) in self.nodes.iter_mut().enumerate() {
            if let Some(cap) = node.capacitance() {
                if cap > 0.0 {
                    if let Node::Floating { voltage, .. } = node {
                        *voltage += (net_current[i] * dt) / cap;
                    }
                }
            }
        }
    }

    /// Returns the current voltage at the given node.
    pub fn voltage(&self, id: NodeId) -> f64 {
        self.nodes[id.0].voltage()
    }
}
