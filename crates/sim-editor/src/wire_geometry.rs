//! Wire geometry generation — produces vertices for wires, nodes, and
//! indicators. Platform-agnostic: no wgpu dependency.

use std::collections::HashSet;

use crate::camera::Camera;
use bytemuck::{Pod, Zeroable};
use sim_core::{Circuit, CrossSection, Node, NodeId, WireId};

/// A single vertex for the wire quad pipeline.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct WireVertex {
    pub position: [f32; 2],
    pub color: [f32; 4],
}

/// Committed-wire color: copper-ish (#E8A060 in sRGB, converted to linear).
pub const COMMITTED_COLOR: [f32; 4] = [0.79, 0.37, 0.13, 0.9];

/// Preview-wire color: same hue at 40% opacity.
const PREVIEW_COLOR: [f32; 4] = [0.79, 0.37, 0.13, 0.4];

/// Selection highlight: bright cyan outline behind the selected wire.
const SELECTED_COLOR: [f32; 4] = [0.0, 0.8, 1.0, 0.6];

/// Selection indicator dot color.
const SELECTION_DOT_COLOR: [f32; 4] = [0.0, 1.0, 1.0, 0.9];

/// Number of triangle segments used to approximate a circle for nodes/dots.
const CIRCLE_SEGMENTS: usize = 12;

/// Extra width (in multiples of wire half-width) for the selection highlight.
const SELECTION_WIDTH_FACTOR: f64 = 2.5;

/// Number of segments used to render each distributed wire's voltage gradient.
const DISTRIBUTED_WIRE_SEGMENTS: usize = 16;

/// Minimum node circle radius in logical pixels.
const MIN_NODE_RADIUS_PX: f64 = 3.0;

/// Node fill color: light gray.
const NODE_COLOR: [f32; 4] = [0.7, 0.7, 0.7, 0.9];

/// Minimum wire thickness in logical pixels — ensures wires are always visible.
const MIN_WIRE_THICKNESS_PX: f64 = 1.5;

/// Reference cross-section area (1 μm²) used to compute relative wire width.
const REFERENCE_AREA_M2: f64 = 1e-12;

/// Fixed voltage source node color: red.
const VOLTAGE_NODE_COLOR: [f32; 4] = [1.0, 0.2, 0.2, 0.9];

/// Ground node color: green.
const GROUND_NODE_COLOR: [f32; 4] = [0.2, 1.0, 0.2, 0.9];

/// Minimum radius for fixed nodes (pixels) — ensures they're visible even without wires.
const FIXED_NODE_MIN_RADIUS_PX: f64 = 5.0;

/// Snap indicator dot color: bright green.
const SNAP_INDICATOR_COLOR: [f32; 4] = [0.2, 1.0, 0.4, 0.9];

/// Snap indicator radius in logical pixels.
const SNAP_INDICATOR_RADIUS_PX: f64 = 5.0;

/// Hover indicator ring color: bright white, semi-transparent.
const HOVER_RING_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 0.6];

/// Outer radius of the hover ring in logical pixels.
const HOVER_RING_OUTER_PX: f64 = 8.0;

/// Inner radius of the hover ring in logical pixels.
const HOVER_RING_INNER_PX: f64 = 5.0;

/// Transistor channel preview color: green at 40% alpha.
const TRANSISTOR_PREVIEW_COLOR: [f32; 4] = [0.2, 0.9, 0.3, 0.4];

/// Transistor committed channel color: green at 90% alpha.
const TRANSISTOR_CHANNEL_COLOR: [f32; 4] = [0.2, 0.9, 0.3, 0.9];

/// Gate bar color: yellow/orange.
const GATE_BAR_COLOR: [f32; 4] = [1.0, 0.8, 0.2, 0.9];

/// Gate oxide gap color: dark (represents insulator).
const GATE_OXIDE_COLOR: [f32; 4] = [0.15, 0.15, 0.25, 0.9];

/// Gate lead wire color: yellow/orange, slightly transparent.
const GATE_LEAD_COLOR: [f32; 4] = [1.0, 0.8, 0.2, 0.7];

/// Gate indicator line color: yellow/orange (for placement preview).
const GATE_INDICATOR_COLOR: [f32; 4] = [1.0, 0.8, 0.2, 0.8];

/// Gate indicator dot radius in logical pixels.
const GATE_DOT_RADIUS_PX: f64 = 5.0;

/// SiO₂ permittivity: ε₀ × εᵣ where εᵣ = 3.9 for silicon dioxide.
const SILICON_DIOXIDE_PERMITTIVITY: f64 = 3.9 * 8.85e-12; // ~3.45e-11 F/m

/// Default gate conductor thickness (meters).
const GATE_CONDUCTOR_THICKNESS: f64 = 50e-9; // 50 nm

/// Gate oxide capacitance used to derive oxide thickness.
/// C = ε₀εᵣ × A / d → d = ε₀εᵣ × A / C
const GATE_OXIDE_CAPACITANCE: f64 = 1e-15; // 1 fF

/// P-type substrate depth below the channel surface (meters).
const SUBSTRATE_DEPTH: f64 = 200e-9; // 200 nm

