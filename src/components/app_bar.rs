//! Top app bar: tombol kembali opsional + judul halaman + aksi (mis. avatar profil).

use dioxus::prelude::*;

use crate::components::icons::Icon;

#[component]
pub fn AppBar(
    title: String,
    on_back: Option<EventHandler<MouseEvent>>,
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
            h1 { class: "app-bar-title", "{title}" }
            div { class: "app-bar-actions", {children} }
        }
    }
}
