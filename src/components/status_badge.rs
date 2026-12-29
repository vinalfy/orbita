//! Badge status monokrom. Status dibedakan lewat teks label dan pola garis/isi,
//! bukan hanya warna. Varian: outline, solid, dashed, double, underlined.

use dioxus::prelude::*;

#[component]
pub fn StatusBadge(label: String, #[props(default = "outline")] variant: &'static str) -> Element {
    rsx! {
        span { class: "badge badge--{variant}", "{label}" }
    }
}
