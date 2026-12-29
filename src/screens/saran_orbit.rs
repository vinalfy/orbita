//! Layar detail Saran Orbit: alasan, data pendukung, keputusan Setujui/Edit/Tolak
//! (tolak wajib alasan), riwayat keputusan, dan Tanya Orbit (panggilan AI).

use dioxus::prelude::*;

use crate::api;
use crate::components::approval_actions::ApprovalActions;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::components::status_badge::StatusBadge;
use crate::model::{SaranOrbit, StatusSaran};
use crate::state::use_app_state;

fn simpan_saran(
    mut st: crate::state::AppState,
    mut saran_sig: Signal<Option<SaranOrbit>>,
    updated: SaranOrbit,
) {
    saran_sig.set(Some(updated.clone()));
    let mut d = st.data.write();
    if let Some(item) = d.saran_orbit.iter_mut().find(|s| s.id == updated.id) {
        *item = updated;
    } else {
        d.saran_orbit.push(updated);
    }
}

#[component]
pub fn SaranOrbitScreen() -> Element {
    let mut st = use_app_state();
    let selected = st.saran_terpilih.read().clone();
    let Some(saran_id) = selected else {
        return rsx! {
            div { class: "empty-state",
                {Icon("chat", 24)}
                p { class: "empty-title", "Belum ada saran yang dipilih." }
                p { class: "empty-text", "Kembali ke Beranda lalu buka salah satu saran di Kotak Orbit." }
            }
        };
    };

    let initial = st.data.read().saran_for(&saran_id).cloned();
    let mut saran_sig = use_signal(|| initial);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| Option::<String>::None);
    let mut reload = use_signal(|| 0u32);

    let mut edit_open = use_signal(|| false);
    let mut edit_ringkasan = use_signal(String::new);
    let mut edit_alasan = use_signal(String::new);
    let mut tolak_open = use_signal(|| false);
    let mut tolak_alasan = use_signal(String::new);
    let mut saving = use_signal(|| false);
    let mut action_error = use_signal(|| Option::<String>::None);

    let mut tanya_q = use_signal(String::new);
    let mut tanya_loading = use_signal(|| false);
    let mut tanya_error = use_signal(|| Option::<String>::None);
    let mut tanya_jawaban = use_signal(|| Option::<(String, String)>::None);

    let id_fetch = saran_id.clone();
    use_effect(move || {
        let _ = *reload.read();
        loading.set(true);
        error.set(None);
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        let id_c = id_fetch.clone();
        spawn(async move {
            match api::saran_orbit(&base, &token).await {
                Ok(list) => {
                    loading.set(false);
                    let found = list.iter().find(|s| s.id == id_c).cloned();
                    st.data.write().saran_orbit = list;
                    if let Some(f) = found {
                        saran_sig.set(Some(f));
                    } else {
                        error.set(Some("Saran tidak ditemukan di server.".into()));
                    }
                }
                Err(e) => {
                    loading.set(false);
                    error.set(Some(e));
                }
            }
        });
    });

    let saran = saran_sig.read().clone();
    let busy = *loading.read();
    let error_now = error.read().clone();
    let saving_now = *saving.read();
    let action_error_now = action_error.read().clone();
    let edit_open_now = *edit_open.read();
    let tolak_open_now = *tolak_open.read();
    let edit_ringkasan_now = edit_ringkasan.read().clone();
    let edit_alasan_now = edit_alasan.read().clone();
    let tolak_alasan_now = tolak_alasan.read().clone();
    let tanya_q_now = tanya_q.read().clone();
    let tanya_busy = *tanya_loading.read();
    let tanya_error_now = tanya_error.read().clone();
    let tanya_jawaban_now = tanya_jawaban.read().clone();
    let saran_id_approve = saran_id.clone();
    let saran_id_edit = saran_id.clone();
    let saran_id_tolak = saran_id.clone();

    rsx! {
        div { class: "detail-stack",
            if busy {
                div { class: "loading-line", role: "status", "aria-live": "polite",
                    span { class: "spinner", "aria-hidden": "true" }
                    span { "Memuat saran Orbit..." }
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
                            let n = *reload.read();
                            reload.set(n + 1);
                        },
                        "Coba lagi"
                    }
                }
            }

            if let Some(s) = saran.clone() {
                section { class: "card saran-detail-card",
                    div { class: "jadwal-card-head",
                        div { class: "nilai-title-wrap",
                            span { class: "nilai-mapel", "{s.student_nama}" }
                            span { class: "section-note", "Kelas {s.kelas}" }
                        }
                        StatusBadge {
                            label: s.status.label().to_string(),
                            variant: s.status.badge_variant(),
                        }
                    }
                    if !s.dibuat_pada.trim().is_empty() {
                        p { class: "section-note num", "Dibuat {s.dibuat_pada}" }
                    }
                    p { class: "saran-detail-ringkasan", "{s.ringkasan}" }
                }

                section { class: "detail-section",
                    h3 { class: "section-title", "Alasan" }
                    if s.alasan.trim().is_empty() {
                        p { class: "section-empty", "Server tidak menyertakan alasan." }
                    } else {
                        p { class: "card card-text", "{s.alasan}" }
                    }
                }

                section { class: "detail-section",
                    h3 { class: "section-title", "Data pendukung" }
                    if s.data_pendukung.is_empty() {
                        p { class: "section-empty", "Belum ada data pendukung." }
                    } else {
                        ul { class: "saran-data-list",
                            for (idx, item) in s.data_pendukung.iter().enumerate() {
                                li { key: "data-{idx}", class: "card saran-data-item",
                                    span { class: "saran-data-bullet", "•" }
                                    span { "{item}" }
                                }
                            }
                        }
                    }
                }

                if s.status == StatusSaran::Menunggu {
                    section { class: "detail-section",
                        h3 { class: "section-title", "Keputusan" }
                        ApprovalActions {
                            disabled: saving_now,
                            on_approve: move |_| {
                                if *saving.read() {
                                    return;
                                }
                                let base = st.base_url.read().clone();
                                let token = st.token.read().clone();
                                let id_c = saran_id_approve.clone();
                                action_error.set(None);
                                saving.set(true);
                                spawn(async move {
                                    match api::setujui_saran(&base, &token, &id_c).await {
                                        Ok(updated) => {
                                            saving.set(false);
                                            simpan_saran(st, saran_sig, updated);
                                            st.show_toast("Saran disetujui".into());
                                        }
                                        Err(e) => {
                                            saving.set(false);
                                            action_error.set(Some(e));
                                        }
                                    }
                                });
                            },
                            on_edit: move |_| {
                                let r = saran_sig
                                    .read()
                                    .as_ref()
                                    .map(|x| x.ringkasan.clone())
                                    .unwrap_or_default();
                                edit_ringkasan.set(r);
                                edit_alasan.set(String::new());
                                edit_open.set(true);
                                tolak_open.set(false);
                                action_error.set(None);
                            },
                            on_reject: move |_| {
                                tolak_alasan.set(String::new());
                                tolak_open.set(true);
                                edit_open.set(false);
                                action_error.set(None);
                            },
                        }

                        if edit_open_now {
                            div { class: "card form-stack",
                                h4 { class: "section-title", "Edit ringkasan saran" }
                                div { class: "field",
                                    label { class: "field-label", r#for: "edit-ringkasan", "Ringkasan hasil edit" }
                                    textarea {
                                        id: "edit-ringkasan",
                                        class: "field-input",
                                        rows: 4,
                                        placeholder: "Tulis ringkasan saran yang sudah diperbaiki",
                                        value: "{edit_ringkasan_now}",
                                        oninput: move |evt| edit_ringkasan.set(evt.value()),
                                    }
                                }
                                div { class: "field",
                                    label { class: "field-label", r#for: "edit-alasan", "Catatan perubahan (opsional)" }
                                    textarea {
                                        id: "edit-alasan",
                                        class: "field-input",
                                        rows: 2,
                                        placeholder: "Alasan perubahan",
                                        value: "{edit_alasan_now}",
                                        oninput: move |evt| edit_alasan.set(evt.value()),
                                    }
                                }
                                div { class: "form-actions",
                                    Button {
                                        variant: "ghost",
                                        disabled: saving_now,
                                        on_click: move |_| edit_open.set(false),
                                        "Batal"
                                    }
                                    Button {
                                        variant: "primary",
                                        disabled: saving_now,
                                        on_click: move |_| {
                                            if *saving.read() {
                                                return;
                                            }
                                            let teks = edit_ringkasan.read().trim().to_string();
                                            if teks.is_empty() {
                                                action_error.set(Some("Ringkasan hasil edit wajib diisi.".into()));
                                                return;
                                            }
                                            let alasan = edit_alasan.read().trim().to_string();
                                            let base = st.base_url.read().clone();
                                            let token = st.token.read().clone();
                                            let id_c = saran_id_edit.clone();
                                            action_error.set(None);
                                            saving.set(true);
                                            spawn(async move {
                                                match api::edit_saran(&base, &token, &id_c, &teks, &alasan).await {
                                                    Ok(updated) => {
                                                        saving.set(false);
                                                        edit_open.set(false);
                                                        simpan_saran(st, saran_sig, updated);
                                                        st.show_toast("Saran diedit".into());
                                                    }
                                                    Err(e) => {
                                                        saving.set(false);
                                                        action_error.set(Some(e));
                                                    }
                                                }
                                            });
                                        },
                                        if saving_now {
                                            span { class: "spinner", "aria-hidden": "true" }
                                            span { "Menyimpan..." }
                                        } else {
                                            span { "Simpan edit" }
                                        }
                                    }
                                }
                            }
                        }

                        if tolak_open_now {
                            div { class: "card form-stack",
                                h4 { class: "section-title", "Tolak saran" }
                                div { class: "field",
                                    label { class: "field-label", r#for: "tolak-alasan", "Alasan penolakan" }
                                    textarea {
                                        id: "tolak-alasan",
                                        class: "field-input",
                                        rows: 3,
                                        placeholder: "Wajib diisi, jelaskan mengapa saran ditolak",
                                        value: "{tolak_alasan_now}",
                                        oninput: move |evt| tolak_alasan.set(evt.value()),
                                    }
                                }
                                div { class: "form-actions",
                                    Button {
                                        variant: "ghost",
                                        disabled: saving_now,
                                        on_click: move |_| tolak_open.set(false),
                                        "Batal"
                                    }
                                    Button {
                                        variant: "danger",
                                        disabled: saving_now,
                                        on_click: move |_| {
                                            if *saving.read() {
                                                return;
                                            }
                                            let alasan = tolak_alasan.read().trim().to_string();
                                            if alasan.is_empty() {
                                                action_error.set(Some("Alasan penolakan wajib diisi.".into()));
                                                return;
                                            }
                                            let base = st.base_url.read().clone();
                                            let token = st.token.read().clone();
                                            let id_c = saran_id_tolak.clone();
                                            action_error.set(None);
                                            saving.set(true);
                                            spawn(async move {
                                                match api::tolak_saran(&base, &token, &id_c, &alasan).await {
                                                    Ok(updated) => {
                                                        saving.set(false);
                                                        tolak_open.set(false);
                                                        simpan_saran(st, saran_sig, updated);
                                                        st.show_toast("Saran ditolak".into());
                                                    }
                                                    Err(e) => {
                                                        saving.set(false);
                                                        action_error.set(Some(e));
                                                    }
                                                }
                                            });
                                        },
                                        if saving_now {
                                            span { class: "spinner", "aria-hidden": "true" }
                                            span { "Mengirim..." }
                                        } else {
                                            span { "Kirim penolakan" }
                                        }
                                    }
                                }
                            }
                        }

                        if let Some(msg) = action_error_now.clone() {
                            p { class: "inline-error", role: "alert",
                                {Icon("warning", 16)}
                                span { "{msg}" }
                            }
                        }
                    }
                } else {
                    section { class: "detail-section",
                        h3 { class: "section-title", "Keputusan" }
                        div { class: "card",
                            p { class: "section-note", "Saran ini sudah diputuskan." }
                            if !s.alasan_keputusan.trim().is_empty() {
                                p { class: "nilai-deskripsi", "Alasan keputusan: {s.alasan_keputusan}" }
                            }
                        }
                    }
                }

                section { class: "detail-section",
                    h3 { class: "section-title", "Riwayat keputusan" }
                    if s.riwayat.is_empty() {
                        p { class: "section-empty", "Belum ada riwayat keputusan." }
                    } else {
                        div { class: "card-list",
                            for (idx, r) in s.riwayat.iter().enumerate() {
                                article { key: "riwayat-{idx}", class: "card riwayat-card",
                                    div { class: "jadwal-card-head",
                                        span { class: "riwayat-aksi", "{r.aksi}" }
                                        span { class: "section-note num", "{r.tanggal}" }
                                    }
                                    if !r.oleh.trim().is_empty() {
                                        span { class: "section-note", "Oleh {r.oleh}" }
                                    }
                                    if !r.teks.trim().is_empty() {
                                        p { class: "nilai-deskripsi", "{r.teks}" }
                                    }
                                    if !r.alasan.trim().is_empty() {
                                        p { class: "nilai-deskripsi", "Alasan: {r.alasan}" }
                                    }
                                }
                            }
                        }
                    }
                }

                section { class: "detail-section",
                    h3 { class: "section-title", "Tanya Orbit" }
                    p { class: "section-hint",
                        "Tanyakan hal terkait siswa ini ke Orbit. Jawaban AI adalah draf awal, periksa kembali sebelum dipakai."
                    }
                    div { class: "field",
                        label { class: "field-label", r#for: "tanya-orbit", "Pertanyaan" }
                        textarea {
                            id: "tanya-orbit",
                            class: "field-input",
                            rows: 3,
                            placeholder: "Contoh: apa yang perlu saya perhatikan dari siswa ini?",
                            value: "{tanya_q_now}",
                            oninput: move |evt| tanya_q.set(evt.value()),
                        }
                    }
                    if let Some(msg) = tanya_error_now.clone() {
                        p { class: "inline-error", role: "alert",
                            {Icon("warning", 16)}
                            span { "{msg}" }
                        }
                    }
                    Button {
                        variant: "primary",
                        full_width: true,
                        disabled: tanya_busy,
                        on_click: {
                            let sid_tanya = saran_sig
                                .read()
                                .as_ref()
                                .map(|x| x.student_id.clone())
                                .unwrap_or_default();
                            move |_| {
                                if *tanya_loading.read() {
                                    return;
                                }
                                let q = tanya_q.read().trim().to_string();
                                if q.is_empty() {
                                    tanya_error.set(Some("Pertanyaan belum diisi.".into()));
                                    return;
                                }
                                let base = st.base_url.read().clone();
                                let token = st.token.read().clone();
                                let sid = if sid_tanya.trim().is_empty() {
                                    None
                                } else {
                                    Some(sid_tanya.clone())
                                };
                                tanya_error.set(None);
                                tanya_jawaban.set(None);
                                tanya_loading.set(true);
                                spawn(async move {
                                    match api::tanya_orbit(&base, &token, &q, sid.as_deref()).await {
                                        Ok(res) => {
                                            tanya_loading.set(false);
                                            let label = if res.label.trim().is_empty() {
                                                "Draf AI, periksa dulu".to_string()
                                            } else {
                                                res.label.clone()
                                            };
                                            tanya_jawaban.set(Some((res.jawaban, label)));
                                        }
                                        Err(e) => {
                                            tanya_loading.set(false);
                                            tanya_error.set(Some(e));
                                        }
                                    }
                                });
                            }
                        },
                        if tanya_busy {
                            span { class: "spinner", "aria-hidden": "true" }
                            span { "Orbit sedang berpikir..." }
                        } else {
                            {Icon("send", 18)}
                            span { "Tanya Orbit" }
                        }
                    }
                    if let Some((jawaban, label)) = tanya_jawaban_now.clone() {
                        article { class: "card tanya-answer", role: "status",
                            StatusBadge { label, variant: "dashed" }
                            p { class: "tanya-answer-text", "{jawaban}" }
                        }
                    }
                }
            } else if !busy && error_now.is_none() {
                div { class: "empty-state",
                    {Icon("chat", 24)}
                    p { class: "empty-title", "Saran tidak ditemukan." }
                    p { class: "empty-text", "Kembali ke Beranda lalu buka ulang saran." }
                }
            }
        }
    }
}
