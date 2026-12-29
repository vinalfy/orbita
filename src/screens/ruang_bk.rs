//! Layar Ruang BK: rujukan masuk, konseling rahasia, tindak lanjut, dan log audit.
//! Isi catatan konseling hanya dirender di layar ini saat peran BK + mode BK.

use dioxus::prelude::*;

use crate::api::{self, RuangBkRes};
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::components::status_badge::StatusBadge;
use crate::model::RencanaPendampingan;
use crate::state::{can_read_konseling, use_app_state, Peran};

fn status_rujukan_variant(status: &str) -> &'static str {
    let s = status.to_lowercase();
    if s.contains("selesai") || s.contains("ditangani") || s.contains("tuntas") {
        "solid"
    } else if s.contains("baru") || s.contains("masuk") || s.contains("menunggu") {
        "outline"
    } else {
        "double"
    }
}

fn terapkan_rencana(
    mut st: crate::state::AppState,
    mut rencana_sig: Signal<Vec<RencanaPendampingan>>,
    updated: RencanaPendampingan,
) {
    {
        let mut list = rencana_sig.write();
        if let Some(item) = list.iter_mut().find(|x| x.id == updated.id) {
            *item = updated.clone();
        } else {
            list.push(updated.clone());
        }
    }
    let mut d = st.data.write();
    if let Some(item) = d
        .rencana_pendampingan
        .iter_mut()
        .find(|x| x.id == updated.id)
    {
        *item = updated;
    } else {
        d.rencana_pendampingan.push(updated);
    }
}

