mod camera;
mod grid;
mod renderer;

use camera::Camera;
use renderer::RenderState;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

/// Zoom factor per discrete scroll line (mouse wheel click).
/// Smaller than the typical browser 1.15 because macOS trackpad
/// fires PixelDelta events with larger accumulated values.
const ZOOM_FACTOR_PER_LINE: f64 = 1.025;

struct App {
    render_state: Option<RenderState>,
    window: Option<Arc<Window>>,
    camera: Camera,
    is_dragging: bool,
    last_cursor_pos: (f64, f64),
    needs_redraw: bool,
}

impl App {
    fn new() -> Self {
        Self {
            render_state: None,
            window: None,
            camera: Camera::new(800.0, 600.0),
            is_dragging: false,
            last_cursor_pos: (0.0, 0.0),
            needs_redraw: true,
        }
    }

    fn request_redraw(&mut self) {
        self.needs_redraw = true;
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

        let attrs = Window::default_attributes().with_title("AutoSynth Simulator");
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create window"),
        );
        let render_state = pollster::block_on(RenderState::new(window.clone()));

        let size = window.inner_size();
        let scale = window.scale_factor();
        self.camera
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
                self.camera
                    .set_screen_size(new_size.width as f64, new_size.height as f64, scale);
                self.request_redraw();
            }
            WindowEvent::MouseInput { state, button, .. } => {
                // Left click + drag = pan (like HTML mockup's alt/meta+drag)
                if button == MouseButton::Left || button == MouseButton::Middle {
                    self.is_dragging = state == ElementState::Pressed;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (px, py) = (position.x, position.y);
                if self.is_dragging {
                    let dx = px - self.last_cursor_pos.0;
                    let dy = py - self.last_cursor_pos.1;
                    self.camera.pan(dx, dy);
                    self.request_redraw();
                }
                self.last_cursor_pos = (px, py);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // Plain scroll = zoom toward cursor (matches HTML mockup).
                let (cx, cy) = self.last_cursor_pos;
                let lines = match delta {
                    MouseScrollDelta::PixelDelta(pos) => {
                        // Trackpad: convert pixel delta to lines.
                        // ~40 physical pixels per logical "line".
                        pos.y / 40.0
                    }
                    MouseScrollDelta::LineDelta(_x, y) => y as f64,
                };
                if lines.abs() > 0.01 {
                    let factor = ZOOM_FACTOR_PER_LINE.powf(lines);
                    self.camera.zoom_toward(cx, cy, factor);
                    self.request_redraw();
                }
            }
            WindowEvent::PinchGesture { delta, .. } => {
                // Trackpad pinch-to-zoom
                let factor = 1.0 + delta;
                let (cx, cy) = self.last_cursor_pos;
                self.camera.zoom_toward(cx, cy, factor);
                self.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if self.needs_redraw {
                    self.needs_redraw = false;
                    if let Some(state) = &self.render_state {
                        state.render(&self.camera);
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