/// How far the substrate extends beyond source/drain along the channel (meters).
const SUBSTRATE_OVERHANG: f64 = 150e-9; // 150 nm

/// N+ source/drain junction depth into the substrate (meters).
const JUNCTION_DEPTH: f64 = 80e-9; // 80 nm

/// N+ source/drain diffusion length along the channel beyond the gate edge (meters).
const DIFFUSION_LENGTH: f64 = 200e-9; // 200 nm

/// P-type substrate color: light blue-gray.
const SUBSTRATE_COLOR: [f32; 4] = [0.55, 0.6, 0.75, 0.9];

/// N+ diffusion region color: amber/orange.
const DIFFUSION_COLOR: [f32; 4] = [0.9, 0.65, 0.2, 0.9];

/// Toggle node ON color: bright green.
const TOGGLE_ON_COLOR: [f32; 4] = [0.2, 1.0, 0.3, 0.9];

/// Toggle node OFF color: dim red.
const TOGGLE_OFF_COLOR: [f32; 4] = [0.6, 0.2, 0.2, 0.9];

/// Toggle node filled circle radius in logical pixels.
const TOGGLE_RADIUS_PX: f64 = 14.0;

/// Toggle node outer ring radius in logical pixels.
const TOGGLE_RING_OUTER_PX: f64 = 18.0;

/// Toggle node inner ring radius in logical pixels.
const TOGGLE_RING_INNER_PX: f64 = 14.0;

