//! Top app bar: tombol kembali opsional, judul, subjudul opsional, dan aksi.

use dioxus::prelude::*;

use crate::components::icons::Icon;

#[component]
pub fn AppBar(
    title: String,
    #[props(default)] subtitle: Option<String>,
    #[props(default)] on_back: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let back_btn = on_back.map(|on_back| {
        rsx! {
            button {
                class: "icon-btn",
                r#type: "button",
                "aria-label": "Kembali",
                onclick: move |evt| on_back.call(evt),
                {Icon("back", 24)}
            }
        }
    });

    rsx! {
        header { class: "app-bar",
            {back_btn}
            div { class: "app-bar-heading",
                h1 { class: "app-bar-title", "{title}" }
                if let Some(sub) = subtitle {
                    if !sub.trim().is_empty() {
                        span { class: "app-bar-sub", "{sub}" }
                    }
                }
            }
            div { class: "app-bar-actions", {children} }
        }
    }
}
