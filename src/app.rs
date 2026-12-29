//! Root aplikasi Orbita: provider state, layar masuk atau shell mobile
//! (app bar + layar + bottom nav dinamis + overlay profil).
//! Tidak ada FAB global; aksi kontekstual ada di Sesi Kelas dan Kotak Orbit.

use dioxus::prelude::*;

use crate::components::app_bar::AppBar;
use crate::components::avatar::Avatar;
use crate::components::bottom_nav::BottomNav;
use crate::components::bottom_sheet::BottomSheet;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::screens::beranda::Beranda;
use crate::screens::ganti_pin::GantiPin;
use crate::screens::jadwal::Jadwal;
use crate::screens::kelas_wali::KelasWali;
use crate::screens::login::Login;
use crate::screens::ruang_bk::RuangBk;
use crate::screens::saran_orbit::SaranOrbitScreen;
use crate::screens::sesi_kelas::SesiKelas;
use crate::screens::siswa::SiswaList;
use crate::screens::siswa_detail::SiswaDetail;
use crate::state::{use_app_state, AppState, Screen};

#[component]
pub fn App() -> Element {
    use_context_provider(AppState::new);
    use_effect(move || {
        // Template bawaan dx menulis <html> tanpa atribut lang; set ke bahasa Indonesia.
        let _ = document::eval("document.documentElement.lang = 'id';");
    });
    let mut st = use_app_state();
    let logged_in = !st.token.read().is_empty();

    let content = if logged_in {
        rsx! { Shell {} }
    } else {
        rsx! { Login {} }
    };

    #[cfg(target_os = "android")]
    let back_listener = rsx! { crate::android::back_handler::GlobalBackHandler {} };
    #[cfg(not(target_os = "android"))]
    let back_listener = rsx! {};

    rsx! {
        document::Title { "Orbita" }
        document::Stylesheet { href: crate::MAIN_CSS }
        div {
            class: "app",
            onkeydown: move |evt: KeyboardEvent| {
                if evt.key() == Key::Escape {
                    st.press_back();
                }
            },
            {back_listener}
            {content}
            Snackbars {}
        }
    }
}

#[component]
fn Shell() -> Element {
    let mut st = use_app_state();
    let screen = *st.screen.read();
    let forced = *st.must_change_pin.read();
    let active = if forced { Screen::GantiPin } else { screen };
    // Tiap pindah layar, gulir kembali ke atas supaya layar baru tidak mewarisi posisi gulir layar sebelumnya.
    use_effect(move || {
        let _ = active;
        let _ = document::eval("document.querySelector('.screen-scroll')?.scrollTo(0, 0);");
    });
    let profile_open = *st.profile_open.read();
    let full_name = st.nama_lengkap();
    let roles = st.roles.read().clone();
    let avatar_name = if !full_name.is_empty() {
        full_name
    } else if let Some(r) = roles.first() {
        r.label().to_string()
    } else {
        "Orbita".to_string()
    };

    let is_detail = active.is_detail() && !forced;
    let show_back = is_detail;
    let title = active.title();

    let mut st_back = st;
    let on_back = if show_back {
        Some(EventHandler::new(move |_evt: MouseEvent| st_back.press_back()))
    } else {
        None
    };

    let body = match active {
        Screen::Beranda => rsx! { Beranda {} },
        Screen::Jadwal => rsx! { Jadwal {} },
        Screen::SesiKelas => rsx! { SesiKelas {} },
        Screen::Siswa => rsx! { SiswaList {} },
        Screen::SiswaDetail => rsx! { SiswaDetail {} },
        Screen::KelasWali => rsx! { KelasWali {} },
        Screen::RuangBk => rsx! { RuangBk {} },
        Screen::SaranOrbit => rsx! { SaranOrbitScreen {} },
        Screen::GantiPin => rsx! { GantiPin {} },
    };

    rsx! {
        div { class: if is_detail { "shell shell--detail" } else { "shell" },
            AppBar { title: title.to_string(), on_back,
                if !forced {
                    button {
                        class: "icon-btn",
                        r#type: "button",
                        "aria-label": "Buka menu profil",
                        onclick: move |_| st.open_profile(),
                        Avatar { name: avatar_name.clone(), size: 32 }
                    }
                }
            }

            main { class: "screen-scroll", {body} }

            if !is_detail && active != Screen::GantiPin {
                BottomNav {}
            }

            if !forced {
                BottomSheet {
                    open: profile_open,
                    title: "Profil",
                    on_close: move |_| st.close_profile(),
                    footer: rsx! {
                        Button {
                            variant: "ghost",
                            full_width: true,
                            on_click: move |_| st.close_profile(),
                            "Tutup"
                        }
                    },
                    ProfileMenu {}
                }
            }
        }
    }
}

#[component]
fn ProfileMenu() -> Element {
    let mut st = use_app_state();
    let nama = st.nama.read().clone();
    let gelar = st.gelar.read().clone();
    let username = st.username.read().clone();
    let base_url = st.base_url.read().clone();
    let roles = st.roles.read().clone();
    let display_name = crate::model::format_nama_gelar(&nama, &gelar);
    let display_name = if display_name.is_empty() {
        "Pengguna Orbita".to_string()
    } else {
        display_name
    };
    let peran_text = roles
        .iter()
        .map(|p| p.label())
        .collect::<Vec<_>>()
        .join(", ");

    rsx! {
        div { class: "profile-id",
            Avatar { name: display_name.clone(), size: 44 }
            div { class: "profile-text",
                div { class: "profile-name", "{display_name}" }
                div { class: "profile-role", "Peran: {peran_text}" }
                if !username.trim().is_empty() {
                    div { class: "profile-role", "@{username}" }
                }
            }
        }

        div { class: "profile-server",
            {Icon("info", 16)}
            span { class: "profile-server-text", "Server: {base_url}" }
        }

        h3 { class: "sheet-section-title", "Sesi" }
        Button {
            variant: "danger",
            full_width: true,
            on_click: move |_| st.logout(),
            span { "Keluar" }
        }
        p { class: "field-help",
            "Keluar akan mengakhiri sesi di server dan kembali ke layar masuk."
        }
    }
}

#[component]
fn Snackbars() -> Element {
    let st = use_app_state();
    let toast = st.toast.read().clone();
    let exit_hint = *st.exit_hint.read();
    let message = match (toast, exit_hint) {
        (Some(t), _) => t,
        (None, true) => "Tekan sekali lagi untuk keluar".to_string(),
        (None, false) => return rsx! {},
    };
    let logged_in = !st.token.read().is_empty();
    let screen = *st.screen.read();
    let has_nav = logged_in && !screen.is_detail() && screen != Screen::GantiPin;
    let class = if has_nav { "snackbar" } else { "snackbar snackbar--low" };

    rsx! {
        div {
            class: "{class}",
            role: "status",
            "aria-live": "polite",
            "{message}"
        }
    }
}
