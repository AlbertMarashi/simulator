use std::sync::{Arc, Mutex};

use dioxus::prelude::*;

use sim_editor::editor::EditorState;

#[component]
pub fn StatusBar(
    editor: Signal<Arc<Mutex<EditorState>>>,
    tool: Signal<&'static str>,
    tick: Signal<u64>,
) -> Element {
    // Reading tick subscribes this component to state changes.
    let _ = tick();

    let (node_count, wire_count, status) = if let Ok(ed) = editor().lock() {
        let status = if ed.sim_running { "Simulating" } else { "Ready" };
        (ed.circuit.node_count(), ed.circuit.wire_count(), status)
    } else {
        (0, 0, "Ready")
    };

    rsx! {
        div { class: "status-bar",
            span {
                span { class: "dot" }
                "{status}"
            }
            span { "{node_count} nodes" }
            span { "{wire_count} wires" }
            div { class: "spacer" }
            span { "{tool()}" }
        }
    }
}
