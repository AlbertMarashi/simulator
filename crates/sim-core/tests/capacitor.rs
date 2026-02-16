//! Tests for the capacitor primitive — capacitive coupling between nodes.
//!
//! A capacitor conducts displacement current: I = C × d(Va - Vb) / dt.
//! Unlike a wire, it blocks DC and only passes transient (AC) current.

use sim_core::units::Length;
use sim_core::{Circuit, CrossSection, Material, Node, Position};

fn pos(x: f64, y: f64) -> Position {
    Position::new(Length::mm(x), Length::mm(y))
}

#[test]
fn capacitor_between_fixed_nodes_does_not_crash() {
    // Two fixed nodes with a capacitor between them.
    // Since neither voltage changes, displacement current is always zero.
    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(1.0, 0.0)));

    circuit.add_capacitor(vcc, gnd, 1e-12); // 1 pF

    circuit.run(100, 1e-13);

    // Fixed nodes should remain at their voltages.
    assert_eq!(circuit.voltage(vcc), 5.0);
    assert_eq!(circuit.voltage(gnd), 0.0);
}

#[test]
fn capacitor_charges_through_resistive_wire() {
    // Series RC circuit: VCC → wire (resistance R) → mid → capacitor (C) → GND
    //
    // The mid node has parasitic capacitance from the wire (C_parasitic).
    // The capacitor adds coupling to GND.
    //
    // At steady state, no displacement current flows through the capacitor
    // (dV/dt → 0), so no current flows at all, and V_mid = VCC = 5V.
    //
    //   VCC (5V) ──[wire 1mm copper 1μm²]── mid ──[cap 1pF]── GND (0V)
    //
    // The wire has R = ρ × L / A = 1.68e-8 × 1e-3 / 1e-12 = 16.8 Ω
    // The wire adds parasitic C = c_per_m × L / 2 = 2e-10 × 1e-3 / 2 = 1e-13 F
    // to each endpoint. The capacitor is 1e-12 F.
    //
    // At steady state: V_mid should approach 5.0V because the capacitor
    // blocks DC — no steady-state current can flow through it, so no
    // voltage drop across the wire.
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let mid = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));

    circuit.add_wire(vcc, mid, copper, area);
    circuit.add_capacitor(mid, gnd, 1e-12);

    // Run to steady state
    circuit.run(100_000, 1e-13);

    let v = circuit.voltage(mid);
    assert!(
        (v - 5.0).abs() < 0.01,
        "expected ≈ 5.0V (capacitor blocks DC), got {v:.4}V"
    );
}

#[test]
fn capacitor_initially_passes_transient_current() {
    // Same RC circuit as above, but check that during the transient,
    // the mid node starts below 5V and rises.
    //
    // After just a few steps, V_mid should be above 0V but well below 5V.
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let mid = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));

    circuit.add_wire(vcc, mid, copper, area);
    circuit.add_capacitor(mid, gnd, 1e-12);

    // Run just a few steps — mid should start charging but not reach 5V
    circuit.run(100, 1e-13);

    let v = circuit.voltage(mid);
    assert!(
        v > 0.1,
        "mid should have started charging, got {v:.4}V"
    );
    assert!(
        v < 4.9,
        "mid should not yet be at steady state, got {v:.4}V"
    );
}
