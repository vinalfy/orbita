//! Layar pembuka: pilih peran. Tema terang/gelap bisa diganti dari sini.

use dioxus::prelude::*;

use crate::components::icons::Icon;
use crate::state::{use_app_state, Role, Theme};

#[component]
pub fn RolePicker() -> Element {
    let mut st = use_app_state();
    let theme = *st.theme.read();
    let (theme_icon, theme_text, theme_label) = match theme {
        Theme::Light => ("moon", "Gelap", "Gunakan tema gelap"),
        Theme::Dark => ("sun", "Terang", "Gunakan tema terang"),
    };
    let roles = Role::ALL;

    rsx! {
        main { class: "role-picker",
            div { class: "rp-inner",
                header { class: "rp-top",
                    span { class: "wordmark",
                        "STARLORD"
                        span { class: "wordmark-dot", "." }
                    }
                    button {
                        class: "theme-btn",
                        r#type: "button",
                        "aria-label": "{theme_label}",
                        onclick: move |_| st.toggle_theme(),
                        {Icon(theme_icon, 18)}
                        span { "{theme_text}" }
                    }
                }

                div { class: "rp-main",
                    h1 { class: "rp-title", "Pilih peran" }
                    p { class: "rp-sub",
                        "Satu tempat untuk riwayat dan catatan siswa. Pilih peran untuk mulai."
                    }

                    div { class: "rp-list",
                        for role in roles {
                            button {
                                key: "{role:?}",
                                class: "role-card",
                                r#type: "button",
                                onclick: move |_| st.switch_role(role),
                                span { class: "role-card-icon", {Icon(role.icon(), 26)} }
                                span { class: "role-card-text",
                                    span { class: "role-card-name", "{role.label()}" }
                                    span { class: "role-card-desc", "{role.description()}" }
                                }
                                span { class: "role-card-chevron", {Icon("chevron_right", 20)} }
                            }
                        }
                    }
                }

                p { class: "rp-foot", "Versi pratinjau, data masih contoh." }
            }
        }
    }
}
