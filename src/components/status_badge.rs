//! Badge status monokrom. Status dibedakan lewat teks label dan pola garis/isi,
//! bukan hanya warna. Varian: outline, solid, dashed, double, underlined.

use dioxus::prelude::*;

#[component]
pub fn StatusBadge(
    label: String,
    #[props(default = "outline")] variant: &'static str,
    #[props(default = false)] dot: bool,
) -> Element {
    let class = if dot {
        format!("badge badge--{variant} badge--dot")
    } else {
        format!("badge badge--{variant}")
    };
    rsx! {
        span { class: "{class}", "{label}" }
    }
}
