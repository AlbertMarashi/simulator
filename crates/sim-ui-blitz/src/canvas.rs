use std::rc::Rc;
use std::sync::{Arc, Mutex};

use dioxus::desktop::window;
use dioxus::prelude::*;

use crate::circuit_canvas::{CircuitCanvas, ZOOM_FACTOR_PER_LINE};
use crate::gpu::Gpu;
use sim_editor::editor::EditorState;

/// Pixels of scroll delta treated as one "line" for panning.
const PIXELS_PER_LINE: f64 = 40.0;

/// Read the canvas container's client rect and update the GPU viewport + editor camera.
async fn sync_canvas_rect(
    mounted: &Option<Rc<MountedData>>,
    gpu: &Arc<Gpu>,
    editor: &Signal<Arc<Mutex<EditorState>>>,
    canvas_origin: &mut Signal<(f64, f64)>,
) {
    let Some(el) = mounted.as_ref() else { return };
    let Ok(rect) = el.get_client_rect().await else { return };

    let scale = window().window.scale_factor();
    let x = (rect.origin.x * scale) as u32;
    let y = (rect.origin.y * scale) as u32;
    let w = (rect.size.width * scale) as u32;
    let h = (rect.size.height * scale) as u32;

    gpu.set_canvas_rect(x, y, w, h);
    canvas_origin.set((rect.origin.x, rect.origin.y));

    if let Ok(mut ed) = editor().lock() {
        ed.set_screen_size(w as f64, h as f64, scale);
    }

    window().window.request_redraw();
}

#[component]
pub fn CanvasArea(
    view_mode: Signal<&'static str>,
    editor: Signal<Arc<Mutex<EditorState>>>,
    mut tick: Signal<u64>,
    mut tool: Signal<&'static str>,
) -> Element {
    let mut mouse_press_pos: Signal<Option<(f64, f64)>> = use_signal(|| None);
    let mut last_cursor_pos: Signal<(f64, f64)> = use_signal(|| (0.0, 0.0));
    let mut is_panning: Signal<bool> = use_signal(|| false);
    let mut canvas_mounted: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let mut canvas_origin: Signal<(f64, f64)> = use_signal(|| (0.0, 0.0));

    let gpu: Arc<Gpu> = consume_context();
    let gpu_mount = gpu.clone();
    let gpu_resize = gpu.clone();

    rsx! {
        div { id: "center",
            ViewTabs { view_mode }

            div {
                id: "canvas-container",
                tabindex: 0,
                onkeydown: move |evt: KeyboardEvent| {
                    let key = evt.key();
                    let mods = evt.modifiers();
                    if let Ok(mut ed) = editor().lock() {
                        match key {
                            Key::Escape => ed.escape(),
                            Key::Backspace | Key::Delete => ed.delete_selected(),
                            Key::Character(ref c) if c.as_str() == "z" && mods.meta() => {
                                if mods.shift() { ed.redo(); } else { ed.undo(); }
                            }
                            Key::Character(ref c) if c.as_str() == "v" && !mods.meta() => {
                                ed.set_voltage_source(3.3);
                            }
                            Key::Character(ref c) if c.as_str() == "g" && !mods.meta() => {
                                ed.set_voltage_source(0.0);
                            }
                            Key::Character(ref c) if c.as_str() == " " => {
                                ed.toggle_simulation();
                            }
                            Key::Character(ref c) if c.as_str() == "]" => {
                                ed.adjust_sim_speed(true);
                            }
                            Key::Character(ref c) if c.as_str() == "[" => {
                                ed.adjust_sim_speed(false);
                            }
                            Key::Character(ref c) if c.as_str() == "=" || c.as_str() == "+" => {
                                let cx = ed.camera.screen_width / 2.0;
                                let cy = ed.camera.screen_height / 2.0;
                                ed.zoom_toward(cx, cy, ZOOM_FACTOR_PER_LINE.powf(3.0));
                            }
                            Key::Character(ref c) if c.as_str() == "-" && !mods.meta() => {
                                let cx = ed.camera.screen_width / 2.0;
                                let cy = ed.camera.screen_height / 2.0;
                                ed.zoom_toward(cx, cy, ZOOM_FACTOR_PER_LINE.powf(-3.0));
                            }
                            Key::Character(ref c) if c.as_str() == "t" && !mods.meta() => {
                                tool.set("transistor");
                                ed.set_tool("transistor");
                            }
                            Key::Character(ref c) if c.as_str() == "w" && !mods.meta() => {
                                tool.set("wire");
                                ed.set_tool("wire");
                            }
                            _ => {}
                        }
                    }
                    { let t = *tick.peek(); tick.set(t + 1); }
                    window().window.request_redraw();
                },
                onmounted: move |cx| {
                    canvas_mounted.set(Some(cx.data()));
                    let gpu = gpu_mount.clone();
                    spawn(async move {
                        sync_canvas_rect(&canvas_mounted(), &gpu, &editor, &mut canvas_origin).await;
                    });
                },
                onresize: move |_| {
                    let gpu = gpu_resize.clone();
                    spawn(async move {
                        sync_canvas_rect(&canvas_mounted(), &gpu, &editor, &mut canvas_origin).await;
                    });
                },
                onclick: move |evt: MouseEvent| {
                    let pos = evt.page_coordinates();
                    let (ox, oy) = canvas_origin();
                    if let Ok(mut ed) = editor().lock() {
                        ed.set_tool(tool());
                        ed.handle_click(pos.x - ox, pos.y - oy);
                    }
                    { let t = *tick.peek(); tick.set(t + 1); }
                    window().window.request_redraw();
                },
                onmousedown: move |evt: MouseEvent| {
                    let pos = evt.page_coordinates();
                    let (ox, oy) = canvas_origin();
                    let (x, y) = (pos.x - ox, pos.y - oy);
                    match evt.trigger_button() {
                        Some(dioxus::html::input_data::MouseButton::Primary) => {
                            mouse_press_pos.set(Some((x, y)));
                        }
                        Some(dioxus::html::input_data::MouseButton::Auxiliary) => {
                            is_panning.set(true);
                        }
                        _ => {}
                    }
                },
                onmouseup: move |evt: MouseEvent| {
                    match evt.trigger_button() {
                        Some(dioxus::html::input_data::MouseButton::Primary) => {
                            mouse_press_pos.set(None);
                        }
                        Some(dioxus::html::input_data::MouseButton::Auxiliary) => {
                            is_panning.set(false);
                        }
                        _ => {}
                    }
                },
                onmousemove: move |evt: MouseEvent| {
                    let pos = evt.page_coordinates();
                    let (ox, oy) = canvas_origin();
                    let (px, py) = (pos.x - ox, pos.y - oy);
                    let (lx, ly) = last_cursor_pos();
                    if is_panning() {
                        let dx = px - lx;
                        let dy = py - ly;
                        if let Ok(mut ed) = editor().lock() {
                            ed.pan(dx, dy);
                        }
                    }
                    last_cursor_pos.set((px, py));
                    if let Ok(mut ed) = editor().lock() {
                        ed.set_tool(tool());
                        ed.handle_cursor_move(px, py);
                    }
                    window().window.request_redraw();
                },
                onwheel: move |evt: WheelEvent| {
                    let delta = evt.delta();
                    let (dx_px, dy_px): (f64, f64) = match delta {
                        dioxus::html::geometry::WheelDelta::Pixels(pos) => (-pos.x, -pos.y),
                        dioxus::html::geometry::WheelDelta::Lines(pos) => {
                            (-pos.x * PIXELS_PER_LINE, -pos.y * PIXELS_PER_LINE)
                        }
                        dioxus::html::geometry::WheelDelta::Pages(pos) => {
                            (-pos.x * PIXELS_PER_LINE * 10.0, -pos.y * PIXELS_PER_LINE * 10.0)
                        }
                    };
                    if let Ok(mut ed) = editor().lock() {
                        let mods = evt.modifiers();
                        if mods.meta() {
                            let lines: f64 = dy_px / PIXELS_PER_LINE;
                            if lines.abs() > 0.01 {
                                let (cx, cy) = last_cursor_pos();
                                let factor = ZOOM_FACTOR_PER_LINE.powf(lines);
                                ed.zoom_toward(cx, cy, factor);
                            }
                        } else if ed.is_selected() || ed.is_drawing() {
                            ed.handle_scroll_thickness(dy_px);
                        } else if mods.shift() {
                            let pan_x: f64 =
                                if dx_px.abs() > dy_px.abs() { dx_px } else { dy_px };
                            if pan_x.abs() > 0.1 {
                                ed.pan(pan_x, 0.0);
                            }
                        } else if dy_px.abs() > 0.1 || dx_px.abs() > 0.1 {
                            ed.pan(dx_px, dy_px);
                        }
                    }
                    { let t = *tick.peek(); tick.set(t + 1); }
                    window().window.request_redraw();
                },
                CircuitCanvas { editor }
            }

            ScaleLegend { editor, tick }
            Hints {}
        }
    }
}

