use dioxus::prelude::*;

use crate::icons::*;

#[component]
pub fn Sidebar(tool: Signal<&'static str>) -> Element {
    rsx! {
        div { class: "sidebar",
            div { class: "logo-mark", "A" }

            SidebarButton { tool, name: "wire", title: "Wire (W)", icon: rsx! { IconWire {} } }
            SidebarButton { tool, name: "transistor", title: "Transistor (T)", icon: rsx! { IconTransistor {} } }
            SidebarButton { tool, name: "capacitor", title: "Capacitor (C)", icon: rsx! { IconCapacitor {} } }
            SidebarButton { tool, name: "resistor", title: "Resistor (R)", icon: rsx! { IconResistor {} } }

            div { class: "sep" }

            SidebarButton { tool, name: "select", title: "Select (V)", icon: rsx! { IconSelect {} } }
            SidebarButton { tool, name: "delete", title: "Delete (X)", icon: rsx! { IconDelete {} } }

            div { class: "spacer" }
            button { title: "Settings", IconSettings {} }
        }
    }
}

#[component]
fn SidebarButton(
    tool: Signal<&'static str>,
    name: &'static str,
    title: &'static str,
    icon: Element,
) -> Element {
    rsx! {
        button {
            class: if tool() == name { "active" } else { "" },
            onclick: move |_| tool.set(name),
            title: title,
            {icon}
        }
    }
}
