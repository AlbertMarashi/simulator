//! Tests for wire geometry — verifying that resistance and capacitance
//! are correctly derived from material properties and wire length.

use sim_core::units::Length;
use sim_core::{Circuit, CrossSection, Material, Node, Position};

#[test]
fn copper_wire_resistance_from_node_positions() {
    // Copper: ρ = 1.68e-8 Ω·m
    // Nodes 1mm apart, cross-section = 1μm²
    // R = 1.68e-8 × 1e-3 / 1e-12 = 16.8Ω
    //
    // We verify indirectly: a voltage divider with known geometry
    // must produce the correct voltage ratio.
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, Position::new(Length::mm(0.0), Length::mm(0.0))));
    let mid = circuit.add_node(Node::floating(Position::new(Length::mm(1.0), Length::mm(0.0))));
    let gnd = circuit.add_node(Node::fixed(0.0, Position::new(Length::mm(2.0), Length::mm(0.0))));

    circuit.add_wire(vcc, mid, copper, area);
    circuit.add_wire(mid, gnd, copper, area);

    circuit.run(1_000, 1e-13);

    // Equal lengths → equal resistance → V_mid = 2.5V
    let v = circuit.voltage(mid);
    assert!(
        (v - 2.5).abs() < 0.01,
        "expected ≈ 2.5V, got {v}V"
    );
}

#[test]
fn thicker_wire_has_lower_resistance() {
    // Two wires of equal length but different cross-sections.
    // Thicker wire (lower R) → more current → voltage pulled toward that side.
    //
    //   VCC ──[thin wire, area=1μm²]── mid ──[thick wire, area=4μm²]── GND
    //
    // R_thin = ρ × L / 1μm², R_thick = ρ × L / 4μm² = R_thin / 4
    // V_mid = VCC × R_thick / (R_thin + R_thick) = 5 × 0.25 / 1.25 = 1.0V
    let copper = Material::copper();

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, Position::new(Length::mm(0.0), Length::mm(0.0))));
    let mid = circuit.add_node(Node::floating(Position::new(Length::mm(1.0), Length::mm(0.0))));
    let gnd = circuit.add_node(Node::fixed(0.0, Position::new(Length::mm(2.0), Length::mm(0.0))));

    circuit.add_wire(vcc, mid, copper, CrossSection::rectangular(Length::um(1.0), Length::um(1.0))); // thin
    circuit.add_wire(mid, gnd, copper, CrossSection::rectangular(Length::um(2.0), Length::um(2.0))); // thick (4× area = 1/4 resistance)

    circuit.run(1_000, 1e-13);

    let v = circuit.voltage(mid);
    assert!(
        (v - 1.0).abs() < 0.01,
        "expected ≈ 1.0V, got {v}V"
    );
}

#[test]
fn aluminum_wire_has_higher_resistance_than_copper() {
    // Same geometry, different materials.
    // Aluminum ρ = 2.65e-8, Copper ρ = 1.68e-8
    //
    //   VCC ──[copper wire]── mid ──[aluminum wire]── GND
    //
    // V_mid = VCC × R_al / (R_cu + R_al) = 5 × 2.65 / (1.68 + 2.65) ≈ 3.06V
    let copper = Material::copper();
    let aluminum = Material::aluminum();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(5.0, Position::new(Length::mm(0.0), Length::mm(0.0))));
    let mid = circuit.add_node(Node::floating(Position::new(Length::mm(1.0), Length::mm(0.0))));
    let gnd = circuit.add_node(Node::fixed(0.0, Position::new(Length::mm(2.0), Length::mm(0.0))));

    circuit.add_wire(vcc, mid, copper, area);
    circuit.add_wire(mid, gnd, aluminum, area);

    circuit.run(1_000, 1e-13);

    let expected = 5.0 * 2.65e-8 / (1.68e-8 + 2.65e-8);
    let v = circuit.voltage(mid);
    assert!(
        (v - expected).abs() < 0.01,
        "expected ≈ {expected:.2}V, got {v}V"
    );
}
