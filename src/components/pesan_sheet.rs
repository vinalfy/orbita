//! Sheet "Pratinjau pesan orang tua" (Wali Kelas & BK).
//! Hanya pratinjau: tidak membuka aplikasi lain dan tidak pernah mengirim pesan.
//! Draf AI bisa diedit; label "Draf AI, periksa dulu" selalu tampil di atas teks draf.

use dioxus::prelude::*;

use crate::api;
use crate::components::bottom_sheet::BottomSheet;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::state::use_app_state;

#[component]
pub fn PesanSheet() -> Element {
    let mut st = use_app_state();
    let selected = st.selected_student.read().clone();

    let snapshot = {
        let data = st.data.read();
        let Some(student) = selected.as_deref().and_then(|id| data.student(id)).cloned() else {
            return rsx! {};
        };
        let kontak = data.kontak_for(&student.id).cloned();
        (student, kontak)
    };
    let (student, kontak) = snapshot;

    let template = format!(
        "Yth. Orang Tua/Wali dari {},\n\nKami ingin menyampaikan informasi mengenai {} di kelas {}.\n\nTerima kasih atas perhatian Bapak/Ibu.",
        student.name, student.name, student.kelas
    );
    let mut draft = use_signal(|| template);
    let mut ai_label = use_signal(|| Option::<String>::None);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    let busy = *loading.read();
    let draft_now = draft.read().clone();
    let label_now = ai_label.read().clone();
    let error_now = error.read().clone();
    let student_id = student.id.clone();

    let on_ai = move |_| {
        if *loading.read() {
            return;
        }
        let sid = student_id.clone();
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        error.set(None);
        loading.set(true);
        spawn(async move {
            match api::ai_pesan_orang_tua(&base, &token, &sid).await {
                Ok(res) => {
                    loading.set(false);
                    draft.set(res.draft);
                    ai_label.set(Some(res.label));
                }
                Err(e) => {
                    loading.set(false);
                    error.set(Some(e));
                }
            }
        });
    };

    rsx! {
        BottomSheet {
            open: true,
            title: "Pratinjau pesan orang tua".to_string(),
            on_close: move |_| st.close_pesan(),
            footer: rsx! {
                div { class: "form-footer",
                    p { class: "form-hint",
                        "Pratinjau saja. Pesan tidak dikirim dari aplikasi ini."
                    }
                    Button {
                        variant: "ghost",
                        full_width: true,
                        on_click: move |_| st.close_pesan(),
                        "Tutup"
                    }
                }
            },

            div { class: "form-stack",
                div { class: "card contact-card",
                    span { class: "contact-icon", {Icon("phone", 20)} }
                    div { class: "contact-main",
                        span { class: "contact-name",
                            if let Some(k) = kontak.clone() {
                                "Kepada: {k.nama}"
                            } else {
                                "Kontak orang tua belum tersedia"
                            }
                        }
                        if let Some(k) = kontak.clone() {
                            span { class: "contact-phone num", "{k.telp}" }
                        }
                        span { class: "contact-sub", "Siswa: {student.name} · Kelas {student.kelas}" }
                    }
                }

                if let Some(label) = label_now {
                    div { class: "ai-label",
                        {Icon("info", 16)}
                        span { "{label}" }
                    }
                }

                div { class: "field",
                    label { class: "field-label", r#for: "pesan-draft", "Isi pesan" }
                    textarea {
                        id: "pesan-draft",
                        class: "field-input",
                        rows: 6,
                        value: "{draft_now}",
                        oninput: move |evt| draft.set(evt.value()),
                    }
                    p { class: "field-help",
                        "Teks bisa diedit bebas. Salin manual bila ingin mengirim lewat aplikasi lain."
                    }
                }

                if let Some(msg) = error_now {
                    p { class: "inline-error", role: "alert",
                        {Icon("warning", 16)}
                        span { "{msg}" }
                    }
                }

                Button {
                    variant: "ghost",
                    full_width: true,
                    disabled: busy,
                    on_click: on_ai,
                    if busy {
                        span { class: "spinner", "aria-hidden": "true" }
                        span { "Menyusun draf..." }
                    } else {
                        {Icon("chat", 18)}
                        span { "Buat draf AI" }
                    }
                }
                p { class: "field-help",
                    "Draf AI dibuat server dari data siswa, absensi, kejadian, dan tindak lanjut. Catatan konseling tidak ikut dikirim."
                }
            }
        }
    }
}
