//! Circuit structure tests — node/wire management, split, remove, orphan cleanup.

use sim_core::units::Length;
use sim_core::{Circuit, CrossSection, Material, Node, Position};

fn pos(x: f64, y: f64) -> Position {
    Position::new(Length::m(x), Length::m(y))
}

/// 1 μm² rectangular cross-section for test convenience.
fn cs_1um2() -> CrossSection {
    CrossSection::rectangular(Length::um(1.0), Length::um(1.0))
}

#[test]
fn node_count_empty() {
    let circuit = Circuit::new();
    assert_eq!(circuit.node_count(), 0);
}

#[test]
fn node_count_after_adding() {
    let mut circuit = Circuit::new();
    circuit.add_node(Node::floating(pos(0.0, 0.0)));
    circuit.add_node(Node::floating(pos(1.0, 0.0)));
    assert_eq!(circuit.node_count(), 2);
}

#[test]
fn node_returns_correct_node() {
    let mut circuit = Circuit::new();
    let id = circuit.add_node(Node::fixed(5.0, pos(1.0, 2.0)));
    let node = circuit.node(id);
    assert_eq!(node.voltage(), 5.0);
    assert_eq!(node.position().x.meters(), 1.0);
}

#[test]
fn wire_endpoints_empty() {
    let circuit = Circuit::new();
    assert_eq!(circuit.wire_endpoints().count(), 0);
}

#[test]
fn node_ids_empty() {
    let circuit = Circuit::new();
    let ids: Vec<_> = circuit.node_ids().collect();
    assert!(ids.is_empty());
}

#[test]
fn node_ids_returns_all_nodes() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let c = circuit.add_node(Node::floating(pos(2.0, 0.0)));
    let ids: Vec<_> = circuit.node_ids().collect();
    assert_eq!(ids.len(), 3);
    assert!(ids.contains(&a));
    assert!(ids.contains(&b));
    assert!(ids.contains(&c));
}

#[test]
fn wire_count_empty() {
    let circuit = Circuit::new();
    assert_eq!(circuit.wire_count(), 0);
}

#[test]
fn wire_count_after_adding() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    circuit.add_wire(a, b, Material::copper(), cs_1um2());
    assert_eq!(circuit.wire_count(), 1);
}

#[test]
fn remove_wire_count_goes_to_zero() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let wire_id = circuit.add_wire(a, b, Material::copper(), cs_1um2());
    assert_eq!(circuit.wire_count(), 1);
    circuit.remove_wire(wire_id);
    assert_eq!(circuit.wire_count(), 0);
}

#[test]
fn remove_wire_subtracts_parasitic_capacitance() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let material = Material::copper();
    let wire_id = circuit.add_wire(a, b, material, cs_1um2());

    // After adding, each node got half the parasitic capacitance
    let cap_before_a = circuit.node(a).capacitance().unwrap();
    assert!(cap_before_a > 0.0);

    circuit.remove_wire(wire_id);

    // After removing, capacitance should be back to zero
    let cap_after_a = circuit.node(a).capacitance().unwrap();
    let cap_after_b = circuit.node(b).capacitance().unwrap();
    assert!((cap_after_a).abs() < 1e-30, "cap_a = {cap_after_a}");
    assert!((cap_after_b).abs() < 1e-30, "cap_b = {cap_after_b}");
}

#[test]
fn split_wire_produces_three_nodes_two_wires() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(2.0, 0.0)));
    let wire_id = circuit.add_wire(a, b, Material::copper(), cs_1um2());

    assert_eq!(circuit.node_count(), 2);
    assert_eq!(circuit.wire_count(), 1);

    circuit.split_wire(wire_id, pos(1.0, 0.0));

    assert_eq!(circuit.node_count(), 3);
    assert_eq!(circuit.wire_count(), 2);
}

#[test]
fn split_wire_mid_node_at_correct_position() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(4.0, 0.0)));
    let wire_id = circuit.add_wire(a, b, Material::copper(), cs_1um2());

    let mid = circuit.split_wire(wire_id, pos(1.0, 0.0));

    let mid_pos = circuit.node(mid).position();
    assert!((mid_pos.x.meters() - 1.0).abs() < 1e-12);
    assert!((mid_pos.y.meters() - 0.0).abs() < 1e-12);
}

