use std::collections::{HashSet, VecDeque};

use sim_core::{Circuit, Conductivity, CrossSection, Length, Material, Node, NodeId, Position, WireId};

use crate::camera::Camera;
use crate::snapping::{
    find_nearest_node, find_nearest_wire, find_wire_along_ray, project_point_onto_segment,
    resolve_click_target, snap_to_angle, ClickTarget,
};

/// Maximum pixel distance from cursor to existing node to snap to it.
const SNAP_THRESHOLD_PX: f64 = 12.0;

/// Minimum dimension for any cross-section edge when scaling.
const MIN_CROSS_SECTION_DIM_M: f64 = 10e-9; // 10 nm

/// Maximum timestep for adaptive simulation (seconds).
const SIM_MAX_DT: f64 = 1e-12;

/// Convergence tolerance for adaptive simulation (volts).
const SIM_TOLERANCE: f64 = 1e-6;

/// Default sim speed: sim-seconds per real-second.
const DEFAULT_SIM_SPEED: f64 = 100e-9; // 100 ns/s

/// Maximum steps per frame to prevent freezing.
const MAX_STEPS_PER_FRAME: usize = 500_000;

/// Nice speed progression: [1, 2.5, 5, 10, 25, 50, ...] × 10^n ns/s
const SPEED_STEPS: [f64; 18] = [
    1e-12, 2.5e-12, 5e-12,       // ps range
    1e-11, 2.5e-11, 5e-11,       // 10ps range
    1e-10, 2.5e-10, 5e-10,       // 100ps range
    1e-9, 2.5e-9, 5e-9,          // ns range
    1e-8, 2.5e-8, 5e-8,          // 10ns range
    1e-7, 2.5e-7, 5e-7,          // 100ns range
];

/// Maximum number of undo snapshots to keep.
const MAX_UNDO_HISTORY: usize = 100;

/// Pixels of scroll delta treated as one "line" for thickness scaling.
const SCROLL_PIXELS_PER_LINE: f64 = 40.0;

/// NMOS channel material: voltage-controlled conductivity.
fn nmos_channel_material() -> Material {
    Material {
        conductivity: Conductivity::voltage_controlled(0.5, 0.7, 0.026, 2.0),
        capacitance_per_meter: 2e-10,
    }
}

/// Gate oxide capacitance for transistor placement (farads).
const GATE_OXIDE_CAPACITANCE: f64 = 1e-15;

/// State machine for transistor placement (3-click: source → drain → gate).
pub enum TransistorDrawState {
    /// No transistor in progress.
    Idle,
    /// Click 1 done: source placed, waiting for drain click.
    HasSource {
        source_world: (f64, f64),
        source_node: Option<NodeId>,
        cross_section: CrossSection,
    },
    /// Click 2 done: source + drain placed, waiting for gate click.
    HasSourceDrain {
        source_world: (f64, f64),
        source_node: Option<NodeId>,
        drain_world: (f64, f64),
        drain_node: Option<NodeId>,
        cross_section: CrossSection,
    },
}

/// State machine for interactive wire drawing and selection.
pub enum WireDrawState {
    /// No wire in progress.
    Idle,
    /// User clicked a start point; waiting for second click to place.
    Drawing {
        start_world: (f64, f64),
        start_node: Option<NodeId>,
        cross_section: CrossSection,
    },
    /// A wire is selected; user can split or delete it.
    Selected {
        wire_id: WireId,
        hit_point: (f64, f64),
        /// Whether an undo snapshot has been saved for the current
        /// modification (e.g. thickness scroll). Reset on each new selection.
        snapshot_saved: bool,
    },
}

