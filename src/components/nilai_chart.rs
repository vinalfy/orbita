//! Grafik batang monokrom untuk nilai: tugas, UTS, UAS, nilai akhir.

use dioxus::prelude::*;

use crate::model::Nilai;

fn baris(label: &'static str, value: Option<f32>, key: &'static str) -> Element {
    let ada = value.is_some();
    let pct = value.unwrap_or(0.0).clamp(0.0, 100.0);
    let teks = match value {
        Some(v) => format!("{v:.1}"),
        None => "Belum ada".to_string(),
    };
    let lebar = format!("width: {pct:.1}%");
    rsx! {
        div { key: "{key}", class: "chart-row",
            span { class: "chart-label", "{label}" }
            div { class: "chart-track",
                if ada {
                    div { class: "chart-fill", style: "{lebar}" }
                }
            }
            span { class: "chart-value num", "{teks}" }
        }
    }
}

#[component]
pub fn NilaiChart(nilai: Nilai) -> Element {
    rsx! {
        div { class: "nilai-chart", role: "img", "aria-label": "Grafik nilai tugas, UTS, UAS, dan nilai akhir",
            {baris("Tugas", nilai.tugas, "tugas")}
            {baris("UTS", nilai.uts, "uts")}
            {baris("UAS", nilai.uas, "uas")}
            {baris("Nilai akhir", nilai.nilai_akhir, "akhir")}
        }
    }
}
