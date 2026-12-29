//! Layar "Detail Siswa" (layar penuh): riwayat utuh siswa.
//! Isi konseling hanya dirender untuk BK; peran lain hanya melihat keterangan rahasia.

use dioxus::prelude::*;

use crate::api;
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
    let boleh_pesan = matches!(role, Role::WaliKelas | Role::Bk);

    // State aksi asinkron untuk layar ini.
    let mut ai_draft = use_signal(|| Option::<String>::None);
    let mut ai_label = use_signal(String::new);
    let mut ai_loading = use_signal(|| false);
    let mut ai_error = use_signal(|| Option::<String>::None);
    let mut tl_saving = use_signal(|| Option::<String>::None);
    let mut tl_error = use_signal(|| Option::<String>::None);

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
        let punya_konseling = data.punya_catatan_konseling(&student.id);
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
    let student_id_ai = student.id.clone();

    let on_ai = move |_| {
        if *ai_loading.read() {
            return;
        }
        let sid = student_id_ai.clone();
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        ai_error.set(None);
        ai_loading.set(true);
        spawn(async move {
            match api::ai_ringkasan(&base, &token, &sid).await {
                Ok(res) => {
                    ai_loading.set(false);
                    ai_draft.set(Some(res.draft));
                    ai_label.set(res.label);
                }
                Err(e) => {
                    ai_loading.set(false);
                    ai_error.set(Some(e));
                }
            }
        });
    };

    let draft_now = ai_draft.read().clone();
    let label_now = ai_label.read().clone();
    let ai_busy = *ai_loading.read();
    let ai_error_now = ai_error.read().clone();
    let tl_busy = tl_saving.read().clone();
    let tl_error_now = tl_error.read().clone();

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

            if boleh_pesan {
                Button {
                    variant: "ghost",
                    full_width: true,
                    on_click: move |_| st.open_pesan(),
                    {Icon("chat", 18)}
                    span { "Pratinjau pesan orang tua" }
                }
            }

            DemoNote {}

            // ---- Ringkasan AI ----
            section { class: "detail-section",
                h3 { class: "section-title", "Ringkasan AI" }
                p { class: "section-hint",
                    "Dibuat server dari data siswa, absensi, kejadian, dan tindak lanjut. Catatan konseling tidak ikut dikirim."
                }

                if ai_busy {
                    div { class: "ai-loading", role: "status",
                        span { class: "spinner", "aria-hidden": "true" }
                        span { "Menyusun ringkasan..." }
                    }
                }

                if let Some(msg) = ai_error_now {
                    p { class: "inline-error", role: "alert",
                        {Icon("warning", 16)}
                        span { "{msg}" }
                    }
                }

                if let Some(draft) = draft_now.clone() {
                    div { class: "ai-result",
                        div { class: "ai-label",
                            {Icon("info", 16)}
                            span { "{label_now}" }
                        }
                        textarea {
                            class: "field-input",
                            rows: 6,
                            "aria-label": "Draf ringkasan AI",
                            value: "{draft}",
                            oninput: move |evt| ai_draft.set(Some(evt.value())),
                        }
                        p { class: "field-help",
                            "Draf bisa diedit. Tidak ada yang dikirim otomatis."
                        }
                    }
                }

                Button {
                    variant: "ghost",
                    full_width: true,
                    disabled: ai_busy,
                    on_click: on_ai,
                    if ai_busy {
                        span { class: "spinner", "aria-hidden": "true" }
                        span { "Menyusun..." }
                    } else if draft_now.is_some() {
                        {Icon("refresh", 18)}
                        span { "Buat ulang ringkasan" }
                    } else {
                        {Icon("note", 18)}
                        span { "Buat ringkasan AI" }
                    }
                }
            }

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

            // ---- Absensi (hanya baca) ----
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
                if let Some(msg) = tl_error_now {
                    p { class: "inline-error", role: "alert",
                        {Icon("warning", 16)}
                        span { "{msg}" }
                    }
                }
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
                                if !t.selesai {
                                    Button {
                                        variant: "ghost",
                                        full_width: true,
                                        disabled: tl_busy.as_deref() == Some(t.id.as_str()),
                                        on_click: {
                                            let tid = t.id.clone();
                                            move |_| {
                                                if tl_saving.read().is_some() {
                                                    return;
                                                }
                                                let id = tid.clone();
                                                let base = st.base_url.read().clone();
                                                let token = st.token.read().clone();
                                                tl_error.set(None);
                                                tl_saving.set(Some(id.clone()));
                                                spawn(async move {
                                                    match api::selesai_tindak_lanjut(&base, &token, &id).await {
                                                        Ok(updated) => {
                                                            tl_saving.set(None);
                                                            if let Some(tl) = st
                                                                .data
                                                                .write()
                                                                .tindak_lanjut
                                                                .iter_mut()
                                                                .find(|t| t.id == updated.id)
                                                            {
                                                                *tl = updated;
                                                            }
                                                            st.show_toast("Tindak lanjut selesai".into());
                                                        }
                                                        Err(e) => {
                                                            tl_saving.set(None);
                                                            tl_error.set(Some(e));
                                                        }
                                                    }
                                                });
                                            }
                                        },
                                        if tl_busy.as_deref() == Some(t.id.as_str()) {
                                            span { class: "spinner", "aria-hidden": "true" }
                                            span { "Menyimpan..." }
                                        } else {
                                            {Icon("check", 18)}
                                            span { "Tandai selesai" }
                                        }
                                    }
                                }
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
