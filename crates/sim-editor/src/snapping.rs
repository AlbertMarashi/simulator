//! Snapping utilities for wire drawing — angle snapping and node proximity snapping.

use sim_core::{Circuit, NodeId, WireId};

/// Snaps a cursor position to the nearest 45° direction from the start point.
///
/// Given a start point and a free cursor position, computes the endpoint
/// along the nearest 45°-multiple direction (0°, 45°, 90°, 135°, 180°,
/// 225°, 270°, 315°) whose length equals the projection of the cursor
/// offset onto that direction.
///
/// Returns the start point unchanged if the cursor is effectively on top of it.
///
/// # Arguments
/// * `start` - the fixed start point (world coordinates)
/// * `cursor` - the free cursor position (world coordinates)
///
/// # Examples
/// ```
/// use sim_editor::snapping::snap_to_angle;
///
/// let snapped = snap_to_angle((0.0, 0.0), (3.0, 0.1));
/// assert!((snapped.0 - 3.0).abs() < 1e-9); // snaps to pure right
/// assert!((snapped.1 - 0.0).abs() < 1e-9);
/// ```
pub fn snap_to_angle(start: (f64, f64), cursor: (f64, f64)) -> (f64, f64) {
    let dx = cursor.0 - start.0;
    let dy = cursor.1 - start.1;

    if dx.abs() < 1e-15 && dy.abs() < 1e-15 {
        return start;
    }

    let angle = dy.atan2(dx);
    let step = std::f64::consts::FRAC_PI_4;
    let snapped_angle = (angle / step).round() * step;

    let dir = (snapped_angle.cos(), snapped_angle.sin());
    let projection = (dx * dir.0 + dy * dir.1).max(0.0);

    (start.0 + dir.0 * projection, start.1 + dir.1 * projection)
}

/// Finds the nearest existing circuit node to a world-space point.
///
/// Iterates all nodes and returns the closest one within `threshold` meters.
/// Returns `None` if the circuit is empty or no node is within range.
///
/// # Arguments
/// * `circuit` - the circuit to search
/// * `click_world` - the click position in world meters
/// * `threshold` - maximum snap distance in world meters
///
/// # Examples
/// ```
/// use sim_editor::snapping::find_nearest_node;
/// use sim_core::Circuit;
///
/// let circuit = Circuit::new();
/// assert!(find_nearest_node(&circuit, (0.0, 0.0), 1.0).is_none());
/// ```
pub fn find_nearest_node(
    circuit: &Circuit,
    click_world: (f64, f64),
    threshold: f64,
) -> Option<(NodeId, (f64, f64))> {
    let mut best: Option<(NodeId, (f64, f64), f64)> = None;

    for id in circuit.node_ids() {
        let pos = circuit.node(id).position();
        let nx = pos.x.meters();
        let ny = pos.y.meters();
        let dx = click_world.0 - nx;
        let dy = click_world.1 - ny;
        let dist = (dx * dx + dy * dy).sqrt();

        let dominated = best.as_ref().is_some_and(|(_, _, d)| dist >= *d);
        if !dominated {
            best = Some((id, (nx, ny), dist));
        }
    }

    best.filter(|(_, _, d)| *d <= threshold)
        .map(|(id, pos, _)| (id, pos))
}

/// Projects a point onto a line segment, returning the closest point and
/// the parameter `t ∈ [0, 1]` along the segment.
///
/// # Arguments
/// * `p` - the point to project
/// * `a` - segment start
/// * `b` - segment end
///
/// # Returns
/// `(closest_x, closest_y, t)` where `t = 0` means closest to `a`,
/// `t = 1` means closest to `b`.
pub fn project_point_onto_segment(
    p: (f64, f64),
    a: (f64, f64),
    b: (f64, f64),
) -> (f64, f64, f64) {
    let ab = (b.0 - a.0, b.1 - a.1);
    let ap = (p.0 - a.0, p.1 - a.1);
    let dot_ab_ab = ab.0 * ab.0 + ab.1 * ab.1;

    if dot_ab_ab < 1e-30 {
        return (a.0, a.1, 0.0);
    }

    let dot_ap_ab = ap.0 * ab.0 + ap.1 * ab.1;
    let t = (dot_ap_ab / dot_ab_ab).clamp(0.0, 1.0);
    let closest = (a.0 + t * ab.0, a.1 + t * ab.1);
    (closest.0, closest.1, t)
}