/// Builds all wire/node/indicator vertices for a single frame.
///
/// Returns a `Vec<WireVertex>` in clip space, ready for upload to a
/// `TriangleList` vertex buffer.
pub fn build_vertices(
    camera: &Camera,
    circuit: &Circuit,
    preview_wire: Option<((f64, f64), (f64, f64), sim_core::CrossSection)>,
    selected_wire: Option<(WireId, (f64, f64))>,
    hover_indicator: Option<(f64, f64)>,
    snap_indicator: Option<(f64, f64)>,
    sim_active: bool,
    transistor_channel_preview: Option<((f64, f64), (f64, f64), sim_core::CrossSection)>,
    transistor_pending_channel: Option<((f64, f64), (f64, f64), sim_core::CrossSection)>,
    transistor_gate_preview: Option<((f64, f64), (f64, f64))>,
    toggle_nodes: &HashSet<NodeId>,
) -> Vec<WireVertex> {
    let (sx, sy, ox, oy) = camera.world_to_clip_transform();
    let mut vertices: Vec<WireVertex> = Vec::new();

    // Compute voltage range for color mapping (skip NaN/infinite values)
    let (v_min, v_max) = if sim_active {
        let mut mn = f64::MAX;
        let mut mx = f64::MIN;
        for node_id in circuit.node_ids() {
            let v = circuit.voltage(node_id);
            if v.is_finite() {
                mn = mn.min(v);
                mx = mx.max(v);
            }
        }
        if mn > mx {
            (0.0, 0.0)
        } else {
            (mn, mx)
        }
    } else {
        (0.0, 0.0)
    };

    // Selection highlight — draw wider outline behind the selected wire
    if let Some((sel_id, _)) = selected_wire {
        for (wire_id, node_a_id, node_b_id, cs) in circuit.wire_endpoints() {
            if wire_id != sel_id {
                continue;
            }
            let pos_a = circuit.node(node_a_id).position();
            let pos_b = circuit.node(node_b_id).position();
            let a = (pos_a.x.meters(), pos_a.y.meters());
            let b = (pos_b.x.meters(), pos_b.y.meters());
            let hw =
                compute_half_width(&cs, camera.zoom) * SELECTION_WIDTH_FACTOR;

            for pos in build_wire_quad(a, b, hw) {
                let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: SELECTED_COLOR,
                });
            }
        }
    }

    // Committed wires — 6 vertices per wire (quad as 2 triangles)
    for (_wire_id, node_a_id, node_b_id, cs) in circuit.wire_endpoints() {
        let pos_a = circuit.node(node_a_id).position();
        let pos_b = circuit.node(node_b_id).position();
        let a = (pos_a.x.meters(), pos_a.y.meters());
        let b = (pos_b.x.meters(), pos_b.y.meters());
        let hw = compute_half_width(&cs, camera.zoom);

        if sim_active {
            let color_a = voltage_to_color(circuit.voltage(node_a_id), v_min, v_max);
            let color_b = voltage_to_color(circuit.voltage(node_b_id), v_min, v_max);
            let quad = build_wire_quad(a, b, hw);
            let colors = [color_a, color_a, color_b, color_b, color_a, color_b];
            for (pos, color) in quad.iter().zip(colors.iter()) {
                let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: *color,
                });
            }
        } else {
            for pos in build_wire_quad(a, b, hw) {
                let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: COMMITTED_COLOR,
                });
            }
        }
    }

    // Distributed wires — rendered as multi-segment quads with voltage sampling
    for (idx, node_a_id, node_b_id, cs) in circuit.distributed_wire_endpoints() {
        let pos_a = circuit.node(node_a_id).position();
        let pos_b = circuit.node(node_b_id).position();
        let a = (pos_a.x.meters(), pos_a.y.meters());
        let b = (pos_b.x.meters(), pos_b.y.meters());
        let hw = compute_half_width(&cs, camera.zoom);

        if sim_active {
            for seg in 0..DISTRIBUTED_WIRE_SEGMENTS {
                let s0 = seg as f64 / DISTRIBUTED_WIRE_SEGMENTS as f64;
                let s1 = (seg + 1) as f64 / DISTRIBUTED_WIRE_SEGMENTS as f64;
                let p0 = (a.0 + (b.0 - a.0) * s0, a.1 + (b.1 - a.1) * s0);
                let p1 = (a.0 + (b.0 - a.0) * s1, a.1 + (b.1 - a.1) * s1);
                let v0 = circuit.distributed_wire_voltage_at(idx, s0);
                let v1 = circuit.distributed_wire_voltage_at(idx, s1);
                let c0 = voltage_to_color(v0, v_min, v_max);
                let c1 = voltage_to_color(v1, v_min, v_max);
                let quad = build_wire_quad(p0, p1, hw);
                let colors = [c0, c0, c1, c1, c0, c1];
                for (pos, color) in quad.iter().zip(colors.iter()) {
                    let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
                    vertices.push(WireVertex {
                        position: clip,
                        color: *color,
                    });
                }
            }
        } else {
            for pos in build_wire_quad(a, b, hw) {
                let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: COMMITTED_COLOR,
                });
            }
        }
    }

    // Transistor cross-section — textbook MOSFET layout:
    //
    //              Gate contact
    //                  |
    //            [Gate conductor]       ← polysilicon/metal
    //            [ Gate  oxide  ]       ← SiO₂
    //  [N+ src]  [  Channel    ]  [N+ drn]   ← surface
    //  [      ]                    [      ]
    //  [========= P-substrate =========== ]
    //
    // "perp" (px,py) points toward the gate (up in the diagram).
    // "along" (nx,ny) points from source to drain (left→right).
    for (_wire_id, source_id, drain_id, gate_id, cs) in circuit.gated_wire_endpoints() {
        let pos_s = circuit.node(source_id).position();
        let pos_d = circuit.node(drain_id).position();
        let pos_g = circuit.node(gate_id).position();
        let s = (pos_s.x.meters(), pos_s.y.meters());
        let d = (pos_d.x.meters(), pos_d.y.meters());
        let g = (pos_g.x.meters(), pos_g.y.meters());

        let mid = ((s.0 + d.0) / 2.0, (s.1 + d.1) / 2.0);

        // Channel direction (along) and perpendicular
        let dx = d.0 - s.0;
        let dy = d.1 - s.1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-15 {
            continue;
        }
        let nx = dx / len;
        let ny = dy / len;
        let px = -ny;
        let py = nx;

        // Orient perp toward gate side
        let gate_dot = (g.0 - mid.0) * px + (g.1 - mid.1) * py;
        let (px, py) = if gate_dot < 0.0 { (-px, -py) } else { (px, py) };

        // --- Physical dimensions ---
        let channel_width = match cs {
            CrossSection::Rectangular { width, .. } => width.meters(),
            CrossSection::Circular { radius } => radius.meters() * 2.0,
        };
        let channel_hw = compute_half_width(&cs, camera.zoom);

        // Gate oxide: d = ε₀εᵣ × A / C
        let channel_area = channel_width * len;
        let oxide_thickness = (SILICON_DIOXIDE_PERMITTIVITY * channel_area / GATE_OXIDE_CAPACITANCE)
            .max(5e-9);

        let gate_thickness = GATE_CONDUCTOR_THICKNESS;

        // The channel surface is at the base position (center of the wire quad).
        // "above" = toward gate (perp direction), "below" = into substrate (-perp).
        // Channel surface line is at offset 0 in the perp direction from the
        // wire centerline. The channel has half-width = channel_width/2 in perp.

        // --- 1. P-type substrate ---
        // Extends from channel surface (perp = -channel_width/2) down by SUBSTRATE_DEPTH,
        // and from source-overhang to drain+overhang along the channel.
        {
            let sub_top = -channel_width / 2.0; // bottom edge of channel
            let sub_bot = sub_top - SUBSTRATE_DEPTH;
            let sub_start = -SUBSTRATE_OVERHANG; // along channel, relative to source
            let sub_end = len + SUBSTRATE_OVERHANG;

            let p0 = (
                s.0 + nx * sub_start + px * sub_top,
                s.1 + ny * sub_start + py * sub_top,
            );
            let p1 = (
                s.0 + nx * sub_start + px * sub_bot,
                s.1 + ny * sub_start + py * sub_bot,
            );
            let p2 = (
                s.0 + nx * sub_end + px * sub_top,
                s.1 + ny * sub_end + py * sub_top,
            );
            let p3 = (
                s.0 + nx * sub_end + px * sub_bot,
                s.1 + ny * sub_end + py * sub_bot,
            );
            build_rect(p0, p1, p2, p3, sx, sy, ox, oy, SUBSTRATE_COLOR, &mut vertices);
        }

        // --- 2. N+ source diffusion region ---
        // From source end, extending DIFFUSION_LENGTH into the channel,
        // going from channel surface down JUNCTION_DEPTH into substrate.
        {
            let diff_top = -channel_width / 2.0;
            let diff_bot = diff_top - JUNCTION_DEPTH;
            // Along channel: from -overhang to +diffusion_length
            let diff_start = -SUBSTRATE_OVERHANG;
            let diff_end = DIFFUSION_LENGTH;

            let p0 = (
                s.0 + nx * diff_start + px * diff_top,
                s.1 + ny * diff_start + py * diff_top,
            );
            let p1 = (
                s.0 + nx * diff_start + px * diff_bot,
                s.1 + ny * diff_start + py * diff_bot,
            );
            let p2 = (
                s.0 + nx * diff_end + px * diff_top,
                s.1 + ny * diff_end + py * diff_top,
            );
            let p3 = (
                s.0 + nx * diff_end + px * diff_bot,
                s.1 + ny * diff_end + py * diff_bot,
            );
            let color = if sim_active {
                voltage_to_color(circuit.voltage(source_id), v_min, v_max)
            } else {
                DIFFUSION_COLOR
            };
            build_rect(p0, p1, p2, p3, sx, sy, ox, oy, color, &mut vertices);
        }

        // --- 3. N+ drain diffusion region ---
        {
            let diff_top = -channel_width / 2.0;
            let diff_bot = diff_top - JUNCTION_DEPTH;
            let diff_start = len - DIFFUSION_LENGTH;
            let diff_end = len + SUBSTRATE_OVERHANG;

            let p0 = (
                s.0 + nx * diff_start + px * diff_top,
                s.1 + ny * diff_start + py * diff_top,
            );
            let p1 = (
                s.0 + nx * diff_start + px * diff_bot,
                s.1 + ny * diff_start + py * diff_bot,
            );
            let p2 = (
                s.0 + nx * diff_end + px * diff_top,
                s.1 + ny * diff_end + py * diff_top,
            );
            let p3 = (
                s.0 + nx * diff_end + px * diff_bot,
                s.1 + ny * diff_end + py * diff_bot,
            );
            let color = if sim_active {
                voltage_to_color(circuit.voltage(drain_id), v_min, v_max)
            } else {
                DIFFUSION_COLOR
            };
            build_rect(p0, p1, p2, p3, sx, sy, ox, oy, color, &mut vertices);
        }

        // --- 4. Channel (green, between source and drain at surface) ---
        {
            let channel_color = if sim_active {
                let vs = circuit.voltage(source_id);
                let vd = circuit.voltage(drain_id);
                voltage_to_color((vs + vd) / 2.0, v_min, v_max)
            } else {
                TRANSISTOR_CHANNEL_COLOR
            };
            for pos in build_wire_quad(s, d, channel_hw) {
                let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: channel_color,
                });
            }
        }

        // --- 5. Gate oxide (SiO₂) on top of channel ---
        {
            let oxide_bot = channel_width / 2.0;
            let oxide_top = oxide_bot + oxide_thickness;

            let p0 = (s.0 + px * oxide_bot, s.1 + py * oxide_bot);
            let p1 = (s.0 + px * oxide_top, s.1 + py * oxide_top);
            let p2 = (d.0 + px * oxide_bot, d.1 + py * oxide_bot);
            let p3 = (d.0 + px * oxide_top, d.1 + py * oxide_top);
            build_rect(p0, p1, p2, p3, sx, sy, ox, oy, GATE_OXIDE_COLOR, &mut vertices);
        }

        // --- 6. Gate conductor on top of oxide ---
        {
            let gate_bot = channel_width / 2.0 + oxide_thickness;
            let gate_top = gate_bot + gate_thickness;

            let gate_s = (s.0 + px * gate_bot, s.1 + py * gate_bot);
            let gate_s_top = (s.0 + px * gate_top, s.1 + py * gate_top);
            let gate_d = (d.0 + px * gate_bot, d.1 + py * gate_bot);
            let gate_d_top = (d.0 + px * gate_top, d.1 + py * gate_top);

            let gate_color = if sim_active {
                voltage_to_color(circuit.voltage(gate_id), v_min, v_max)
            } else {
                GATE_BAR_COLOR
            };
            build_rect(gate_s, gate_s_top, gate_d, gate_d_top, sx, sy, ox, oy, gate_color, &mut vertices);

            // Lead wire: from gate conductor midpoint to gate node
            let gate_mid = (
                (gate_s.0 + gate_s_top.0 + gate_d.0 + gate_d_top.0) / 4.0,
                (gate_s.1 + gate_s_top.1 + gate_d.1 + gate_d_top.1) / 4.0,
            );
            let lead_hw = (gate_thickness / 2.0).max(MIN_WIRE_THICKNESS_PX / (2.0 * camera.zoom) * 0.5);
            for pos in build_wire_quad(gate_mid, g, lead_hw) {
                let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: GATE_LEAD_COLOR,
                });
            }
        }
    }

    // Node circles — rendered on top of wires
    for node_id in circuit.node_ids() {
        let node = circuit.node(node_id);
        let pos = node.position();
        let center = (pos.x.meters(), pos.y.meters());

        // Toggle nodes get a special rendering
        if toggle_nodes.contains(&node_id) {
            let voltage = node.voltage();
            let color = if voltage > 0.5 { TOGGLE_ON_COLOR } else { TOGGLE_OFF_COLOR };
            let fill_r = TOGGLE_RADIUS_PX / camera.zoom;
            let ring_outer = TOGGLE_RING_OUTER_PX / camera.zoom;
            let ring_inner = TOGGLE_RING_INNER_PX / camera.zoom;

            // Filled circle
            for tri in build_circle_triangles(center, fill_r, CIRCLE_SEGMENTS) {
                for pt in tri {
                    let clip = world_to_clip(pt.0, pt.1, sx, sy, ox, oy);
                    vertices.push(WireVertex {
                        position: clip,
                        color,
                    });
                }
            }
            // Outer ring
            for tri in build_ring_triangles(center, ring_inner, ring_outer, CIRCLE_SEGMENTS) {
                for pt in tri {
                    let clip = world_to_clip(pt.0, pt.1, sx, sy, ox, oy);
                    vertices.push(WireVertex {
                        position: clip,
                        color,
                    });
                }
            }
            continue;
        }

        // Determine color and radius based on node type
        let (color, radius) = match node {
            Node::Fixed { voltage, .. } => {
                let c = if sim_active {
                    voltage_to_color(*voltage, v_min, v_max)
                } else if *voltage == 0.0 {
                    GROUND_NODE_COLOR
                } else {
                    VOLTAGE_NODE_COLOR
                };
                let min_r = FIXED_NODE_MIN_RADIUS_PX / camera.zoom;
                let wire_r = compute_node_radius(circuit, node_id, camera.zoom);
                (c, wire_r.max(min_r))
            }
            Node::Floating { .. } => {
                let c = if sim_active {
                    voltage_to_color(circuit.voltage(node_id), v_min, v_max)
                } else {
                    NODE_COLOR
                };
                (c, compute_node_radius(circuit, node_id, camera.zoom))
            }
        };

        if radius <= 0.0 {
            continue;
        }

        for tri in build_circle_triangles(center, radius, CIRCLE_SEGMENTS) {
            for pt in tri {
                let clip = world_to_clip(pt.0, pt.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color,
                });
            }
        }
    }

    // Selection indicator dot on the wire
    if let Some((_, hit_point)) = selected_wire {
        let dot_radius = MIN_NODE_RADIUS_PX * 1.5 / camera.zoom;
        for tri in build_circle_triangles(hit_point, dot_radius, CIRCLE_SEGMENTS) {
            for pt in tri {
                let clip = world_to_clip(pt.0, pt.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: SELECTION_DOT_COLOR,
                });
            }
        }
    }

    // Preview wire — use the drawing's cross-section for thickness
    if let Some((start, end, cs)) = preview_wire {
        let hw = compute_half_width(&cs, camera.zoom);
        for pos in build_wire_quad(start, end, hw) {
            let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
            vertices.push(WireVertex {
                position: clip,
                color: PREVIEW_COLOR,
            });
        }
    }

    // Snap indicator dot (while drawing)
    if let Some(snap_pos) = snap_indicator {
        let radius = SNAP_INDICATOR_RADIUS_PX / camera.zoom;
        for tri in build_circle_triangles(snap_pos, radius, CIRCLE_SEGMENTS) {
            for pt in tri {
                let clip = world_to_clip(pt.0, pt.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: SNAP_INDICATOR_COLOR,
                });
            }
        }
    }

    // Hover indicator ring
    if let Some(hover_pos) = hover_indicator {
        let outer_r = HOVER_RING_OUTER_PX / camera.zoom;
        let inner_r = HOVER_RING_INNER_PX / camera.zoom;
        for tri in build_ring_triangles(hover_pos, inner_r, outer_r, CIRCLE_SEGMENTS) {
            for pt in tri {
                let clip = world_to_clip(pt.0, pt.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: HOVER_RING_COLOR,
                });
            }
        }
    }

    // Transistor channel preview (source → cursor, while placing drain)
    if let Some((start, end, cs)) = transistor_channel_preview {
        let hw = compute_half_width(&cs, camera.zoom);
        for pos in build_wire_quad(start, end, hw) {
            let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
            vertices.push(WireVertex {
                position: clip,
                color: TRANSISTOR_PREVIEW_COLOR,
            });
        }
    }

    // Transistor pending channel (source → drain, while placing gate)
    if let Some((start, end, cs)) = transistor_pending_channel {
        let hw = compute_half_width(&cs, camera.zoom);
        for pos in build_wire_quad(start, end, hw) {
            let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
            vertices.push(WireVertex {
                position: clip,
                color: TRANSISTOR_CHANNEL_COLOR,
            });
        }
    }

    // Gate indicator line (channel midpoint → cursor) + dot at cursor
    if let Some((mid, cursor)) = transistor_gate_preview {
        let gate_hw = 1.0 / camera.zoom; // thin line, 1 logical pixel
        for pos in build_wire_quad(mid, cursor, gate_hw) {
            let clip = world_to_clip(pos.0, pos.1, sx, sy, ox, oy);
            vertices.push(WireVertex {
                position: clip,
                color: GATE_INDICATOR_COLOR,
            });
        }
        // Dot at cursor end
        let dot_radius = GATE_DOT_RADIUS_PX / camera.zoom;
        for tri in build_circle_triangles(cursor, dot_radius, CIRCLE_SEGMENTS) {
            for pt in tri {
                let clip = world_to_clip(pt.0, pt.1, sx, sy, ox, oy);
                vertices.push(WireVertex {
                    position: clip,
                    color: GATE_INDICATOR_COLOR,
                });
            }
        }
    }

    vertices
}

