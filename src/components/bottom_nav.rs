//! Bottom navigation mobile: 2-3 item sesuai peran, item aktif ditandai aksen + aria-current.

use dioxus::prelude::*;

use crate::components::icons::Icon;
use crate::state::{menu_for, nav_icon, use_app_state, Role, Screen};

#[component]
pub fn BottomNav(role: Role) -> Element {
    let mut st = use_app_state();
    let current = *st.screen.read();
    let items: Vec<(Screen, &'static str, bool)> = menu_for(role)
        .into_iter()
        .map(|(screen, label)| (screen, label, screen == current))
        .collect();

    rsx! {
        nav { class: "bottom-nav", "aria-label": "Navigasi utama",
            for (idx, (screen, label, active)) in items.into_iter().enumerate() {
                button {
                    key: "{idx}",
                    class: if active { "nav-item nav-item--active" } else { "nav-item" },
                    r#type: "button",
                    "aria-current": if active { Some("page") } else { None },
                    onclick: move |_| st.jump_tab(screen),
                    span { class: "nav-item-icon", {Icon(nav_icon(screen), 22)} }
                    span { class: "nav-label", "{label}" }
                }
            }
        }
    }
}
