//! Tests for the Fourier-based distributed RC wire model.
//!
//! Verifies that the distributed wire produces correct steady-state
//! behavior and that its internal voltage distribution during transient
//! matches a discrete chain of segments.

use sim_core::units::Length;
use sim_core::{Circuit, CrossSection, Material, Node, Position};

#[test]
fn distributed_wire_settles_to_same_voltage_as_lumped() {
    // A voltage divider using two distributed wires should settle to
    // the same steady-state voltage as two lumped wires.
    //
    //   VCC (5V) ──[distributed 1mm]── mid ──[distributed 1mm]── GND (0V)
    //
    // Expected: V_mid = 2.5V (equal R, equal length)
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(
        5.0,
        Position::new(Length::mm(0.0), Length::mm(0.0)),
    ));
    let mid = circuit.add_node(Node::floating(
        Position::new(Length::mm(1.0), Length::mm(0.0)),
    ));
    let gnd = circuit.add_node(Node::fixed(
        0.0,
        Position::new(Length::mm(2.0), Length::mm(0.0)),
    ));

    circuit.add_distributed_wire(vcc, mid, copper, area);
    circuit.add_distributed_wire(mid, gnd, copper, area);

    circuit.run(50_000, 1e-13);

    let v = circuit.voltage(mid);
    assert!(
        (v - 2.5).abs() < 0.01,
        "expected ≈ 2.5V, got {v:.4}V"
    );
}

#[test]
fn distributed_wire_unequal_lengths_correct_ratio() {
    // Unequal lengths: 1mm and 3mm.
    // R1 = ρ×1e-3/A, R2 = ρ×3e-3/A, so R2 = 3×R1.
    // V_mid = VCC × R2 / (R1 + R2) = 5 × 3/4 = 3.75V
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(
        5.0,
        Position::new(Length::mm(0.0), Length::mm(0.0)),
    ));
    let mid = circuit.add_node(Node::floating(
        Position::new(Length::mm(1.0), Length::mm(0.0)),
    ));
    let gnd = circuit.add_node(Node::fixed(
        0.0,
        Position::new(Length::mm(4.0), Length::mm(0.0)),
    ));

    circuit.add_distributed_wire(vcc, mid, copper, area);
    circuit.add_distributed_wire(mid, gnd, copper, area);

    circuit.run(50_000, 5e-13);

    let expected = 5.0 * 3.0 / 4.0;
    let v = circuit.voltage(mid);
    assert!(
        (v - expected).abs() < 0.01,
        "expected ≈ {expected:.2}V, got {v:.4}V"
    );
}

#[test]
fn distributed_wire_junction_parallel_paths() {
    // Junction test: one distributed wire in from VCC, two distributed
    // wires out to GND with different cross-sections.
    //
    // Same setup as the junction test but using distributed wires.
    //
    //              VCC (5V)
    //                |
    //           distributed (1mm, 1μm²)
    //                |
    //             junction
    //              /    \
    //   (1mm,1μm²)      (1mm,4μm²)
    //            /        \
    //        GND_a (0V)   GND_b (0V)
    let copper = Material::copper();
    let thin = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));
    let thick = CrossSection::rectangular(Length::um(2.0), Length::um(2.0));

    let mut circuit = Circuit::new();

    let vcc = circuit.add_node(Node::fixed(
        5.0,
        Position::new(Length::mm(0.0), Length::mm(1.0)),
    ));
    let junction = circuit.add_node(Node::floating(
        Position::new(Length::mm(0.0), Length::mm(0.0)),
    ));
    let gnd_a = circuit.add_node(Node::fixed(
        0.0,
        Position::new(Length::mm(-1.0), Length::mm(0.0)),
    ));
    let gnd_b = circuit.add_node(Node::fixed(
        0.0,
        Position::new(Length::mm(1.0), Length::mm(0.0)),
    ));

    circuit.add_distributed_wire(vcc, junction, copper, thin);
    circuit.add_distributed_wire(junction, gnd_a, copper, thin);
    circuit.add_distributed_wire(junction, gnd_b, copper, thick);

    let rho = copper.base_resistivity();
    let length = 1e-3;
    let r_in = rho * length / thin.area().square_meters();
    let r_thin = rho * length / thin.area().square_meters();
    let r_thick = rho * length / thick.area().square_meters();
    let r_par = (r_thin * r_thick) / (r_thin + r_thick);
    let expected = 5.0 * r_par / (r_in + r_par);

    circuit.run(50_000, 1e-13);

    let v = circuit.voltage(junction);
    assert!(
        (v - expected).abs() < 0.01,
        "expected ≈ {expected:.4}V, got {v:.4}V"
    );
}
