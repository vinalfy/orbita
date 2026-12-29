//! Bottom sheet: sheet dari bawah dengan backdrop, header, body scroll, dan footer tetap.
//! Footer berada di luar area scroll supaya tombol aksi tetap terlihat saat keyboard muncul.

use dioxus::prelude::*;

use crate::components::icons::Icon;

#[component]
pub fn BottomSheet(
    open: bool,
    title: String,
    on_close: EventHandler<MouseEvent>,
    children: Element,
    footer: Element,
) -> Element {
    if !open {
        return rsx! {};
    }

    rsx! {
        div { class: "sheet-layer",
            div {
                class: "sheet-backdrop",
                "aria-hidden": "true",
                onclick: move |evt| on_close.call(evt),
            }
            div {
                class: "sheet",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "{title}",
                div { class: "sheet-head",
                    h2 { class: "sheet-title", "{title}" }
                    button {
                        class: "icon-btn",
                        r#type: "button",
                        "aria-label": "Tutup {title}",
                        onclick: move |evt| on_close.call(evt),
                        {Icon("close", 22)}
                    }
                }
                div { class: "sheet-body", {children} }
                div { class: "sheet-footer", {footer} }
            }
        }
    }
}