#[component]
pub fn RuangBk() -> Element {
    let mut st = use_app_state();
    let roles = st.roles.read().clone();
    if !roles.contains(&Peran::Bk) {
        return rsx! {
            div { class: "empty-state",
                {Icon("lock", 24)}
                p { class: "empty-title", "Halaman ini khusus BK." }
                p { class: "empty-text", "Akun Anda tidak memiliki peran BK." }
            }
        };
    }

    let mode = *st.mode.read();
    let screen = *st.screen.read();
    let boleh_konseling = can_read_konseling(&roles, mode, screen);
    let _ = &mode;

    let initial = {
        let d = st.data.read();
        RuangBkRes {
            rujukan: d.rujukan.clone(),
            konseling: d.konseling.clone(),
            rencana_pendampingan: d.rencana_pendampingan.clone(),
            audit_log: d.audit_log.clone(),
        }
    };
    let mut rujukan_sig = use_signal(|| initial.rujukan.clone());
    let mut konseling_sig = use_signal(|| initial.konseling.clone());
    let mut rencana_sig = use_signal(|| initial.rencana_pendampingan.clone());
    let mut audit_sig = use_signal(|| initial.audit_log.clone());
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| Option::<String>::None);
    let mut reload = use_signal(|| 0u32);

    let mut selesai_saving = use_signal(|| Option::<String>::None);
    let mut selesai_error = use_signal(|| Option::<String>::None);

    use_effect(move || {
        let _ = *reload.read();
        let roles_now = st.roles.read().clone();
        let mode_now = *st.mode.read();
        let screen_now = *st.screen.read();
        let boleh = can_read_konseling(&roles_now, mode_now, screen_now);
        loading.set(true);
        error.set(None);
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        spawn(async move {
            match api::ruang_bk(&base, &token).await {
                Ok(res) => {
                    loading.set(false);
                    rujukan_sig.set(res.rujukan.clone());
                    rencana_sig.set(res.rencana_pendampingan.clone());
                    audit_sig.set(res.audit_log.clone());
                    if boleh {
                        konseling_sig.set(res.konseling.clone());
                    } else {
                        konseling_sig.set(Vec::new());
                    }
                    let mut d = st.data.write();
                    d.rujukan = res.rujukan;
                    d.rencana_pendampingan = res.rencana_pendampingan;
                    d.audit_log = res.audit_log;
                    if boleh {
                        d.konseling = res.konseling;
                    } else {
                        d.konseling.clear();
                    }
                }
                Err(e) => {
                    loading.set(false);
                    error.set(Some(e));
                }
            }
        });
    });

    let busy = *loading.read();
    let error_now = error.read().clone();
    let rujukan_list = rujukan_sig.read().clone();
    let konseling_list = konseling_sig.read().clone();
    let rencana_list = rencana_sig.read().clone();
    let audit_list = audit_sig.read().clone();
    let selesai_now = selesai_saving.read().clone();
    let selesai_error_now = selesai_error.read().clone();

    let students = st.data.read().students.clone();
    let nama_siswa = |id: &str, fallback: &str| -> String {
        if !fallback.trim().is_empty() {
            return fallback.to_string();
        }
        students
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Siswa".to_string())
    };

    rsx! {
        div { class: "screen-stack",
            div { class: "screen-head",
                h2 { class: "screen-heading", "Ruang BK" }
                p { class: "screen-sub",
                    "Rujukan masuk, konseling rahasia, dan tindak lanjut siswa."
                }
            }

            if !boleh_konseling {
                p { class: "notice-box", role: "alert",
                    {Icon("lock", 18)}
                    span { "Catatan konseling terkunci. Buka Ruang BK dalam mode BK untuk membaca." }
                }
            }

            if busy {
                div { class: "loading-line", role: "status", "aria-live": "polite",
                    span { class: "spinner", "aria-hidden": "true" }
                    span { "Memuat Ruang BK..." }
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

            section { class: "detail-section",
                div { class: "section-title-row",
                    h3 { class: "section-title", "Rujukan masuk" }
                    span { class: "section-note num", "{rujukan_list.len()} rujukan" }
                }
                if rujukan_list.is_empty() {
                    div { class: "empty-state",
                        {Icon("users", 24)}
                        p { class: "empty-title", "Belum ada rujukan masuk." }
                        p { class: "empty-text", "Rujukan dari guru akan tampil di sini." }
                    }
                } else {
                    div { class: "card-list",
                        for r in rujukan_list.clone() {
                            {
                                let nama = nama_siswa(&r.student_id, &r.student_nama);
                                let sid_open = r.student_id.clone();
                                let status_tampil = if r.status.trim().is_empty() {
                                    "Baru".to_string()
                                } else {
                                    r.status.clone()
                                };
                                let variant = status_rujukan_variant(&status_tampil);
                                rsx! {
                                    article { key: "rujukan-{r.id}", class: "card rujukan-card",
                                        div { class: "jadwal-card-head",
                                            div { class: "nilai-title-wrap",
                                                span { class: "nilai-mapel", "{nama}" }
                                                if !r.kelas.trim().is_empty() {
                                                    span { class: "section-note", "Kelas {r.kelas}" }
                                                }
                                            }
                                            StatusBadge { label: status_tampil, variant }
                                        }
                                        div { class: "jadwal-meta",
                                            if !r.pengirim.trim().is_empty() {
                                                span { "Dari {r.pengirim}" }
                                                span { class: "dot-sep", "·" }
                                            }
                                            span { class: "num", "{r.tanggal}" }
                                        }
                                        if !r.alasan.trim().is_empty() {
                                            p { class: "nilai-deskripsi", "Alasan: {r.alasan}" }
                                        }
                                        if !r.catatan.trim().is_empty() {
                                            p { class: "section-note", "{r.catatan}" }
                                        }
                                        if !r.student_id.trim().is_empty() {
                                            Button {
                                                variant: "ghost",
                                                full_width: true,
                                                on_click: move |_| st.open_student(sid_open.clone()),
                                                "Buka profil siswa"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "detail-section",
                div { class: "section-title-row",
                    h3 { class: "section-title", "Konseling" }
                    StatusBadge { label: "Rahasia".to_string(), variant: "double" }
                }
                if !boleh_konseling {
                    div { class: "secret-note",
                        {Icon("shield", 20)}
                        span { "Catatan konseling hanya bisa dibaca di Ruang BK dengan mode BK." }
                    }
                } else if konseling_list.is_empty() {
                    div { class: "empty-state",
                        p { class: "empty-title", "Belum ada catatan konseling." }
                        p { class: "empty-text", "Catatan sesi konseling akan tampil di sini." }
                    }
                } else {
                    p { class: "section-hint",
                        "Catatan ini rahasia. Jangan dibagikan di luar Ruang BK."
                    }
                    div { class: "card-list",
                        for k in konseling_list.clone() {
                            {
                                let nama = nama_siswa(&k.student_id, "");
                                rsx! {
                                    article { key: "konseling-{k.id}", class: "card konseling-card",
                                        div { class: "jadwal-card-head",
                                            span { class: "nilai-mapel", "{nama}" }
                                            span { class: "section-note num", "{k.tanggal}" }
                                        }
                                        if !k.topik.trim().is_empty() {
                                            StatusBadge { label: k.topik.clone(), variant: "outline" }
                                        }
                                        p { class: "konseling-isi", "{k.isi}" }
                                        if !k.konselor.trim().is_empty() {
                                            span { class: "section-note", "Konselor: {k.konselor}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "detail-section",
                div { class: "section-title-row",
                    h3 { class: "section-title", "Tindak lanjut" }
                    span { class: "section-note num", "{rencana_list.len()} rencana" }
                }
                if let Some(msg) = selesai_error_now.clone() {
                    p { class: "inline-error", role: "alert",
                        {Icon("warning", 16)}
                        span { "{msg}" }
                    }
                }
                if rencana_list.is_empty() {
                    div { class: "empty-state",
                        p { class: "empty-title", "Belum ada rencana pendampingan." }
                        p { class: "empty-text", "Rencana tindak lanjut siswa akan tampil di sini." }
                    }
                } else {
                    div { class: "card-list",
                        for r in rencana_list.clone() {
                            {
                                let rid = r.id.clone();
                                let rid_btn = r.id.clone();
                                let nama = nama_siswa(&r.student_id, &r.student_nama);
                                let selesai = r.selesai_tampil();
                                let sedang = selesai_now.as_deref() == Some(rid.as_str());
                                rsx! {
                                    article { key: "rencana-{rid}", class: "card tindak-card",
                                        div { class: "jadwal-card-head",
                                            div { class: "nilai-title-wrap",
                                                span { class: "tindak-judul", "{r.judul_tampil()}" }
                                                span { class: "section-note", "{nama}" }
                                            }
                                            if selesai {
                                                StatusBadge { label: "Selesai".to_string(), variant: "solid" }
                                            } else {
                                                StatusBadge { label: "Berjalan".to_string(), variant: "outline" }
                                            }
                                        }
                                        if !r.deskripsi.trim().is_empty() && r.deskripsi.trim() != r.judul.trim() {
                                            p { class: "tindak-desc", "{r.deskripsi}" }
                                        }
                                        if !r.tenggat.trim().is_empty() {
                                            p { class: "section-note num", "Tenggat {r.tenggat}" }
                                        }
                                        if !r.dibuat_oleh.trim().is_empty() {
                                            p { class: "section-note", "Dibuat oleh {r.dibuat_oleh}" }
                                        }
                                        if !selesai {
                                            Button {
                                                variant: "ghost",
                                                full_width: true,
                                                disabled: selesai_now.is_some(),
                                                on_click: move |_| {
                                                    if selesai_saving.read().is_some() {
                                                        return;
                                                    }
                                                    let base = st.base_url.read().clone();
                                                    let token = st.token.read().clone();
                                                    let id_c = rid_btn.clone();
                                                    selesai_error.set(None);
                                                    selesai_saving.set(Some(id_c.clone()));
                                                    spawn(async move {
                                                        match api::selesai_rencana(&base, &token, &id_c).await {
                                                            Ok(updated) => {
                                                                selesai_saving.set(None);
                                                                terapkan_rencana(st, rencana_sig, updated);
                                                                st.show_toast("Tindak lanjut selesai".into());
                                                            }
                                                            Err(e) => {
                                                                selesai_saving.set(None);
                                                                selesai_error.set(Some(e));
                                                            }
                                                        }
                                                    });
                                                },
                                                if sedang {
                                                    span { class: "spinner", "aria-hidden": "true" }
                                                    span { "Menyimpan..." }
                                                } else {
                                                    {Icon("check", 18)}
                                                    span { "Tandai selesai" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if !audit_list.is_empty() {
                section { class: "detail-section",
                    h3 { class: "section-title", "Log audit" }
                    div { class: "card-list",
                        for a in audit_list.clone() {
                            div { key: "audit-{a.id}", class: "card audit-row",
                                div { class: "jadwal-card-head",
                                    span { class: "audit-aksi", "{a.aksi}" }
                                    span { class: "section-note num", "{a.waktu}" }
                                }
                                span { class: "section-note", "{a.aktor} · {a.target}" }
                                if !a.detail.trim().is_empty() {
                                    p { class: "section-note", "{a.detail}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

