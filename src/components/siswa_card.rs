//! Kartu siswa: foto formal, nama, nomor absen, dan kelas.

use dioxus::prelude::*;

use crate::components::avatar::initials;

#[component]
pub fn SiswaCard(
    nama: String,
    #[props(default = 0)] nomor_absen: u32,
    #[props(default)] kelas: String,
    #[props(default)] foto_url: String,
) -> Element {
    let foto = foto_url.trim().to_string();
    let inisial = initials(&nama);
    let nomor = if nomor_absen == 0 {
        "Nomor absen belum tersedia".to_string()
    } else {
        format!("No. absen {nomor_absen}")
    };

    rsx! {
        div { class: "siswa-card",
            div { class: "siswa-photo-wrap",
                if foto.is_empty() {
                    div {
                        class: "siswa-photo siswa-photo--kosong",
                        role: "img",
                        "aria-label": "Foto formal {nama} belum tersedia",
                        span { class: "siswa-photo-inisial", "{inisial}" }
                    }
                } else {
                    img {
                        class: "siswa-photo",
                        src: "{foto}",
                        alt: "Foto formal {nama}",
                        loading: "lazy",
                    }
                }
            }
            div { class: "siswa-card-main",
                span { class: "siswa-card-nama", "{nama}" }
                span { class: "siswa-card-meta",
                    span { class: "num", "{nomor}" }
                    if !kelas.trim().is_empty() {
                        span { class: "siswa-card-sep", "·" }
                        span { "Kelas {kelas}" }
                    }
                }
            }
        }
    }
}