/// Converts a world-space point (meters) to clip-space using pre-computed
/// camera transform parameters.
pub fn world_to_clip(wx: f64, wy: f64, sx: f64, sy: f64, ox: f64, oy: f64) -> [f32; 2] {
    [(wx * sx + ox) as f32, (wy * sy + oy) as f32]
}

/// Builds a quad (two triangles, 6 vertices) for a wire segment.
///
/// Returns the 6 world-space corner positions. If the wire has zero length,
/// returns an empty vec (nothing to render).
///
/// # Arguments
/// * `a` - start endpoint in world meters
/// * `b` - end endpoint in world meters
/// * `half_width` - half the desired wire thickness in world meters
pub fn build_wire_quad(a: (f64, f64), b: (f64, f64), half_width: f64) -> Vec<(f64, f64)> {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = (dx * dx + dy * dy).sqrt();

    if len < 1e-15 {
        return Vec::new();
    }

    let nx = dx / len;
    let ny = dy / len;
    // Perpendicular direction
    let px = -ny * half_width;
    let py = nx * half_width;

    let p0 = (a.0 + px, a.1 + py);
    let p1 = (a.0 - px, a.1 - py);
    let p2 = (b.0 + px, b.1 + py);
    let p3 = (b.0 - px, b.1 - py);

    // Two triangles: [p0, p1, p2] and [p2, p1, p3]
    vec![p0, p1, p2, p2, p1, p3]
}

