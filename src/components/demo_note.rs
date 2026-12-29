//! Penanda data contoh: menegaskan bahwa semua nama dan data di aplikasi fiktif.

use dioxus::prelude::*;

use crate::components::icons::Icon;

#[component]
pub fn DemoNote() -> Element {
    rsx! {
        p { class: "demo-note",
            span { class: "demo-note-icon", {Icon("info", 16)} }
            span { "Data contoh. Semua nama, nomor, dan catatan di aplikasi ini fiktif." }
        }
    }
}
