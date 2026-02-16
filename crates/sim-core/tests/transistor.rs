//! MOSFET transistor tests — composing gate oxide capacitor + gated channel wire.
//!
//! A MOSFET is not a new primitive. It's a composition:
//!   - Gate oxide: `add_capacitor(gate, source, C_ox)` — capacitive coupling
//!   - Channel: `add_gated_wire(source, drain, gate, channel_material, cs)` —
//!     voltage-controlled resistance
//!
//! These tests verify that the composed behavior matches expected transistor
//! operation: NMOS inverter, pull-down network, threshold behavior.
//!
//! # Geometry
//!
//! All dimensions are at realistic μm scale:
//!   - Channel length: 1 μm (distance between source and drain nodes)
//!   - Pull-up length: 10 μm (poly-silicon resistor)
//!   - Cross-section: 1 μm × 1 μm = 1 μm²
//!   - VDD = 3.3V, timestep = 1 fs
//!
//! # Circuit topology
//!
//! NMOS inverter with poly-silicon resistive pull-up:
//!
//! ```text
//!   VDD (3.3V) ──[pull-up (poly-Si, 10μm)]── out ──[NMOS channel, 1μm]── GND
//!                                                          │
//!                                                     gate ─┤
//!                                                          │
//!                                                    [gate oxide cap]
//!                                                          │
//!                                                      GND (source)
//! ```
//!
//! NMOS: source=GND (node_a), drain=out (node_b), gate=control.
//! V_gs = V_gate - V_source = V_gate - 0 = V_gate.
//!
//! # Resistance budget
//!
//! Pull-up: poly-Si (ρ=5e-4 Ω·m), 10μm, 1μm² → R = 5 kΩ
//! Channel off:  ρ_0=0.5 Ω·m, 1μm, 1μm² → R = 500 kΩ (100× pull-up)
//! Channel on:   V_gs=3.3V, V_th=0.7V, V_scale=0.026V, α=2 → R ≈ 50 Ω (1/100 pull-up)
//!
//! Divider on:  V_out = 3.3 × 50/(50+5000) ≈ 0.033V (output LOW)
//! Divider off: V_out = 3.3 × 500k/(500k+5k) ≈ 3.27V  (output HIGH)

use sim_core::units::Length;
use sim_core::{Circuit, Conductivity, CrossSection, Material, Node, NodeId, Position};

/// Positions in μm — realistic IC scale.
fn pos(x: f64, y: f64) -> Position {
    Position::new(Length::um(x), Length::um(y))
}

/// 1 μm × 1 μm cross-section.
fn cs() -> CrossSection {
    CrossSection::rectangular(Length::um(1.0), Length::um(1.0))
}

/// Silicon channel material for an NMOS transistor.
///
/// Models the inversion layer's voltage-dependent conductivity:
///   ρ(V_gs) = ρ_0 / (1 + ((V_gs - V_th) / V_scale)^α)
///
/// ρ_0     = 0.5 Ω·m   — off-state (weakly inverted channel)
///                         R_off = 0.5 × 1μm / 1μm² = 500 kΩ
/// V_th    = 0.7 V       — threshold voltage (typical NMOS)
/// V_scale = 0.026 V     — tuned so R_on ≈ 50 Ω at V_gs = 3.3V
/// alpha   = 2.0          — square-law (standard MOSFET model)
fn nmos_channel() -> Material {
    Material {
        conductivity: Conductivity::voltage_controlled(0.5, 0.7, 0.026, 2.0),
        capacitance_per_meter: 2e-10,
    }
}

/// Poly-silicon pull-up resistor.
///
/// ρ = 5e-4 Ω·m (heavily doped poly-Si).
/// At 10 μm length, 1 μm² area → R = 5 kΩ.
fn poly_silicon() -> Material {
    Material {
        conductivity: Conductivity::constant(5e-4),
        capacitance_per_meter: 2e-10,
    }
}

