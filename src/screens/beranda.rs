//! Layar Beranda: sapaan, jadwal hari ini, dan Kotak Orbit berisi saran menunggu keputusan.

use dioxus::prelude::*;

use crate::api;
use crate::components::button::Button;
use crate::components::demo_note::DemoNote;
use crate::components::icons::Icon;
use crate::components::saran_card::SaranCard;
use crate::components::status_badge::StatusBadge;
use crate::model::{SaranOrbit, StatusSaran};
use crate::state::{use_app_state, Screen};

#[component]
pub fn Beranda() -> Element {
    let mut st = use_app_state();
    let roles = st.roles.read().clone();
    let full_name = st.nama_lengkap();
    let greeting_name = if full_name.is_empty() {
        "Pengguna Orbita".to_string()
    } else {
        full_name
    };
    let peran_text = roles
        .iter()
        .map(|p| p.label())
        .collect::<Vec<_>>()
        .join(", ");

    let initial = {
        let data = st.data.read();
        let hari = data.hari_ini.clone();
        let jadwal: Vec<_> = data
            .jadwal
            .iter()
            .filter(|j| j.hari_ini(&hari))
            .cloned()
            .collect();
        let saran: Vec<_> = data
            .saran_orbit
            .iter()
            .filter(|s| s.status == StatusSaran::Menunggu)
            .cloned()
            .collect();
        (jadwal, saran, hari)
    };
    let hari_ini = initial.2;
    let mut jadwal_items = use_signal(|| initial.0);
    let mut saran_items = use_signal(|| initial.1);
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
            match api::beranda(&base, &token).await {
                Ok(res) => {
                    loading.set(false);
                    jadwal_items.set(res.jadwal_hari_ini);
                    saran_items.set(res.saran_orbit);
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
    let jadwal_now = jadwal_items.read().clone();
    let saran_now: Vec<SaranOrbit> = saran_items
        .read()
        .iter()
        .filter(|s| s.status == StatusSaran::Menunggu)
        .cloned()
        .collect();

    rsx! {
        div { class: "screen-stack",
            section { class: "beranda-head",
                h2 { class: "screen-heading", "Halo, {greeting_name}" }
                if !peran_text.is_empty() {
                    p { class: "screen-sub", "Peran: {peran_text}" }
                }
                p { class: "screen-sub",
                    if hari_ini.trim().is_empty() {
                        "Ringkasan hari ini dari server sekolah."
                    } else {
                        "Ringkasan {hari_ini}."
                    }
                }
            }

            if busy {
                div { class: "loading-line", role: "status", "aria-live": "polite",
                    span { class: "spinner", "aria-hidden": "true" }
                    span { "Memuat data beranda..." }
                }
            }

            if let Some(msg) = error_now {
                div { class: "error-box", role: "alert",
                    p { class: "inline-error",
                        {Icon("warning", 16)}
                        span { "{msg}" }
                    }
                    Button {
                        variant: "ghost",
                        on_click: move |_| {
                            let n = *refresh.read();
                            refresh.set(n + 1);
                        },
                        "Coba lagi"
                    }
                }
            }

            section { class: "detail-section",
                div { class: "section-title-row",
                    h3 { class: "section-title", "Jadwal hari ini" }
                    button {
                        class: "text-link",
                        r#type: "button",
                        onclick: move |_| st.jump_tab(Screen::Jadwal),
                        "Lihat semua jadwal"
                    }
                }
                if jadwal_now.is_empty() {
                    div { class: "empty-state",
                        p { class: "empty-title", "Tidak ada jadwal hari ini." }
                        p { class: "empty-text", "Jadwal yang tampil akan mengikuti data server." }
                    }
                } else {
                    div { class: "card-list",
                        for j in jadwal_now {
                            {
                                let j_click = j.clone();
                                let status = j.status;
                                rsx! {
                                    button {
                                        key: "{j.id}",
                                        class: "jadwal-card jadwal-card--{status.css_class()}",
                                        r#type: "button",
                                        onclick: move |_| st.open_sesi(j_click.clone()),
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
                                            span { class: "dot-sep", "·" }
                                            span { class: "num", "{j.jam()}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "detail-section",
                div { class: "section-title-row",
                    h3 { class: "section-title", "Kotak Orbit" }
                    span { class: "section-note num", "{saran_now.len()} menunggu keputusan" }
                }
                if saran_now.is_empty() {
                    div { class: "empty-state",
                        p { class: "empty-title", "Kotak Orbit kosong." }
                        p { class: "empty-text", "Tidak ada saran yang menunggu keputusan saat ini." }
                    }
                } else {
                    div { class: "card-list",
                        for s in saran_now {
                            SaranCard {
                                key: "{s.id}",
                                saran: s.clone(),
                                on_open: move |id| st.open_saran(id),
                            }
                        }
                    }
                }
            }

            DemoNote {}
        }
    }
}
