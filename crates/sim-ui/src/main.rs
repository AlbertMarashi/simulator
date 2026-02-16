mod renderer;
mod text;
mod wire_renderer;

use renderer::RenderState;
use sim_editor::editor::EditorState;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

/// Zoom factor per discrete scroll line (Cmd+scroll).
const ZOOM_FACTOR_PER_LINE: f64 = 1.025;

/// Pixels of scroll delta treated as one "line" for panning.
const PIXELS_PER_LINE: f64 = 40.0;

/// Maximum pixel distance between press and release to count as a "click".
const CLICK_THRESHOLD_PX: f64 = 3.0;

struct App {
    render_state: Option<RenderState>,
    window: Option<Arc<Window>>,
    editor: EditorState,
    /// Screen position where the current mouse press began.
    mouse_press_pos: Option<(f64, f64)>,
    /// Middle-button drag for panning.
    is_panning: bool,
    last_cursor_pos: (f64, f64),
    modifiers: ModifiersState,
    last_frame_time: Instant,
}

impl App {
    fn new() -> Self {
        Self {
            render_state: None,
            window: None,
            editor: EditorState::new(1200.0, 600.0),
            mouse_press_pos: None,
            is_panning: false,
            last_cursor_pos: (0.0, 0.0),
            modifiers: ModifiersState::empty(),
            last_frame_time: Instant::now(),
        }
    }

    fn request_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = Window::default_attributes()
            .with_title("AutoSynth Simulator")
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 800.0));
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create window"),
        );
        let render_state = pollster::block_on(RenderState::new(window.clone()));

        let size = window.inner_size();
        let scale = window.scale_factor();
        self.editor
            .set_screen_size(size.width as f64, size.height as f64, scale);

        self.window = Some(window);
        self.render_state = Some(render_state);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if let Some(state) = &mut self.render_state {
                    state.resize(new_size.width, new_size.height);
                }
                let scale = self.window.as_ref().map_or(1.0, |w| w.scale_factor());
                self.editor
                    .set_screen_size(new_size.width as f64, new_size.height as f64, scale);
                self.editor.pan(0.0, 0.0); // mark dirty
                self.request_redraw();
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.modifiers = mods.state();
            }
            WindowEvent::MouseInput { state, button, .. } => match button {
                MouseButton::Left => {
                    if state == ElementState::Pressed {
                        self.mouse_press_pos = Some(self.last_cursor_pos);
                    } else if let Some(press_pos) = self.mouse_press_pos.take() {
                        let dx = self.last_cursor_pos.0 - press_pos.0;
                        let dy = self.last_cursor_pos.1 - press_pos.1;
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist < CLICK_THRESHOLD_PX {
                            self.editor
                                .handle_click(self.last_cursor_pos.0, self.last_cursor_pos.1);
                            self.request_redraw();
                        }
                    }
                }
                MouseButton::Middle => {
                    self.is_panning = state == ElementState::Pressed;
                }
                _ => {}
            },
            WindowEvent::CursorMoved { position, .. } => {
                let (px, py) = (position.x, position.y);
                if self.is_panning {
                    let dx = px - self.last_cursor_pos.0;
                    let dy = py - self.last_cursor_pos.1;
                    self.editor.pan(dx, dy);
                }
                self.last_cursor_pos = (px, py);
                self.editor.handle_cursor_move(px, py);
                if self.editor.needs_redraw() {
                    self.request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx_px, dy_px) = match delta {
                    MouseScrollDelta::PixelDelta(pos) => (pos.x, pos.y),
                    MouseScrollDelta::LineDelta(x, y) => {
                        (x as f64 * PIXELS_PER_LINE, y as f64 * PIXELS_PER_LINE)
                    }
                };

                if self.modifiers.super_key() {
                    // Cmd+scroll = zoom toward cursor
                    let lines = dy_px / PIXELS_PER_LINE;
                    if lines.abs() > 0.01 {
                        let (cx, cy) = self.last_cursor_pos;
                        let factor = ZOOM_FACTOR_PER_LINE.powf(lines);
                        self.editor.zoom_toward(cx, cy, factor);
                    }
                } else if self.editor.is_selected() || self.editor.is_drawing() {
                    // Scroll while drawing/selected = change wire thickness
                    self.editor.handle_scroll_thickness(dy_px);
                } else if self.modifiers.shift_key() {
                    // Shift+scroll = pan left/right
                    let pan_x = if dx_px.abs() > dy_px.abs() {
                        dx_px
                    } else {
                        dy_px
                    };
                    if pan_x.abs() > 0.1 {
                        self.editor.pan(pan_x, 0.0);
                    }
                } else {
                    // Plain scroll = pan
                    if dy_px.abs() > 0.1 || dx_px.abs() > 0.1 {
                        self.editor.pan(dx_px, dy_px);
                    }
                }
                self.request_redraw();
            }
            WindowEvent::PinchGesture { delta, .. } => {
                let factor = 1.0 + delta;
                let (cx, cy) = self.last_cursor_pos;
                self.editor.zoom_toward(cx, cy, factor);
                self.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match &event.logical_key {
                        Key::Named(NamedKey::Escape) => {
                            self.editor.escape();
                        }
                        Key::Character(c) if c.as_str() == "z" && self.modifiers.super_key() => {
                            if self.modifiers.shift_key() {
                                self.editor.redo();
                            } else {
                                self.editor.undo();
                            }
                        }
                        Key::Named(NamedKey::Delete | NamedKey::Backspace) => {
                            self.editor.delete_selected();
                        }
                        Key::Character(c) if c.as_str() == "v" && !self.modifiers.super_key() => {
                            self.editor.set_voltage_source(3.3);
                        }
                        Key::Character(c) if c.as_str() == "g" && !self.modifiers.super_key() => {
                            self.editor.set_voltage_source(0.0);
                        }
                        Key::Named(NamedKey::Space) => {
                            self.editor.toggle_simulation();
                        }
                        Key::Character(c) if c.as_str() == "]" => {
                            self.editor.adjust_sim_speed(true);
                        }
                        Key::Character(c) if c.as_str() == "[" => {
                            self.editor.adjust_sim_speed(false);
                        }
                        _ => {}
                    }
                    if self.editor.needs_redraw() {
                        self.request_redraw();
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                // Run simulation steps based on elapsed wall time
                let now = Instant::now();
                let elapsed = now.duration_since(self.last_frame_time).as_secs_f64();
                self.last_frame_time = now;
                self.editor.step_simulation(elapsed);

                if self.editor.needs_redraw() {
                    self.editor.clear_redraw_flag();
                    let preview = self.editor.preview_wire();
                    let selection = self.editor.selected_wire();
                    let hover = self.editor.hover_indicator;
                    let snap = self.editor.snap_indicator;
                    let sim_active = self.editor.sim_has_run;
                    if let Some(state) = &mut self.render_state {
                        state.render(
                            &self.editor.camera,
                            &self.editor.circuit,
                            preview,
                            selection,
                            hover,
                            snap,
                            sim_active,
                            self.editor.sim_running,
                        );
                    }
                }

                // Keep animating while sim is running
                if self.editor.sim_running {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            _ => {}
        }
    }
}

fn main() {
    env_logger::init();
    let event_loop = EventLoop::new().expect("failed to create event loop");
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("event loop error");
}
