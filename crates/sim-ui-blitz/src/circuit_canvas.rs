//! Circuit canvas component — placeholder element in the DOM.
//!
//! The actual rendering is done by the wgpu surface on the parent window
//! (see gpu.rs). This component just provides the transparent HTML element
//! that the wgpu content shows through.

use std::sync::{Arc, Mutex};

use dioxus::prelude::*;

use sim_editor::editor::EditorState;

/// Zoom factor per discrete scroll line (Cmd+scroll).
pub const ZOOM_FACTOR_PER_LINE: f64 = 1.025;

/// Dioxus component that provides the canvas area in the DOM.
/// The wgpu surface renders underneath this transparent element.
#[component]
pub fn CircuitCanvas(editor: Signal<Arc<Mutex<EditorState>>>) -> Element {
    rsx! {
        div {
            id: "circuit-canvas",
            // Transparent — wgpu shows through from the parent window
        }
    }
}
