use dioxus::prelude::*;

#[component]
pub fn IconWire() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round",
            line { x1: "5", y1: "19", x2: "19", y2: "5" }
            circle { cx: "5", cy: "19", r: "2" }
            circle { cx: "19", cy: "5", r: "2" }
        }
    }
}

#[component]
pub fn IconTransistor() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round",
            path { d: "M8 6v12" }
            path { d: "M12 8v8" }
            path { d: "M16 6v12" }
        }
    }
}

#[component]
pub fn IconCapacitor() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round",
            line { x1: "9", y1: "6", x2: "9", y2: "18" }
            line { x1: "15", y1: "6", x2: "15", y2: "18" }
            line { x1: "3", y1: "12", x2: "9", y2: "12" }
            line { x1: "15", y1: "12", x2: "21", y2: "12" }
        }
    }
}

#[component]
pub fn IconResistor() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round", "stroke-linejoin": "round",
            path { d: "M3 12h3l2-4 2 8 2-8 2 8 2-4h3" }
        }
    }
}

#[component]
pub fn IconSelect() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round",
            path { d: "M5 3l14 9-7 2-3 7z" }
        }
    }
}

#[component]
pub fn IconDelete() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "1.5", "stroke-linecap": "round",
            line { x1: "7", y1: "7", x2: "17", y2: "17" }
            line { x1: "17", y1: "7", x2: "7", y2: "17" }
        }
    }
}

#[component]
pub fn IconSettings() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "1.5",
            circle { cx: "12", cy: "12", r: "3" }
            path { d: "M12 1v2m0 18v2m11-11h-2M3 12H1m16.36-5.64l-1.42 1.42M7.05 16.95l-1.42 1.42m12.73 0l-1.42-1.42M7.05 7.05L5.63 5.63" }
        }
    }
}

#[component]
pub fn IconPause() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "currentColor", stroke: "none",
            rect { x: "5", y: "3", width: "4", height: "18", rx: "1" }
            rect { x: "15", y: "3", width: "4", height: "18", rx: "1" }
        }
    }
}

#[component]
pub fn IconPlay() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "currentColor", stroke: "none",
            polygon { points: "6,3 20,12 6,21" }
        }
    }
}

#[component]
pub fn IconStep() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "currentColor", stroke: "none",
            polygon { points: "4,3 16,12 4,21" }
            rect { x: "17", y: "3", width: "3", height: "18", rx: "1" }
        }
    }
}

#[component]
pub fn IconReset() -> Element {
    rsx! {
        svg { class: "icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round", "stroke-linejoin": "round",
            path { d: "M3 12a9 9 0 1 1 3 6.9" }
            path { d: "M3 21v-6h6" }
        }
    }
}

#[component]
pub fn IconEye() -> Element {
    rsx! {
        svg { class: "eye-icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": "1.5",
            path { d: "M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" }
            circle { cx: "12", cy: "12", r: "3" }
        }
    }
}
