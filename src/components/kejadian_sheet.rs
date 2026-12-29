//! Bottom sheet "Catat kejadian": siswa (cari nama), jenis, catatan singkat,
//! perlu tindak lanjut. Footer Simpan/Batal tetap terlihat saat keyboard muncul.
//! Isian yang belum disimpan tidak hilang tanpa konfirmasi.

use dioxus::prelude::*;

use crate::api;
use crate::components::avatar::Avatar;
use crate::components::bottom_sheet::BottomSheet;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::model::Student;
use crate::state::use_app_state;

const JENIS: [&str; 3] = ["Pelanggaran", "Prestasi", "Lainnya"];
const MAX_CATATAN: usize = 300;

#[component]
pub fn KejadianSheet() -> Element {
    let mut st = use_app_state();
    let preset = st.sheet_preset_student.read().clone();
    let mut student_id = use_signal(|| preset);
    let mut query = use_signal(String::new);
    let mut jenis = use_signal(|| JENIS[0].to_string());
    let mut catatan = use_signal(String::new);
    let mut perlu_tl = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut save_error = use_signal(|| Option::<String>::None);
    let discard_open = *st.sheet_discard_open.read();
    let saving_now = *saving.read();
    let save_error_now = save_error.read().clone();

    let students = st.data.read().students.clone();
    let selected = student_id.read().clone();
    let selected_student = selected
        .as_deref()
        .and_then(|id| students.iter().find(|s| s.id == id))
        .cloned();

    let q = query.read().trim().to_lowercase();
    // Pencarian siswa hanya mencocokkan nama dan kelas; isi konseling tidak pernah ikut dicari.
    let filtered: Vec<Student> = students
        .iter()
        .filter(|s| {
            q.is_empty()
                || s.name.to_lowercase().contains(&q)
                || s.kelas.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    let catatan_now = catatan.read().clone();
    let catatan_len = catatan_now.chars().count();
    let valid = selected_student.is_some() && !catatan_now.trim().is_empty();

    let on_save = move |_| {
        if *saving.read() {
            return;
        }
        let Some(sid) = student_id.read().clone() else {
            return;
        };
        let note = catatan.read().trim().to_string();
        if note.is_empty() {
            return;
        }
        let jenis_now = jenis.read().clone();
        let perlu = *perlu_tl.read();
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        save_error.set(None);
        saving.set(true);
        spawn(async move {
            match api::create_kejadian(&base, &token, &sid, &jenis_now, &note, perlu).await {
                Ok(kejadian) => {
                    saving.set(false);
                    st.data.write().kejadian.insert(0, kejadian);
                    st.close_sheet();
                    st.show_toast("Kejadian tersimpan".into());
                }
                Err(e) => {
                    saving.set(false);
                    save_error.set(Some(e));
                }
            }
        });
    };

    let on_close = move |_| st.request_close_sheet();

    rsx! {
        BottomSheet {
            open: true,
            title: "Catat kejadian".to_string(),
            on_close,
            footer: rsx! {
                div { class: "form-footer",
                    if let Some(msg) = save_error_now.clone() {
                        p { class: "inline-error", role: "alert",
                            {Icon("warning", 16)}
                            span { "{msg}" }
                        }
                    }
                    if !valid {
                        p { class: "form-hint", id: "simpan-hint",
                            "Pilih siswa dan isi catatan untuk menyimpan."
                        }
                    }
                    div { class: "form-actions",
                        Button {
                            variant: "ghost",
                            disabled: saving_now,
                            on_click: move |_| st.request_close_sheet(),
                            "Batal"
                        }
                        Button {
                            variant: "primary",
                            disabled: !valid || saving_now,
                            on_click: on_save,
                            if saving_now {
                                span { class: "spinner", "aria-hidden": "true" }
                                span { "Menyimpan..." }
                            } else {
                                span { "Simpan" }
                            }
                        }
                    }
                }
            },

            div { class: "form-stack",
                // ---- Siswa ----
                div { class: "field",
                    div { class: "field-label-row",
                        span { class: "field-label", "Siswa" }
                        span { class: "field-tag", "Wajib" }
                    }
                    if let Some(student) = selected_student.clone() {
                        div { class: "selected-student",
                            Avatar { name: student.name.clone(), size: 40 }
                            span { class: "selected-student-main",
                                span { class: "selected-student-name", "{student.name}" }
                                span { class: "selected-student-meta", "Kelas {student.kelas}" }
                            }
                            Button {
                                variant: "ghost",
                                on_click: move |_| {
                                    student_id.set(None);
                                    query.set(String::new());
                                    *st.sheet_dirty.write() = true;
                                },
                                "Ganti"
                            }
                        }
                    } else {
                        div { class: "search-field",
                            span { class: "search-icon", {Icon("search", 18)} }
                            input {
                                class: "search-input",
                                r#type: "search",
                                placeholder: "Cari nama atau kelas",
                                "aria-label": "Cari siswa untuk dicatat",
                                autocomplete: "off",
                                value: "{query}",
                                oninput: move |evt| query.set(evt.value()),
                            }
                        }
                        if filtered.is_empty() {
                            p { class: "field-empty", "Tidak ada siswa yang cocok dengan pencarian." }
                        } else {
                            div {
                                class: "pick-list",
                                role: "radiogroup",
                                "aria-label": "Pilih siswa",
                                for s in filtered {
                                    label { key: "{s.id}", class: "pick-row",
                                        input {
                                            class: "pick-radio",
                                            r#type: "radio",
                                            name: "siswa",
                                            value: "{s.id}",
                                            onchange: {
                                                let id = s.id.clone();
                                                move |_| {
                                                    student_id.set(Some(id.clone()));
                                                    *st.sheet_dirty.write() = true;
                                                }
                                            },
                                        }
                                        Avatar { name: s.name.clone(), size: 32 }
                                        span { class: "pick-main",
                                            span { class: "pick-name", "{s.name}" }
                                            span { class: "pick-meta", "Kelas {s.kelas}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // ---- Jenis ----
                fieldset { class: "field fieldset-reset",
                    legend { class: "field-label", "Jenis" }
                    div { class: "segmented",
                        for j in JENIS {
                            label {
                                key: "{j}",
                                class: if *jenis.read() == j { "seg-option seg-option--on" } else { "seg-option" },
                                input {
                                    class: "seg-input",
                                    r#type: "radio",
                                    name: "jenis",
                                    value: "{j}",
                                    checked: *jenis.read() == j,
                                    onchange: move |_| {
                                        jenis.set(j.to_string());
                                        *st.sheet_dirty.write() = true;
                                    },
                                }
                                span { "{j}" }
                            }
                        }
                    }
                }

                // ---- Catatan ----
                div { class: "field",
                    div { class: "field-label-row",
                        label { class: "field-label", r#for: "catatan-kejadian", "Catatan singkat" }
                        span { class: "char-count num", "{catatan_len}/{MAX_CATATAN}" }
                    }
                    textarea {
                        id: "catatan-kejadian",
                        class: "field-input",
                        rows: 3,
                        maxlength: MAX_CATATAN,
                        placeholder: "Contoh: Terlambat 10 menit tanpa keterangan",
                        value: "{catatan_now}",
                        oninput: move |evt| {
                            catatan.set(evt.value());
                            *st.sheet_dirty.write() = true;
                        },
                    }
                    p { class: "field-help",
                        "Tulis singkat dan faktual. Jangan menulis isi konseling."
                    }
                }

                // ---- Perlu tindak lanjut ----
                label { class: "check-row",
                    input {
                        class: "check-input",
                        r#type: "checkbox",
                        checked: *perlu_tl.read(),
                        onchange: move |evt| {
                            perlu_tl.set(evt.checked());
                            *st.sheet_dirty.write() = true;
                        },
                    }
                    span { class: "check-main",
                        span { class: "check-title", "Perlu tindak lanjut" }
                        span { class: "check-desc",
                            "Tandai jika perlu ditindaklanjuti wali kelas atau BK."
                        }
                    }
                }

                div { class: "field-meta",
                    {Icon("info", 14)}
                    span { "Pencatat mengikuti akun yang login. Waktu diisi otomatis oleh server saat disimpan." }
                }
            }
        }

        if discard_open {
            div { class: "confirm-layer",
                div {
                    class: "confirm-backdrop",
                    "aria-hidden": "true",
                    onclick: move |_| *st.sheet_discard_open.write() = false,
                }
                div {
                    class: "confirm-card",
                    role: "alertdialog",
                    "aria-modal": "true",
                    "aria-labelledby": "discard-title",
                    "aria-describedby": "discard-desc",
                    h2 { id: "discard-title", class: "confirm-title", "Buang catatan?" }
                    p { id: "discard-desc", class: "confirm-text",
                        "Isian yang belum disimpan akan hilang."
                    }
                    div { class: "confirm-actions",
                        Button {
                            variant: "ghost",
                            on_click: move |_| *st.sheet_discard_open.write() = false,
                            "Lanjut mengisi"
                        }
                        Button {
                            variant: "danger",
                            on_click: move |_| st.close_sheet(),
                            "Buang"
                        }
                    }
                }
            }
        }
    }
}