/// Computes the half-width for a wire in world meters.
///
/// For rectangular cross-sections, uses the actual width. For circular,
/// uses the diameter. Ensures the wire is always at least
/// `MIN_WIRE_THICKNESS_PX` logical pixels wide.
pub fn compute_half_width(cs: &CrossSection, zoom: f64) -> f64 {
    let physical_hw = match cs {
        CrossSection::Rectangular { width, .. } => width.meters() / 2.0,
        CrossSection::Circular { radius } => radius.meters(),
    };
    let area_m2 = cs.area().square_meters();
    let base_min_hw = MIN_WIRE_THICKNESS_PX / (2.0 * zoom);
    let relative_scale = (area_m2 / REFERENCE_AREA_M2).sqrt().clamp(0.5, 10.0);
    let scaled_min_hw = base_min_hw * relative_scale;
    physical_hw.max(scaled_min_hw)
}

/// Computes the radius of a node circle in world meters.
pub fn compute_node_radius(circuit: &Circuit, node_id: NodeId, zoom: f64) -> f64 {
    let mut max_area = 0.0_f64;
    for (_, na, nb, cs) in circuit.wire_endpoints() {
        if na == node_id || nb == node_id {
            max_area = max_area.max(cs.area().square_meters());
        }
    }

    if max_area == 0.0 {
        return 0.0;
    }

    let physical_radius = max_area.sqrt() / 2.0 * 1.5;
    let min_radius = MIN_NODE_RADIUS_PX / zoom;
    physical_radius.max(min_radius)
}

