//! Tests for voltage divider circuits — verifying that the simulation
//! engine correctly computes steady-state voltages using Ohm's law
//! and RC charge dynamics.

use sim_core::units::Length;
use sim_core::{Circuit, CrossSection, Material, Node, Position};

#[test]
fn equal_length_wires_settle_to_half_vcc() {
    // Two equal-length copper wires between VCC (5V) and GND (0V).
    // Nodes placed 1mm apart on a line:
    //
    //   VCC (0,0) ──[1mm]── mid (1mm,0) ──[1mm]── GND (2mm,0)
    //
    // Both wires: same material, same cross-section, same length.
    // R1 = R2, so V_mid = VCC / 2 = 2.5V
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, Position::new(Length::mm(0.0), Length::mm(0.0))));
    let mid = circuit.add_node(Node::floating(Position::new(Length::mm(1.0), Length::mm(0.0))));
    let gnd = circuit.add_node(Node::fixed(0.0, Position::new(Length::mm(2.0), Length::mm(0.0))));

    circuit.add_wire(vcc, mid, copper, area);
    circuit.add_wire(mid, gnd, copper, area);

    // R per wire = 1.68e-8 × 1e-3 / 1e-12 = 16.8Ω
    // R_parallel = 8.4Ω
    // C_mid = half of wire1 cap + half of wire2 cap = 2 × (0.5 × 2e-13) = 2e-13 F
    // RC = 8.4 × 2e-13 ≈ 1.68e-12 s ≈ 1.68ps
    // 5×RC ≈ 8.4ps. Run 1000 steps × 0.1ps = 100ps — plenty.
    circuit.run(1_000, 1e-13);

    let v = circuit.voltage(mid);
    assert!(
        (v - 2.5).abs() < 0.01,
        "expected ≈ 2.5V, got {v}V"
    );
}

#[test]
fn unequal_length_wires_voltage_ratio() {
    // Wire 1: 1mm long, Wire 2: 3mm long (same material/cross-section).
    // R1 = 16.8Ω, R2 = 50.4Ω
    // V_mid = VCC × R2 / (R1 + R2) = 5.0 × 50.4 / 67.2 = 3.75V
    //
    //   VCC (0,0) ──[1mm]── mid (1mm,0) ──[3mm]── GND (4mm,0)
    //
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

    let expected_r1 = copper.base_resistivity() * 1e-3 / area.area().square_meters();
    let expected_r2 = copper.base_resistivity() * 3e-3 / area.area().square_meters();
    let expected_v = 5.0 * expected_r2 / (expected_r1 + expected_r2);

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, Position::new(Length::mm(0.0), Length::mm(0.0))));
    let mid = circuit.add_node(Node::floating(Position::new(Length::mm(1.0), Length::mm(0.0))));
    let gnd = circuit.add_node(Node::fixed(0.0, Position::new(Length::mm(4.0), Length::mm(0.0))));

    circuit.add_wire(vcc, mid, copper, area);
    circuit.add_wire(mid, gnd, copper, area);

    circuit.run(1_000, 5e-13);

    let v = circuit.voltage(mid);
    assert!(
        (v - expected_v).abs() < 0.01,
        "expected ≈ {expected_v}V, got {v}V"
    );
}

#[test]
fn wire_placed_diagonally_uses_euclidean_distance() {
    // Nodes at (0,0) and (3mm, 4mm) — distance = 5mm.
    // This verifies the engine uses Euclidean distance, not just X or Y.
    //
    //   VCC (0,0) ──[5mm diagonal]── mid ──[5mm]── GND
    //
    // Both wires are 5mm, so equal R → V_mid = 2.5V
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, Position::new(Length::mm(0.0), Length::mm(0.0))));
    let mid = circuit.add_node(Node::floating(Position::new(Length::mm(3.0), Length::mm(4.0))));
    // Place GND so it's also 5mm from mid
    let gnd = circuit.add_node(Node::fixed(0.0, Position::new(Length::mm(8.0), Length::mm(4.0))));

    circuit.add_wire(vcc, mid, copper, area);
    circuit.add_wire(mid, gnd, copper, area);

    // R per wire = 1.68e-8 × 5e-3 / 1e-12 = 84Ω
    // C per wire = 2e-10 × 5e-3 = 1e-12 F
    // C_mid = 0.5 × 1e-12 + 0.5 × 1e-12 = 1e-12 F
    // R_par = 42Ω, RC = 42 × 1e-12 = 42ps
    // 5×RC = 210ps. Run 1000 × 1ps = 1000ps.
    circuit.run(1_000, 1e-12);

    let v = circuit.voltage(mid);
    assert!(
        (v - 2.5).abs() < 0.01,
        "expected ≈ 2.5V, got {v}V"
    );
}
