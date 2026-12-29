//! Badge status: tint lembut + teks + ikon (status tidak pernah hanya warna).

use dioxus::prelude::*;

use crate::components::icons::Icon;

#[component]
pub fn Badge(status: &'static str, children: Element) -> Element {
    let (class, icon) = match status {
        "danger" => ("badge badge--danger", Some("warning")),
        "warning" => ("badge badge--warning", Some("refresh")),
        "success" => ("badge badge--success", Some("check")),
        "info" => ("badge badge--info", Some("calendar")),
        _ => ("badge badge--neutral", None),
    };

    rsx! {
        span { class: "{class}",
            if let Some(icon) = icon {
                span { class: "badge-icon", {Icon(icon, 14)} }
            }
            {children}
        }
    }
}