/// Builds a filled rectangle from 4 corners as 2 triangles (6 vertices).
///
/// Winding: [p0, p1, p2] and [p2, p1, p3]. Caller must ensure the points
/// form a valid quad (p0–p2 is one edge, p1–p3 is the opposite).
fn build_rect(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    sx: f64, sy: f64, ox: f64, oy: f64,
    color: [f32; 4],
    vertices: &mut Vec<WireVertex>,
) {
    for pt in [p0, p1, p2, p2, p1, p3] {
        let clip = world_to_clip(pt.0, pt.1, sx, sy, ox, oy);
        vertices.push(WireVertex { position: clip, color });
    }
}

/// Builds a filled circle as triangle-fan triangles.
pub fn build_circle_triangles(
    center: (f64, f64),
    radius: f64,
    num_segments: usize,
) -> Vec<[(f64, f64); 3]> {
    let mut triangles = Vec::with_capacity(num_segments);
    for i in 0..num_segments {
        let theta0 = 2.0 * std::f64::consts::PI * i as f64 / num_segments as f64;
        let theta1 = 2.0 * std::f64::consts::PI * (i + 1) as f64 / num_segments as f64;
        triangles.push([
            center,
            (
                center.0 + radius * theta0.cos(),
                center.1 + radius * theta0.sin(),
            ),
            (
                center.0 + radius * theta1.cos(),
                center.1 + radius * theta1.sin(),
            ),
        ]);
    }
    triangles
}

