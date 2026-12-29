//! Layar "Hari Ini": siswa yang perlu perhatian, dikelompokkan per alasan.

use dioxus::prelude::*;

use crate::components::attention::AttentionList;
use crate::components::demo_note::DemoNote;

#[component]
pub fn HariIni() -> Element {
    rsx! {
        div { class: "screen-stack",
            div { class: "screen-head",
                h2 { class: "screen-heading", "Perlu perhatian hari ini" }
                p { class: "screen-sub", "Ketuk siswa untuk melihat riwayatnya." }
            }
            AttentionList {}
            DemoNote {}
        }
    }
}