#[component]
fn ViewTabs(view_mode: Signal<&'static str>) -> Element {
    rsx! {
        div { class: "view-tabs",
            ViewTabButton { view_mode, name: "voltage", label: "Voltage" }
            ViewTabButton { view_mode, name: "current", label: "Current" }
            ViewTabButton { view_mode, name: "resistance", label: "Resistance" }
            ViewTabButton { view_mode, name: "material", label: "Material" }
        }
    }
}

#[component]
fn ViewTabButton(
    view_mode: Signal<&'static str>,
    name: &'static str,
    label: &'static str,
) -> Element {
    rsx! {
        button {
            class: if view_mode() == name { "active" } else { "" },
            onclick: move |_| view_mode.set(name),
            "{label}"
        }
    }
}

#[component]
fn ScaleLegend(editor: Signal<Arc<Mutex<EditorState>>>, tick: Signal<u64>) -> Element {
    // Reading tick subscribes this component to state changes.
    let _ = tick();

    let (bar_width, scale_text) = if let Ok(ed) = editor().lock() {
        let (_minor_m, major_m) = sim_editor::grid::compute_grid_spacing(ed.camera.zoom);
        let major_px = major_m * ed.camera.zoom;
        (major_px, sim_editor::grid::format_length(major_m))
    } else {
        (60.0, "—".to_string())
    };

    let bar_style = format!("width: {bar_width:.1}px");

    rsx! {
        div { class: "scale-legend",
            div { class: "scale-bar-container", style: "{bar_style}",
                div { class: "scale-tick" }
                div { class: "scale-bar" }
                div { class: "scale-tick" }
            }
            span { class: "scale-value", "{scale_text}" }
        }
    }
}

#[component]
fn Hints() -> Element {
    rsx! {
        div { class: "hints",
            HintRow { key_name: "Click", label: "place node" }
            HintRow { key_name: "Scroll", label: "zoom / wire width" }
            HintRow { key_name: "Drag", label: "pan" }
        }
    }
}

#[component]
fn HintRow(key_name: &'static str, label: &'static str) -> Element {
    rsx! {
        div { class: "hint-row",
            span { class: "kbd", "{key_name}" }
            span { class: "hint-label", "{label}" }
        }
    }
}
