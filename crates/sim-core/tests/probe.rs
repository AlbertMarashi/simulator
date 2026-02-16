//! Probe integration tests — verify voltage and current recording.

use sim_core::units::Length;
use sim_core::{Circuit, CrossSection, Material, Node, Position};

fn pos(x: f64, y: f64) -> Position {
    Position::new(Length::mm(x), Length::mm(y))
}

fn cs_1um2() -> CrossSection {
    CrossSection::rectangular(Length::um(1.0), Length::um(1.0))
}

#[test]
fn voltage_probe_records_samples() {
    let mut circuit = Circuit::new();
    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let out = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    circuit.add_wire(vcc, out, Material::copper(), cs_1um2());
    circuit.add_wire(out, gnd, Material::copper(), cs_1um2());

    let probe_idx = circuit.add_voltage_probe(out, "out");
    assert!(circuit.voltage_probe(probe_idx).is_empty());

    circuit.run_until_stable(1e-6, 1e-4, 100_000);

    let probe = circuit.voltage_probe(probe_idx);
    assert!(!probe.is_empty(), "probe should have at least one sample");

    // Final voltage should be near 2.5V (voltage divider)
    let last = probe.latest().unwrap();
    assert!(
        (last.voltage - 2.5).abs() < 0.1,
        "expected ~2.5V, got {:.4}V",
        last.voltage
    );
}

#[test]
fn voltage_probe_time_increases() {
    let mut circuit = Circuit::new();
    let vcc = circuit.add_node(Node::fixed(3.3, pos(0.0, 0.0)));
    let out = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    circuit.add_wire(vcc, out, Material::copper(), cs_1um2());
    circuit.add_wire(out, gnd, Material::copper(), cs_1um2());

    circuit.add_voltage_probe(out, "out");
    circuit.run_until_stable(1e-6, 1e-4, 100_000);

    let probe = circuit.voltage_probe(0);
    let samples = probe.samples();
    for i in 1..samples.len() {
        assert!(
            samples[i].time > samples[i - 1].time,
            "time should be monotonically increasing"
        );
    }
}

#[test]
fn voltage_probe_time_span() {
    let mut circuit = Circuit::new();
    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let out = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    circuit.add_wire(vcc, out, Material::copper(), cs_1um2());
    circuit.add_wire(out, gnd, Material::copper(), cs_1um2());

    circuit.add_voltage_probe(out, "out");
    circuit.run_until_stable(1e-6, 1e-4, 100_000);

    let probe = circuit.voltage_probe(0);
    let (t0, t1) = probe.time_span().unwrap();
    assert!(t0 > 0.0, "first sample time should be > 0");
    assert!(t1 >= t0, "last time should be >= first time");
    // Last sample time should match total sim time
    let diff = (t1 - circuit.sim_time()).abs();
    assert!(
        diff < 1e-20,
        "last sample time ({t1:.6e}) should match sim_time ({:.6e})",
        circuit.sim_time()
    );
}

#[test]
fn voltage_probe_voltage_range() {
    let mut circuit = Circuit::new();
    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let out = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    circuit.add_wire(vcc, out, Material::copper(), cs_1um2());
    circuit.add_wire(out, gnd, Material::copper(), cs_1um2());

    circuit.add_voltage_probe(out, "out");
    circuit.run_until_stable(1e-6, 1e-4, 100_000);

    let (v_min, v_max) = circuit.voltage_probe(0).voltage_range().unwrap();
    assert!(v_min >= 0.0, "min voltage should be >= 0");
    assert!(v_max <= 5.0, "max voltage should be <= 5");
    // Settled value should be near 2.5V
    let last = circuit.voltage_probe(0).latest().unwrap().voltage;
    assert!(
        (last - 2.5).abs() < 0.1,
        "settled voltage should be ~2.5V, got {last:.4}V"
    );
}

