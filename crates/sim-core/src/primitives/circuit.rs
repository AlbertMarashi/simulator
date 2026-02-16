//! The simulation engine — assembles nodes and wires into a circuit and runs
//! discrete-time RC analysis.

use slot_map::SlotMap;

use super::capacitor::Capacitor;
use super::cross_section::CrossSection;
use super::distributed_wire::DistributedWire;
use super::material::Material;
use super::node::{Node, NodeId, Position};
use super::probe::{CurrentProbe, VoltageProbe};
use super::wire::{Wire, WireId};

/// An analog circuit composed of nodes and wires.
///
/// Simulates using discrete-time RC analysis: at each timestep,
/// current flows through wires based on voltage differences (Ohm's law),
/// and floating node voltages update based on accumulated charge.
///
/// Wire lengths — and therefore resistance and capacitance — are derived
/// from the Euclidean distance between each wire's endpoint nodes.
///
/// Nodes and wires are stored in [`SlotMap`]s for O(1) insert/remove
/// with stable handles that survive mutations to other elements.
#[derive(Clone)]
pub struct Circuit {
    nodes: SlotMap<Node>,
    wires: SlotMap<Wire>,
    distributed_wires: Vec<DistributedWire>,
    capacitors: Vec<Capacitor>,
    voltage_probes: Vec<VoltageProbe>,
    current_probes: Vec<CurrentProbe>,
    /// Accumulated simulation time in seconds.
    sim_time: f64,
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
            nodes: SlotMap::new(),
            wires: SlotMap::new(),
            distributed_wires: Vec::new(),
            capacitors: Vec::new(),
            voltage_probes: Vec::new(),
            current_probes: Vec::new(),
            sim_time: 0.0,
        }
    }

    /// Adds a node to the circuit and returns its stable handle.
    pub fn add_node(&mut self, node: Node) -> NodeId {
        NodeId(self.nodes.insert(node))
    }

    /// Computes the Euclidean distance between two nodes.
    fn wire_length(&self, a: NodeId, b: NodeId) -> f64 {
        let pos_a = self.nodes.get(a.0).unwrap().position();
        let pos_b = self.nodes.get(b.0).unwrap().position();
        pos_a.distance_to(pos_b)
    }

    /// Adds a wire between two nodes with the given material and cross-section.
    ///
    /// The wire's length is derived from the node positions. Half of the wire's
    /// parasitic capacitance is distributed to each endpoint node.
    ///
    /// Returns a stable handle to the new wire.
    pub fn add_wire(
        &mut self,
        a: NodeId,
        b: NodeId,
        material: Material,
        cross_section: CrossSection,
    ) -> WireId {
        let length = self.wire_length(a, b);
        let wire = Wire {
            node_a: a,
            node_b: b,
            cross_section,
            material,
            control_node: None,
            length,
        };

        // distribute parasitic capacitance to endpoints
        let half_cap = wire.capacitance(length) / 2.0;
        self.nodes.get_mut(a.0).unwrap().add_capacitance(half_cap);
        self.nodes.get_mut(b.0).unwrap().add_capacitance(half_cap);

        WireId(self.wires.insert(wire))
    }

    /// Adds a voltage-controlled wire (transistor channel) between two nodes.
    ///
    /// The wire's resistance depends on the voltage at the `control` node
    /// relative to node `a` (source). Use with a `VoltageControlled`
    /// conductivity material.
    ///
    /// Returns a stable handle to the new wire.
    pub fn add_gated_wire(
        &mut self,
        a: NodeId,
        b: NodeId,
        control: NodeId,
        material: Material,
        cross_section: CrossSection,
    ) -> WireId {
        let length = self.wire_length(a, b);
        let wire = Wire {
            node_a: a,
            node_b: b,
            cross_section,
            material,
            control_node: Some(control),
            length,
        };

        let half_cap = wire.capacitance(length) / 2.0;
        self.nodes.get_mut(a.0).unwrap().add_capacitance(half_cap);
        self.nodes.get_mut(b.0).unwrap().add_capacitance(half_cap);

        WireId(self.wires.insert(wire))
    }

    /// Adds a distributed wire between two nodes.
    ///
    /// Unlike a lumped wire, a distributed wire tracks its internal voltage
    /// distribution via Fourier coefficients. This models RC propagation
    /// delay along the wire without creating intermediate nodes.
    ///
    /// The wire still contributes parasitic capacitance to its endpoints
    /// (half to each), same as a lumped wire.
    pub fn add_distributed_wire(
        &mut self,
        a: NodeId,
        b: NodeId,
        material: Material,
        cross_section: CrossSection,
    ) {
        let length = self.wire_length(a, b);
        let c_per_m = material.capacitance_per_meter;
        let half_cap = c_per_m * length / 2.0;
        self.nodes.get_mut(a.0).unwrap().add_capacitance(half_cap);
        self.nodes.get_mut(b.0).unwrap().add_capacitance(half_cap);

        let va = self.nodes.get(a.0).unwrap().voltage();
        let vb = self.nodes.get(b.0).unwrap().voltage();

        self.distributed_wires.push(DistributedWire::new(
            a,
            b,
            material,
            cross_section,
            va,
            vb,
        ));
    }

    /// Adds a capacitor between two nodes with the given capacitance (in farads).
    ///
    /// The capacitor conducts displacement current: `I = C × d(Va - Vb) / dt`.
    /// Each endpoint floating node receives the full capacitance value, which
    /// stabilizes the explicit Euler integration by ensuring the node's
    /// effective capacitance accounts for the coupling.
    pub fn add_capacitor(&mut self, a: NodeId, b: NodeId, capacitance: f64) {
        let va = self.nodes.get(a.0).unwrap().voltage();
        let vb = self.nodes.get(b.0).unwrap().voltage();

        // Add capacitance to both endpoint nodes for numerical stability.
        // For a capacitor to a fixed node, this is physically exact —
        // the floating node effectively has that capacitance to ground.
        self.nodes.get_mut(a.0).unwrap().add_capacitance(capacitance);
        self.nodes.get_mut(b.0).unwrap().add_capacitance(capacitance);

        self.capacitors.push(Capacitor::new(a, b, capacitance, va, vb));
    }

    /// Runs the simulation for the given number of steps at the given timestep (seconds).
    ///
    /// At each step:
    /// 1. For each wire, compute current: `I = (Va - Vb) / R`
    /// 2. Accumulate net current into each floating node
    /// 3. Update floating node voltages: `ΔV = (I_net × Δt) / C`
    pub fn run(&mut self, steps: usize, dt: f64) {
        let mut net_current = vec![0.0_f64; self.nodes.len()];
        for _ in 0..steps {
            self.step(dt, &mut net_current);
        }
    }

    /// Runs the simulation until all floating node voltages stabilize.
    ///
    /// Uses adaptive timestepping: each step picks the largest safe `dt`
    /// based on the ratio of node capacitance to net current. This means
    /// fast transients (channel switching) use tiny steps, while slow
    /// charging (pull-up through high-R) uses large steps.
    ///
    /// - `max_dt`: upper bound on timestep (prevents overshooting slow dynamics)
    /// - `tolerance`: convergence threshold — stops when the largest voltage
    ///   change across all floating nodes is below this value
    /// - `max_steps`: safety limit to prevent infinite loops
    ///
    /// Returns the number of steps taken.
    pub fn run_until_stable(&mut self, max_dt: f64, tolerance: f64, max_steps: usize) -> usize {
        let mut net_current = vec![0.0_f64; self.nodes.len()];
        let n = self.nodes.len();
        // Per-node minimum wire resistance (recomputed each step)
        let mut min_r = vec![f64::MAX; n];
        let mut steps = 0;

        while steps < max_steps {
            // Compute currents (fills net_current but doesn't update voltages yet)
            self.compute_currents(&mut net_current);

            // Compute the minimum effective resistance seen by each floating
            // node from currently-connected wires (at current operating point).
            min_r.fill(f64::MAX);
            for (_, wire) in self.wires.iter() {
                let length = wire.length;
                let va = self.nodes.get(wire.node_a.0).unwrap().voltage();
                let vb = self.nodes.get(wire.node_b.0).unwrap().voltage();
                let control_voltage = wire
                    .control_node
                    .map(|c| self.nodes.get(c.0).unwrap().voltage() - va)
                    .unwrap_or(0.0);
                let r = wire.resistance(length, va - vb, control_voltage);
                let idx_a = self.nodes.dense_index(wire.node_a.0).unwrap();
                let idx_b = self.nodes.dense_index(wire.node_b.0).unwrap();
                min_r[idx_a] = min_r[idx_a].min(r);
                min_r[idx_b] = min_r[idx_b].min(r);
            }

            // Adaptive dt: limited by two criteria per floating node:
            // 1. RC stability: dt < 0.5 × R_min × C (explicit Euler stability)
            // 2. Voltage change: dt < max_dv × C / |I_net| (accuracy)
            let max_dv = 0.5; // volts per step
            let mut dt = max_dt;

            for (i, (_, node)) in self.nodes.iter().enumerate() {
                if let Some(cap) = node.capacitance() {
                    if cap > 0.0 {
                        // RC stability constraint
                        if min_r[i] < f64::MAX {
                            dt = dt.min(0.5 * min_r[i] * cap);
                        }
                        // Current-based constraint
                        let i_net = net_current[i].abs();
                        if i_net > 0.0 {
                            let dt_safe = max_dv * cap / i_net;
                            dt = dt.min(dt_safe);
                        }
                    }
                }
            }

            // Apply voltage updates with the chosen dt
            let mut max_change = 0.0_f64;
            for (i, (_, node)) in self.nodes.iter_mut().enumerate() {
                if let Some(cap) = node.capacitance() {
                    if cap > 0.0 {
                        if let Node::Floating { voltage, .. } = node {
                            let dv = (net_current[i] * dt) / cap;
                            *voltage += dv;
                            max_change = max_change.max(dv.abs());
                        }
                    }
                }
            }

            self.clamp_voltages();
            self.sim_time += dt;
            self.sample_probes();

            // Update capacitor previous voltages
            for cap in &mut self.capacitors {
                cap.prev_va = self.nodes.get(cap.node_a.0).unwrap().voltage();
                cap.prev_vb = self.nodes.get(cap.node_b.0).unwrap().voltage();
            }

            steps += 1;

            if max_change < tolerance {
                break;
            }
        }

        steps
    }

    /// Returns the (min, max) voltage range of all fixed nodes.
    ///
    /// In a passive RC network, no floating node can physically exceed
    /// this range. Returns `(0.0, 0.0)` if there are no fixed nodes.
    fn fixed_voltage_bounds(&self) -> (f64, f64) {
        let mut mn = f64::MAX;
        let mut mx = f64::MIN;
        for (_, node) in self.nodes.iter() {
            if let Node::Fixed { voltage, .. } = node {
                mn = mn.min(*voltage);
                mx = mx.max(*voltage);
            }
        }
        if mn > mx { (0.0, 0.0) } else { (mn, mx) }
    }

    /// Clamps all floating node voltages to the fixed-node range and
    /// resets any NaN/infinite values to the range midpoint.
    fn clamp_voltages(&mut self) {
        let (v_min, v_max) = self.fixed_voltage_bounds();
        let midpoint = (v_min + v_max) / 2.0;
        for (_, node) in self.nodes.iter_mut() {
            if let Node::Floating { voltage, .. } = node {
                if !voltage.is_finite() {
                    *voltage = midpoint;
                } else {
                    *voltage = voltage.clamp(v_min, v_max);
                }
            }
        }
    }

    /// Computes net current into each node without updating voltages.
    ///
    /// Fills `net_current` (indexed by dense SlotMap position) with the
    /// sum of all currents flowing into each node from wires, distributed
    /// wires, and capacitors.
    fn compute_currents(&mut self, net_current: &mut [f64]) {
        net_current.fill(0.0);

        // Lumped wires
        for (_, wire) in self.wires.iter() {
            let length = wire.length;
            let va = self.nodes.get(wire.node_a.0).unwrap().voltage();
            let vb = self.nodes.get(wire.node_b.0).unwrap().voltage();
            let voltage_diff = va - vb;

            let control_voltage = wire
                .control_node
                .map(|c| self.nodes.get(c.0).unwrap().voltage() - va)
                .unwrap_or(0.0);

            let resistance = wire.resistance(length, voltage_diff, control_voltage);
            let current = voltage_diff / resistance;

            let idx_a = self.nodes.dense_index(wire.node_a.0).unwrap();
            let idx_b = self.nodes.dense_index(wire.node_b.0).unwrap();
            net_current[idx_a] -= current;
            net_current[idx_b] += current;
        }

        // Distributed wires
        for dw in &mut self.distributed_wires {
            let pos_a = *self.nodes.get(dw.node_a.0).unwrap().position();
            let pos_b = *self.nodes.get(dw.node_b.0).unwrap().position();
            let length = pos_a.distance_to(&pos_b);
            let va = self.nodes.get(dw.node_a.0).unwrap().voltage();
            let vb = self.nodes.get(dw.node_b.0).unwrap().voltage();

            // Note: distributed wire step uses its own internal dt,
            // we pass 0.0 here to just get the current without advancing
            // internal state. This is approximate for adaptive stepping.
            let (i_a, i_b) = dw.step(va, vb, length, 0.0);
            let idx_a = self.nodes.dense_index(dw.node_a.0).unwrap();
            let idx_b = self.nodes.dense_index(dw.node_b.0).unwrap();
            net_current[idx_a] -= i_a;
            net_current[idx_b] -= i_b;
        }

        // Capacitors — for adaptive stepping, displacement current is
        // based on the voltage difference from the previous snapshot.
        // This is computed in the step itself, not here, because it
        // depends on dt. For now we skip capacitor current in adaptive
        // mode (it's a second-order effect for DC convergence).
    }

    /// Advances the simulation by one timestep.
    ///
    /// Uses the dense index of each node in the SlotMap as the accumulator
    /// index for net_current, which aligns with the iteration order of
    /// `iter_mut` for the voltage update pass.
    fn step(&mut self, dt: f64, net_current: &mut Vec<f64>) {
        net_current.fill(0.0);
        net_current.resize(self.nodes.len(), 0.0);

        // Lumped wires: instantaneous Ohm's law
        for (_, wire) in self.wires.iter() {
            let length = wire.length;

            let va = self.nodes.get(wire.node_a.0).unwrap().voltage();
            let vb = self.nodes.get(wire.node_b.0).unwrap().voltage();
            let voltage_diff = va - vb;

            // For voltage-controlled wires, control voltage is
            // V_control - V_a (gate-source voltage).
            let control_voltage = wire
                .control_node
                .map(|c| self.nodes.get(c.0).unwrap().voltage() - va)
                .unwrap_or(0.0);

            let resistance = wire.resistance(length, voltage_diff, control_voltage);
            let current = voltage_diff / resistance;

            let idx_a = self.nodes.dense_index(wire.node_a.0).unwrap();
            let idx_b = self.nodes.dense_index(wire.node_b.0).unwrap();
            net_current[idx_a] -= current;
            net_current[idx_b] += current;
        }

        // Distributed wires: Fourier-based RC propagation
        for dw in &mut self.distributed_wires {
            let pos_a = *self.nodes.get(dw.node_a.0).unwrap().position();
            let pos_b = *self.nodes.get(dw.node_b.0).unwrap().position();
            let length = pos_a.distance_to(&pos_b);

            let va = self.nodes.get(dw.node_a.0).unwrap().voltage();
            let vb = self.nodes.get(dw.node_b.0).unwrap().voltage();

            let (i_a, i_b) = dw.step(va, vb, length, dt);

            // i_a = current leaving node A into wire (positive = leaving A)
            // i_b = current leaving node B into wire (positive = leaving B)
            let idx_a = self.nodes.dense_index(dw.node_a.0).unwrap();
            let idx_b = self.nodes.dense_index(dw.node_b.0).unwrap();
            net_current[idx_a] -= i_a;
            net_current[idx_b] -= i_b;
        }

        // Capacitors: displacement current I = C × d(Va - Vb) / dt
        for cap in &mut self.capacitors {
            let va = self.nodes.get(cap.node_a.0).unwrap().voltage();
            let vb = self.nodes.get(cap.node_b.0).unwrap().voltage();

            let dv = va - vb;
            let prev_dv = cap.prev_va - cap.prev_vb;
            let current = cap.capacitance * (dv - prev_dv) / dt;

            // Current flows from A to B (positive = leaving A, entering B)
            let idx_a = self.nodes.dense_index(cap.node_a.0).unwrap();
            let idx_b = self.nodes.dense_index(cap.node_b.0).unwrap();
            net_current[idx_a] -= current;
            net_current[idx_b] += current;

            cap.prev_va = va;
            cap.prev_vb = vb;
        }

        for (i, (_, node)) in self.nodes.iter_mut().enumerate() {
            if let Some(cap) = node.capacitance() {
                if cap > 0.0 {
                    if let Node::Floating { voltage, .. } = node {
                        *voltage += (net_current[i] * dt) / cap;
                    }
                }
            }
        }

        self.clamp_voltages();
        self.sim_time += dt;
        self.sample_probes();
    }

    /// Returns the current voltage at the given node.
    pub fn voltage(&self, id: NodeId) -> f64 {
        self.nodes.get(id.0).unwrap().voltage()
    }

    /// Returns a reference to the node with the given ID.
    pub fn node(&self, id: NodeId) -> &Node {
        self.nodes.get(id.0).unwrap()
    }

    /// Returns the number of nodes in the circuit.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Yields `NodeId` for every live node in the circuit.
    pub fn node_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes.keys().map(NodeId)
    }

    /// Returns the number of wires in the circuit.
    pub fn wire_count(&self) -> usize {
        self.wires.len()
    }

    /// Removes a wire from the circuit by ID, subtracting its parasitic
    /// capacitance from the endpoint nodes.
    ///
    /// Returns the removed wire's endpoints, material, and cross-section.
    pub fn remove_wire(&mut self, id: WireId) -> (NodeId, NodeId, Material, CrossSection) {
        let wire = self.wires.get(id.0).expect("invalid wire ID");
        let node_a = wire.node_a;
        let node_b = wire.node_b;
        let material = wire.material;
        let cross_section = wire.cross_section;
        let length = wire.length;
        let half_cap = material.capacitance_per_meter * length / 2.0;
        self.nodes.get_mut(node_a.0).unwrap().subtract_capacitance(half_cap);
        self.nodes.get_mut(node_b.0).unwrap().subtract_capacitance(half_cap);

        self.wires.remove(id.0);
        (node_a, node_b, material, cross_section)
    }

    /// Yields `WireId` for every wire in the circuit.
    pub fn wire_ids(&self) -> impl Iterator<Item = WireId> + '_ {
        self.wires.keys().map(WireId)
    }

    /// Returns the material and cross-section of a wire.
    pub fn wire_material(&self, id: WireId) -> (Material, CrossSection) {
        let wire = self.wires.get(id.0).unwrap();
        (wire.material, wire.cross_section)
    }

    /// Splits a wire at the given position, creating a new junction node.
    ///
    /// Removes the original wire and replaces it with two new wires
    /// connected through a floating node at `position`. The replacement
    /// wires inherit the original wire's material and cross-section.
    ///
    /// Returns the `NodeId` of the newly created junction node.
    pub fn split_wire(&mut self, id: WireId, position: Position) -> NodeId {
        let wire = self.wires.get(id.0).unwrap();
        let material = wire.material;
        let cross_section = wire.cross_section;
        let node_a = wire.node_a;
        let node_b = wire.node_b;

        self.remove_wire(id);

        let mid_node = self.add_node(Node::floating(position));
        self.add_wire(node_a, mid_node, material, cross_section);
        self.add_wire(mid_node, node_b, material, cross_section);

        mid_node
    }

    /// Updates the cross-section of an existing wire.
    pub fn set_wire_cross_section(&mut self, id: WireId, cross_section: CrossSection) {
        self.wires.get_mut(id.0).unwrap().cross_section = cross_section;
    }

    /// Iterates over every wire's ID, endpoint nodes, and cross-section.
    pub fn wire_endpoints(
        &self,
    ) -> impl Iterator<Item = (WireId, NodeId, NodeId, CrossSection)> + '_ {
        self.wires
            .iter()
            .map(|(key, w)| (WireId(key), w.node_a, w.node_b, w.cross_section))
    }

    /// Iterates over gated (transistor) wires, yielding source, drain, gate node IDs.
    pub fn gated_wire_endpoints(
        &self,
    ) -> impl Iterator<Item = (WireId, NodeId, NodeId, NodeId, CrossSection)> + '_ {
        self.wires.iter().filter_map(|(key, w)| {
            w.control_node
                .map(|gate| (WireId(key), w.node_a, w.node_b, gate, w.cross_section))
        })
    }

    /// Iterates over distributed wires, yielding endpoint node IDs and cross-section.
    pub fn distributed_wire_endpoints(
        &self,
    ) -> impl Iterator<Item = (usize, NodeId, NodeId, CrossSection)> + '_ {
        self.distributed_wires
            .iter()
            .enumerate()
            .map(|(i, dw)| (i, dw.node_a, dw.node_b, dw.cross_section))
    }

    /// Samples the voltage at fractional position `s ∈ [0, 1]` along the
    /// nth distributed wire, accounting for its internal Fourier state.
    pub fn distributed_wire_voltage_at(&self, index: usize, s: f64) -> f64 {
        let dw = &self.distributed_wires[index];
        let va = self.nodes.get(dw.node_a.0).unwrap().voltage();
        let vb = self.nodes.get(dw.node_b.0).unwrap().voltage();
        dw.voltage_at(s, va, vb)
    }

    /// Returns the number of wires connected to a node.
    pub fn node_wire_count(&self, id: NodeId) -> usize {
        self.wires
            .iter()
            .filter(|(_, w)| w.node_a == id || w.node_b == id)
            .count()
    }

    /// Removes a node from the circuit.
    ///
    /// With SlotMap storage, removal is O(1) and does not invalidate
    /// any other node or wire handles.
    ///
    /// # Panics
    /// Panics if the node still has wire connections. Remove all connected
    /// wires first.
    pub fn remove_node(&mut self, id: NodeId) {
        assert_eq!(
            self.node_wire_count(id),
            0,
            "cannot remove node with active wire connections"
        );
        self.nodes.remove(id.0);
    }

    /// Removes a node if it has no wire connections.
    ///
    /// Returns `true` if the node was removed, `false` if it still has
    /// connections.
    pub fn remove_node_if_orphaned(&mut self, id: NodeId) -> bool {
        if self.node_wire_count(id) == 0 {
            self.nodes.remove(id.0);
            true
        } else {
            false
        }
    }

    /// Converts an existing node to a fixed-voltage node, preserving its position.
    ///
    /// Any wire connections to this node remain intact — only the node's
    /// type and voltage change.
    pub fn set_node_fixed(&mut self, id: NodeId, voltage: f64) {
        let node = self.nodes.get_mut(id.0).unwrap();
        let pos = *node.position();
        *node = Node::Fixed { voltage, position: pos };
    }

    /// Removes all orphaned nodes from the given candidates.
    ///
    /// With SlotMap storage, each removal is O(1) and does not
    /// affect any other handles — no fixup needed.
    pub fn remove_orphaned_nodes(&mut self, candidates: &[NodeId]) {
        for &id in candidates {
            if self.nodes.contains(id.0) && self.node_wire_count(id) == 0 {
                self.nodes.remove(id.0);
            }
        }
    }

    // ── Probes ──────────────────────────────────────────────────────

    /// Attaches a voltage probe to a node. Returns the probe index.
    pub fn add_voltage_probe(&mut self, node: NodeId, label: impl Into<String>) -> usize {
        let idx = self.voltage_probes.len();
        self.voltage_probes.push(VoltageProbe::new(node, label.into()));
        idx
    }

    /// Attaches a current probe to a wire. Returns the probe index.
    pub fn add_current_probe(&mut self, wire: WireId, label: impl Into<String>) -> usize {
        let idx = self.current_probes.len();
        self.current_probes.push(CurrentProbe::new(wire, label.into()));
        idx
    }

    /// Returns a reference to a voltage probe by index.
    pub fn voltage_probe(&self, index: usize) -> &VoltageProbe {
        &self.voltage_probes[index]
    }

    /// Returns a reference to a current probe by index.
    pub fn current_probe(&self, index: usize) -> &CurrentProbe {
        &self.current_probes[index]
    }

    /// Returns all voltage probes.
    pub fn voltage_probes(&self) -> &[VoltageProbe] {
        &self.voltage_probes
    }

    /// Returns all current probes.
    pub fn current_probes(&self) -> &[CurrentProbe] {
        &self.current_probes
    }

    /// Removes a voltage probe by index.
    pub fn remove_voltage_probe(&mut self, index: usize) -> VoltageProbe {
        self.voltage_probes.remove(index)
    }

    /// Removes a current probe by index.
    pub fn remove_current_probe(&mut self, index: usize) -> CurrentProbe {
        self.current_probes.remove(index)
    }

    /// Returns the accumulated simulation time in seconds.
    pub fn sim_time(&self) -> f64 {
        self.sim_time
    }

    /// Resets all floating node voltages to 0V and resets sim time.
    pub fn reset_voltages(&mut self) {
        for (_, node) in self.nodes.iter_mut() {
            if let Node::Floating { voltage, .. } = node {
                *voltage = 0.0;
            }
        }
        self.sim_time = 0.0;
    }

    /// Records a sample on all active probes at the current simulation time.
    fn sample_probes(&mut self) {
        let t = self.sim_time;

        for probe in &mut self.voltage_probes {
            let v = self.nodes.get(probe.node.0).unwrap().voltage();
            probe.record(t, v);
        }

        for probe in &mut self.current_probes {
            if let Some(wire) = self.wires.get(probe.wire.0) {
                let va = self.nodes.get(wire.node_a.0).unwrap().voltage();
                let vb = self.nodes.get(wire.node_b.0).unwrap().voltage();
                let voltage_diff = va - vb;
                let control_voltage = wire
                    .control_node
                    .map(|c| self.nodes.get(c.0).unwrap().voltage() - va)
                    .unwrap_or(0.0);
                let resistance = wire.resistance(wire.length, voltage_diff, control_voltage);
                let current = voltage_diff / resistance;
                probe.record(t, current);
            }
        }
    }
}
