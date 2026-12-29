//! Root aplikasi: provider state, layar pembuka atau shell mobile (app bar + layar +
//! bottom nav + FAB + overlay).

use dioxus::prelude::*;

use crate::components::app_bar::AppBar;
use crate::components::avatar::Avatar;
use crate::components::bottom_nav::BottomNav;
use crate::components::bottom_sheet::BottomSheet;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::components::kejadian_sheet::KejadianSheet;
use crate::screens::hari_ini::HariIni;
use crate::screens::role_picker::RolePicker;
use crate::screens::siswa::SiswaList;
use crate::screens::siswa_detail::SiswaDetail;
use crate::screens::PlaceholderScreen;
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
        None => rsx! { RolePicker {} },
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
    let profile_open = *st.profile_open.read();
    let sheet_open = *st.sheet_open.read();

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
        Screen::KelasSaya => rsx! { PlaceholderScreen { body: "Ringkasan kelas Anda akan tampil di sini." } },
        Screen::Kasus => rsx! { PlaceholderScreen { body: "Daftar kasus aktif akan tampil di sini." } },
        Screen::KasusDetail => rsx! { PlaceholderScreen { body: "Detail kasus dan sesi konseling akan tampil di sini." } },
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
                KejadianSheet { role }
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

    rsx! {
        div { class: "profile-id",
            Avatar { name: role.label().to_string(), size: 44 }
            div { class: "profile-text",
                div { class: "profile-name", "{role.label()}" }
                div { class: "profile-role", "Peran aktif" }
            }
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

        h3 { class: "sheet-section-title", "Ganti peran" }
        div { class: "role-options",
            for r in Role::ALL {
                button {
                    key: "{r:?}",
                    class: "role-option",
                    r#type: "button",
                    "aria-pressed": if r == role { "true" } else { "false" },
                    onclick: move |_| st.switch_role(r),
                    span { class: "role-option-icon", {Icon(r.icon(), 20)} }
                    span { class: "role-option-main",
                        span { class: "role-option-name", "{r.label()}" }
                        span { class: "role-option-desc", "{r.description()}" }
                    }
                    if r == role {
                        span { class: "role-option-check", {Icon("check", 18)} }
                    }
                }
            }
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