#[test]
fn current_probe_records_samples() {
    let mut circuit = Circuit::new();
    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let out = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    let wire_a = circuit.add_wire(vcc, out, Material::copper(), cs_1um2());
    circuit.add_wire(out, gnd, Material::copper(), cs_1um2());

    let probe_idx = circuit.add_current_probe(wire_a, "I_a");
    circuit.run_until_stable(1e-6, 1e-4, 100_000);

    let probe = circuit.current_probe(probe_idx);
    assert!(!probe.is_empty());

    // In steady state, current should be non-zero (flowing through divider)
    let last = probe.latest().unwrap();
    assert!(
        last.current.abs() > 0.0,
        "expected non-zero steady-state current"
    );
}

#[test]
fn current_probe_current_range() {
    let mut circuit = Circuit::new();
    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let out = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    let wire_a = circuit.add_wire(vcc, out, Material::copper(), cs_1um2());
    circuit.add_wire(out, gnd, Material::copper(), cs_1um2());

    circuit.add_current_probe(wire_a, "I_a");
    circuit.run_until_stable(1e-6, 1e-4, 100_000);

    let (i_min, i_max) = circuit.current_probe(0).current_range().unwrap();
    // Current should be positive (flowing from VCC to out)
    assert!(i_max > 0.0, "max current should be positive");
    eprintln!("current range: {i_min:.6}A to {i_max:.6}A");
}

#[test]
fn multiple_probes_independent() {
    let mut circuit = Circuit::new();
    let vcc = circuit.add_node(Node::fixed(3.3, pos(0.0, 0.0)));
    let mid = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let out = circuit.add_node(Node::floating(pos(2.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(3.0, 0.0)));
    circuit.add_wire(vcc, mid, Material::copper(), cs_1um2());
    circuit.add_wire(mid, out, Material::copper(), cs_1um2());
    circuit.add_wire(out, gnd, Material::copper(), cs_1um2());

    let p0 = circuit.add_voltage_probe(mid, "mid");
    let p1 = circuit.add_voltage_probe(out, "out");

    circuit.run_until_stable(1e-6, 1e-4, 100_000);

    let v_mid = circuit.voltage_probe(p0).latest().unwrap().voltage;
    let v_out = circuit.voltage_probe(p1).latest().unwrap().voltage;

    // mid should be at ~2.2V (2/3 of 3.3), out at ~1.1V (1/3 of 3.3)
    assert!(v_mid > v_out, "mid ({v_mid:.2}V) should be > out ({v_out:.2}V)");
    assert!(
        (v_mid - 2.2).abs() < 0.2,
        "mid should be ~2.2V, got {v_mid:.4}V"
    );
    assert!(
        (v_out - 1.1).abs() < 0.2,
        "out should be ~1.1V, got {v_out:.4}V"
    );
}

#[test]
fn sim_time_tracks_accumulation() {
    let mut circuit = Circuit::new();
    let vcc = circuit.add_node(Node::fixed(5.0, pos(0.0, 0.0)));
    let out = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let gnd = circuit.add_node(Node::fixed(0.0, pos(2.0, 0.0)));
    circuit.add_wire(vcc, out, Material::copper(), cs_1um2());
    circuit.add_wire(out, gnd, Material::copper(), cs_1um2());

    assert_eq!(circuit.sim_time(), 0.0);
    circuit.run_until_stable(1e-6, 1e-4, 100_000);
    assert!(circuit.sim_time() > 0.0, "sim_time should advance");

    let t1 = circuit.sim_time();
    // Run again — time should continue accumulating
    circuit.run_until_stable(1e-6, 1e-4, 100_000);
    assert!(
        circuit.sim_time() >= t1,
        "sim_time should not decrease on second run"
    );
}

#[test]
fn probe_label() {
    let mut circuit = Circuit::new();
    let node = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let idx = circuit.add_voltage_probe(node, "my_probe");
    assert_eq!(circuit.voltage_probe(idx).label(), "my_probe");
}

#[test]
fn remove_probe() {
    let mut circuit = Circuit::new();
    let node = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    circuit.add_voltage_probe(node, "a");
    circuit.add_voltage_probe(node, "b");
    assert_eq!(circuit.voltage_probes().len(), 2);

    let removed = circuit.remove_voltage_probe(0);
    assert_eq!(removed.label(), "a");
    assert_eq!(circuit.voltage_probes().len(), 1);
    assert_eq!(circuit.voltage_probe(0).label(), "b");
}