#[test]
fn split_wire_preserves_material_and_cross_section() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(4.0, 0.0)));
    let cs = CrossSection::rectangular(Length::um(3.5), Length::um(1.0));
    let wire_id = circuit.add_wire(a, b, Material::aluminum(), cs);

    circuit.split_wire(wire_id, pos(2.0, 0.0));

    // Both replacement wires should have the same cross-section
    for (_, _, _, wire_cs) in circuit.wire_endpoints() {
        assert_eq!(wire_cs, cs);
    }
}

#[test]
fn set_wire_cross_section_updates_value() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let wire_id = circuit.add_wire(a, b, Material::copper(), cs_1um2());

    let new_cs = CrossSection::rectangular(Length::um(2.0), Length::um(3.0));
    circuit.set_wire_cross_section(wire_id, new_cs);

    let (_, cs) = circuit.wire_material(wire_id);
    assert_eq!(cs, new_cs);
}

#[test]
fn wire_endpoints_yields_correct_pairs() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let c = circuit.add_node(Node::floating(pos(2.0, 0.0)));
    let area = cs_1um2();
    let w1 = circuit.add_wire(a, b, Material::copper(), area);
    let w2 = circuit.add_wire(b, c, Material::copper(), area);

    let endpoints: Vec<_> = circuit.wire_endpoints().collect();
    assert_eq!(endpoints.len(), 2);
    assert!(endpoints.contains(&(w1, a, b, area)));
    assert!(endpoints.contains(&(w2, b, c, area)));
}

#[test]
fn node_wire_count_no_connections() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    assert_eq!(circuit.node_wire_count(a), 0);
}

#[test]
fn node_wire_count_one_wire() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    circuit.add_wire(a, b, Material::copper(), cs_1um2());
    assert_eq!(circuit.node_wire_count(a), 1);
    assert_eq!(circuit.node_wire_count(b), 1);
}

#[test]
fn remove_node_decrements_count() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let _b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    assert_eq!(circuit.node_count(), 2);
    circuit.remove_node(a);
    assert_eq!(circuit.node_count(), 1);
}

#[test]
fn remove_orphaned_nodes_cleans_both_endpoints() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let wire_id = circuit.add_wire(a, b, Material::copper(), cs_1um2());
    assert_eq!(circuit.node_count(), 2);

    let (na, nb, _, _) = circuit.remove_wire(wire_id);
    circuit.remove_orphaned_nodes(&[na, nb]);
    assert_eq!(circuit.node_count(), 0);
}

#[test]
fn remove_orphaned_nodes_keeps_connected() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let c = circuit.add_node(Node::floating(pos(2.0, 0.0)));
    let w1 = circuit.add_wire(a, b, Material::copper(), cs_1um2());
    circuit.add_wire(b, c, Material::copper(), cs_1um2());

    // Remove wire a-b; b still connected to c, a is orphaned
    let (na, nb, _, _) = circuit.remove_wire(w1);
    circuit.remove_orphaned_nodes(&[na, nb]);

    // a removed, b and c remain
    assert_eq!(circuit.node_count(), 2);
    assert_eq!(circuit.wire_count(), 1);
}

#[test]
fn remove_node_preserves_wire_endpoints() {
    let mut circuit = Circuit::new();
    let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
    let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
    let c = circuit.add_node(Node::floating(pos(2.0, 0.0)));
    // Wire from b to c
    circuit.add_wire(b, c, Material::copper(), cs_1um2());

    // Remove a — with SlotMap, b and c handles remain valid
    circuit.remove_node(a);

    assert_eq!(circuit.node_count(), 2);
    // Wire should still connect the same physical nodes
    let (_, na, nb, _) = circuit.wire_endpoints().next().unwrap();
    let pos_a = circuit.node(na).position();
    let pos_b = circuit.node(nb).position();
    assert!((pos_a.x.meters() - 1.0).abs() < 1e-12);
    assert!((pos_b.x.meters() - 2.0).abs() < 1e-12);
}
