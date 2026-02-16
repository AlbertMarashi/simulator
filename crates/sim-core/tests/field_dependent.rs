//! Tests for field-dependent and voltage-controlled conductivity.
//!
//! Covers:
//! - Self-field-dependent materials (varistors)
//! - Voltage-controlled channels (transistor-like behavior)
//! - MOSFET-like composition: gate oxide capacitor + gated channel

use sim_core::units::Length;
use sim_core::{Circuit, Conductivity, CrossSection, Material, Node, Position};

fn pos(x: f64, y: f64) -> Position {
    Position::new(Length::mm(x), Length::mm(y))
}

fn cs() -> CrossSection {
    CrossSection::rectangular(Length::um(1.0), Length::um(1.0))
}

#[test]
fn constant_conductivity_behaves_like_before() {
    // A voltage divider with constant-conductivity copper should still
    // settle to the midpoint voltage, same as before the refactor.
    let copper = Material::copper();

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let mid = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));

    circuit.add_wire(vcc, mid, copper, cs());
    circuit.add_wire(mid, gnd, copper, cs());

    circuit.run(10_000, 1e-13);

    let v = circuit.voltage(mid);
    assert!(
        (v - 2.5).abs() < 0.01,
        "expected ≈ 2.5V, got {v:.4}V"
    );
}

#[test]
fn semiconductor_conducts_more_at_higher_voltage() {
    // Two separate circuits with the same semiconductor wire,
    // but different driving voltages. The higher-voltage one should
    // see a lower effective resistance (field-dependent), shifting
    // the voltage divider ratio upward.
    let semiconductor = Material {
        conductivity: Conductivity::field_dependent(1.0, 1000.0, 2.0),
        capacitance_per_meter: 2e-10,
    };
    let copper = Material::copper();

    // Circuit with 5V drive
    let mut circuit_5v = Circuit::new();
    let vcc_5 = circuit_5v.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let mid_5 = circuit_5v.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd_5 = circuit_5v.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    circuit_5v.add_wire(vcc_5, mid_5, semiconductor, cs());
    circuit_5v.add_wire(mid_5, gnd_5, copper, cs());

    // Circuit with 1V drive
    let mut circuit_1v = Circuit::new();
    let vcc_1 = circuit_1v.add_node(Node::fixed(1.0, pos(0.0, 0.0)));
    let mid_1 = circuit_1v.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd_1 = circuit_1v.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    circuit_1v.add_wire(vcc_1, mid_1, semiconductor, cs());
    circuit_1v.add_wire(mid_1, gnd_1, copper, cs());

    circuit_5v.run(1000, 1e-13);
    circuit_1v.run(1000, 1e-13);

    let v5 = circuit_5v.voltage(mid_5);
    let v1 = circuit_1v.voltage(mid_1);
    assert!(v5 > 0.0, "5V circuit mid should be above 0V, got {v5:.4}V");
    assert!(v1 > 0.0, "1V circuit mid should be above 0V, got {v1:.4}V");

    let ratio_5v = v5 / 5.0;
    let ratio_1v = v1 / 1.0;
    assert!(
        ratio_5v > ratio_1v,
        "5V divider ratio ({ratio_5v:.4}) should exceed 1V ratio ({ratio_1v:.4})"
    );
}

#[test]
fn gated_wire_off_when_gate_below_threshold() {
    // A voltage-controlled channel between VCC and a floating node.
    // Gate is held at 0V, threshold is 0.5V → channel is off.
    // The floating node should stay near 0V (only leakage current
    // through the very high off-state resistance).
    //
    //   VCC (5V) ──[gated channel, source=mid]── mid ──[copper wire]── GND (0V)
    //                                              |
    //                                         gate (0V)
    //
    // node_a = mid (source), node_b = vcc (drain), control = gate
    // V_gs = V_gate - V_mid = 0 - 0 = 0 → below threshold → off
    let channel = Material {
        conductivity: Conductivity::voltage_controlled(1e-6, 0.5, 0.5, 2.0),
        capacitance_per_meter: 2e-10,
    };
    let copper = Material::copper();

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let mid = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    let gate = circuit.add_node(Node::fixed(0.0, pos(0.5, 1.0)));

    // source=mid, drain=vcc, control=gate
    circuit.add_gated_wire(mid, vcc, gate, channel, cs());
    circuit.add_wire(mid, gnd, copper, cs());

    circuit.run(10_000, 1e-13);

    let v = circuit.voltage(mid);
    assert!(
        v < 0.5,
        "channel should be mostly off (gate < Vth), got V_mid = {v:.4}V"
    );
}

#[test]
fn gated_wire_on_when_gate_above_threshold() {
    // Same circuit but gate is held at 5V → well above threshold.
    // Channel should be on, and mid should approach VCC (since channel
    // resistance is low and copper to GND provides the load).
    //
    // node_a = mid (source), node_b = vcc (drain), control = gate
    // V_gs = V_gate - V_mid = 5 - 0 = 5V → well above threshold → on
    let channel = Material {
        conductivity: Conductivity::voltage_controlled(1e-6, 0.5, 0.5, 2.0),
        capacitance_per_meter: 2e-10,
    };
    let copper = Material::copper();

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let mid = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    let gate = circuit.add_node(Node::fixed(5.0, pos(0.5, 1.0)));

    circuit.add_gated_wire(mid, vcc, gate, channel, cs());
    circuit.add_wire(mid, gnd, copper, cs());

    circuit.run(10_000, 1e-13);

    // With gate on, channel R is low. Voltage divider between
    // channel (low R) and copper wire (low R). Mid should be
    // somewhere between 0 and 5V — the exact value depends on
    // the ratio. Just verify it's significantly above zero.
    let v = circuit.voltage(mid);
    assert!(
        v > 1.0,
        "channel should be on (gate >> Vth), got V_mid = {v:.4}V"
    );
}

#[test]
fn gate_voltage_modulates_channel_current() {
    // Two identical circuits, differing only in gate voltage.
    // Higher gate → lower channel resistance → higher mid voltage
    // in the voltage divider.
    let channel = Material {
        conductivity: Conductivity::voltage_controlled(1e-6, 0.5, 0.5, 2.0),
        capacitance_per_meter: 2e-10,
    };
    let copper = Material::copper();

    // Circuit with gate = 2V (just above threshold)
    // node_a = mid (source), node_b = vcc (drain), control = gate
    let mut circuit_2v = Circuit::new();
    let vcc = circuit_2v.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let mid = circuit_2v.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit_2v.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    let gate = circuit_2v.add_node(Node::fixed(2.0, pos(0.5, 1.0)));
    circuit_2v.add_gated_wire(mid, vcc, gate, channel, cs());
    circuit_2v.add_wire(mid, gnd, copper, cs());

    // Circuit with gate = 5V (well above threshold)
    let mut circuit_5v = Circuit::new();
    let vcc2 = circuit_5v.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let mid2 = circuit_5v.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd2 = circuit_5v.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    let gate2 = circuit_5v.add_node(Node::fixed(5.0, pos(0.5, 1.0)));
    circuit_5v.add_gated_wire(mid2, vcc2, gate2, channel, cs());
    circuit_5v.add_wire(mid2, gnd2, copper, cs());

    circuit_2v.run(50_000, 1e-13);
    circuit_5v.run(50_000, 1e-13);

    let v_low_gate = circuit_2v.voltage(mid);
    let v_high_gate = circuit_5v.voltage(mid2);

    assert!(
        v_high_gate > v_low_gate,
        "higher gate ({v_high_gate:.4}V) should produce higher \
         mid voltage than lower gate ({v_low_gate:.4}V)"
    );
}
