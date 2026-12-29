//! Rencana Aksi Orbit Agent: rail langkah bernomor, badge Otomatis vs Perlu
//! Persetujuan, disclosure data pendukung, dan aksi Setujui / Edit / Tolak.
//! Semua aksi tulis menunggu persetujuan guru; UI tidak pernah mengeksekusi langsung.

use dioxus::prelude::*;
use serde_json::Value as JsonValue;

use crate::api;
use crate::components::bottom_sheet::BottomSheet;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::components::status_badge::StatusBadge;
use crate::model::{AgentLangkah, AgentPersetujuan, label_status_agen};
use crate::state::use_app_state;

fn ringkas_nilai(v: &JsonValue) -> String {
    match v {
        JsonValue::Null => String::new(),
        JsonValue::String(s) => s.trim().to_string(),
        JsonValue::Bool(b) => {
            if *b {
                "ya".to_string()
            } else {
                "tidak".to_string()
            }
        }
        JsonValue::Number(n) => n.to_string(),
        JsonValue::Array(arr) => arr
            .iter()
            .map(ringkas_nilai)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        JsonValue::Object(_) => serde_json::to_string(v).unwrap_or_default(),
    }
}

fn ringkas_argumen(arg: &JsonValue) -> String {
    let Some(map) = arg.as_object() else {
        return ringkas_nilai(arg);
    };
    if map.is_empty() {
        return String::new();
    }
    map.iter()
        .map(|(k, v)| {
            let label = k.replace('_', " ");
            let nilai = ringkas_nilai(v);
            if nilai.is_empty() {
                label
            } else {
                format!("{label}: {nilai}")
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn json_cantik(v: &JsonValue) -> String {
    serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string())
}

fn label_badge(step: &AgentLangkah) -> String {
    if step.otomatis() {
        "Otomatis".to_string()
    } else if step.status == "MenungguPersetujuan" {
        "Perlu Persetujuan".to_string()
    } else if step.status == "Menunggu" {
        "Menunggu".to_string()
    } else {
        label_status_agen(&step.status)
    }
}

fn varian_badge(step: &AgentLangkah) -> &'static str {
    if step.otomatis() {
        "outline"
    } else if step.status == "MenungguPersetujuan" {
        "solid"
    } else {
        step.badge_variant()
    }
}

fn kelas_step(step: &AgentLangkah) -> &'static str {
    match step.status.as_str() {
        "MenungguPersetujuan" => "menunggu-persetujuan",
        "Menunggu" => "menunggu",
        "Selesai" => "selesai",
        "Ditolak" => "ditolak",
        "Gagal" => "gagal",
        _ => "netral",
    }
}

#[component]
fn LangkahCard(
    step: AgentLangkah,
    persetujuan: Option<AgentPersetujuan>,
    run_menunggu: bool,
    disabled: bool,
    on_setujui: EventHandler<String>,
    on_edit: EventHandler<AgentLangkah>,
    on_tolak: EventHandler<AgentLangkah>,
) -> Element {
    let mut terbuka = use_signal(|| false);
    let expanded = *terbuka.read();
    let ringkasan = ringkas_argumen(&step.argumen);
    let argumen_pretty = json_cantik(&step.argumen);
    let hasil_pretty = if step.hasil.is_null() {
        None
    } else {
        Some(json_cantik(&step.hasil))
    };
    let badge_label = label_badge(&step);
    let badge_variant = varian_badge(&step);
    let kelas = kelas_step(&step);
    let bisa_diputuskan = step.bisa_diputuskan() && run_menunggu;

    let step_id_setujui = step.id.clone();
    let step_edit = step.clone();
    let step_tolak = step.clone();

    rsx! {
        article { class: "langkah-card langkah-card--{kelas}",
            div { class: "langkah-top",
                span { class: "langkah-nomor num", "{step.urutan}" }
                div { class: "langkah-title-wrap",
                    h4 { class: "langkah-tool", "{step.nama_tool}" }
                    span { class: "langkah-jenis", "{step.jenis}" }
                }
                StatusBadge { label: badge_label, variant: badge_variant, dot: true }
            }

            if !ringkasan.is_empty() {
                p { class: "langkah-ringkasan", "{ringkasan}" }
            }

            if step.otomatis() && !expanded {
                p { class: "langkah-status-teks", "Status: {step.status_label()}" }
            }

            if let Some(p) = persetujuan {
                p { class: "langkah-keputusan",
                    "Keputusan: {p.keputusan}"
                    if !p.waktu.trim().is_empty() {
                        span { class: "dot-sep", " · " }
                        span { class: "num", "{p.waktu}" }
                    }
                }
                if !p.alasan.trim().is_empty() {
                    p { class: "langkah-alasan", "Alasan: {p.alasan}" }
                }
            }

            button {
                class: "disclosure-btn",
                r#type: "button",
                "aria-expanded": if expanded { "true" } else { "false" },
                onclick: move |_| terbuka.set(!terbuka()),
                span { class: "disclosure-chevron", {Icon("chevron_right", 18)} }
                span { "Data pendukung" }
            }

            if expanded {
                div { class: "disclosure-panel",
                    p { class: "disclosure-label", "Argumen" }
                    pre { class: "agent-json", "{argumen_pretty}" }
                    if let Some(hasil) = hasil_pretty {
                        p { class: "disclosure-label", "Hasil" }
                        pre { class: "agent-json", "{hasil}" }
                    }
                }
            }

            if bisa_diputuskan {
                div { class: "approval-actions langkah-actions",
                    Button {
                        variant: "primary",
                        disabled,
                        on_click: move |_| on_setujui.call(step_id_setujui.clone()),
                        "Setujui"
                    }
                    Button {
                        variant: "ghost",
                        disabled,
                        on_click: move |_| on_edit.call(step_edit.clone()),
                        "Edit"
                    }
                    Button {
                        variant: "danger",
                        disabled,
                        on_click: move |_| on_tolak.call(step_tolak.clone()),
                        "Tolak"
                    }
                }
            } else if step.status == "Menunggu" {
                p { class: "langkah-terkunci", "Menunggu langkah sebelumnya diputuskan." }
            }
        }
    }
}

#[component]
pub fn RencanaAksi(on_changed: EventHandler<()>) -> Element {
    let mut st = use_app_state();
    let mut edit_step = use_signal(|| Option::<AgentLangkah>::None);
    let mut edit_argumen = use_signal(String::new);
    let mut edit_alasan = use_signal(String::new);
    let mut edit_error = use_signal(|| Option::<String>::None);
    let mut tolak_step = use_signal(|| Option::<AgentLangkah>::None);
    let mut tolak_alasan = use_signal(String::new);
    let mut tolak_error = use_signal(|| Option::<String>::None);

    let run_opt = st.agent.read().clone();
    let sending = *st.agent_kirim.read();
    let loading = *st.agent_loading.read();
    let error_now = st.agent_error.read().clone();
    let aksi_busy = loading || sending;

    let edit_open_now = edit_step.read().is_some();
    let edit_argumen_now = edit_argumen.read().clone();
    let edit_alasan_now = edit_alasan.read().clone();
    let edit_error_now = edit_error.read().clone();
    let edit_tool_now = edit_step
        .read()
        .as_ref()
        .map(|s| s.nama_tool.clone())
        .unwrap_or_default();
    let tolak_open_now = tolak_step.read().is_some();
    let tolak_alasan_now = tolak_alasan.read().clone();
    let tolak_error_now = tolak_error.read().clone();
    let tolak_tool_now = tolak_step
        .read()
        .as_ref()
        .map(|s| s.nama_tool.clone())
        .unwrap_or_default();

    let mut simpan_edit = move || {
        if *st.agent_loading.read() || *st.agent_kirim.read() {
            return;
        }
        let Some(step) = edit_step.read().clone() else {
            return;
        };
        let teks = edit_argumen.read().trim().to_string();
        let arg: JsonValue = match serde_json::from_str::<JsonValue>(&teks) {
            Ok(v) if v.is_object() => v,
            _ => {
                edit_error.set(Some("Argumen harus berupa objek JSON yang valid.".into()));
                return;
            }
        };
        let alasan = edit_alasan.read().trim().to_string();
        if alasan.chars().count() > 300 {
            edit_error.set(Some("Alasan edit maksimal 300 karakter.".into()));
            return;
        }
        let Some(run_id) = st.agent.read().as_ref().map(|r| r.run_id.clone()) else {
            return;
        };
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        edit_error.set(None);
        *st.agent_error.write() = None;
        *st.agent_loading.write() = true;
        spawn(async move {
            match api::agent_edit(&base, &token, &run_id, &step.id, arg, &alasan).await {
                Ok(res) => {
                    *st.agent_loading.write() = false;
                    edit_step.set(None);
                    st.terapkan_agen(res);
                    st.show_toast("Langkah diedit dan dijalankan".into());
                    on_changed.call(());
                }
                Err(e) => {
                    *st.agent_loading.write() = false;
                    edit_error.set(Some(e));
                }
            }
        });
    };

    let mut simpan_tolak = move || {
        if *st.agent_loading.read() || *st.agent_kirim.read() {
            return;
        }
        let Some(step) = tolak_step.read().clone() else {
            return;
        };
        let alasan = tolak_alasan.read().trim().to_string();
        if alasan.is_empty() {
            tolak_error.set(Some("Alasan penolakan wajib diisi.".into()));
            return;
        }
        if alasan.chars().count() > 500 {
            tolak_error.set(Some("Alasan penolakan maksimal 500 karakter.".into()));
            return;
        }
        let Some(run_id) = st.agent.read().as_ref().map(|r| r.run_id.clone()) else {
            return;
        };
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        tolak_error.set(None);
        *st.agent_error.write() = None;
        *st.agent_loading.write() = true;
        spawn(async move {
            match api::agent_tolak(&base, &token, &run_id, &step.id, &alasan).await {
                Ok(res) => {
                    *st.agent_loading.write() = false;
                    tolak_step.set(None);
                    st.terapkan_agen(res);
                    st.show_toast("Langkah ditolak".into());
                    on_changed.call(());
                }
                Err(e) => {
                    *st.agent_loading.write() = false;
                    tolak_error.set(Some(e));
                }
            }
        });
    };

    let mut muat_ulang_status = move || {
        if *st.agent_loading.read() || *st.agent_kirim.read() {
            return;
        }
        let Some(run_id) = st.agent.read().as_ref().map(|r| r.run_id.clone()) else {
            return;
        };
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        *st.agent_error.write() = None;
        *st.agent_loading.write() = true;
        spawn(async move {
            match api::agent_status(&base, &token, &run_id).await {
                Ok(res) => {
                    *st.agent_loading.write() = false;
                    st.terapkan_agen(res);
                }
                Err(e) => {
                    *st.agent_loading.write() = false;
                    *st.agent_error.write() = Some(e);
                }
            }
        });
    };

    rsx! {
        div { class: "rencana-wrap",
            if sending {
                div { class: "loading-line", role: "status", "aria-live": "polite",
                    span { class: "spinner", "aria-hidden": "true" }
                    span { "Mengirim perintah ke Orbit..." }
                }
            } else if loading {
                div { class: "loading-line", role: "status", "aria-live": "polite",
                    span { class: "spinner", "aria-hidden": "true" }
                    span { "Memuat status rencana..." }
                }
            }

            if let Some(msg) = error_now.clone() {
                div { class: "error-box", role: "alert",
                    p { class: "inline-error",
                        {Icon("warning", 16)}
                        span { "{msg}" }
                    }
                    Button {
                        variant: "ghost",
                        on_click: move |_| {
                            *st.agent_error.write() = None;
                        },
                        "Tutup pesan"
                    }
                }
            }

            if let Some(run) = run_opt {
                {
                    let agent_run = run.run();
                    let run_menunggu = run.status == "MenungguPersetujuan";
                    rsx! {
                        section { class: "rencana-aksi", "aria-label": "Rencana Aksi",
                            div { class: "rencana-head",
                                h4 { class: "rencana-title", "Rencana Aksi" }
                                StatusBadge {
                                    label: agent_run.status_label(),
                                    variant: agent_run.badge_variant(),
                                    dot: true,
                                }
                            }
                            if run_menunggu {
                                p { class: "rencana-note",
                                    "Aksi tulis belum dijalankan. Periksa lalu pilih Setujui, Edit, atau Tolak."
                                }
                            }
                            div { class: "rencana-rail",
                                for step in run.langkah.clone() {
                                    {
                                        let persetujuan = run
                                            .persetujuan
                                            .iter()
                                            .rev()
                                            .find(|p| p.langkah_id == step.id)
                                            .cloned();
                                        let step_key = step.id.clone();
                                        rsx! {
                                            LangkahCard {
                                                key: "{step_key}",
                                                step: step.clone(),
                                                persetujuan,
                                                run_menunggu,
                                                disabled: aksi_busy,
                                                on_setujui: move |step_id: String| {
                                                    if *st.agent_loading.read() || *st.agent_kirim.read() {
                                                        return;
                                                    }
                                                    let Some(run_id) = st.agent.read().as_ref().map(|r| r.run_id.clone()) else {
                                                        return;
                                                    };
                                                    let base = st.base_url.read().clone();
                                                    let token = st.token.read().clone();
                                                    *st.agent_error.write() = None;
                                                    *st.agent_loading.write() = true;
                                                    spawn(async move {
                                                        match api::agent_setujui(&base, &token, &run_id, &step_id).await {
                                                            Ok(res) => {
                                                                *st.agent_loading.write() = false;
                                                                let selesai = res.status == "Selesai";
                                                                let ringkasan = res.ringkasan.clone();
                                                                st.terapkan_agen(res);
                                                                st.show_toast(if selesai && !ringkasan.trim().is_empty() {
                                                                    ringkasan
                                                                } else {
                                                                    "Langkah disetujui".to_string()
                                                                });
                                                                on_changed.call(());
                                                            }
                                                            Err(e) => {
                                                                *st.agent_loading.write() = false;
                                                                *st.agent_error.write() = Some(e);
                                                            }
                                                        }
                                                    });
                                                },
                                                on_edit: move |step: AgentLangkah| {
                                                    edit_argumen.set(json_cantik(&step.argumen));
                                                    edit_alasan.set(String::new());
                                                    edit_error.set(None);
                                                    edit_step.set(Some(step));
                                                },
                                                on_tolak: move |step: AgentLangkah| {
                                                    tolak_alasan.set(String::new());
                                                    tolak_error.set(None);
                                                    tolak_step.set(Some(step));
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                            if !run.ringkasan.trim().is_empty() {
                                div { class: "rencana-ringkasan",
                                    p { class: "rencana-ringkasan-label", "Ringkasan" }
                                    p { class: "rencana-ringkasan-teks", "{run.ringkasan}" }
                                }
                            }
                            div { class: "rencana-foot",
                                button {
                                    class: "text-link",
                                    r#type: "button",
                                    disabled: aksi_busy,
                                    onclick: move |_| muat_ulang_status(),
                                    "Muat ulang status"
                                }
                            }
                        }
                    }
                }
            }

            BottomSheet {
                open: edit_open_now,
                title: "Edit langkah".to_string(),
                on_close: move |_| {
                    edit_step.set(None);
                    edit_error.set(None);
                },
                footer: rsx! {
                    div { class: "form-actions",
                        Button {
                            variant: "ghost",
                            disabled: aksi_busy,
                            on_click: move |_| {
                                edit_step.set(None);
                                edit_error.set(None);
                            },
                            "Batal"
                        }
                        Button {
                            variant: "primary",
                            disabled: aksi_busy,
                            on_click: move |_| simpan_edit(),
                            if aksi_busy {
                                span { class: "spinner", "aria-hidden": "true" }
                                span { "Menyimpan..." }
                            } else {
                                span { "Simpan edit" }
                            }
                        }
                    }
                },
                div { class: "form-stack",
                    p { class: "field-help", "Tool: {edit_tool_now}" }
                    div { class: "field",
                        label { class: "field-label", r#for: "agent-edit-argumen", "Argumen (JSON)" }
                        textarea {
                            id: "agent-edit-argumen",
                            class: "field-input agent-json-input",
                            rows: 8,
                            spellcheck: "false",
                            value: "{edit_argumen_now}",
                            oninput: move |evt| edit_argumen.set(evt.value()),
                        }
                        p { class: "field-help",
                            "Edit argumen dalam format objek JSON. Argumen divalidasi ulang oleh server sebelum dijalankan."
                        }
                    }
                    div { class: "field",
                        label { class: "field-label", r#for: "agent-edit-alasan", "Alasan edit (opsional)" }
                        textarea {
                            id: "agent-edit-alasan",
                            class: "field-input",
                            rows: 2,
                            placeholder: "Catatan mengapa argumen diubah",
                            value: "{edit_alasan_now}",
                            oninput: move |evt| edit_alasan.set(evt.value()),
                        }
                    }
                    if let Some(msg) = edit_error_now {
                        p { class: "inline-error", role: "alert",
                            {Icon("warning", 16)}
                            span { "{msg}" }
                        }
                    }
                }
            }

            BottomSheet {
                open: tolak_open_now,
                title: "Tolak langkah".to_string(),
                on_close: move |_| {
                    tolak_step.set(None);
                    tolak_error.set(None);
                },
                footer: rsx! {
                    div { class: "form-actions",
                        Button {
                            variant: "ghost",
                            disabled: aksi_busy,
                            on_click: move |_| {
                                tolak_step.set(None);
                                tolak_error.set(None);
                            },
                            "Batal"
                        }
                        Button {
                            variant: "danger",
                            disabled: aksi_busy || tolak_alasan_now.trim().is_empty(),
                            on_click: move |_| simpan_tolak(),
                            if aksi_busy {
                                span { class: "spinner", "aria-hidden": "true" }
                                span { "Mengirim..." }
                            } else {
                                span { "Kirim penolakan" }
                            }
                        }
                    }
                },
                div { class: "form-stack",
                    p { class: "field-help", "Tool: {tolak_tool_now}" }
                    div { class: "field",
                        label { class: "field-label", r#for: "agent-tolak-alasan", "Alasan penolakan" }
                        textarea {
                            id: "agent-tolak-alasan",
                            class: "field-input",
                            rows: 3,
                            required: true,
                            placeholder: "Wajib diisi, jelaskan mengapa langkah ditolak",
                            value: "{tolak_alasan_now}",
                            oninput: move |evt| tolak_alasan.set(evt.value()),
                        }
                        if tolak_alasan_now.trim().is_empty() {
                            p { class: "field-help", "Alasan wajib diisi sebelum mengirim penolakan." }
                        }
                    }
                    if let Some(msg) = tolak_error_now {
                        p { class: "inline-error", role: "alert",
                            {Icon("warning", 16)}
                            span { "{msg}" }
                        }
                    }
                }
            }
        }
    }
}
