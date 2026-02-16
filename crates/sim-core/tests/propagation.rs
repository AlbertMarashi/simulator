//! Tests for voltage propagation through distributed RC wire chains.
//!
//! A long wire split into N segments with intermediate nodes exhibits
//! propagation delay — voltage reaches the near end before the far end.
//! This is the foundation for visualizing voltage gradients along wires.

use sim_core::units::Length;
use sim_core::{Circuit, CrossSection, Material, Node, NodeId, Position};

/// Builds a chain of N segments along the X axis, from (0,0) to (total_length, 0).
/// Returns (circuit, [node_ids from left to right]).
///
/// Layout:
///   VCC ── seg0 ── n1 ── seg1 ── n2 ── ... ── n(N-1) ── segN ── GND
///
/// VCC is fixed at `vcc_voltage`, GND is fixed at 0V.
/// All intermediate nodes are floating. All segments use the same
/// material and cross-section.
fn build_wire_chain(
    segments: usize,
    total_length: Length,
    material: Material,
    cross_section: CrossSection,
    vcc_voltage: f64,
) -> (Circuit, Vec<NodeId>) {
    let mut circuit = Circuit::new();
    let mut node_ids = Vec::with_capacity(segments + 1);

    let seg_length_m = total_length.meters() / segments as f64;

    // Create all nodes: VCC, N-1 intermediate, GND
    for i in 0..=segments {
        let x = Length::m(seg_length_m * i as f64);
        let pos = Position::new(x, Length::m(0.0));

        let node = if i == 0 {
            Node::fixed(vcc_voltage, pos)
        } else if i == segments {
            Node::fixed(0.0, pos)
        } else {
            Node::floating(pos)
        };

        node_ids.push(circuit.add_node(node));
    }

    // Wire up adjacent nodes
    for i in 0..segments {
        circuit.add_wire(node_ids[i], node_ids[i + 1], material, cross_section);
    }

    (circuit, node_ids)
}

#[test]
fn voltage_reaches_near_end_before_far_end() {
    // A 10mm copper wire split into 10 segments (1mm each).
    // VCC (5V) on the left, GND (0V) on the right.
    //
    // After a small number of timesteps, the node nearest VCC should
    // have a higher voltage than the node nearest GND, because the
    // voltage wavefront hasn't fully propagated yet.
    //
    // Per segment (1mm, copper, 1μm²):
    //   R = 1.68e-8 × 1e-3 / 1e-12 = 16.8Ω
    //   C = 2e-10 × 1e-3 = 2e-13 F
    //   RC = 16.8 × 2e-13 ≈ 3.36e-12 s ≈ 3.36ps
    //
    // Run just a few RC time constants — enough for the near end to
    // start charging but not enough for steady state.
    let (mut circuit, nodes) = build_wire_chain(
        10,
        Length::mm(10.0),
        Material::copper(),
        CrossSection::rectangular(Length::um(1.0), Length::um(1.0)),
        5.0,
    );

    // Run for ~5 segment RC time constants (not whole-chain steady state)
    // 5 × 3.36ps ≈ 17ps → 170 steps at 0.1ps
    circuit.run(170, 1e-13);

    // nodes[0] = VCC (5V), nodes[10] = GND (0V)
    // nodes[1] = nearest to VCC, nodes[9] = nearest to GND
    let v_near = circuit.voltage(nodes[1]);
    let v_far = circuit.voltage(nodes[9]);

    assert!(
        v_near > v_far,
        "near-VCC node ({v_near:.4}V) should have higher voltage \
         than near-GND node ({v_far:.4}V) during propagation"
    );

    // Also verify it's not at steady state yet — at steady state,
    // the chain is a linear voltage divider: V(i) = 5.0 × (10-i)/10.
    // Node 1 steady state = 4.5V, node 9 steady state = 0.5V.
    // During transient, the far nodes should still be lagging.
    let v_mid = circuit.voltage(nodes[5]);
    let steady_state_mid = 2.5;

    // Mid node should not yet be at steady state
    assert!(
        (v_mid - steady_state_mid).abs() > 0.05,
        "mid node ({v_mid:.4}V) should not yet be at steady state ({steady_state_mid}V)"
    );
}

#[test]
fn distributed_chain_settles_to_linear_gradient() {
    // After enough time, a uniform chain from VCC to GND should settle
    // to a linear voltage gradient: V(i) = VCC × (N - i) / N
    //
    // This is just Ohm's law — equal resistors in series produce equal
    // voltage drops.
    let segments = 10;
    let (mut circuit, nodes) = build_wire_chain(
        segments,
        Length::mm(10.0),
        Material::copper(),
        CrossSection::rectangular(Length::um(1.0), Length::um(1.0)),
        5.0,
    );

    // Run to full steady state: whole-chain RC is much larger.
    // For a distributed RC line of N segments, settling time ≈ N² × RC_segment.
    // 100 × 3.36ps = 336ps. Use 10× that = 3.36ns → 33600 steps at 0.1ps.
    circuit.run(50_000, 1e-13);

    for i in 1..segments {
        let expected = 5.0 * (segments - i) as f64 / segments as f64;
        let actual = circuit.voltage(nodes[i]);
        assert!(
            (actual - expected).abs() < 0.01,
            "node {i}: expected ≈ {expected:.2}V, got {actual:.4}V"
        );
    }
}

#[test]
fn more_segments_means_slower_propagation() {
    // Same total wire length and properties, but different segment counts.
    // More segments = more realistic distributed RC = slower propagation
    // to the far end after the same elapsed time.
    //
    // This demonstrates why segment count matters for visualization fidelity.
    let material = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));
    let total_length = Length::mm(10.0);
    let steps = 300;
    let dt = 1e-13;

    // Coarse: 4 segments
    let (mut coarse, coarse_nodes) = build_wire_chain(4, total_length, material, area, 5.0);
    coarse.run(steps, dt);

    // Fine: 20 segments
    let (mut fine, fine_nodes) = build_wire_chain(20, total_length, material, area, 5.0);
    fine.run(steps, dt);

    // Check the midpoint node voltage.
    // Coarse midpoint = node 2 (of 0..4), Fine midpoint = node 10 (of 0..20).
    let v_coarse_mid = coarse.voltage(coarse_nodes[2]);
    let v_fine_mid = fine.voltage(fine_nodes[10]);

    // The coarse model should be closer to steady state (2.5V) because
    // fewer RC stages means faster settling. The fine model should be
    // further from steady state because it more accurately captures
    // the distributed delay.
    let coarse_error = (v_coarse_mid - 2.5).abs();
    let fine_error = (v_fine_mid - 2.5).abs();

    assert!(
        fine_error > coarse_error,
        "fine model midpoint ({v_fine_mid:.4}V, error={fine_error:.4}) should be \
         further from steady state than coarse ({v_coarse_mid:.4}V, error={coarse_error:.4})"
    );
}
