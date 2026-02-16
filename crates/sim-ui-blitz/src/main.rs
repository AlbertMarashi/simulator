mod canvas;
mod circuit_canvas;
mod gpu;
mod icons;
mod panel;
mod sidebar;
mod status_bar;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use dioxus::desktop::tao::event::{ElementState, Event as WryEvent};
use dioxus::desktop::tao::keyboard::{Key as TaoKey, ModifiersState};
use dioxus::desktop::{use_wry_event_handler, window, Config, tao::window::WindowBuilder};
use dioxus::prelude::*;

use canvas::CanvasArea;
use gpu::Gpu;
use panel::Panel;
use sidebar::Sidebar;
use sim_editor::editor::EditorState;
use status_bar::StatusBar;

const VARIABLES_CSS: Asset = asset!("/assets/variables.css");
const STYLES_CSS: Asset = asset!("/assets/styles.css");

#[component]
fn App() -> Element {
    let tool = use_signal(|| "wire");
    let view_mode = use_signal(|| "voltage");
    let editor = use_signal(|| Arc::new(Mutex::new(EditorState::new(1200.0, 800.0))));
    // Bumped whenever editor state changes — components read this to re-render.
    let mut tick: Signal<u64> = use_signal(|| 0);
    // Track wall clock for time-based simulation stepping.
    let last_frame_time: Arc<Mutex<Instant>> = use_signal(|| Arc::new(Mutex::new(Instant::now())))();

    let gpu: Arc<Gpu> = consume_context();

    // Sync surface size on first load — the window may not be fully laid out
    // when Gpu::new() reads inner_size(), causing blurriness until resize.
    let gpu_init = gpu.clone();
    use_effect(move || {
        let size = window().window.inner_size();
        gpu_init.resize(size.width, size.height);
        window().window.request_redraw();
    });

    // Track modifier keys at native level (WKWebView eats Cmd+key combos).
    let modifiers: Arc<Mutex<ModifiersState>> = Arc::new(Mutex::new(ModifiersState::empty()));

    // Handle window events — resize + keyboard + redraw
    use_wry_event_handler(move |event, _| {
        use dioxus::desktop::tao::event::WindowEvent;

        match event {
            WryEvent::WindowEvent {
                event: WindowEvent::ModifiersChanged(mods),
                ..
            } => {
                if let Ok(mut m) = modifiers.lock() {
                    *m = *mods;
                }
            }
            WryEvent::WindowEvent {
                event: WindowEvent::KeyboardInput { event: key_event, .. },
                ..
            } if key_event.state == ElementState::Pressed => {
                let mods = modifiers.lock().map(|m| *m).unwrap_or(ModifiersState::empty());
                let mut handled = false;
                if let Ok(mut ed) = editor().lock() {
                    match &key_event.logical_key {
                        TaoKey::Character(c) if &**c == "z" && mods.super_key() => {
                            if mods.shift_key() { ed.redo(); } else { ed.undo(); }
                            handled = true;
                        }
                        TaoKey::Character(c) if &**c == "v" && !mods.super_key() => {
                            ed.set_voltage_source(3.3);
                            handled = true;
                        }
                        TaoKey::Character(c) if &**c == "g" && !mods.super_key() => {
                            ed.set_voltage_source(0.0);
                            handled = true;
                        }
                        _ => {}
                    }
                }
                if handled {
                    { let t = *tick.peek(); tick.set(t + 1); }
                    window().window.request_redraw();
                }
            }
            WryEvent::WindowEvent {
                event: WindowEvent::Resized(new_size),
                ..
            } => {
                gpu.resize(new_size.width, new_size.height);
                window().window.request_redraw();
            }
            WryEvent::RedrawRequested(_) => {
                // Compute real elapsed time since last frame
                let elapsed = if let Ok(mut last) = last_frame_time.lock() {
                    let now = Instant::now();
                    let dt = now.duration_since(*last).as_secs_f64();
                    *last = now;
                    dt
                } else {
                    1.0 / 60.0 // fallback
                };

                if let Ok(mut ed) = editor().lock() {
                    let was_running = ed.sim_running;
                    if ed.step_simulation(elapsed) {
                        { let t = *tick.peek(); tick.set(t + 1); }
                    }

                    gpu.render(
                        &ed.camera,
                        &ed.circuit,
                        ed.preview_wire(),
                        ed.selected_wire(),
                        ed.hover_indicator,
                        ed.snap_indicator,
                        ed.sim_has_run,
                        ed.transistor_channel_preview(),
                        ed.transistor_pending_channel(),
                        ed.transistor_gate_preview_line(),
                        ed.toggle_node_ids(),
                    );

                    if was_running {
                        window().window.request_redraw();
                    }
                }
            }
            _ => {}
        }
    });

    rsx! {
        document::Link { rel: "stylesheet", href: VARIABLES_CSS }
        document::Link { rel: "stylesheet", href: STYLES_CSS }
        div {
            id: "app",
            Sidebar { tool }
            CanvasArea { view_mode, editor, tick, tool }
            Panel { editor, tick }
            StatusBar { editor, tool, tick }
        }
    }
}

fn custom_menu_bar() -> muda::Menu {
    use muda::{Menu, PredefinedMenuItem, Submenu};

    let menu = Menu::new();

    let window_menu = Submenu::new("Window", true);
    window_menu
        .append_items(&[
            &PredefinedMenuItem::fullscreen(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(None),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::maximize(None),
            &PredefinedMenuItem::minimize(None),
            &PredefinedMenuItem::close_window(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::quit(None),
        ])
        .unwrap();

    // Edit menu WITHOUT undo/redo — we handle those ourselves.
    let edit_menu = Submenu::new("Edit", true);
    edit_menu
        .append_items(&[
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::select_all(None),
        ])
        .unwrap();

    menu.append_items(&[&window_menu, &edit_menu]).unwrap();

    #[cfg(target_os = "macos")]
    window_menu.set_as_windows_menu_for_nsapp();

    menu
}

fn main() {
    let config = Config::new()
        .with_window(WindowBuilder::new().with_transparent(true))
        .with_menu(custom_menu_bar())
        .with_on_window(|win, dom| {
            let gpu = Arc::new(Gpu::new(win));
            gpu.render_clear();
            dom.provide_root_context(gpu);
        })
        .with_as_child_window();

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(App);
}
