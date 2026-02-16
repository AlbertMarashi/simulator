use std::sync::{Arc, Mutex};

use dioxus::desktop::window;
use dioxus::prelude::*;

use crate::icons::*;
use sim_editor::editor::EditorState;

/// Format simulation time in human-readable units.
fn format_sim_time(seconds: f64) -> String {
    if seconds == 0.0 {
        return "t = 0 s".to_string();
    }
    let abs = seconds.abs();
    let (scale, unit) = if abs >= 1.0 {
        (1.0, "s")
    } else if abs >= 1e-3 {
        (1e-3, "ms")
    } else if abs >= 1e-6 {
        (1e-6, "μs")
    } else if abs >= 1e-9 {
        (1e-9, "ns")
    } else {
        (1e-12, "ps")
    };
    let value = seconds / scale;
    format!("t = {value:.2} {unit}")
}

#[component]
pub fn Panel(editor: Signal<Arc<Mutex<EditorState>>>, tick: Signal<u64>) -> Element {
    rsx! {
        div { class: "panel",
            SimulationSection { editor, tick }
            PropertiesSection {}
            LayersSection {}
        }
    }
}

#[component]
fn SimulationSection(editor: Signal<Arc<Mutex<EditorState>>>, mut tick: Signal<u64>) -> Element {
    // Reading tick subscribes this component to state changes.
    let _ = tick();

    let (sim_running, sim_time_str, speed_str) = if let Ok(ed) = editor().lock() {
        (
            ed.sim_running,
            format_sim_time(ed.circuit.sim_time()),
            ed.format_sim_speed(),
        )
    } else {
        (false, "t = 0 s".to_string(), "100ns/s".to_string())
    };

    let play_label = if sim_running { "Pause" } else { "Run" };
    let play_class = if sim_running { "play-btn active" } else { "play-btn" };

    rsx! {
        div { class: "panel-section",
            div { class: "panel-section-header", "Simulation" }
            div { class: "sim-transport",
                button {
                    class: "{play_class}",
                    title: "{play_label}",
                    onclick: move |_| {
                        if let Ok(mut ed) = editor().lock() {
                            ed.toggle_simulation();
                        }
                        { let t = *tick.peek(); tick.set(t + 1); }
                        window().window.request_redraw();
                    },
                    if sim_running { IconPause {} } else { IconPlay {} }
                }
                button {
                    title: "Step",
                    onclick: move |_| {
                        if let Ok(mut ed) = editor().lock() {
                            ed.step_simulation_once();
                        }
                        { let t = *tick.peek(); tick.set(t + 1); }
                        window().window.request_redraw();
                    },
                    IconStep {}
                }
                button {
                    title: "Reset",
                    onclick: move |_| {
                        if let Ok(mut ed) = editor().lock() {
                            ed.circuit.reset_voltages();
                            ed.sim_running = false;
                            ed.sim_has_run = false;
                        }
                        { let t = *tick.peek(); tick.set(t + 1); }
                        window().window.request_redraw();
                    },
                    IconReset {}
                }
                span { class: "sim-time", "{sim_time_str}" }
            }
            div { class: "speed-controls",
                button {
                    class: "speed-btn",
                    onclick: move |_| {
                        if let Ok(mut ed) = editor().lock() {
                            ed.adjust_sim_speed(false);
                        }
                        { let t = *tick.peek(); tick.set(t + 1); }
                    },
                    "−"
                }
                span { class: "speed-value", "{speed_str}" }
                button {
                    class: "speed-btn",
                    onclick: move |_| {
                        if let Ok(mut ed) = editor().lock() {
                            ed.adjust_sim_speed(true);
                        }
                        { let t = *tick.peek(); tick.set(t + 1); }
                    },
                    "+"
                }
            }
        }
    }
}

#[component]
fn PropertiesSection() -> Element {
    rsx! {
        div { class: "panel-section",
            div { class: "panel-section-header", "Properties" }
            div { class: "prop-grid",
                PropItem { label: "Material", value: "Copper", color: "copper" }
                PropItemWithUnit { label: "Resistivity", value: "1.68e-8", unit: "Ω·m" }
            }
        }
    }
}

#[component]
fn LayersSection() -> Element {
    rsx! {
        div { class: "panel-section",
            div { class: "panel-section-header", "Layers" }
            LayerRow { color: "var(--copper)", name: "Copper wires", count: "—" }
            LayerRow { color: "var(--accent)", name: "Transistors", count: "—" }
            LayerRow { color: "var(--yellow)", name: "Capacitors", count: "—" }
        }
    }
}

// ── Sub-components ──

#[component]
fn PropItem(
    label: &'static str,
    value: &'static str,
    #[props(default)] color: &'static str,
) -> Element {
    let class = if color.is_empty() {
        "prop-value".to_string()
    } else {
        format!("prop-value {color}")
    };
    rsx! {
        div { class: "prop-item",
            span { class: "prop-label", "{label}" }
            span { class: "{class}", "{value}" }
        }
    }
}

#[component]
fn PropItemWithUnit(
    label: &'static str,
    value: &'static str,
    unit: &'static str,
    #[props(default)] color: &'static str,
) -> Element {
    let class = if color.is_empty() {
        "prop-value".to_string()
    } else {
        format!("prop-value {color}")
    };
    rsx! {
        div { class: "prop-item",
            span { class: "prop-label", "{label}" }
            span { class: "{class}",
                "{value} "
                span { class: "prop-unit", "{unit}" }
            }
        }
    }
}

#[component]
fn LayerRow(color: &'static str, name: &'static str, count: &'static str) -> Element {
    rsx! {
        div { class: "layer-row",
            IconEye {}
            span { class: "layer-dot", style: "background: {color}" }
            span { class: "layer-name", "{name}" }
            span { class: "layer-count", "{count}" }
        }
    }
}
