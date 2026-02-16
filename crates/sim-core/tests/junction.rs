//! Tests for junction nodes — verifying that the simulation engine
//! correctly handles nodes where multiple wires meet, including
//! parallel resistance paths and current splitting.

use sim_core::units::Length;
use sim_core::{Circuit, CrossSection, Material, Node, Position};

#[test]
fn junction_with_two_parallel_paths_to_ground() {
    // A junction node fed by one wire from VCC, splitting into two
    // parallel paths to ground with different resistances.
    //
    //              VCC (5V)
    //                |
    //           wire_in (1mm, 1μm²)
    //                |
    //             junction
    //              /    \
    //   thin (1mm,1μm²)  thick (1mm,4μm²)
    //            /        \
    //        GND_a (0V)   GND_b (0V)
    //
    // All wires are copper, 1mm long.
    // R_in   = ρ × L / A = 1.68e-8 × 1e-3 / 1e-12 = 16.8Ω
    // R_thin = same = 16.8Ω
    // R_thick = ρ × L / (4×A) = 16.8 / 4 = 4.2Ω
    //
    // Parallel: R_par = (R_thin × R_thick) / (R_thin + R_thick)
    //                  = (16.8 × 4.2) / (16.8 + 4.2)
    //                  = 70.56 / 21.0
    //                  = 3.36Ω
    //
    // Voltage divider: V_junction = VCC × R_par / (R_in + R_par)
    //                             = 5.0 × 3.36 / (16.8 + 3.36)
    //                             = 5.0 × 3.36 / 20.16
    //                             ≈ 0.8333V
    let copper = Material::copper();
    let thin_area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));
    let thick_area = CrossSection::rectangular(Length::um(2.0), Length::um(2.0));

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

    // Wire from VCC down to junction (1mm)
    circuit.add_wire(vcc, junction, copper, thin_area);
    // Thin path to GND_a (1mm horizontal left)
    circuit.add_wire(junction, gnd_a, copper, thin_area);
    // Thick path to GND_b (1mm horizontal right)
    circuit.add_wire(junction, gnd_b, copper, thick_area);

    let rho = copper.base_resistivity();
    let length = 1e-3;
    let r_in = rho * length / thin_area.area().square_meters();
    let r_thin = rho * length / thin_area.area().square_meters();
    let r_thick = rho * length / thick_area.area().square_meters();
    let r_par = (r_thin * r_thick) / (r_thin + r_thick);
    let expected_v = 5.0 * r_par / (r_in + r_par);

    circuit.run(10_000, 1e-13);

    let v = circuit.voltage(junction);
    assert!(
        (v - expected_v).abs() < 0.01,
        "expected ≈ {expected_v:.4}V, got {v:.4}V"
    );
}

#[test]
fn junction_with_equal_parallel_paths_halves_resistance() {
    // Two identical parallel paths from junction to ground.
    // Parallel resistance = R/2, so it's like a 2:1 divider.
    //
    //         VCC (5V)
    //           |
    //       wire_in (1mm, 1μm²)  R_in = 16.8Ω
    //           |
    //        junction
    //         /    \
    //   (1mm,1μm²) (1mm,1μm²)   each 16.8Ω, parallel = 8.4Ω
    //       /        \
    //   GND_a (0V)  GND_b (0V)
    //
    // V_junction = 5 × 8.4 / (16.8 + 8.4) = 5 × 8.4 / 25.2 = 5/3 ≈ 1.667V
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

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

    circuit.add_wire(vcc, junction, copper, area);
    circuit.add_wire(junction, gnd_a, copper, area);
    circuit.add_wire(junction, gnd_b, copper, area);

    let expected_v = 5.0 / 3.0;

    circuit.run(10_000, 1e-13);

    let v = circuit.voltage(junction);
    assert!(
        (v - expected_v).abs() < 0.01,
        "expected ≈ {expected_v:.4}V, got {v:.4}V"
    );
}

#[test]
fn four_way_junction_three_paths_to_ground() {
    // One wire in from VCC, three identical paths to ground.
    // Parallel resistance = R/3.
    //
    //         VCC (5V)
    //           |
    //       wire_in (1mm, 1μm²)  R = 16.8Ω
    //           |
    //        junction
    //        / | \
    //     (1mm each, 1μm²)  each 16.8Ω, parallel = 16.8/3 = 5.6Ω
    //      /   |   \
    //   GND_a GND_b GND_c
    //
    // V_junction = 5 × 5.6 / (16.8 + 5.6) = 5 × 5.6 / 22.4 = 1.25V
    let copper = Material::copper();
    let area = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));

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
        Position::new(Length::mm(-1.0), Length::mm(-1.0)),
    ));
    let gnd_b = circuit.add_node(Node::fixed(
        0.0,
        Position::new(Length::mm(0.0), Length::mm(-1.0)),
    ));
    let gnd_c = circuit.add_node(Node::fixed(
        0.0,
        Position::new(Length::mm(1.0), Length::mm(-1.0)),
    ));

    circuit.add_wire(vcc, junction, copper, area);
    circuit.add_wire(junction, gnd_a, copper, area);
    circuit.add_wire(junction, gnd_b, copper, area);
    circuit.add_wire(junction, gnd_c, copper, area);

    // GND nodes are at different distances (diagonal vs straight)
    // gnd_a: distance = sqrt(1² + 1²) = sqrt(2) mm ≈ 1.414mm
    // gnd_b: distance = 1mm
    // gnd_c: distance = sqrt(1² + 1²) = sqrt(2) mm ≈ 1.414mm
    let rho = copper.base_resistivity();
    let a = area.area().square_meters();
    let r_in = rho * 1e-3 / a;
    let r_a = rho * (2.0_f64).sqrt() * 1e-3 / a;
    let r_b = rho * 1e-3 / a;
    let r_c = rho * (2.0_f64).sqrt() * 1e-3 / a;

    // Three resistors in parallel: 1/R_par = 1/R_a + 1/R_b + 1/R_c
    let r_par = 1.0 / (1.0 / r_a + 1.0 / r_b + 1.0 / r_c);
    let expected_v = 5.0 * r_par / (r_in + r_par);

    circuit.run(10_000, 1e-13);

    let v = circuit.voltage(junction);
    assert!(
        (v - expected_v).abs() < 0.01,
        "expected ≈ {expected_v:.4}V, got {v:.4}V"
    );
}