/// Builds an NMOS inverter circuit at μm scale and returns (circuit, out_node).
///
/// Node layout (μm):
///   VDD at (0, 0)  ──[10 μm pull-up]──  out at (10, 0)  ──[1 μm channel]──  GND at (11, 0)
///                                        gate at (10, 1)
///
/// `gate_voltage`: fixed voltage applied to the gate node.
fn build_nmos_inverter(gate_voltage: f64) -> (Circuit, NodeId) {
    let channel = nmos_channel();
    let pullup = poly_silicon();

    let mut circuit = Circuit::new();

    let vdd = circuit.add_node(Node::fixed(3.3, pos(0.0, 0.0)));
    let out = circuit.add_node(Node::floating(pos(10.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(11.0, 0.0)));
    let gate = circuit.add_node(Node::fixed(gate_voltage, pos(10.0, 1.0)));

    // Pull-up: poly-Si resistor from VDD to out (10 μm → 5 kΩ)
    circuit.add_wire(vdd, out, pullup, cs());

    // NMOS channel: source=GND (node_a), drain=out (node_b), gate=control
    // Channel is 1 μm long (distance from out to gnd)
    // V_gs = V_gate - V_GND = gate_voltage
    circuit.add_gated_wire(gnd, out, gate, channel, cs());

    // Gate oxide capacitor: 1 fF (typical for ~1 μm² gate area)
    circuit.add_capacitor(gate, gnd, 1e-15);

    (circuit, out)
}

/// NMOS inverter: gate high → output pulled low.
///
/// V_gs = 3.3V >> V_th = 0.7V → channel on (R ≈ 50 Ω).
/// Voltage divider: 50 Ω / (50 + 5000) ≈ 1% → out ≈ 0.03V.
#[test]
fn nmos_inverter_gate_high_output_low() {
    let (mut circuit, out) = build_nmos_inverter(3.3);
    circuit.run(30_000, 1e-15);

    let v = circuit.voltage(out);
    assert!(
        v < 0.5,
        "NMOS inverter with gate HIGH: out should be near GND, got {v:.4}V"
    );
}

/// NMOS inverter: gate low → output pulled high.
///
/// V_gs = 0V < V_th = 0.7V → channel off (R = 500 kΩ).
/// Pull-up dominates: out ≈ 3.27V.
#[test]
fn nmos_inverter_gate_low_output_high() {
    let (mut circuit, out) = build_nmos_inverter(0.0);
    circuit.run(30_000, 1e-15);

    let v = circuit.voltage(out);
    assert!(
        v > 2.5,
        "NMOS inverter with gate LOW: out should be near VDD, got {v:.4}V"
    );
}

/// Verify the inverter inverts: gate HIGH gives lower output than gate LOW.
#[test]
fn nmos_inverter_output_inverts_input() {
    let (mut circuit_high, out_high) = build_nmos_inverter(3.3);
    let (mut circuit_low, out_low) = build_nmos_inverter(0.0);

    circuit_high.run(30_000, 1e-15);
    circuit_low.run(30_000, 1e-15);

    let v_high_gate = circuit_high.voltage(out_high);
    let v_low_gate = circuit_low.voltage(out_low);

    assert!(
        v_low_gate > v_high_gate + 2.0,
        "inverter should invert with clear separation: \
         gate LOW → out {v_low_gate:.4}V, gate HIGH → out {v_high_gate:.4}V \
         (expected >2V difference)"
    );
}

/// Adaptive timestepping converges to the same result with far fewer steps.
#[test]
fn nmos_inverter_adaptive_matches_fixed() {
    // Fixed timestep reference
    let (mut fixed_high, out_fixed) = build_nmos_inverter(3.3);
    fixed_high.run(30_000, 1e-15);
    let v_fixed = fixed_high.voltage(out_fixed);

    // Adaptive timestep
    let (mut adaptive_high, out_adaptive) = build_nmos_inverter(3.3);
    let steps = adaptive_high.run_until_stable(
        1e-12,  // max_dt: 1 ps (1000× larger than fixed dt)
        1e-4,   // tolerance: 0.1 mV convergence
        100_000, // safety limit
    );
    let v_adaptive = adaptive_high.voltage(out_adaptive);

    eprintln!("adaptive: {v_adaptive:.6}V in {steps} steps, fixed: {v_fixed:.6}V in 30000 steps");
    assert!(
        (v_fixed - v_adaptive).abs() < 0.1,
        "adaptive ({v_adaptive:.4}V in {steps} steps) should match \
         fixed ({v_fixed:.4}V in 30000 steps)"
    );
    assert!(
        steps < 10_000,
        "adaptive should converge in far fewer steps, took {steps}"
    );
}

/// Adaptive timestep works for gate-low (slow pull-up charging) too.
#[test]
fn nmos_inverter_adaptive_gate_low() {
    let (mut circuit, out) = build_nmos_inverter(0.0);
    let steps = circuit.run_until_stable(1e-12, 1e-4, 100_000);
    let v = circuit.voltage(out);

    assert!(
        v > 2.5,
        "adaptive gate LOW: out should be near VDD, got {v:.4}V in {steps} steps"
    );
}
