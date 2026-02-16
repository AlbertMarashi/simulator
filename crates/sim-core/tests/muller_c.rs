//! Muller C-element integration tests — verifies correct CMOS behavior.
//!
//! The C-element outputs HIGH when both inputs are HIGH, LOW when both
//! are LOW, and **holds its previous state** when inputs disagree.
//!
//! # Truth table (with memory)
//!
//! | A | B | Out       |
//! |---|---|-----------|
//! | 0 | 0 | 0         |
//! | 0 | 1 | hold      |
//! | 1 | 0 | hold      |
//! | 1 | 1 | 1         |

use sim_core::gates::add_muller_c;
use sim_core::units::Length;
use sim_core::{Circuit, Node, Position};

const HIGH: f64 = 3.3;
const LOW: f64 = 0.0;

const THRESHOLD_HIGH: f64 = 2.0;
const THRESHOLD_LOW: f64 = 1.0;

fn pos(x: f64, y: f64) -> Position {
    Position::new(Length::um(x), Length::um(y))
}

fn is_high(v: f64) -> bool {
    v > THRESHOLD_HIGH
}
fn is_low(v: f64) -> bool {
    v < THRESHOLD_LOW
}

/// Both inputs LOW → output LOW.
#[test]
fn both_low_output_low() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::fixed(LOW, pos(-10.0, 0.0)));
    let b = circuit.add_node(Node::fixed(LOW, pos(-10.0, 10.0)));
    let out = add_muller_c(&mut circuit, a, b, (0.0, 0.0));

    circuit.run_until_stable(1e-12, 1e-4, 200_000);
    let v = circuit.voltage(out);
    eprintln!("both_low: out={v:.4}V");
    assert!(is_low(v), "C(0,0) should be LOW, got {v:.4}V");
}

/// Both inputs HIGH → output HIGH.
#[test]
fn both_high_output_high() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::fixed(HIGH, pos(-10.0, 0.0)));
    let b = circuit.add_node(Node::fixed(HIGH, pos(-10.0, 10.0)));
    let out = add_muller_c(&mut circuit, a, b, (0.0, 0.0));

    circuit.run_until_stable(1e-12, 1e-4, 200_000);
    let v = circuit.voltage(out);
    eprintln!("both_high: out={v:.4}V");
    assert!(is_high(v), "C(1,1) should be HIGH, got {v:.4}V");
}

/// After both HIGH → output HIGH, dropping one input should hold HIGH.
#[test]
fn hold_high_when_inputs_disagree() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::fixed(HIGH, pos(-10.0, 0.0)));
    let b = circuit.add_node(Node::fixed(HIGH, pos(-10.0, 10.0)));
    let out = add_muller_c(&mut circuit, a, b, (0.0, 0.0));

    // Settle to HIGH
    circuit.run_until_stable(1e-12, 1e-4, 200_000);
    let v = circuit.voltage(out);
    assert!(is_high(v), "C(1,1) should be HIGH first, got {v:.4}V");

    // Drop input A to LOW, B stays HIGH → output should hold HIGH
    circuit.set_node_fixed(a, LOW);
    circuit.run_until_stable(1e-12, 1e-4, 200_000);
    let v = circuit.voltage(out);
    eprintln!("hold_high: A=LOW, B=HIGH -> out={v:.4}V");
    assert!(is_high(v), "C(0,1) after C(1,1) should hold HIGH, got {v:.4}V");
}

/// After both LOW → output LOW, raising one input should hold LOW.
#[test]
fn hold_low_when_inputs_disagree() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::fixed(LOW, pos(-10.0, 0.0)));
    let b = circuit.add_node(Node::fixed(LOW, pos(-10.0, 10.0)));
    let out = add_muller_c(&mut circuit, a, b, (0.0, 0.0));

    // Settle to LOW
    circuit.run_until_stable(1e-12, 1e-4, 200_000);
    let v = circuit.voltage(out);
    assert!(is_low(v), "C(0,0) should be LOW first, got {v:.4}V");

    // Raise input A to HIGH, B stays LOW → output should hold LOW
    circuit.set_node_fixed(a, HIGH);
    circuit.run_until_stable(1e-12, 1e-4, 200_000);
    let v = circuit.voltage(out);
    eprintln!("hold_low: A=HIGH, B=LOW -> out={v:.4}V");
    assert!(is_low(v), "C(1,0) after C(0,0) should hold LOW, got {v:.4}V");
}
