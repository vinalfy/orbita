//! Root aplikasi: provider state, layar masuk atau shell mobile (app bar + layar +
//! bottom nav + FAB + overlay).

use dioxus::prelude::*;

use crate::components::app_bar::AppBar;
use crate::components::avatar::Avatar;
use crate::components::bottom_nav::BottomNav;
use crate::components::bottom_sheet::BottomSheet;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::components::kejadian_sheet::KejadianSheet;
use crate::components::pesan_sheet::PesanSheet;
use crate::screens::hari_ini::HariIni;
use crate::screens::kasus::KasusList;
use crate::screens::kasus_detail::KasusDetail;
use crate::screens::kelas_saya::KelasSaya;
use crate::screens::login::Login;
use crate::screens::siswa::SiswaList;
use crate::screens::siswa_detail::SiswaDetail;
use crate::state::{use_app_state, AppState, Role, Screen, Theme};

#[component]
pub fn App() -> Element {
    use_context_provider(AppState::new);
    use_effect(move || {
        // Template bawaan dx menulis <html> tanpa atribut lang; set ke bahasa Indonesia.
        let _ = document::eval("document.documentElement.lang = 'id';");
    });
    let mut st = use_app_state();
    let theme = *st.theme.read();
    let theme_attr = theme.attr();
    let role = *st.role.read();

    let content = match role {
        None => rsx! { Login {} },
        Some(role) => rsx! { Shell { role } },
    };

    #[cfg(target_os = "android")]
    let back_listener = rsx! { crate::android::back_handler::GlobalBackHandler {} };
    #[cfg(not(target_os = "android"))]
    let back_listener = rsx! {};

    rsx! {
        document::Title { "STARLORD" }
        document::Stylesheet { href: crate::MAIN_CSS }
        div {
            class: "app",
            "data-theme": "{theme_attr}",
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
fn Shell(role: Role) -> Element {
    let mut st = use_app_state();
    let screen = *st.screen.read();
    // Tiap pindah layar, gulir kembali ke atas supaya layar baru tidak mewarisi posisi gulir layar sebelumnya.
    use_effect(move || {
        let _ = screen;
        let _ = document::eval("document.querySelector('.screen-scroll')?.scrollTo(0, 0);");
    });
    let profile_open = *st.profile_open.read();
    let sheet_open = *st.sheet_open.read();
    let pesan_open = *st.pesan_open.read();
    let has_student = st.selected_student.read().is_some();

    let is_detail = screen.is_detail();
    // Panah kembali hanya di layar detail; layar tab tetap berjudul + avatar (tombol Back
    // Android / Escape tetap mem-pop back-stack, lihat state::go_back).
    let show_back = is_detail;
    let title = screen.title();

    let mut st_back = st;
    let on_back = if show_back {
        Some(EventHandler::new(move |_evt: MouseEvent| st_back.press_back()))
    } else {
        None
    };

    let body = match screen {
        Screen::HariIni => rsx! { HariIni {} },
        Screen::Siswa => rsx! { SiswaList {} },
        Screen::SiswaDetail => rsx! { SiswaDetail {} },
        Screen::KelasSaya => rsx! { KelasSaya {} },
        Screen::Kasus => rsx! { KasusList {} },
        Screen::KasusDetail => rsx! { KasusDetail {} },
    };

    rsx! {
        div { class: if is_detail { "shell shell--detail" } else { "shell" },
            AppBar { title: title.to_string(), on_back,
                button {
                    class: "icon-btn",
                    r#type: "button",
                    "aria-label": "Buka menu profil",
                    onclick: move |_| st.open_profile(),
                    Avatar { name: role.label().to_string(), size: 32 }
                }
            }

            main { class: "screen-scroll", {body} }

            if !is_detail {
                BottomNav { role }
                button {
                    class: "fab",
                    r#type: "button",
                    onclick: move |_| st.open_sheet(),
                    {Icon("plus", 22)}
                    span { "Catat kejadian" }
                }
            }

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
                ProfileMenu { role }
            }

            if sheet_open {
                KejadianSheet {}
            }

            if pesan_open && has_student {
                PesanSheet {}
            }
        }
    }
}

#[component]
fn ProfileMenu(role: Role) -> Element {
    let mut st = use_app_state();
    let theme = *st.theme.read();
    let light_selected = if theme == Theme::Light { "true" } else { "false" };
    let dark_selected = if theme == Theme::Dark { "true" } else { "false" };
    let nama = st.nama.read().clone();
    let username = st.username.read().clone();
    let base_url = st.base_url.read().clone();
    let display_name = if nama.is_empty() { role.label().to_string() } else { nama };

    rsx! {
        div { class: "profile-id",
            Avatar { name: display_name.clone(), size: 44 }
            div { class: "profile-text",
                div { class: "profile-name", "{display_name}" }
                div { class: "profile-role", "{role.label()} · @{username}" }
            }
        }

        div { class: "profile-server",
            {Icon("info", 16)}
            span { class: "profile-server-text", "Server: {base_url}" }
        }

        h3 { class: "sheet-section-title", "Tema" }
        div { class: "theme-switch",
            button {
                class: "theme-option",
                r#type: "button",
                "aria-pressed": "{light_selected}",
                onclick: move |_| st.set_theme(Theme::Light),
                {Icon("sun", 18)}
                span { "Terang" }
            }
            button {
                class: "theme-option",
                r#type: "button",
                "aria-pressed": "{dark_selected}",
                onclick: move |_| st.set_theme(Theme::Dark),
                {Icon("moon", 18)}
                span { "Gelap" }
            }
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
    let has_nav = st.role.read().is_some() && !st.screen.read().is_detail();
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
