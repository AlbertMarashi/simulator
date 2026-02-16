//! Half adder integration tests — verifies correct logic for all input combinations.
//!
//! A half adder computes single-bit addition:
//!   Sum   = A XOR B
//!   Carry = A AND B
//!
//! Built from 5 NAND gates (4 for XOR + 2 for AND = 6, but the NAND(A,B)
//! could be shared; here we use independent sub-circuits for clarity).
//!
//! # Truth table
//!
//! | A | B | Sum | Carry |
//! |---|---|-----|-------|
//! | 0 | 0 |  0  |   0   |
//! | 0 | 1 |  1  |   0   |
//! | 1 | 0 |  1  |   0   |
//! | 1 | 1 |  0  |   1   |
//!
//! Each test builds the full circuit, runs to DC steady state with
//! adaptive timestepping, and checks that outputs are above or below
//! logic thresholds.

use sim_core::gates::{add_half_adder, add_nand};
use sim_core::units::Length;
use sim_core::{Circuit, Node, Position};

const HIGH: f64 = 3.3;
const LOW: f64 = 0.0;

// Logic thresholds — conservative for 3.3V NMOS with series voltage drops.
const THRESHOLD_HIGH: f64 = 2.0;
const THRESHOLD_LOW: f64 = 1.0;

fn pos(x: f64, y: f64) -> Position {
    Position::new(Length::um(x), Length::um(y))
}

/// Builds a half adder with fixed inputs, runs to DC stability,
/// returns (sum_voltage, carry_voltage).
fn run_half_adder(a_voltage: f64, b_voltage: f64) -> (f64, f64) {
    let mut circuit = Circuit::new();

    let input_a = circuit.add_node(Node::fixed(a_voltage, pos(-10.0, 0.0)));
    let input_b = circuit.add_node(Node::fixed(b_voltage, pos(-10.0, 10.0)));

    let outputs = add_half_adder(&mut circuit, input_a, input_b, (0.0, 0.0));

    let steps = circuit.run_until_stable(1e-12, 1e-4, 200_000);
    let v_sum = circuit.voltage(outputs.sum);
    let v_carry = circuit.voltage(outputs.carry);
    eprintln!(
        "A={a_voltage:.1}V B={b_voltage:.1}V -> sum={v_sum:.4}V carry={v_carry:.4}V ({steps} steps)"
    );

    (v_sum, v_carry)
}

fn is_high(v: f64) -> bool {
    v > THRESHOLD_HIGH
}
fn is_low(v: f64) -> bool {
    v < THRESHOLD_LOW
}

// --- NAND gate standalone tests (verify the building block first) ---

/// NAND(0, 0) = 1
#[test]
fn nand_0_0() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::fixed(LOW, pos(-10.0, 0.0)));
    let b = circuit.add_node(Node::fixed(LOW, pos(-10.0, 10.0)));
    let out = add_nand(&mut circuit, a, b, (0.0, 0.0));
    circuit.run_until_stable(1e-12, 1e-4, 100_000);
    let v = circuit.voltage(out);
    assert!(is_high(v), "NAND(0,0) should be HIGH, got {v:.4}V");
}

/// NAND(0, 1) = 1
#[test]
fn nand_0_1() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::fixed(LOW, pos(-10.0, 0.0)));
    let b = circuit.add_node(Node::fixed(HIGH, pos(-10.0, 10.0)));
    let out = add_nand(&mut circuit, a, b, (0.0, 0.0));
    circuit.run_until_stable(1e-12, 1e-4, 100_000);
    let v = circuit.voltage(out);
    assert!(is_high(v), "NAND(0,1) should be HIGH, got {v:.4}V");
}

/// NAND(1, 0) = 1
#[test]
fn nand_1_0() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::fixed(HIGH, pos(-10.0, 0.0)));
    let b = circuit.add_node(Node::fixed(LOW, pos(-10.0, 10.0)));
    let out = add_nand(&mut circuit, a, b, (0.0, 0.0));
    circuit.run_until_stable(1e-12, 1e-4, 100_000);
    let v = circuit.voltage(out);
    assert!(is_high(v), "NAND(1,0) should be HIGH, got {v:.4}V");
}

/// NAND(1, 1) = 0
#[test]
fn nand_1_1() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::fixed(HIGH, pos(-10.0, 0.0)));
    let b = circuit.add_node(Node::fixed(HIGH, pos(-10.0, 10.0)));
    let out = add_nand(&mut circuit, a, b, (0.0, 0.0));
    circuit.run_until_stable(1e-12, 1e-4, 100_000);
    let v = circuit.voltage(out);
    assert!(is_low(v), "NAND(1,1) should be LOW, got {v:.4}V");
}

// --- Half adder truth table ---

/// 0 + 0 = 0, carry 0
#[test]
fn half_adder_0_0() {
    let (sum, carry) = run_half_adder(LOW, LOW);
    assert!(is_low(sum), "Sum should be LOW for 0+0, got {sum:.4}V");
    assert!(
        is_low(carry),
        "Carry should be LOW for 0+0, got {carry:.4}V"
    );
}

/// 0 + 1 = 1, carry 0
#[test]
fn half_adder_0_1() {
    let (sum, carry) = run_half_adder(LOW, HIGH);
    assert!(is_high(sum), "Sum should be HIGH for 0+1, got {sum:.4}V");
    assert!(
        is_low(carry),
        "Carry should be LOW for 0+1, got {carry:.4}V"
    );
}

/// 1 + 0 = 1, carry 0
#[test]
fn half_adder_1_0() {
    let (sum, carry) = run_half_adder(HIGH, LOW);
    assert!(is_high(sum), "Sum should be HIGH for 1+0, got {sum:.4}V");
    assert!(
        is_low(carry),
        "Carry should be LOW for 1+0, got {carry:.4}V"
    );
}

/// 1 + 1 = 0, carry 1
#[test]
fn half_adder_1_1() {
    let (sum, carry) = run_half_adder(HIGH, HIGH);
    assert!(is_low(sum), "Sum should be LOW for 1+1, got {sum:.4}V");
    assert!(
        is_high(carry),
        "Carry should be HIGH for 1+1, got {carry:.4}V"
    );
}