/// Platform-agnostic editor state holding the circuit, camera, wire-drawing
/// state machine, undo/redo stacks, and simulation controls.
pub struct EditorState {
    pub circuit: Circuit,
    pub camera: Camera,
    pub wire_state: WireDrawState,
    /// Currently active tool: `"wire"`, `"transistor"`, etc.
    pub active_tool: &'static str,
    /// State machine for transistor placement.
    pub transistor_state: TransistorDrawState,
    /// Gate indicator preview line: channel midpoint → cursor (while in HasSourceDrain).
    pub transistor_gate_preview: Option<((f64, f64), (f64, f64))>,
    /// Snapped preview endpoint in world coordinates (only while Drawing).
    pub preview_end: Option<(f64, f64)>,
    /// World position of the current hover target (node or wire body).
    pub hover_indicator: Option<(f64, f64)>,
    /// World position of the snap-to-wire indicator while drawing.
    pub snap_indicator: Option<(f64, f64)>,
    /// Cross-section used for the next wire — persists across draws.
    pub last_cross_section: CrossSection,
    /// Node IDs that act as toggle switches (click to flip voltage).
    pub toggle_nodes: HashSet<NodeId>,
    /// Undo stack: previous circuit states.
    pub undo_stack: VecDeque<Circuit>,
    /// Redo stack: undone circuit states.
    pub redo_stack: Vec<Circuit>,
    /// Whether the simulation is currently running.
    pub sim_running: bool,
    /// Whether the simulation has been run at least once (for voltage coloring).
    pub sim_has_run: bool,
    /// Simulation speed: sim-seconds advanced per real-second.
    pub sim_speed: f64,
    needs_redraw: bool,
}

impl EditorState {
    pub fn new(screen_width: f64, screen_height: f64) -> Self {
        let mut ed = Self {
            circuit: Circuit::new(),
            camera: Camera::new(screen_width, screen_height),
            wire_state: WireDrawState::Idle,
            active_tool: "wire",
            transistor_state: TransistorDrawState::Idle,
            transistor_gate_preview: None,
            preview_end: None,
            hover_indicator: None,
            snap_indicator: None,
            last_cross_section: CrossSection::rectangular(Length::um(1.0), Length::um(1.0)),
            toggle_nodes: HashSet::new(),
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            sim_running: false,
            sim_has_run: false,
            sim_speed: DEFAULT_SIM_SPEED,
            needs_redraw: true,
        };
        ed.setup_demo_inverter();
        ed
    }

    /// Builds a demo NMOS inverter circuit so new users have something to play with.
    ///
    /// ```text
    ///     VCC (3.3V)         Input (3.3V)
    ///        |                  |
    ///        | pull-up wire     | gate wire
    ///        | (long, high R)   |
    ///        |                  |
    ///     Output ── drain    gate
    ///                |
    ///             [channel]
    ///                |
    ///             source
    ///                |
    ///              GND (0V)
    /// ```
    fn setup_demo_inverter(&mut self) {
        let cs = CrossSection::rectangular(Length::nm(100.0), Length::nm(100.0));

        let pos = |x_um: f64, y_um: f64| Position::new(Length::um(x_um), Length::um(y_um));

        // Poly-silicon for pull-up resistor (ρ = 5e-4 Ω·m, ~30000x copper)
        let poly_si = Material {
            conductivity: Conductivity::constant(5e-4),
            capacitance_per_meter: 2e-10,
        };

        // VCC at top (positive Y = up on screen)
        let vcc = self.circuit.add_node(Node::fixed(3.3, pos(0.0, 30.0)));
        // Output in the middle — this is where you read the result
        let output = self.circuit.add_node(Node::floating(pos(0.0, 5.0)));
        // GND at bottom
        let gnd = self.circuit.add_node(Node::fixed(0.0, pos(0.0, 0.0)));
        // Gate node
        let gate = self.circuit.add_node(Node::floating(pos(-8.0, 2.5)));
        // Input — click to toggle between 3.3V and 0V
        let input = self.circuit.add_node(Node::fixed(3.3, pos(-16.0, 2.5)));

        // Pull-up: poly-Si from VCC → Output (10 μm, ~5 kΩ)
        self.circuit.add_wire(vcc, output, poly_si, cs);

        // NMOS channel: GND (source) → Output (drain), controlled by gate
        self.circuit
            .add_gated_wire(gnd, output, gate, nmos_channel_material(), cs);
        self.circuit
            .add_capacitor(gate, gnd, GATE_OXIDE_CAPACITANCE);

        // Gate wire: Input → Gate (copper, low resistance)
        self.circuit.add_wire(input, gate, Material::copper(), cs);

        // Mark input as a toggle node (click to flip between 3.3V and 0V)
        self.toggle_nodes.insert(input);
    }

    // --- Redraw management ---

    fn mark_dirty(&mut self) {
        self.needs_redraw = true;
    }

    pub fn needs_redraw(&self) -> bool {
        self.needs_redraw
    }

    pub fn clear_redraw_flag(&mut self) {
        self.needs_redraw = false;
    }

