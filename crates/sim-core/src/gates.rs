//! Gate builder functions — composable NMOS-logic gates with poly-Si pull-ups.
//!
//! Each function takes a `&mut Circuit` and input `NodeId`s, wires up the
//! gate internals, and returns the output `NodeId`. Gates create their own
//! local VDD and GND fixed nodes at positions that give correct wire lengths.
//!
//! # Gate library
//!
//! - [`add_nand`]: 2-input NAND (two series NMOS + pull-up)
//! - [`add_not`]: inverter (NAND with tied inputs)
//! - [`add_and`]: 2-input AND (NAND + NOT)
//! - [`add_xor`]: 2-input XOR (4 NANDs)
//! - [`add_half_adder`]: Sum + Carry from two inputs
//! - [`add_muller_c`]: 2-input Muller C-element (CMOS with feedback)
//!
//! # Physical parameters
//!
//! All gates use the same μm-scale geometry as the transistor tests:
//! - Channel: 1 μm, ρ_0 = 0.5 Ω·m, V_th = 0.7V, V_scale = 0.026V, α = 2
//! - Pull-up: 10 μm poly-Si (ρ = 5e-4 Ω·m → R = 5 kΩ)
//! - Cross-section: 1 μm × 1 μm
//! - VDD = 3.3V
//! - Gate oxide: 1 fF per transistor

use crate::primitives::circuit::Circuit;
use crate::primitives::cross_section::CrossSection;
use crate::primitives::node::{Node, NodeId, Position};
use crate::primitives::material::Material;
use crate::units::Length;
use crate::Conductivity;

const VDD_VOLTAGE: f64 = 3.3;
const GATE_OXIDE_CAPACITANCE: f64 = 1e-15;

fn pos(x: f64, y: f64) -> Position {
    Position::new(Length::um(x), Length::um(y))
}

fn cs() -> CrossSection {
    CrossSection::rectangular(Length::um(1.0), Length::um(1.0))
}

fn nmos_channel() -> Material {
    Material {
        conductivity: Conductivity::voltage_controlled(0.5, 0.7, 0.026, 2.0),
        capacitance_per_meter: 2e-10,
    }
}

fn pmos_channel() -> Material {
    Material {
        conductivity: Conductivity::voltage_controlled_pmos(0.5, 0.7, 0.026, 2.0),
        capacitance_per_meter: 2e-10,
    }
}

fn poly_silicon() -> Material {
    Material {
        conductivity: Conductivity::constant(5e-4),
        capacitance_per_meter: 2e-10,
    }
}