/// Maps a voltage to a color using a white→red ramp.
pub fn voltage_to_color(voltage: f64, v_min: f64, v_max: f64) -> [f32; 4] {
    if !voltage.is_finite() || (v_max - v_min).abs() < 1e-15 {
        return COMMITTED_COLOR;
    }

    let t = ((voltage - v_min) / (v_max - v_min)).clamp(0.0, 1.0) as f32;

    // Lerp from white (1,1,1) @ 10% alpha  →  red (1,0,0) @ 90% alpha
    let r = 1.0;
    let g = 1.0 - t;
    let b = 1.0 - t;
    let a = 0.1 + t * 0.8;

    [r, g, b, a]
}

/// Builds an annulus (ring) as triangle-list triangles.
pub fn build_ring_triangles(
    center: (f64, f64),
    inner_radius: f64,
    outer_radius: f64,
    num_segments: usize,
) -> Vec<[(f64, f64); 3]> {
    let mut triangles = Vec::with_capacity(2 * num_segments);
    for i in 0..num_segments {
        let theta0 = 2.0 * std::f64::consts::PI * i as f64 / num_segments as f64;
        let theta1 = 2.0 * std::f64::consts::PI * (i + 1) as f64 / num_segments as f64;
        let (c0, s0) = (theta0.cos(), theta0.sin());
        let (c1, s1) = (theta1.cos(), theta1.sin());

        let inner0 = (center.0 + inner_radius * c0, center.1 + inner_radius * s0);
        let outer0 = (center.0 + outer_radius * c0, center.1 + outer_radius * s0);
        let inner1 = (center.0 + inner_radius * c1, center.1 + inner_radius * s1);
        let outer1 = (center.0 + outer_radius * c1, center.1 + outer_radius * s1);

        triangles.push([inner0, outer0, inner1]);
        triangles.push([inner1, outer0, outer1]);
    }
    triangles
}

