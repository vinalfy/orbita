//! Layar "Siswa": daftar siswa dengan pencarian nama/kelas.
//! Bisa difilter ke satu kelas lewat state.filter_kelas (dari Sesi Kelas).

use dioxus::prelude::*;

use crate::components::demo_note::DemoNote;
use crate::components::icons::Icon;
use crate::components::student_row::StudentRow;
use crate::state::use_app_state;

#[component]
pub fn SiswaList() -> Element {
    let mut st = use_app_state();
    let mut query = use_signal(String::new);
    let students = st.data.read().students.clone();
    let filter_kelas = st.filter_kelas.read().clone();

    let query_now = query.read().clone();
    let q = query_now.trim().to_lowercase();
    let has_query = !q.is_empty();
    // Pencarian hanya mencocokkan nama dan kelas. Isi konseling tidak pernah ikut dicari.
    let filtered: Vec<_> = students
        .iter()
        .filter(|s| {
            let kelas_ok = match &filter_kelas {
                Some(k) if !k.trim().is_empty() => s.kelas == *k,
                _ => true,
            };
            kelas_ok
                && (!has_query
                    || s.name.to_lowercase().contains(&q)
                    || s.kelas.to_lowercase().contains(&q))
        })
        .cloned()
        .collect();
    let count = filtered.len();
    let total = students.len();

    rsx! {
        div { class: "screen-stack",
            if let Some(k) = filter_kelas.clone() {
                if !k.trim().is_empty() {
                    div { class: "filter-chip-row",
                        span { class: "badge badge--double", "Kelas {k}" }
                        button {
                            class: "text-link",
                            r#type: "button",
                            onclick: move |_| *st.filter_kelas.write() = None,
                            "Tampilkan semua kelas"
                        }
                    }
                }
            }

            div { class: "search-field",
                span { class: "search-icon", {Icon("search", 18)} }
                input {
                    class: "search-input",
                    r#type: "search",
                    placeholder: "Cari nama atau kelas",
                    "aria-label": "Cari siswa berdasarkan nama atau kelas",
                    autocomplete: "off",
                    value: "{query_now}",
                    oninput: move |evt| query.set(evt.value()),
                }
                if has_query {
                    button {
                        class: "search-clear",
                        r#type: "button",
                        "aria-label": "Hapus pencarian",
                        onclick: move |_| query.set(String::new()),
                        {Icon("close", 18)}
                    }
                }
            }

            p { class: "result-count num",
                if has_query {
                    "{count} dari {total} siswa"
                } else {
                    "{total} siswa"
                }
            }

            if filtered.is_empty() {
                div { class: "empty-state",
                    {Icon("search", 24)}
                    p { class: "empty-title", "Tidak ada siswa yang cocok." }
                    p { class: "empty-text", "Coba kata kunci nama atau kelas lain." }
                }
            } else {
                div { class: "card-list",
                    for s in filtered {
                        StudentRow {
                            key: "{s.id}",
                            student: s.clone(),
                            on_select: move |id| st.open_student(id),
                        }
                    }
                }
            }

            DemoNote {}
        }
    }
}