/// Adds a 2-input NAND gate to the circuit.
///
/// Topology: two NMOS in series between output and GND, with a poly-Si
/// pull-up from VDD to output. Both inputs must be HIGH to pull output LOW.
///
/// ```text
/// local_vdd ──[10μm pull-up]── out ──[NMOS_B, 1μm]── mid ──[NMOS_A, 1μm]── local_gnd
///                                       gate=input_b          gate=input_a
/// ```
///
/// `origin`: (x, y) in micrometers — bottom-left of the gate layout.
/// Returns the output node.
pub fn add_nand(
    circuit: &mut Circuit,
    input_a: NodeId,
    input_b: NodeId,
    origin: (f64, f64),
) -> NodeId {
    let (ox, oy) = origin;

    let local_vdd = circuit.add_node(Node::fixed(VDD_VOLTAGE, pos(ox, oy)));
    let out = circuit.add_node(Node::floating(pos(ox + 10.0, oy)));
    let mid = circuit.add_node(Node::floating(pos(ox + 11.0, oy)));
    let local_gnd = circuit.add_node(Node::fixed(0.0, pos(ox + 12.0, oy)));

    // Pull-up: poly-Si from VDD to out (10 μm → 5 kΩ)
    circuit.add_wire(local_vdd, out, poly_silicon(), cs());

    // NMOS_A: source=GND, drain=mid, gate=input_a
    circuit.add_gated_wire(local_gnd, mid, input_a, nmos_channel(), cs());

    // NMOS_B: source=mid, drain=out, gate=input_b
    circuit.add_gated_wire(mid, out, input_b, nmos_channel(), cs());

    // Gate oxide capacitors (gate to source for each NMOS)
    circuit.add_capacitor(input_a, local_gnd, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(input_b, mid, GATE_OXIDE_CAPACITANCE);

    out
}

/// Adds an inverter (NOT gate) to the circuit.
///
/// Implemented as NAND with both inputs tied together.
pub fn add_not(circuit: &mut Circuit, input: NodeId, origin: (f64, f64)) -> NodeId {
    add_nand(circuit, input, input, origin)
}

/// Adds a 2-input AND gate to the circuit.
///
/// Implemented as NAND followed by NOT. The inverter is placed 20 μm
/// to the right of the NAND gate.
pub fn add_and(
    circuit: &mut Circuit,
    input_a: NodeId,
    input_b: NodeId,
    origin: (f64, f64),
) -> NodeId {
    let nand_out = add_nand(circuit, input_a, input_b, origin);
    add_not(circuit, nand_out, (origin.0 + 20.0, origin.1))
}

/// Adds a 2-input XOR gate to the circuit.
///
/// Implemented with 4 NAND gates:
/// ```text
/// XOR(A, B) = NAND(NAND(A, NAND(A,B)), NAND(B, NAND(A,B)))
/// ```
///
/// Layout (relative to origin):
/// - NAND₁(A, B) at (0, 0)
/// - NAND₂(A, NAND₁) at (20, 0)
/// - NAND₃(B, NAND₁) at (20, 20)
/// - NAND₄(NAND₂, NAND₃) at (40, 10)
pub fn add_xor(
    circuit: &mut Circuit,
    input_a: NodeId,
    input_b: NodeId,
    origin: (f64, f64),
) -> NodeId {
    let (ox, oy) = origin;

    let nand_ab = add_nand(circuit, input_a, input_b, (ox, oy));
    let nand_a_nab = add_nand(circuit, input_a, nand_ab, (ox + 20.0, oy));
    let nand_b_nab = add_nand(circuit, input_b, nand_ab, (ox + 20.0, oy + 20.0));
    add_nand(circuit, nand_a_nab, nand_b_nab, (ox + 40.0, oy + 10.0))
}

/// Output nodes from a half adder.
pub struct HalfAdderOutputs {
    /// Sum = A XOR B.
    pub sum: NodeId,
    /// Carry = A AND B.
    pub carry: NodeId,
}

/// Adds a half adder to the circuit.
///
/// A half adder computes single-bit addition:
/// - Sum = A XOR B
/// - Carry = A AND B
///
/// The XOR block is placed at `origin`; the AND block is placed 50 μm
/// below to avoid overlap.
pub fn add_half_adder(
    circuit: &mut Circuit,
    input_a: NodeId,
    input_b: NodeId,
    origin: (f64, f64),
) -> HalfAdderOutputs {
    let sum = add_xor(circuit, input_a, input_b, origin);
    let carry = add_and(circuit, input_a, input_b, (origin.0, origin.1 + 50.0));
    HalfAdderOutputs { sum, carry }
}

/// Adds a 2-input Muller C-element to the circuit.
///
/// The C-element is the fundamental building block of asynchronous logic.
/// Output goes HIGH when both inputs are HIGH, LOW when both are LOW,
/// and **holds its previous state** when inputs disagree.
///
/// Implemented as a CMOS majority gate `majority(A, B, Q)` with an
/// output inverter. The majority gate has 3 pairs of series PMOS/NMOS
/// paths (AB, AQ, BQ), and the inverter provides the correct output
/// polarity and feeds Q back.
///
/// ```text
///   VDD─[pA]─┐   VDD─[pA]─┐   VDD─[pB]─┐
///        [pB]─┤       [pQ]─┤       [pQ]─┤        VDD─[pmos gate=pre]─┐
///             └── pre ─────┴────────────┘                             out
///             ┌────────────┬────────────┐        GND─[nmos gate=pre]─┘
///        [nB]─┤       [nQ]─┤       [nQ]─┤              │
///   GND─[nA]─┘   GND─[nA]─┘   GND─[nB]─┘        [poly pull-up]
///                                                      │
///     (path AB)    (path AQ)    (path BQ)             VDD
/// ```
///
/// When both inputs agree, the majority gate drives `pre` to the
/// opposite level, and the inverter produces the correct output.
/// When inputs disagree, the Q feedback path holds the previous state.
///
/// `origin`: (x, y) in micrometers — bottom-left of the gate layout.
/// Returns the output node.
pub fn add_muller_c(
    circuit: &mut Circuit,
    input_a: NodeId,
    input_b: NodeId,
    origin: (f64, f64),
) -> NodeId {
    let (ox, oy) = origin;

    // Majority gate: out = majority(A, B, Q) = AB + AQ + BQ
    // This is the standard CMOS Muller C-element implementation.
    //
    // Pull-up (PMOS, active when gate LOW):
    //   Path 1: PMOS_A series PMOS_B → both A,B LOW → out HIGH
    //   Path 2: PMOS_A series PMOS_Q → A LOW, Q LOW → out HIGH
    //   Path 3: PMOS_B series PMOS_Q → B LOW, Q LOW → out HIGH
    //
    // Pull-down (NMOS, active when gate HIGH):
    //   Path 1: NMOS_A series NMOS_B → both A,B HIGH → out LOW
    //   Path 2: NMOS_A series NMOS_Q → A HIGH, Q HIGH → out LOW
    //   Path 3: NMOS_B series NMOS_Q → B HIGH, Q HIGH → out LOW
    //
    // Note: Q feeds back from output. For PMOS, "Q LOW" means output
    // is already LOW and we want to transition to HIGH, which only
    // happens when at least one input also goes LOW. For NMOS, "Q HIGH"
    // means output is HIGH and we want to pull down.
    //
    // Wait — that makes out = ¬majority(A, B, Q) because PMOS pulls
    // up when gates are LOW. So we need an output inverter, or we
    // use inverted feedback.
    //
    // Standard approach: compute ¬majority(A, B, Q_prev), then invert
    // through an output inverter to get the correct polarity. The
    // inverter output is the real Q, and Q_prev is the output of the
    // majority gate (pre-inverter).

    let vdd1 = circuit.add_node(Node::fixed(VDD_VOLTAGE, pos(ox, oy + 8.0)));
    let vdd2 = circuit.add_node(Node::fixed(VDD_VOLTAGE, pos(ox + 2.0, oy + 8.0)));
    let vdd3 = circuit.add_node(Node::fixed(VDD_VOLTAGE, pos(ox + 4.0, oy + 8.0)));
    let gnd1 = circuit.add_node(Node::fixed(0.0, pos(ox, oy)));
    let gnd2 = circuit.add_node(Node::fixed(0.0, pos(ox + 2.0, oy)));
    let gnd3 = circuit.add_node(Node::fixed(0.0, pos(ox + 4.0, oy)));

    // Pre-inverter node
    let pre = circuit.add_node(Node::floating(pos(ox + 2.0, oy + 4.0)));

    // Series intermediate nodes for PMOS
    let mp_ab = circuit.add_node(Node::floating(pos(ox, oy + 6.0)));
    let mp_aq = circuit.add_node(Node::floating(pos(ox + 2.0, oy + 6.0)));
    let mp_bq = circuit.add_node(Node::floating(pos(ox + 4.0, oy + 6.0)));

    // Series intermediate nodes for NMOS
    let mn_ab = circuit.add_node(Node::floating(pos(ox, oy + 2.0)));
    let mn_aq = circuit.add_node(Node::floating(pos(ox + 2.0, oy + 2.0)));
    let mn_bq = circuit.add_node(Node::floating(pos(ox + 4.0, oy + 2.0)));

    // Output node (after inverter)
    let out = circuit.add_node(Node::floating(pos(ox + 6.0, oy + 4.0)));

    // --- Pull-up PMOS paths (all converge on `pre`) ---
    // Path AB: VDD → [PMOS gate=A] → mp_ab → [PMOS gate=B] → pre
    circuit.add_gated_wire(vdd1, mp_ab, input_a, pmos_channel(), cs());
    circuit.add_gated_wire(mp_ab, pre, input_b, pmos_channel(), cs());

    // Path AQ: VDD → [PMOS gate=A] → mp_aq → [PMOS gate=out] → pre
    circuit.add_gated_wire(vdd2, mp_aq, input_a, pmos_channel(), cs());
    circuit.add_gated_wire(mp_aq, pre, out, pmos_channel(), cs());

    // Path BQ: VDD → [PMOS gate=B] → mp_bq → [PMOS gate=out] → pre
    circuit.add_gated_wire(vdd3, mp_bq, input_b, pmos_channel(), cs());
    circuit.add_gated_wire(mp_bq, pre, out, pmos_channel(), cs());

    // --- Pull-down NMOS paths (all converge on `pre`) ---
    // Path AB: GND → [NMOS gate=A] → mn_ab → [NMOS gate=B] → pre
    circuit.add_gated_wire(gnd1, mn_ab, input_a, nmos_channel(), cs());
    circuit.add_gated_wire(mn_ab, pre, input_b, nmos_channel(), cs());

    // Path AQ: GND → [NMOS gate=A] → mn_aq → [NMOS gate=out] → pre
    circuit.add_gated_wire(gnd2, mn_aq, input_a, nmos_channel(), cs());
    circuit.add_gated_wire(mn_aq, pre, out, nmos_channel(), cs());

    // Path BQ: GND → [NMOS gate=B] → mn_bq → [NMOS gate=out] → pre
    circuit.add_gated_wire(gnd3, mn_bq, input_b, nmos_channel(), cs());
    circuit.add_gated_wire(mn_bq, pre, out, nmos_channel(), cs());

    // --- Output inverter: pre → out ---
    let inv_vdd = circuit.add_node(Node::fixed(VDD_VOLTAGE, pos(ox + 6.0, oy + 6.0)));
    let inv_gnd = circuit.add_node(Node::fixed(0.0, pos(ox + 6.0, oy + 2.0)));
    circuit.add_gated_wire(inv_vdd, out, pre, pmos_channel(), cs());
    circuit.add_gated_wire(inv_gnd, out, pre, nmos_channel(), cs());
    // Weak pull-up to establish initial state
    circuit.add_wire(inv_vdd, out, poly_silicon(), cs());

    // Gate oxide capacitors (one per gate terminal)
    circuit.add_capacitor(input_a, vdd1, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(input_b, mp_ab, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(input_a, vdd2, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(out, mp_aq, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(input_b, vdd3, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(out, mp_bq, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(input_a, gnd1, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(input_b, mn_ab, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(input_a, gnd2, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(out, mn_aq, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(input_b, gnd3, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(out, mn_bq, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(pre, inv_vdd, GATE_OXIDE_CAPACITANCE);
    circuit.add_capacitor(pre, inv_gnd, GATE_OXIDE_CAPACITANCE);

    out
}
