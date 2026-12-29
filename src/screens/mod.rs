//! Layar-layar STARLORD. Untuk saat ini baru layar pembuka (pilih peran);
//! layar lain masih placeholder jujur yang diisi pada task berikutnya.

pub mod hari_ini;
pub mod role_picker;
pub mod siswa;
pub mod siswa_detail;

use dioxus::prelude::*;

use crate::components::badge::Badge;

/// Placeholder untuk layar yang belum diisi (ditandai jelas "Segera hadir").
#[component]
pub fn PlaceholderScreen(body: String) -> Element {
    rsx! {
        section { class: "placeholder-card",
            Badge { status: "neutral", "Segera hadir" }
            p { class: "placeholder-text", "{body}" }
        }
    }
}
