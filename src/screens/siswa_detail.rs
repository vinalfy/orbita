//! Layar "Detail Siswa" (layar penuh): riwayat utuh siswa.
//! Isi konseling hanya dirender untuk BK; peran lain hanya melihat keterangan rahasia.

use dioxus::prelude::*;

use crate::components::avatar::Avatar;
use crate::components::badge::Badge;
use crate::components::button::Button;
use crate::components::demo_note::DemoNote;
use crate::components::icons::Icon;
use crate::model::{Kejadian, Konseling, TindakLanjut};
use crate::state::{can_read_konseling, use_app_state, Role};

fn jenis_status(jenis: &str) -> &'static str {
    match jenis {
        "Pelanggaran" => "danger",
        "Prestasi" => "success",
        _ => "neutral",
    }
}

#[component]
pub fn SiswaDetail() -> Element {
    let mut st = use_app_state();
    let role = st.role.read().unwrap_or(Role::GuruMapel);
    let selected = st.selected_student.read().clone();
    let boleh_konseling = can_read_konseling(role);

    let snapshot = {
        let data = st.data.read();
        let Some(student) = selected.as_deref().and_then(|id| data.student(id)).cloned() else {
            return rsx! {
                div { class: "empty-state",
                    p { class: "empty-title", "Siswa tidak ditemukan." }
                    p { class: "empty-text", "Kembali ke daftar siswa lalu pilih ulang." }
                }
            };
        };
        let absensi = data.absensi_for(&student.id).cloned();
        let kejadian: Vec<Kejadian> = data.kejadian_for(&student.id).into_iter().cloned().collect();
        let tindak: Vec<TindakLanjut> = data
            .tindak_lanjut_for(&student.id)
            .into_iter()
            .cloned()
            .collect();
        let kontak = data.kontak_for(&student.id).cloned();
        let punya_konseling = data.punya_konseling(&student.id);
        // Isi konseling hanya disalin dari data bila peran berhak membaca (BK).
        let konseling: Vec<Konseling> = if boleh_konseling {
            data.konseling_for(&student.id).into_iter().cloned().collect()
        } else {
            Vec::new()
        };
        (
            student,
            absensi,
            kejadian,
            tindak,
            kontak,
            punya_konseling,
            konseling,
        )
    };
    let (student, absensi, kejadian, tindak, kontak, punya_konseling, konseling) = snapshot;

    let student_id = student.id.clone();

    rsx! {
        div { class: "detail-stack",
            section { class: "card student-head",
                Avatar { name: student.name.clone(), size: 56 }
                div { class: "student-head-main",
                    h2 { class: "student-head-name", "{student.name}" }
                    p { class: "student-head-meta", "Kelas {student.kelas}" }
                }
            }

            Button {
                variant: "primary",
                full_width: true,
                on_click: move |_| st.open_sheet_for(student_id.clone()),
                {Icon("plus", 18)}
                span { "Catat kejadian" }
            }

            DemoNote {}

            // ---- Kejadian ----
            section { class: "detail-section",
                h3 { class: "section-title", "Kejadian" }
                if kejadian.is_empty() {
                    p { class: "section-empty", "Belum ada kejadian untuk siswa ini." }
                } else {
                    div { class: "card-list",
                        for k in kejadian {
                            article { key: "{k.id}", class: "card kejadian-card",
                                div { class: "kejadian-top",
                                    Badge { status: jenis_status(&k.jenis), "{k.jenis}" }
                                    span { class: "kejadian-time num", "{k.waktu}" }
                                }
                                p { class: "kejadian-note", "{k.catatan}" }
                                div { class: "kejadian-foot",
                                    span { class: "kejadian-by", "Dicatat oleh {k.pencatat}" }
                                    if k.perlu_tindak_lanjut {
                                        Badge { status: "warning", "Perlu tindak lanjut" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ---- Absensi (data contoh, hanya baca) ----
            section { class: "detail-section",
                div { class: "section-title-row",
                    h3 { class: "section-title", "Absensi" }
                    span { class: "section-note", "Hanya baca" }
                }
                if let Some(a) = absensi {
                    div { class: "card stat-row",
                        div { class: "stat",
                            span { class: "stat-value num", "{a.hadir}" }
                            span { class: "stat-label", "Hadir" }
                        }
                        div { class: "stat",
                            span { class: "stat-value num", "{a.tidak_hadir}" }
                            span { class: "stat-label", "Tidak hadir" }
                        }
                    }
                } else {
                    p { class: "section-empty", "Data absensi belum tersedia." }
                }
            }

            // ---- Tindak lanjut ----
            section { class: "detail-section",
                h3 { class: "section-title", "Tindak lanjut" }
                if tindak.is_empty() {
                    p { class: "section-empty", "Tidak ada tindak lanjut untuk siswa ini." }
                } else {
                    div { class: "card-list",
                        for t in tindak {
                            div { key: "{t.id}", class: "card tindak-row",
                                if t.selesai {
                                    Badge { status: "success", "Selesai" }
                                } else {
                                    Badge { status: "warning", "Belum selesai" }
                                }
                                p { class: "tindak-desc", "{t.deskripsi}" }
                            }
                        }
                    }
                }
            }

            // ---- Konseling ----
            if boleh_konseling {
                if !konseling.is_empty() {
                    section { class: "detail-section",
                        h3 { class: "section-title", "Konseling" }
                        div { class: "card-list",
                            for c in konseling {
                                article { key: "{c.id}", class: "card kejadian-card",
                                    div { class: "kejadian-top",
                                        Badge { status: "info", "Sesi konseling" }
                                        span { class: "kejadian-time num", "{c.tanggal}" }
                                    }
                                    p { class: "kejadian-note", "{c.isi}" }
                                }
                            }
                        }
                    }
                }
            } else if punya_konseling {
                section { class: "detail-section",
                    h3 { class: "section-title", "Konseling" }
                    div { class: "secret-note",
                        {Icon("shield", 20)}
                        span { "Ada catatan konseling (rahasia)" }
                    }
                }
            }

            // ---- Kontak orang tua ----
            section { class: "detail-section",
                h3 { class: "section-title", "Kontak orang tua" }
                if let Some(k) = kontak {
                    div { class: "card contact-card",
                        span { class: "contact-icon", {Icon("phone", 20)} }
                        div { class: "contact-main",
                            span { class: "contact-name", "{k.nama}" }
                            span { class: "contact-phone num", "{k.telp}" }
                        }
                    }
                } else {
                    p { class: "section-empty", "Kontak orang tua belum tersedia." }
                }
            }
        }
    }
}