/// Returns the `WireVertex` buffer layout description, suitable for
/// creating a `wgpu::VertexBufferLayout`.
pub const VERTEX_SIZE: u64 = std::mem::size_of::<WireVertex>() as u64;

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-12;

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < EPSILON
    }

    fn approx_eq_pt(a: (f64, f64), b: (f64, f64)) -> bool {
        approx_eq(a.0, b.0) && approx_eq(a.1, b.1)
    }

    // --- build_wire_quad ---

    #[test]
    fn quad_horizontal_wire() {
        let verts = build_wire_quad((0.0, 0.0), (4.0, 0.0), 1.0);
        assert_eq!(verts.len(), 6);
        assert!(approx_eq_pt(verts[0], (0.0, 1.0)), "p0: {:?}", verts[0]);
        assert!(approx_eq_pt(verts[1], (0.0, -1.0)), "p1: {:?}", verts[1]);
        assert!(approx_eq_pt(verts[2], (4.0, 1.0)), "p2: {:?}", verts[2]);
        assert!(approx_eq_pt(verts[3], (4.0, 1.0)), "p2: {:?}", verts[3]);
        assert!(approx_eq_pt(verts[4], (0.0, -1.0)), "p1: {:?}", verts[4]);
        assert!(approx_eq_pt(verts[5], (4.0, -1.0)), "p3: {:?}", verts[5]);
    }

    #[test]
    fn quad_vertical_wire() {
        let verts = build_wire_quad((0.0, 0.0), (0.0, 3.0), 0.5);
        assert_eq!(verts.len(), 6);
        assert!(approx_eq_pt(verts[0], (-0.5, 0.0)), "p0: {:?}", verts[0]);
        assert!(approx_eq_pt(verts[1], (0.5, 0.0)), "p1: {:?}", verts[1]);
        assert!(approx_eq_pt(verts[2], (-0.5, 3.0)), "p2: {:?}", verts[2]);
    }

    #[test]
    fn quad_diagonal_wire() {
        let verts = build_wire_quad((0.0, 0.0), (1.0, 1.0), 0.5);
        assert_eq!(verts.len(), 6);
        let s = 0.5 / std::f64::consts::SQRT_2;
        assert!(approx_eq_pt(verts[0], (-s, s)), "p0: {:?}", verts[0]);
        assert!(approx_eq_pt(verts[1], (s, -s)), "p1: {:?}", verts[1]);
    }

    #[test]
    fn quad_zero_length_returns_empty() {
        let verts = build_wire_quad((3.0, 4.0), (3.0, 4.0), 1.0);
        assert!(verts.is_empty());
    }

    // --- build_circle_triangles ---

    #[test]
    fn circle_correct_triangle_count() {
        let tris = build_circle_triangles((0.0, 0.0), 1.0, 8);
        assert_eq!(tris.len(), 8);
    }

    #[test]
    fn circle_all_triangles_share_center() {
        let center = (3.0, 4.0);
        let tris = build_circle_triangles(center, 1.0, 6);
        for tri in &tris {
            assert!(
                approx_eq_pt(tri[0], center),
                "first vertex should be center"
            );
        }
    }

    // --- build_ring_triangles ---

    #[test]
    fn ring_correct_triangle_count() {
        let tris = build_ring_triangles((0.0, 0.0), 0.5, 1.0, 8);
        assert_eq!(tris.len(), 16); // 2 × 8 segments
    }

    #[test]
    fn ring_no_vertex_at_center() {
        let center = (3.0, 4.0);
        let tris = build_ring_triangles(center, 0.5, 1.0, 6);
        for tri in &tris {
            for pt in tri {
                assert!(
                    !approx_eq_pt(*pt, center),
                    "ring vertex should not be at center"
                );
            }
        }
    }

    // --- compute_node_radius ---

    use sim_core::{Circuit, CrossSection, Length, Material, Node, Position};

    fn pos(x: f64, y: f64) -> Position {
        Position::new(Length::m(x), Length::m(y))
    }

    fn cs_um2(um2: f64) -> CrossSection {
        let side = Length::m((um2 * 1e-12).sqrt());
        CrossSection::rectangular(side, side)
    }

    #[test]
    fn node_radius_single_wire() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
        let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
        let cs = cs_um2(100.0);
        circuit.add_wire(a, b, Material::copper(), cs);
        let radius = compute_node_radius(&circuit, a, 1e10);
        let expected = cs.area().square_meters().sqrt() / 2.0 * 1.5;
        assert!(
            approx_eq(radius, expected),
            "radius={radius}, expected={expected}"
        );
    }

    #[test]
    fn node_radius_two_wires_uses_max() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
        let b = circuit.add_node(Node::floating(pos(1.0, 0.0)));
        let c = circuit.add_node(Node::floating(pos(0.0, 1.0)));
        let small = cs_um2(1.0);
        let big = cs_um2(100.0);
        circuit.add_wire(a, b, Material::copper(), small);
        circuit.add_wire(a, c, Material::copper(), big);
        let radius = compute_node_radius(&circuit, a, 1e10);
        let expected = big.area().square_meters().sqrt() / 2.0 * 1.5;
        assert!(
            approx_eq(radius, expected),
            "radius={radius}, expected={expected}"
        );
    }

    #[test]
    fn node_radius_no_wires_returns_zero() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
        let radius = compute_node_radius(&circuit, a, 100.0);
        assert!(approx_eq(radius, 0.0), "radius={radius}, expected 0.0");
    }

    // --- compute_half_width ---

    #[test]
    fn half_width_min_pixel_wins_when_zoomed_out() {
        // 1μm × 1μm rectangular cross-section at low zoom
        let cs = cs_um2(1.0);
        let hw = compute_half_width(&cs, 100.0);
        // physical_hw = 1e-6 / 2 = 5e-7, min_hw should dominate
        assert!(hw > 5e-7, "hw = {hw}, should be larger than physical");
    }

    #[test]
    fn half_width_physical_wins_when_zoomed_in() {
        // Large cross-section at high zoom
        let cs = CrossSection::rectangular(Length::m(1.0), Length::m(1.0));
        let hw = compute_half_width(&cs, 1e6);
        assert!(approx_eq(hw, 0.5), "hw = {hw}");
    }

    #[test]
    fn half_width_rectangular_uses_width() {
        // 2m wide, 0.1m tall — half-width should be 1.0, not sqrt(area)/2
        let cs = CrossSection::rectangular(Length::m(2.0), Length::m(0.1));
        let hw = compute_half_width(&cs, 1e6);
        assert!(approx_eq(hw, 1.0), "hw = {hw}, expected 1.0 (width/2)");
    }

    // --- voltage_to_color ---

    fn approx_eq_color(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn voltage_to_color_min_is_white_10pct() {
        let c = voltage_to_color(0.0, 0.0, 1.0);
        assert!(approx_eq_color(c, [1.0, 1.0, 1.0, 0.1]), "got {c:?}");
    }

    #[test]
    fn voltage_to_color_max_is_red() {
        let c = voltage_to_color(1.0, 0.0, 1.0);
        assert!(approx_eq_color(c, [1.0, 0.0, 0.0, 0.9]), "got {c:?}");
    }

    #[test]
    fn voltage_to_color_mid_is_half_red() {
        let c = voltage_to_color(0.5, 0.0, 1.0);
        assert!(approx_eq_color(c, [1.0, 0.5, 0.5, 0.5]), "got {c:?}");
    }

    #[test]
    fn voltage_to_color_equal_range_falls_back_to_committed() {
        let c = voltage_to_color(5.0, 5.0, 5.0);
        assert!(approx_eq_color(c, COMMITTED_COLOR), "got {c:?}");
    }

    #[test]
    fn voltage_to_color_clamps_below_min() {
        let c = voltage_to_color(-1.0, 0.0, 1.0);
        assert!(approx_eq_color(c, [1.0, 1.0, 1.0, 0.1]), "got {c:?}");
    }

    #[test]
    fn voltage_to_color_clamps_above_max() {
        let c = voltage_to_color(2.0, 0.0, 1.0);
        assert!(approx_eq_color(c, [1.0, 0.0, 0.0, 0.9]), "got {c:?}");
    }
}
