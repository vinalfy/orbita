//! Layar "Kelas Saya" (Wali Kelas): ringkasan kelas yang diampu dan siswa di dalamnya.

use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::badge::Badge;
use crate::components::demo_note::DemoNote;
use crate::components::icons::Icon;
use crate::model::{AppData, HARI_INI_DUMMY};
use crate::state::use_app_state;

struct KelasSnapshot {
    kelas: String,
    total: usize,
    absen_3x: usize,
    pelanggaran_hari_ini: usize,
    tl_belum: usize,
    siswa: Vec<Row>,
}

struct Row {
    id: String,
    name: String,
    tidak_hadir: u32,
    pelanggaran_hari_ini: bool,
    tl_belum: bool,
}

fn snapshot(data: &AppData) -> Option<KelasSnapshot> {
    let kelas = data.kelas_wali.clone()?;
    let siswa: Vec<Row> = data
        .students
        .iter()
        .filter(|s| s.kelas == kelas)
        .map(|s| {
            let tidak_hadir = data.absensi_for(&s.id).map(|a| a.tidak_hadir).unwrap_or(0);
            let pelanggaran_hari_ini = data
                .kejadian
                .iter()
                .any(|k| k.student_id == s.id && k.jenis == "Pelanggaran" && k.waktu.starts_with(HARI_INI_DUMMY));
            let tl_belum = data
                .tindak_lanjut
                .iter()
                .any(|t| t.student_id == s.id && !t.selesai);
            Row {
                id: s.id.clone(),
                name: s.name.clone(),
                tidak_hadir,
                pelanggaran_hari_ini,
                tl_belum,
            }
        })
        .collect();
    let total = siswa.len();
    let absen_3x = siswa.iter().filter(|r| r.tidak_hadir >= 3).count();
    let pelanggaran_hari_ini = siswa.iter().filter(|r| r.pelanggaran_hari_ini).count();
    let tl_belum = siswa.iter().filter(|r| r.tl_belum).count();
    Some(KelasSnapshot {
        kelas,
        total,
        absen_3x,
        pelanggaran_hari_ini,
        tl_belum,
        siswa,
    })
}

#[component]
pub fn KelasSaya() -> Element {
    let mut st = use_app_state();
    let snap = {
        let data = st.data.read();
        snapshot(&data)
    };

    let Some(k) = snap else {
        return rsx! {
            div { class: "screen-stack",
                div { class: "empty-state",
                    {Icon("users", 24)}
                    p { class: "empty-title", "Kelas belum ditetapkan." }
                    p { class: "empty-text",
                        "Akun wali kelas ini belum terhubung ke kelas mana pun di data contoh."
                    }
                }
                DemoNote {}
            }
        };
    };

    rsx! {
        div { class: "screen-stack",
            div { class: "screen-head",
                h2 { class: "screen-heading", "Kelas {k.kelas}" }
                p { class: "screen-sub", "Ringkasan kelas yang Anda ampu hari ini." }
            }

            div { class: "stat-grid",
                div { class: "card stat-card",
                    span { class: "stat-value num", "{k.total}" }
                    span { class: "stat-label", "Siswa" }
                }
                div { class: "card stat-card",
                    span { class: "stat-value num", "{k.absen_3x}" }
                    span { class: "stat-label", "Sering tidak hadir" }
                }
                div { class: "card stat-card",
                    span { class: "stat-value num", "{k.pelanggaran_hari_ini}" }
                    span { class: "stat-label", "Pelanggaran hari ini" }
                }
                div { class: "card stat-card",
                    span { class: "stat-value num", "{k.tl_belum}" }
                    span { class: "stat-label", "Tindak lanjut belum selesai" }
                }
            }

            section { class: "detail-section",
                div { class: "section-title-row",
                    h3 { class: "section-title", "Siswa di kelas ini" }
                    span { class: "section-note num", "{k.total} siswa" }
                }
                if k.siswa.is_empty() {
                    p { class: "section-empty", "Belum ada siswa di kelas ini." }
                } else {
                    div { class: "card-list",
                        for s in k.siswa {
                            button {
                                key: "{s.id}",
                                class: "attention-item",
                                r#type: "button",
                                onclick: {
                                    let id = s.id.clone();
                                    move |_| st.open_student(id.clone())
                                },
                                Avatar { name: s.name.clone(), size: 40 }
                                span { class: "attention-main",
                                    span { class: "attention-name", "{s.name}" }
                                    if s.tidak_hadir >= 3 || s.pelanggaran_hari_ini || s.tl_belum {
                                        span { class: "attention-tags",
                                            if s.tidak_hadir >= 3 {
                                                Badge { status: "warning", "Tidak hadir {s.tidak_hadir}x" }
                                            }
                                            if s.pelanggaran_hari_ini {
                                                Badge { status: "danger", "Pelanggaran" }
                                            }
                                            if s.tl_belum {
                                                Badge { status: "warning", "Belum selesai" }
                                            }
                                        }
                                    } else {
                                        span { class: "attention-detail", "Tidak ada catatan mendesak." }
                                    }
                                }
                                span { class: "attention-chevron", {Icon("chevron_right", 18)} }
                            }
                        }
                    }
                }
            }

            DemoNote {}
        }
    }
}
