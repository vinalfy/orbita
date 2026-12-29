//! Layar "Detail Kasus" (BK): identitas kasus, aksi tandai selesai, dan sesi konseling.

use dioxus::prelude::*;

use crate::api;
use crate::components::avatar::Avatar;
use crate::components::badge::Badge;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::state::use_app_state;

#[component]
pub fn KasusDetail() -> Element {
    let mut st = use_app_state();
    let selected = st.selected_kasus.read().clone();
    let mut saving = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    let snapshot = {
        let data = st.data.read();
        let Some(kasus) = selected.as_deref().and_then(|id| data.kasus_for(id)).cloned() else {
            return rsx! {
                div { class: "empty-state",
                    {Icon("shield", 24)}
                    p { class: "empty-title", "Kasus tidak ditemukan." }
                    p { class: "empty-text", "Kembali ke daftar kasus lalu pilih ulang." }
                }
            };
        };
        let student = data.student(&kasus.student_id).cloned();
        // Sesi konseling: cocokkan tanggal sesi dengan catatan konseling siswa yang sama.
        let sessions: Vec<(String, Option<String>)> = kasus
            .sesi_konseling
            .iter()
            .map(|tanggal| {
                let isi = data
                    .konseling
                    .iter()
                    .find(|c| c.student_id == kasus.student_id && &c.tanggal == tanggal)
                    .map(|c| c.isi.clone());
                (tanggal.clone(), isi)
            })
            .collect();
        (kasus, student, sessions)
    };
    let (kasus, student, sessions) = snapshot;
    let selesai = kasus.status == "Selesai";
    let kasus_id = kasus.id.clone();
    let busy = *saving.read();
    let error_now = error.read().clone();

    let on_selesai = move |_| {
        if *saving.read() {
            return;
        }
        let id = kasus_id.clone();
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        error.set(None);
        saving.set(true);
        spawn(async move {
            match api::selesai_kasus(&base, &token, &id).await {
                Ok(updated) => {
                    saving.set(false);
                    if let Some(k) = st.data.write().kasus.iter_mut().find(|k| k.id == updated.id) {
                        *k = updated;
                    }
                    st.show_toast("Kasus ditandai selesai".into());
                }
                Err(e) => {
                    saving.set(false);
                    error.set(Some(e));
                }
            }
        });
    };

    let student_id = kasus.student_id.clone();

    rsx! {
        div { class: "detail-stack",
            section { class: "card student-head",
                if let Some(s) = student.clone() {
                    Avatar { name: s.name.clone(), size: 56 }
                    div { class: "student-head-main",
                        h2 { class: "student-head-name", "{kasus.judul}" }
                        p { class: "student-head-meta", "{s.name} · Kelas {s.kelas}" }
                    }
                } else {
                    div { class: "student-head-main",
                        h2 { class: "student-head-name", "{kasus.judul}" }
                        p { class: "student-head-meta", "Siswa tidak ditemukan" }
                    }
                }
            }

            div { class: "kasus-status-row",
                if selesai {
                    Badge { status: "success", "Selesai" }
                    span { class: "section-note", "Kasus ini sudah ditandai selesai." }
                } else {
                    Badge { status: "info", "Aktif" }
                    span { class: "section-note", "Masih dalam pendampingan BK." }
                }
            }

            if !selesai {
                Button {
                    variant: "primary",
                    full_width: true,
                    disabled: busy,
                    on_click: on_selesai,
                    if busy {
                        span { class: "spinner", "aria-hidden": "true" }
                        span { "Menyimpan..." }
                    } else {
                        {Icon("check", 18)}
                        span { "Tandai kasus selesai" }
                    }
                }
            }

            if let Some(msg) = error_now {
                p { class: "inline-error", role: "alert",
                    {Icon("warning", 16)}
                    span { "{msg}" }
                }
            }

            if student.is_some() {
                Button {
                    variant: "ghost",
                    full_width: true,
                    on_click: move |_| st.open_student(student_id.clone()),
                    {Icon("user", 18)}
                    span { "Lihat detail siswa" }
                }
            }

            section { class: "detail-section",
                div { class: "section-title-row",
                    h3 { class: "section-title", "Sesi konseling" }
                    span { class: "section-note num", "{sessions.len()} sesi" }
                }
                if sessions.is_empty() {
                    p { class: "section-empty", "Belum ada sesi konseling untuk kasus ini." }
                } else {
                    div { class: "card-list",
                        for (idx, (tanggal, isi)) in sessions.into_iter().enumerate() {
                            article { key: "{idx}", class: "card kejadian-card",
                                div { class: "kejadian-top",
                                    Badge { status: "info", "Sesi konseling" }
                                    span { class: "kejadian-time num", "{tanggal}" }
                                }
                                if let Some(isi) = isi {
                                    p { class: "kejadian-note", "{isi}" }
                                } else {
                                    p { class: "section-empty", "Catatan sesi belum ditulis." }
                                }
                            }
                        }
                    }
                }
            }

            p { class: "demo-note",
                span { class: "demo-note-icon", {Icon("info", 16)} }
                span { "Catatan konseling bersifat rahasia dan hanya terlihat oleh peran BK." }
            }
        }
    }
}
