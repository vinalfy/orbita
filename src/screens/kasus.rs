//! Layar "Kasus" (BK): daftar kasus aktif dan selesai. Hanya BK yang bisa membuka layar ini.

use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::badge::Badge;
use crate::components::icons::Icon;
use crate::state::use_app_state;

#[component]
pub fn KasusList() -> Element {
    let mut st = use_app_state();
    let mut cases = {
        let data = st.data.read();
        let mut list: Vec<_> = data
            .kasus
            .iter()
            .map(|k| {
                let student = data.student(&k.student_id).cloned();
                (k.clone(), student)
            })
            .collect();
        // Kasus aktif tampil lebih dulu, lalu yang selesai.
        list.sort_by_key(|(k, _)| if k.status == "Selesai" { 1 } else { 0 });
        list
    };

    if cases.is_empty() {
        return rsx! {
            div { class: "screen-stack",
                div { class: "empty-state",
                    {Icon("shield", 24)}
                    p { class: "empty-title", "Belum ada kasus." }
                    p { class: "empty-text",
                        "Kasus yang ditangani BK akan muncul di sini beserta sesi konselingnya."
                    }
                }
            }
        };
    }

    rsx! {
        div { class: "screen-stack",
            div { class: "screen-head",
                h2 { class: "screen-heading", "Kasus bimbingan" }
                p { class: "screen-sub", "Ketuk kasus untuk melihat sesi konseling dan menandai selesai." }
            }

            div { class: "card-list",
                for (k, student) in cases.drain(..) {
                    button {
                        key: "{k.id}",
                        class: "attention-item kasus-item",
                        r#type: "button",
                        onclick: {
                            let id = k.id.clone();
                            move |_| st.open_kasus(id.clone())
                        },
                        if let Some(s) = student.clone() {
                            Avatar { name: s.name.clone(), size: 40 }
                        }
                        span { class: "attention-main",
                            span { class: "attention-name", "{k.judul}" }
                            span { class: "attention-tags",
                                if k.status == "Selesai" {
                                    Badge { status: "success", "Selesai" }
                                } else {
                                    Badge { status: "info", "Aktif" }
                                }
                                if let Some(s) = student {
                                    span { class: "attention-kelas", "{s.name} · Kelas {s.kelas}" }
                                }
                            }
                            span { class: "attention-detail num",
                                "{k.sesi_konseling.len()} sesi konseling"
                            }
                        }
                        span { class: "attention-chevron", {Icon("chevron_right", 18)} }
                    }
                }
            }
        }
    }
}
