//! Tab bar horizontal untuk profil siswa. Bisa digulir mendatar di layar sempit.

use dioxus::prelude::*;

#[component]
pub fn TabBar(active: String, tabs: Vec<String>, on_select: EventHandler<String>) -> Element {
    rsx! {
        div { class: "tab-bar", role: "tablist", "aria-label": "Tab profil siswa",
            for tab in tabs {
                {
                    let is_active = tab == active;
                    let value = tab.clone();
                    rsx! {
                        button {
                            key: "{tab}",
                            class: if is_active { "tab tab--active" } else { "tab" },
                            r#type: "button",
                            role: "tab",
                            "aria-selected": if is_active { "true" } else { "false" },
                            onclick: move |_| on_select.call(value.clone()),
                            "{tab}"
                        }
                    }
                }
            }
        }
    }
}