/// Minimum `t` value to consider a point as "on the wire body" rather than
/// near an endpoint (where node snap takes precedence).
const WIRE_BODY_T_MIN: f64 = 0.05;

/// Maximum `t` value for wire body detection — symmetric with `WIRE_BODY_T_MIN`.
const WIRE_BODY_T_MAX: f64 = 0.95;

/// Finds the nearest wire body to a world-space point.
///
/// Iterates all wires and returns the closest one whose nearest point is
/// within `threshold` meters and not too close to either endpoint (t ∈
/// [0.05, 0.95]). Points near endpoints are handled by node snapping
/// instead.
///
/// # Returns
/// `Some((wire_id, closest_point))` if a wire body is within threshold,
/// `None` otherwise.
pub fn find_nearest_wire(
    circuit: &Circuit,
    click_world: (f64, f64),
    threshold: f64,
) -> Option<(WireId, (f64, f64))> {
    let mut best: Option<(WireId, (f64, f64), f64)> = None;

    for (wire_id, node_a, node_b, _area) in circuit.wire_endpoints() {
        let pos_a = circuit.node(node_a).position();
        let pos_b = circuit.node(node_b).position();
        let a = (pos_a.x.meters(), pos_a.y.meters());
        let b = (pos_b.x.meters(), pos_b.y.meters());

        let (cx, cy, t) = project_point_onto_segment(click_world, a, b);

        if t < WIRE_BODY_T_MIN || t > WIRE_BODY_T_MAX {
            continue;
        }

        let dx = click_world.0 - cx;
        let dy = click_world.1 - cy;
        let dist = (dx * dx + dy * dy).sqrt();

        let dominated = best.as_ref().is_some_and(|(_, _, d)| dist >= *d);
        if !dominated {
            best = Some((wire_id, (cx, cy), dist));
        }
    }

    best.filter(|(_, _, d)| *d <= threshold)
        .map(|(id, pos, _)| (id, pos))
}

/// The result of resolving a click in world space — identifies what the
/// user clicked on, with nodes taking priority over wire bodies.
#[derive(Debug, PartialEq)]
pub enum ClickTarget {
    /// Clicked on or near an existing node.
    Node(NodeId, (f64, f64)),
    /// Clicked on the body of a wire (not near its endpoints).
    WireBody(WireId, (f64, f64)),
    /// Clicked on empty space.
    Empty((f64, f64)),
}

/// Resolves a click position to its target: node, wire body, or empty space.
///
/// Nodes have priority — if the click is near both a node and a wire body,
/// the node wins.
pub fn resolve_click_target(
    circuit: &Circuit,
    world_pos: (f64, f64),
    threshold: f64,
) -> ClickTarget {
    if let Some((node_id, pos)) = find_nearest_node(circuit, world_pos, threshold) {
        return ClickTarget::Node(node_id, pos);
    }

    if let Some((wire_id, pos)) = find_nearest_wire(circuit, world_pos, threshold) {
        return ClickTarget::WireBody(wire_id, pos);
    }

    ClickTarget::Empty(world_pos)
}

