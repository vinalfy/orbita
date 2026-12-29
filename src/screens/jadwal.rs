//! Layar Jadwal: daftar jadwal dengan status Akan datang, Berlangsung, dan Selesai.

use dioxus::prelude::*;

use crate::api;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::components::status_badge::StatusBadge;
use crate::model::StatusJadwal;
use crate::state::use_app_state;

#[component]
pub fn Jadwal() -> Element {
    let mut st = use_app_state();
    let initial = st.data.read().jadwal.clone();
    let mut items = use_signal(|| initial);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| Option::<String>::None);
    let mut refresh = use_signal(|| 0u32);

    use_effect(move || {
        let _ = *refresh.read();
        loading.set(true);
        error.set(None);
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        spawn(async move {
            match api::jadwal(&base, &token).await {
                Ok(mut list) => {
                    loading.set(false);
                    list.sort_by_key(|j| match j.status {
                        StatusJadwal::Berlangsung => 0,
                        StatusJadwal::AkanDatang => 1,
                        StatusJadwal::Selesai => 2,
                    });
                    st.data.write().jadwal = list.clone();
                    items.set(list);
                }
                Err(e) => {
                    loading.set(false);
                    error.set(Some(e));
                }
            }
        });
    });

    let busy = *loading.read();
    let error_now = error.read().clone();
    let list = items.read().clone();

    rsx! {
        div { class: "screen-stack",
            div { class: "screen-head",
                div { class: "section-title-row",
                    h2 { class: "screen-heading", "Jadwal" }
                    button {
                        class: "text-link",
                        r#type: "button",
                        onclick: move |_| {
                            let n = *refresh.read();
                            refresh.set(n + 1);
                        },
                        "Muat ulang"
                    }
                }
                p { class: "screen-sub",
                    "Akan datang bisa dilihat, Berlangsung bisa diisi absensi, Selesai hanya lihat dengan koreksi beralasan."
                }
            }

            if busy {
                div { class: "loading-line", role: "status", "aria-live": "polite",
                    span { class: "spinner", "aria-hidden": "true" }
                    span { "Memuat jadwal..." }
                }
            }

            if let Some(msg) = error_now {
                p { class: "inline-error", role: "alert",
                    {Icon("warning", 16)}
                    span { "{msg}" }
                }
            }

            if list.is_empty() {
                if !busy {
                    div { class: "empty-state",
                        {Icon("calendar", 24)}
                        p { class: "empty-title", "Belum ada jadwal." }
                        p { class: "empty-text", "Jadwal dari server akan muncul di sini." }
                    }
                }
            } else {
                div { class: "card-list",
                    for j in list {
                        {
                            let j_click = j.clone();
                            let kelas_click = j.kelas.clone();
                            let status = j.status;
                            let class = format!("jadwal-card jadwal-card--{}", status.css_class());
                            let action_label = match status {
                                StatusJadwal::AkanDatang => "Lihat siswa",
                                StatusJadwal::Berlangsung => "Isi absensi",
                                StatusJadwal::Selesai => "Lihat atau koreksi",
                            };
                            let hint = match status {
                                StatusJadwal::AkanDatang => "Sesi belum berlangsung. Daftar siswa hanya bisa dilihat.",
                                StatusJadwal::Berlangsung => "Sesi berlangsung. Isi absensi dan catatan kelas.",
                                StatusJadwal::Selesai => "Sesi selesai. Hanya lihat, koreksi wajib menyertakan alasan.",
                            };
                            let variant = match status {
                                StatusJadwal::Berlangsung => "primary",
                                _ => "ghost",
                            };
                            rsx! {
                                article { key: "{j.id}", class: "{class}",
                                    div { class: "jadwal-card-head",
                                        span { class: "jadwal-mapel", "{j.mapel}" }
                                        StatusBadge {
                                            label: status.label().to_string(),
                                            variant: status.badge_variant(),
                                        }
                                    }
                                    div { class: "jadwal-meta",
                                        span { "Kelas {j.kelas}" }
                                        if !j.ruang.trim().is_empty() {
                                            span { class: "dot-sep", "·" }
                                            span { "{j.ruang}" }
                                        }
                                        if !j.hari.trim().is_empty() {
                                            span { class: "dot-sep", "·" }
                                            span { "{j.hari}" }
                                        }
                                        span { class: "dot-sep", "·" }
                                        span { class: "num", "{j.jam()}" }
                                    }
                                    p { class: "jadwal-hint", "{hint}" }
                                    Button {
                                        variant,
                                        full_width: true,
                                        on_click: move |_| {
                                            if status == StatusJadwal::AkanDatang {
                                                st.open_siswa_list(Some(kelas_click.clone()));
                                            } else {
                                                st.open_sesi(j_click.clone());
                                            }
                                        },
                                        "{action_label}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