    // --- State queries ---

    pub fn is_idle(&self) -> bool {
        matches!(self.wire_state, WireDrawState::Idle)
            && matches!(self.transistor_state, TransistorDrawState::Idle)
    }

    pub fn is_drawing(&self) -> bool {
        matches!(self.wire_state, WireDrawState::Drawing { .. })
            || !matches!(self.transistor_state, TransistorDrawState::Idle)
    }

    pub fn is_selected(&self) -> bool {
        matches!(self.wire_state, WireDrawState::Selected { .. })
    }

    /// Sets the active tool, canceling any in-progress drawing.
    pub fn set_tool(&mut self, tool: &'static str) {
        if self.active_tool != tool {
            self.active_tool = tool;
            // Cancel in-progress operations
            self.wire_state = WireDrawState::Idle;
            self.transistor_state = TransistorDrawState::Idle;
            self.preview_end = None;
            self.snap_indicator = None;
            self.transistor_gate_preview = None;
            self.mark_dirty();
        }
    }

    /// Returns the transistor channel preview (source → cursor) while in HasSource.
    pub fn transistor_channel_preview(&self) -> Option<((f64, f64), (f64, f64), CrossSection)> {
        if let TransistorDrawState::HasSource {
            source_world,
            cross_section,
            ..
        } = self.transistor_state
        {
            self.preview_end
                .map(|end| (source_world, end, cross_section))
        } else {
            None
        }
    }

    /// Returns the committed channel endpoints + cross-section while in HasSourceDrain.
    pub fn transistor_pending_channel(&self) -> Option<((f64, f64), (f64, f64), CrossSection)> {
        if let TransistorDrawState::HasSourceDrain {
            source_world,
            drain_world,
            cross_section,
            ..
        } = self.transistor_state
        {
            Some((source_world, drain_world, cross_section))
        } else {
            None
        }
    }

    /// Returns the gate indicator line (channel midpoint → cursor) while in HasSourceDrain.
    pub fn transistor_gate_preview_line(&self) -> Option<((f64, f64), (f64, f64))> {
        self.transistor_gate_preview
    }

    /// Returns the set of toggle node IDs for rendering.
    pub fn toggle_node_ids(&self) -> &HashSet<NodeId> {
        &self.toggle_nodes
    }

    /// Toggles a toggle node's voltage between 3.3V and 0V.
    pub fn toggle_node(&mut self, id: NodeId) {
        self.save_undo_snapshot();
        let v = self.circuit.node(id).voltage();
        let new_v = if v > 0.5 { 0.0 } else { 3.3 };
        self.circuit.set_node_fixed(id, new_v);
        self.mark_dirty();
    }

    /// Returns the preview wire endpoints and cross-section if currently drawing.
    pub fn preview_wire(&self) -> Option<((f64, f64), (f64, f64), CrossSection)> {
        if let WireDrawState::Drawing {
            start_world,
            cross_section,
            ..
        } = self.wire_state
        {
            self.preview_end
                .map(|end| (start_world, end, cross_section))
        } else {
            None
        }
    }

    /// Returns the selected wire ID and hit-point, if any.
    pub fn selected_wire(&self) -> Option<(WireId, (f64, f64))> {
        if let WireDrawState::Selected {
            wire_id,
            hit_point,
            ..
        } = self.wire_state
        {
            Some((wire_id, hit_point))
        } else {
            None
        }
    }

    // --- Camera delegation ---

