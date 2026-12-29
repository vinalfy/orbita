//! Avatar inisial (placeholder orang, bukan foto asli).

use dioxus::prelude::*;

/// "Guru Mapel" -> "GM", "BK" -> "BK".
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let out: String = if words.len() >= 2 {
        words.iter().take(2).filter_map(|w| w.chars().next()).collect()
    } else {
        words.first().map(|w| w.chars().take(2).collect()).unwrap_or_default()
    };
    out.to_uppercase()
}

#[component]
pub fn Avatar(name: String, #[props(default = 36)] size: u32) -> Element {
    let text = initials(&name);
    let font_size = ((size as f32) * 0.4).round().max(11.0) as u32;

    rsx! {
        span {
            class: "avatar",
            style: "width: {size}px; height: {size}px; font-size: {font_size}px",
            "aria-hidden": "true",
            "{text}"
        }
    }
}
