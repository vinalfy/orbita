//! Kartu ringkas saran Orbit untuk Kotak Orbit di Beranda.

use dioxus::prelude::*;

use crate::components::icons::Icon;
use crate::components::status_badge::StatusBadge;
use crate::model::SaranOrbit;

#[component]
pub fn SaranCard(saran: SaranOrbit, on_open: EventHandler<String>) -> Element {
    let id = saran.id.clone();
    let nama = if saran.student_nama.trim().is_empty() {
        "Siswa".to_string()
    } else {
        saran.student_nama.clone()
    };
    let meta = if saran.kelas.trim().is_empty() {
        String::new()
    } else {
        format!("Kelas {}", saran.kelas)
    };

    rsx! {
        button {
            class: "saran-card",
            r#type: "button",
            onclick: move |_| on_open.call(id.clone()),
            div { class: "saran-card-top",
                span { class: "saran-card-name", "{nama}" }
                StatusBadge {
                    label: saran.status.label().to_string(),
                    variant: saran.status.badge_variant(),
                }
            }
            if !meta.is_empty() {
                span { class: "saran-card-kelas", "{meta}" }
            }
            p { class: "saran-card-ringkasan", "{saran.ringkasan}" }
            span { class: "saran-card-link",
                span { "Buka saran" }
                {Icon("chevron_right", 18)}
            }
        }
    }
}