    pub fn zoom_toward(&mut self, screen_x: f64, screen_y: f64, factor: f64) {
        self.camera.zoom_toward(screen_x, screen_y, factor);
        self.mark_dirty();
    }

    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.camera.pan(dx, dy);
        self.mark_dirty();
    }

    pub fn set_screen_size(
        &mut self,
        physical_width: f64,
        physical_height: f64,
        scale_factor: f64,
    ) {
        self.camera
            .set_screen_size(physical_width, physical_height, scale_factor);
    }

    // --- Undo / Redo ---

    /// Saves the current circuit state to the undo stack before a mutation.
    pub fn save_undo_snapshot(&mut self) {
        self.undo_stack.push_back(self.circuit.clone());
        if self.undo_stack.len() > MAX_UNDO_HISTORY {
            self.undo_stack.pop_front();
        }
        self.redo_stack.clear();
    }

    /// Undoes the last circuit mutation by restoring the previous snapshot.
    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop_back() {
            self.redo_stack.push(self.circuit.clone());
            self.circuit = prev;
            self.wire_state = WireDrawState::Idle;
            self.transistor_state = TransistorDrawState::Idle;
            self.transistor_gate_preview = None;
            self.preview_end = None;
            self.snap_indicator = None;
            self.mark_dirty();
        }
    }

    /// Redoes a previously undone mutation.
    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push_back(self.circuit.clone());
            self.circuit = next;
            self.wire_state = WireDrawState::Idle;
            self.transistor_state = TransistorDrawState::Idle;
            self.transistor_gate_preview = None;
            self.preview_end = None;
            self.snap_indicator = None;
            self.mark_dirty();
        }
    }

    // --- Input handling ---

    /// Computes the snap threshold in world meters for the current zoom level.
    fn snap_threshold_world(&self) -> f64 {
        SNAP_THRESHOLD_PX / self.camera.zoom
    }

    /// Resolves a click position to a world position and optional existing node.
    /// If the position is near an existing node, snaps to it.
    fn resolve_endpoint(&self, world_pos: (f64, f64), threshold: f64) -> ((f64, f64), Option<NodeId>) {
        match find_nearest_node(&self.circuit, world_pos, threshold) {
            Some((id, pos)) => (pos, Some(id)),
            None => (world_pos, None),
        }
    }

    /// Handles a confirmed "click" at the given screen position.
    /// Dispatches to the active tool's handler.
    pub fn handle_click(&mut self, screen_x: f64, screen_y: f64) {
        // Check for toggle node click first (works regardless of active tool)
        let (wx, wy) = self.camera.screen_to_world(screen_x, screen_y);
        let threshold = self.snap_threshold_world();
        if let Some((node_id, _)) = find_nearest_node(&self.circuit, (wx, wy), threshold) {
            if self.toggle_nodes.contains(&node_id) {
                self.toggle_node(node_id);
                return;
            }
        }

        match self.active_tool {
            "transistor" => self.handle_transistor_click(screen_x, screen_y),
            _ => self.handle_wire_click(screen_x, screen_y),
        }
    }

    /// Handles a click for the wire tool.
    fn handle_wire_click(&mut self, screen_x: f64, screen_y: f64) {
        let (wx, wy) = self.camera.screen_to_world(screen_x, screen_y);
        let threshold = self.snap_threshold_world();

        match self.wire_state {
            WireDrawState::Idle => {
                let target = resolve_click_target(&self.circuit, (wx, wy), threshold);
                match target {
                    ClickTarget::Node(id, pos) => {
                        self.wire_state = WireDrawState::Drawing {
                            start_world: pos,
                            start_node: Some(id),
                            cross_section: self.last_cross_section,
                        };
                        self.preview_end = Some(pos);
                    }
                    ClickTarget::WireBody(wire_id, hit_point) => {
                        self.wire_state = WireDrawState::Selected {
                            wire_id,
                            hit_point,
                            snapshot_saved: false,
                        };
                    }
                    ClickTarget::Empty(_) => {
                        self.wire_state = WireDrawState::Drawing {
                            start_world: (wx, wy),
                            start_node: None,
                            cross_section: self.last_cross_section,
                        };
                        self.preview_end = Some((wx, wy));
                    }
                }
                self.mark_dirty();
            }
            WireDrawState::Drawing {
                start_world,
                start_node,
                cross_section,
            } => {
                self.save_undo_snapshot();
                let end_world = snap_to_angle(start_world, (wx, wy));
                let end_snap = find_nearest_node(&self.circuit, end_world, threshold);
                let (end, end_node) = match end_snap {
                    Some((id, pos)) => (pos, Some(id)),
                    None => {
                        // Compute ray direction for angle-constrained wire snap
                        let ray_dir =
                            (end_world.0 - start_world.0, end_world.1 - start_world.1);
                        let wire_hit = if ray_dir.0.abs() > 1e-15 || ray_dir.1.abs() > 1e-15 {
                            find_wire_along_ray(
                                &self.circuit,
                                start_world,
                                ray_dir,
                                end_world,
                                threshold,
                            )
                        } else {
                            None
                        };
                        // Fall back to perpendicular snap if ray didn't hit
                        let wire_hit = wire_hit
                            .or_else(|| find_nearest_wire(&self.circuit, end_world, threshold));
                        match wire_hit {
                            Some((wire_id, snap_pos)) => {
                                let junction = self.circuit.split_wire(
                                    wire_id,
                                    Position::new(
                                        Length::m(snap_pos.0),
                                        Length::m(snap_pos.1),
                                    ),
                                );
                                (snap_pos, Some(junction))
                            }
                            None => (end_world, None),
                        }
                    }
                };
                let end_id =
                    self.commit_wire(start_world, end, start_node, end_node, cross_section);
                self.last_cross_section = cross_section;
                self.wire_state = WireDrawState::Drawing {
                    start_world: end,
                    start_node: Some(end_id),
                    cross_section,
                };
                self.preview_end = Some(end);
                self.mark_dirty();
            }
            WireDrawState::Selected {
                hit_point,
                wire_id,
                ..
            } => {
                self.save_undo_snapshot();
                let junction = self.circuit.split_wire(
                    wire_id,
                    Position::new(Length::m(hit_point.0), Length::m(hit_point.1)),
                );
                let pos = {
                    let node = self.circuit.node(junction);
                    let p = node.position();
                    (p.x.meters(), p.y.meters())
                };
                self.wire_state = WireDrawState::Drawing {
                    start_world: pos,
                    start_node: Some(junction),
                    cross_section: self.last_cross_section,
                };
                self.preview_end = Some(pos);
                self.mark_dirty();
            }
        }
    }

    /// Handles a click for the transistor tool (3-click: source → drain → gate).
    fn handle_transistor_click(&mut self, screen_x: f64, screen_y: f64) {
        let (wx, wy) = self.camera.screen_to_world(screen_x, screen_y);
        let threshold = self.snap_threshold_world();

        match self.transistor_state {
            TransistorDrawState::Idle => {
                // Click 1: place source
                let target = resolve_click_target(&self.circuit, (wx, wy), threshold);
                let (pos, node) = match target {
                    ClickTarget::Node(id, p) => (p, Some(id)),
                    ClickTarget::WireBody(wire_id, hit_point) => {
                        self.save_undo_snapshot();
                        let junction = self.circuit.split_wire(
                            wire_id,
                            Position::new(Length::m(hit_point.0), Length::m(hit_point.1)),
                        );
                        let p = {
                            let n = self.circuit.node(junction);
                            let pp = n.position();
                            (pp.x.meters(), pp.y.meters())
                        };
                        (p, Some(junction))
                    }
                    ClickTarget::Empty(_) => ((wx, wy), None),
                };
                self.transistor_state = TransistorDrawState::HasSource {
                    source_world: pos,
                    source_node: node,
                    cross_section: self.last_cross_section,
                };
                self.preview_end = Some(pos);
                self.mark_dirty();
            }
            TransistorDrawState::HasSource {
                source_world,
                source_node,
                cross_section,
            } => {
                // Click 2: place drain (angle-snapped)
                let end_world = snap_to_angle(source_world, (wx, wy));
                let (drain_pos, drain_node) = self.resolve_endpoint(end_world, threshold);
                self.transistor_state = TransistorDrawState::HasSourceDrain {
                    source_world,
                    source_node,
                    drain_world: drain_pos,
                    drain_node,
                    cross_section,
                };
                self.preview_end = None;
                // Initialize gate preview from channel midpoint
                let mid = (
                    (source_world.0 + drain_pos.0) / 2.0,
                    (source_world.1 + drain_pos.1) / 2.0,
                );
                self.transistor_gate_preview = Some((mid, (wx, wy)));
                self.mark_dirty();
            }
            TransistorDrawState::HasSourceDrain {
                source_world,
                source_node,
                drain_world,
                drain_node,
                cross_section,
            } => {
                // Click 3: place gate — commit the transistor
                self.save_undo_snapshot();
                let (gate_pos, gate_node) = self.resolve_endpoint((wx, wy), threshold);

                // Ensure source node exists
                let src_id = source_node.unwrap_or_else(|| {
                    self.circuit.add_node(Node::floating(Position::new(
                        Length::m(source_world.0),
                        Length::m(source_world.1),
                    )))
                });
                // Ensure drain node exists
                let drn_id = drain_node.unwrap_or_else(|| {
                    self.circuit.add_node(Node::floating(Position::new(
                        Length::m(drain_world.0),
                        Length::m(drain_world.1),
                    )))
                });
                // Ensure gate node exists
                let gate_id = gate_node.unwrap_or_else(|| {
                    self.circuit.add_node(Node::floating(Position::new(
                        Length::m(gate_pos.0),
                        Length::m(gate_pos.1),
                    )))
                });

                // Add gated wire (channel) and gate oxide capacitor
                self.circuit.add_gated_wire(
                    src_id,
                    drn_id,
                    gate_id,
                    nmos_channel_material(),
                    cross_section,
                );
                self.circuit
                    .add_capacitor(gate_id, src_id, GATE_OXIDE_CAPACITANCE);

                self.last_cross_section = cross_section;
                self.transistor_state = TransistorDrawState::Idle;
                self.transistor_gate_preview = None;
                self.preview_end = None;
                self.snap_indicator = None;
                self.mark_dirty();
            }
        }
    }

    /// Updates editor state for cursor movement (call after panning).
    ///
    /// Updates hover indicator, drawing preview, and selected hit point.
    pub fn handle_cursor_move(&mut self, screen_x: f64, screen_y: f64) {
        let (wx, wy) = self.camera.screen_to_world(screen_x, screen_y);
        let threshold = self.snap_threshold_world();

        // Update hover indicator
        let old_hover = self.hover_indicator;
        self.hover_indicator =
            if let Some((_, pos)) = find_nearest_node(&self.circuit, (wx, wy), threshold) {
                Some(pos)
            } else if let Some((_, pos)) = find_nearest_wire(&self.circuit, (wx, wy), threshold) {
                Some(pos)
            } else {
                None
            };
        if self.hover_indicator != old_hover {
            self.mark_dirty();
        }

        match self.wire_state {
            WireDrawState::Drawing { start_world, .. } => {
                let end_world = snap_to_angle(start_world, (wx, wy));
                let end = match find_nearest_node(&self.circuit, end_world, threshold) {
                    Some((_, pos)) => {
                        self.snap_indicator = Some(pos);
                        pos
                    }
                    None => {
                        // Try ray-based wire body snap
                        let ray_dir =
                            (end_world.0 - start_world.0, end_world.1 - start_world.1);
                        let wire_hit = if ray_dir.0.abs() > 1e-15 || ray_dir.1.abs() > 1e-15 {
                            find_wire_along_ray(
                                &self.circuit,
                                start_world,
                                ray_dir,
                                end_world,
                                threshold,
                            )
                        } else {
                            None
                        };
                        match wire_hit {
                            Some((_, snap_pos)) => {
                                self.snap_indicator = Some(snap_pos);
                                snap_pos
                            }
                            None => {
                                self.snap_indicator = None;
                                end_world
                            }
                        }
                    }
                };
                self.preview_end = Some(end);
                self.mark_dirty();
            }
            WireDrawState::Selected {
                wire_id,
                ref mut hit_point,
                ..
            } => {
                // Project cursor onto the selected wire
                let (_, node_a, node_b, _) = self
                    .circuit
                    .wire_endpoints()
                    .find(|(id, _, _, _)| *id == wire_id)
                    .expect("selected wire must exist in circuit");
                let pos_a = self.circuit.node(node_a).position();
                let pos_b = self.circuit.node(node_b).position();
                let a = (pos_a.x.meters(), pos_a.y.meters());
                let b = (pos_b.x.meters(), pos_b.y.meters());
                let (cx, cy, _) = project_point_onto_segment((wx, wy), a, b);
                *hit_point = (cx, cy);
                self.mark_dirty();
            }
            WireDrawState::Idle => {}
        }

        // Transistor cursor updates
        match self.transistor_state {
            TransistorDrawState::HasSource { source_world, .. } => {
                let end_world = snap_to_angle(source_world, (wx, wy));
                let end = match find_nearest_node(&self.circuit, end_world, threshold) {
                    Some((_, pos)) => {
                        self.snap_indicator = Some(pos);
                        pos
                    }
                    None => {
                        self.snap_indicator = None;
                        end_world
                    }
                };
                self.preview_end = Some(end);
                self.mark_dirty();
            }
            TransistorDrawState::HasSourceDrain {
                source_world,
                drain_world,
                ..
            } => {
                let mid = (
                    (source_world.0 + drain_world.0) / 2.0,
                    (source_world.1 + drain_world.1) / 2.0,
                );
                let gate_end = match find_nearest_node(&self.circuit, (wx, wy), threshold) {
                    Some((_, pos)) => {
                        self.snap_indicator = Some(pos);
                        pos
                    }
                    None => {
                        self.snap_indicator = None;
                        (wx, wy)
                    }
                };
                self.transistor_gate_preview = Some((mid, gate_end));
                self.mark_dirty();
            }
            TransistorDrawState::Idle => {}
        }
    }

    /// Cancels the current drawing or selection.
    pub fn escape(&mut self) {
        let mut changed = false;
        if !matches!(self.wire_state, WireDrawState::Idle) {
            self.wire_state = WireDrawState::Idle;
            self.preview_end = None;
            self.snap_indicator = None;
            changed = true;
        }
        if !matches!(self.transistor_state, TransistorDrawState::Idle) {
            self.transistor_state = TransistorDrawState::Idle;
            self.transistor_gate_preview = None;
            self.preview_end = None;
            self.snap_indicator = None;
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    /// Deletes the currently selected wire.
    pub fn delete_selected(&mut self) {
        if let WireDrawState::Selected { wire_id, .. } = self.wire_state {
            self.save_undo_snapshot();
            let (node_a, node_b, _, _) = self.circuit.remove_wire(wire_id);
            self.circuit.remove_orphaned_nodes(&[node_a, node_b]);
            self.wire_state = WireDrawState::Idle;
            self.mark_dirty();
        }
    }

    /// Converts the current Drawing start node to a fixed-voltage node.
    pub fn set_voltage_source(&mut self, voltage: f64) {
        if let WireDrawState::Drawing {
            start_world,
            start_node,
            ..
        } = self.wire_state
        {
            self.save_undo_snapshot();
            match start_node {
                Some(id) => {
                    self.circuit.set_node_fixed(id, voltage);
                }
                None => {
                    self.circuit.add_node(Node::fixed(
                        voltage,
                        Position::new(Length::m(start_world.0), Length::m(start_world.1)),
                    ));
                }
            }
            self.wire_state = WireDrawState::Idle;
            self.preview_end = None;
            self.snap_indicator = None;
            self.mark_dirty();
        }
    }

    /// Handles scroll-to-change-thickness for both drawing and selected states.
    pub fn handle_scroll_thickness(&mut self, dy_px: f64) {
        let factor = (1.0 + (dy_px / SCROLL_PIXELS_PER_LINE) * 0.1).clamp(0.5, 2.0);

        match self.wire_state {
            WireDrawState::Selected {
                wire_id,
                ref mut snapshot_saved,
                ..
            } => {
                if !*snapshot_saved {
                    self.undo_stack.push_back(self.circuit.clone());
                    if self.undo_stack.len() > MAX_UNDO_HISTORY {
                        self.undo_stack.pop_front();
                    }
                    self.redo_stack.clear();
                    *snapshot_saved = true;
                }
                let (_, cs) = self.circuit.wire_material(wire_id);
                let new_cs = scale_cross_section(cs, factor);
                self.circuit.set_wire_cross_section(wire_id, new_cs);
                self.mark_dirty();
            }
            WireDrawState::Drawing {
                ref mut cross_section,
                ..
            } => {
                *cross_section = scale_cross_section(*cross_section, factor);
                self.mark_dirty();
            }
            WireDrawState::Idle => {}
        }
    }

    // --- Simulation ---

    pub fn toggle_simulation(&mut self) {
        self.sim_running = !self.sim_running;
        if self.sim_running {
            self.sim_has_run = true;
        }
        self.mark_dirty();
    }

    pub fn adjust_sim_speed(&mut self, increase: bool) {
        if increase {
            // Find next speed step above current
            for &s in &SPEED_STEPS {
                if s > self.sim_speed * 1.01 {
                    self.sim_speed = s;
                    return;
                }
            }
            // Already at max
        } else {
            // Find next speed step below current
            for &s in SPEED_STEPS.iter().rev() {
                if s < self.sim_speed * 0.99 {
                    self.sim_speed = s;
                    return;
                }
            }
            // Already at min
        }
    }

    /// Runs simulation steps for the given real elapsed time.
    /// Returns true if any steps were run (meaning a redraw is needed).
    pub fn step_simulation(&mut self, elapsed_real_secs: f64) -> bool {
        if self.sim_running && elapsed_real_secs > 0.0 {
            let sim_time_to_advance = elapsed_real_secs * self.sim_speed;
            let steps = ((sim_time_to_advance / SIM_MAX_DT) as usize)
                .max(1)
                .min(MAX_STEPS_PER_FRAME);
            self.circuit.run_until_stable(SIM_MAX_DT, SIM_TOLERANCE, steps);
            self.needs_redraw = true;
            true
        } else {
            false
        }
    }

    /// Runs a single batch of simulation steps (for the Step button).
    /// Uses a fixed batch size independent of frame timing.
    pub fn step_simulation_once(&mut self) {
        let steps = ((self.sim_speed * (1.0 / 60.0)) / SIM_MAX_DT) as usize;
        let steps = steps.max(1).min(MAX_STEPS_PER_FRAME);
        self.circuit.run_until_stable(SIM_MAX_DT, SIM_TOLERANCE, steps);
        self.sim_has_run = true;
        self.needs_redraw = true;
    }

    /// Formats the current sim speed as a human-readable string.
    pub fn format_sim_speed(&self) -> String {
        crate::grid::format_length(self.sim_speed).replace(' ', "") + "/s"
    }

    // --- Internal helpers ---

    /// Creates a wire in the circuit, reusing existing nodes when provided.
    /// Returns the `NodeId` of the end node (for auto-continue drawing).
    fn commit_wire(
        &mut self,
        start: (f64, f64),
        end: (f64, f64),
        start_node: Option<NodeId>,
        end_node: Option<NodeId>,
        cross_section: CrossSection,
    ) -> NodeId {
        let node_a = start_node.unwrap_or_else(|| {
            self.circuit.add_node(Node::floating(Position::new(
                Length::m(start.0),
                Length::m(start.1),
            )))
        });
        let node_b = end_node.unwrap_or_else(|| {
            self.circuit.add_node(Node::floating(Position::new(
                Length::m(end.0),
                Length::m(end.1),
            )))
        });
        self.circuit
            .add_wire(node_a, node_b, Material::copper(), cross_section);
        node_b
    }
}

/// Scales a cross-section by a multiplicative factor, clamping each
/// dimension to a minimum of `MIN_CROSS_SECTION_DIM_M`.
pub fn scale_cross_section(cs: CrossSection, factor: f64) -> CrossSection {
    match cs {
        CrossSection::Rectangular { width, height } => {
            let new_w = (width.meters() * factor).max(MIN_CROSS_SECTION_DIM_M);
            let new_h = (height.meters() * factor).max(MIN_CROSS_SECTION_DIM_M);
            CrossSection::rectangular(Length::m(new_w), Length::m(new_h))
        }
        CrossSection::Circular { radius } => {
            let new_r = (radius.meters() * factor).max(MIN_CROSS_SECTION_DIM_M);
            CrossSection::circular(Length::m(new_r))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-15;

    #[test]
    fn scale_rectangular_doubles_both_dims() {
        let cs = CrossSection::rectangular(Length::um(1.0), Length::um(2.0));
        let scaled = scale_cross_section(cs, 2.0);
        match scaled {
            CrossSection::Rectangular { width, height } => {
                assert!((width.meters() - 2e-6).abs() < EPSILON);
                assert!((height.meters() - 4e-6).abs() < EPSILON);
            }
            _ => panic!("expected Rectangular"),
        }
    }

    #[test]
    fn scale_clamps_to_minimum() {
        let cs = CrossSection::rectangular(Length::nm(5.0), Length::nm(5.0));
        let scaled = scale_cross_section(cs, 0.5);
        // 5nm * 0.5 = 2.5nm, but min is 10nm
        match scaled {
            CrossSection::Rectangular { width, height } => {
                assert!((width.meters() - MIN_CROSS_SECTION_DIM_M).abs() < EPSILON);
                assert!((height.meters() - MIN_CROSS_SECTION_DIM_M).abs() < EPSILON);
            }
            _ => panic!("expected Rectangular"),
        }
    }

    #[test]
    fn scale_circular() {
        let cs = CrossSection::circular(Length::um(1.0));
        let scaled = scale_cross_section(cs, 3.0);
        match scaled {
            CrossSection::Circular { radius } => {
                assert!((radius.meters() - 3e-6).abs() < EPSILON);
            }
            _ => panic!("expected Circular"),
        }
    }
}