/// 2D cross product: `a.x * b.y - a.y * b.x`.
fn cross2d(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

/// Computes the intersection of a ray with a line segment.
///
/// Returns `Some((intersection_point, t_ray))` if the ray hits the segment
/// body (excluding the region within `WIRE_BODY_T_MIN`/`WIRE_BODY_T_MAX`
/// of the endpoints). Returns `None` for parallel rays, hits behind the
/// ray origin, or hits near segment endpoints.
///
/// # Arguments
/// * `ray_origin` - start point of the ray
/// * `ray_dir` - direction of the ray (need not be normalized)
/// * `seg_a` - segment start
/// * `seg_b` - segment end
pub fn ray_segment_intersection(
    ray_origin: (f64, f64),
    ray_dir: (f64, f64),
    seg_a: (f64, f64),
    seg_b: (f64, f64),
) -> Option<((f64, f64), f64)> {
    let seg_dir = (seg_b.0 - seg_a.0, seg_b.1 - seg_a.1);
    let denom = cross2d(ray_dir, seg_dir);

    if denom.abs() < 1e-12 {
        return None; // parallel
    }

    let f = (seg_a.0 - ray_origin.0, seg_a.1 - ray_origin.1);
    let t_ray = cross2d(f, seg_dir) / denom;
    let t_seg = cross2d(f, ray_dir) / denom;

    if t_ray <= 0.0 {
        return None; // behind ray origin
    }

    if t_seg < WIRE_BODY_T_MIN || t_seg > WIRE_BODY_T_MAX {
        return None; // near endpoint
    }

    let intersection = (
        ray_origin.0 + t_ray * ray_dir.0,
        ray_origin.1 + t_ray * ray_dir.1,
    );
    Some((intersection, t_ray))
}

/// Finds the nearest wire body intersected by an angle-constrained ray.
///
/// Shoots a ray from `ray_origin` in direction `ray_dir` and finds the
/// closest wire segment it hits. The intersection must also be within
/// `threshold` distance of `cursor_world` (the raw cursor position) to
/// avoid snapping to wires far from where the user is pointing.
///
/// # Returns
/// `Some((wire_id, intersection_point))` if a wire is hit, `None` otherwise.
pub fn find_wire_along_ray(
    circuit: &Circuit,
    ray_origin: (f64, f64),
    ray_dir: (f64, f64),
    cursor_world: (f64, f64),
    threshold: f64,
) -> Option<(WireId, (f64, f64))> {
    let mut best: Option<(WireId, (f64, f64), f64)> = None;

    for (wire_id, node_a, node_b, _) in circuit.wire_endpoints() {
        let pos_a = circuit.node(node_a).position();
        let pos_b = circuit.node(node_b).position();
        let a = (pos_a.x.meters(), pos_a.y.meters());
        let b = (pos_b.x.meters(), pos_b.y.meters());

        if let Some((hit, t_ray)) = ray_segment_intersection(ray_origin, ray_dir, a, b) {
            // Check that intersection is close to where the cursor is pointing
            let dx = hit.0 - cursor_world.0;
            let dy = hit.1 - cursor_world.1;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > threshold {
                continue;
            }

            let dominated = best.as_ref().is_some_and(|(_, _, t)| t_ray >= *t);
            if !dominated {
                best = Some((wire_id, hit, t_ray));
            }
        }
    }

    best.map(|(id, pos, _)| (id, pos))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-9;

    fn approx_eq(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < EPSILON && (a.1 - b.1).abs() < EPSILON
    }

    #[test]
    fn zero_delta_returns_start() {
        let result = snap_to_angle((1.0, 2.0), (1.0, 2.0));
        assert_eq!(result, (1.0, 2.0));
    }

    #[test]
    fn snaps_to_right() {
        // Cursor slightly above pure right → snaps to 0°
        let result = snap_to_angle((0.0, 0.0), (5.0, 0.3));
        assert!(approx_eq(result, (5.0, 0.0)), "got {result:?}");
    }

    #[test]
    fn snaps_to_up() {
        // Cursor slightly right of pure up → snaps to 90°
        let result = snap_to_angle((0.0, 0.0), (0.2, 4.0));
        assert!(approx_eq(result, (0.0, 4.0)), "got {result:?}");
    }

    #[test]
    fn snaps_to_left() {
        let result = snap_to_angle((0.0, 0.0), (-3.0, 0.1));
        assert!(approx_eq(result, (-3.0, 0.0)), "got {result:?}");
    }

    #[test]
    fn snaps_to_down() {
        let result = snap_to_angle((0.0, 0.0), (0.1, -5.0));
        assert!(approx_eq(result, (0.0, -5.0)), "got {result:?}");
    }

    #[test]
    fn snaps_to_diagonal_45() {
        // Cursor at roughly 45° → snaps to 45° diagonal
        let result = snap_to_angle((0.0, 0.0), (3.0, 3.2));
        // Projection of (3.0, 3.2) onto (1/√2, 1/√2) = (3.0 + 3.2)/√2
        let proj = (3.0 + 3.2) / std::f64::consts::SQRT_2;
        let expected = (proj / std::f64::consts::SQRT_2, proj / std::f64::consts::SQRT_2);
        assert!(approx_eq(result, expected), "got {result:?}, expected {expected:?}");
    }

    #[test]
    fn snaps_to_diagonal_135() {
        let result = snap_to_angle((0.0, 0.0), (-3.0, 3.2));
        let proj = (-3.0 * (-1.0 / std::f64::consts::SQRT_2))
            + (3.2 * (1.0 / std::f64::consts::SQRT_2));
        let expected = (
            -1.0 / std::f64::consts::SQRT_2 * proj,
            1.0 / std::f64::consts::SQRT_2 * proj,
        );
        assert!(approx_eq(result, expected), "got {result:?}, expected {expected:?}");
    }

    #[test]
    fn nonzero_start_point() {
        // Start at (1, 1), cursor at (4, 1.1) → snaps right to (4, 1)
        let result = snap_to_angle((1.0, 1.0), (4.0, 1.1));
        assert!(approx_eq(result, (4.0, 1.0)), "got {result:?}");
    }

    #[test]
    fn backward_projection_clamped_to_zero() {
        let result = snap_to_angle((0.0, 0.0), (1e-16, 0.0));
        // Tiny delta → returns start
        assert_eq!(result, (0.0, 0.0));
    }

    // --- project_point_onto_segment tests ---

    #[test]
    fn project_midpoint_of_horizontal_segment() {
        let (cx, cy, t) = project_point_onto_segment((2.0, 1.0), (0.0, 0.0), (4.0, 0.0));
        assert!((cx - 2.0).abs() < EPSILON);
        assert!((cy - 0.0).abs() < EPSILON);
        assert!((t - 0.5).abs() < EPSILON);
    }

    #[test]
    fn project_clamps_to_start() {
        let (cx, cy, t) = project_point_onto_segment((-1.0, 0.0), (0.0, 0.0), (4.0, 0.0));
        assert!((cx - 0.0).abs() < EPSILON);
        assert!((cy - 0.0).abs() < EPSILON);
        assert!((t - 0.0).abs() < EPSILON);
    }

    #[test]
    fn project_clamps_to_end() {
        let (cx, cy, t) = project_point_onto_segment((10.0, 0.0), (0.0, 0.0), (4.0, 0.0));
        assert!((cx - 4.0).abs() < EPSILON);
        assert!((cy - 0.0).abs() < EPSILON);
        assert!((t - 1.0).abs() < EPSILON);
    }

    // --- find_nearest_node tests ---

    use sim_core::{Circuit, CrossSection, Length, Material, Node, Position};

    fn pos(x: f64, y: f64) -> Position {
        Position::new(Length::m(x), Length::m(y))
    }

    #[test]
    fn nearest_node_empty_circuit() {
        let circuit = Circuit::new();
        assert!(find_nearest_node(&circuit, (0.0, 0.0), 1.0).is_none());
    }

    #[test]
    fn nearest_node_within_threshold() {
        let mut circuit = Circuit::new();
        let id = circuit.add_node(Node::floating(pos(1.0, 0.0)));
        let result = find_nearest_node(&circuit, (1.05, 0.0), 0.1);
        assert_eq!(result, Some((id, (1.0, 0.0))));
    }

    #[test]
    fn nearest_node_outside_threshold() {
        let mut circuit = Circuit::new();
        circuit.add_node(Node::floating(pos(1.0, 0.0)));
        let result = find_nearest_node(&circuit, (5.0, 0.0), 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn nearest_node_returns_closest() {
        let mut circuit = Circuit::new();
        circuit.add_node(Node::floating(pos(0.0, 0.0)));
        let b = circuit.add_node(Node::floating(pos(3.0, 0.0)));
        circuit.add_node(Node::floating(pos(6.0, 0.0)));
        let result = find_nearest_node(&circuit, (3.1, 0.0), 1.0);
        assert_eq!(result, Some((b, (3.0, 0.0))));
    }

    #[test]
    fn near_boundary_between_right_and_diagonal() {
        // 22.5° is the boundary between 0° and 45°
        // Just below 22.5° → snaps to 0° (right)
        let angle = 20.0_f64.to_radians();
        let cursor = (angle.cos() * 5.0, angle.sin() * 5.0);
        let result = snap_to_angle((0.0, 0.0), cursor);
        // Should snap to 0° — y should be ~0
        assert!(result.1.abs() < EPSILON, "expected y≈0, got {}", result.1);
    }

    // --- find_nearest_wire tests ---

    /// Helper: builds a circuit with a horizontal wire from (0,0) to (10,0).
    fn circuit_with_horizontal_wire() -> Circuit {
        let mut c = Circuit::new();
        let a = c.add_node(Node::floating(pos(0.0, 0.0)));
        let b = c.add_node(Node::floating(pos(10.0, 0.0)));
        c.add_wire(a, b, Material::copper(), CrossSection::rectangular(Length::um(1.0), Length::um(1.0)));
        c
    }

    #[test]
    fn find_nearest_wire_empty_circuit() {
        let circuit = Circuit::new();
        assert!(find_nearest_wire(&circuit, (0.0, 0.0), 1.0).is_none());
    }

    #[test]
    fn find_nearest_wire_near_body() {
        let circuit = circuit_with_horizontal_wire();
        let wire0 = circuit.wire_ids().next().unwrap();
        // Click at (5.0, 0.1) — 0.1m from wire body midpoint
        let result = find_nearest_wire(&circuit, (5.0, 0.1), 1.0);
        assert!(result.is_some());
        let (id, (cx, cy)) = result.unwrap();
        assert_eq!(id, wire0);
        assert!((cx - 5.0).abs() < EPSILON);
        assert!((cy - 0.0).abs() < EPSILON);
    }

    #[test]
    fn find_nearest_wire_too_far() {
        let circuit = circuit_with_horizontal_wire();
        // Click at (5.0, 5.0) — 5m from wire, threshold 1m
        assert!(find_nearest_wire(&circuit, (5.0, 5.0), 1.0).is_none());
    }

    #[test]
    fn find_nearest_wire_excludes_endpoints() {
        let circuit = circuit_with_horizontal_wire();
        // Click at (0.1, 0.0) — near start (t ≈ 0.01 < 0.05)
        assert!(find_nearest_wire(&circuit, (0.1, 0.0), 1.0).is_none());
        // Click at (9.9, 0.0) — near end (t ≈ 0.99 > 0.95)
        assert!(find_nearest_wire(&circuit, (9.9, 0.0), 1.0).is_none());
    }

    #[test]
    fn find_nearest_wire_picks_closest() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
        let b = circuit.add_node(Node::floating(pos(10.0, 0.0)));
        let c = circuit.add_node(Node::floating(pos(0.0, 2.0)));
        let d = circuit.add_node(Node::floating(pos(10.0, 2.0)));
        circuit.add_wire(a, b, Material::copper(), CrossSection::rectangular(Length::um(1.0), Length::um(1.0))); // wire 0 at y=0
        circuit.add_wire(c, d, Material::copper(), CrossSection::rectangular(Length::um(1.0), Length::um(1.0))); // wire 1 at y=2
        let wire_ids: Vec<_> = circuit.wire_ids().collect();

        // Click at (5.0, 0.3) — closer to wire 0
        let result = find_nearest_wire(&circuit, (5.0, 0.3), 1.0);
        assert_eq!(result.unwrap().0, wire_ids[0]);

        // Click at (5.0, 1.8) — closer to wire 1
        let result = find_nearest_wire(&circuit, (5.0, 1.8), 1.0);
        assert_eq!(result.unwrap().0, wire_ids[1]);
    }

    // --- resolve_click_target tests ---

    // --- ray_segment_intersection tests ---

    #[test]
    fn ray_hits_horizontal_segment_perpendicularly() {
        // Ray from (5, -1) going up (0, 1), segment from (0,0) to (10,0)
        let result = ray_segment_intersection((5.0, -1.0), (0.0, 1.0), (0.0, 0.0), (10.0, 0.0));
        let (hit, t_ray) = result.expect("should hit");
        assert!(approx_eq(hit, (5.0, 0.0)), "hit={hit:?}");
        assert!((t_ray - 1.0).abs() < EPSILON, "t_ray={t_ray}");
    }

    #[test]
    fn ray_parallel_to_segment_returns_none() {
        // Ray going right, segment going right — parallel
        let result = ray_segment_intersection((0.0, 1.0), (1.0, 0.0), (0.0, 0.0), (10.0, 0.0));
        assert!(result.is_none());
    }

    #[test]
    fn ray_behind_origin_returns_none() {
        // Ray from (5, 1) going up (+y), segment at y=0 — behind
        let result = ray_segment_intersection((5.0, 1.0), (0.0, 1.0), (0.0, 0.0), (10.0, 0.0));
        assert!(result.is_none());
    }

    #[test]
    fn ray_near_segment_endpoint_returns_none() {
        // Ray hits segment at t_seg ≈ 0.02, within endpoint exclusion zone
        let result = ray_segment_intersection((0.2, -1.0), (0.0, 1.0), (0.0, 0.0), (10.0, 0.0));
        assert!(result.is_none(), "t_seg=0.02 should be excluded");
    }

    #[test]
    fn ray_at_45_degrees_hits_segment() {
        // Ray from (0, -5) going at 45° (1, 1), segment from (0,0) to (10,0)
        // Intersection: ray at (0,-5) + t*(1,1) = (t, -5+t)
        // Segment at y=0: -5+t=0 → t=5, x=5, t_seg=5/10=0.5
        let result = ray_segment_intersection((0.0, -5.0), (1.0, 1.0), (0.0, 0.0), (10.0, 0.0));
        let (hit, _) = result.expect("should hit");
        assert!(approx_eq(hit, (5.0, 0.0)), "hit={hit:?}");
    }

    // --- find_wire_along_ray tests ---

    #[test]
    fn find_wire_along_ray_hits_wire() {
        let circuit = circuit_with_horizontal_wire();
        let wire0 = circuit.wire_ids().next().unwrap();
        // Ray from (5, -1) going up, cursor at (5, -1), threshold 2.0
        let result = find_wire_along_ray(&circuit, (5.0, -1.0), (0.0, 1.0), (5.0, -1.0), 2.0);
        let (id, hit) = result.expect("should find wire");
        assert_eq!(id, wire0);
        assert!(approx_eq(hit, (5.0, 0.0)), "hit={hit:?}");
    }

    #[test]
    fn find_wire_along_ray_too_far_from_cursor() {
        let circuit = circuit_with_horizontal_wire();
        // Ray from (5, -10) going up, cursor at (5, -10), threshold 2.0
        // Intersection at (5, 0) is 10m from cursor — exceeds threshold
        let result = find_wire_along_ray(&circuit, (5.0, -10.0), (0.0, 1.0), (5.0, -10.0), 2.0);
        assert!(result.is_none());
    }

    #[test]
    fn find_wire_along_ray_picks_closest() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
        let b = circuit.add_node(Node::floating(pos(10.0, 0.0)));
        let c = circuit.add_node(Node::floating(pos(0.0, 3.0)));
        let d = circuit.add_node(Node::floating(pos(10.0, 3.0)));
        let cs = CrossSection::rectangular(Length::um(1.0), Length::um(1.0));
        circuit.add_wire(a, b, Material::copper(), cs); // wire at y=0
        circuit.add_wire(c, d, Material::copper(), cs); // wire at y=3
        let wire_ids: Vec<_> = circuit.wire_ids().collect();

        // Ray from (5, -1) going up → hits y=0 first (t=1), then y=3 (t=4)
        let result = find_wire_along_ray(&circuit, (5.0, -1.0), (0.0, 1.0), (5.0, -1.0), 5.0);
        assert_eq!(result.unwrap().0, wire_ids[0]);
    }

    #[test]
    fn resolve_prefers_node_over_wire_body() {
        let mut circuit = Circuit::new();
        let a = circuit.add_node(Node::floating(pos(0.0, 0.0)));
        let b = circuit.add_node(Node::floating(pos(10.0, 0.0)));
        // Place a node right on the wire body at (5, 0)
        let mid = circuit.add_node(Node::floating(pos(5.0, 0.0)));
        circuit.add_wire(a, b, Material::copper(), CrossSection::rectangular(Length::um(1.0), Length::um(1.0)));

        // Click at (5.0, 0.05) — near both the node at (5,0) and the wire body
        let result = resolve_click_target(&circuit, (5.0, 0.05), 1.0);
        assert_eq!(result, ClickTarget::Node(mid, (5.0, 0.0)));
    }

    #[test]
    fn resolve_finds_wire_body_when_no_node_nearby() {
        let circuit = circuit_with_horizontal_wire();
        let wire0 = circuit.wire_ids().next().unwrap();
        // Click at (5.0, 0.1) — no node at midpoint, but wire body is there
        let result = resolve_click_target(&circuit, (5.0, 0.1), 1.0);
        match result {
            ClickTarget::WireBody(id, _) => assert_eq!(id, wire0),
            other => panic!("expected WireBody, got {other:?}"),
        }
    }

    #[test]
    fn resolve_returns_empty_when_nothing_nearby() {
        let circuit = circuit_with_horizontal_wire();
        let result = resolve_click_target(&circuit, (5.0, 50.0), 1.0);
        assert_eq!(result, ClickTarget::Empty((5.0, 50.0)));
    }
}
