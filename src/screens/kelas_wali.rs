//! Layar Kelas Wali: siswa kelas binaan, rekap absensi, nilai semua mapel
//! (mapel lain baca saja + Minta koreksi ke guru mapel), dan pengesahan rapor.

use dioxus::prelude::*;

use crate::api;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::components::siswa_card::SiswaCard;
use crate::components::status_badge::StatusBadge;
use crate::model::{AppData, Rapor};
use crate::state::{use_app_state, Peran};

fn terapkan_rapor(
    mut data: Signal<AppData>,
    mut rapor_sig: Signal<Option<Rapor>>,
    updated: Rapor,
) {
    rapor_sig.set(Some(updated.clone()));
    let mut d = data.write();
    if let Some(item) = d
        .rapor
        .iter_mut()
        .find(|r| r.id == updated.id || r.student_id == updated.student_id)
    {
        *item = updated;
    } else {
        d.rapor.push(updated);
    }
}

#[component]
pub fn KelasWali() -> Element {
    let mut st = use_app_state();
    let roles = st.roles.read().clone();
    if !roles.contains(&Peran::WaliKelas) {
        return rsx! {
            div { class: "empty-state",
                {Icon("lock", 24)}
                p { class: "empty-title", "Halaman ini khusus wali kelas." }
                p { class: "empty-text", "Akun Anda tidak memiliki peran Wali Kelas." }
            }
        };
    }

    let data = st.data.read().clone();
    let kelas = match data.kelas_wali.clone() {
        Some(k) if !k.trim().is_empty() => k,
        _ => data
            .students
            .first()
            .map(|s| s.kelas.clone())
            .filter(|k| !k.trim().is_empty())
            .unwrap_or_else(|| "Kelas wali belum tersedia".to_string()),
    };
    let kelas_ada = data
        .kelas_wali
        .as_deref()
        .map(|k| !k.trim().is_empty())
        .unwrap_or(false);
    let students: Vec<crate::model::Student> = if kelas_ada {
        data.kelas_siswa(&kelas).into_iter().cloned().collect()
    } else {
        data.students.clone()
    };
    let own_mapel = data.mapel_dari_jadwal();

    let mut selected = use_signal(|| Option::<String>::None);
    let mut rapor = use_signal(|| Option::<Rapor>::None);
    let mut loading_rapor = use_signal(|| false);
    let mut error_rapor = use_signal(|| Option::<String>::None);
    let mut reload_rapor = use_signal(|| 0u32);

    let mut minta_id = use_signal(|| Option::<String>::None);
    let mut minta_alasan = use_signal(String::new);
    let mut minta_saving = use_signal(|| false);
    let mut minta_error = use_signal(|| Option::<String>::None);
    let mut minta_info = use_signal(|| Option::<String>::None);

    let mut sah_saving = use_signal(|| false);
    let mut sah_error = use_signal(|| Option::<String>::None);

    let selected_now = selected.read().clone();
    use_effect(move || {
        let _ = *reload_rapor.read();
        let Some(sid) = selected.read().clone() else {
            loading_rapor.set(false);
            return;
        };
        loading_rapor.set(true);
        error_rapor.set(None);
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        spawn(async move {
            match api::rapor(&base, &token, &sid).await {
                Ok(r) => {
                    loading_rapor.set(false);
                    terapkan_rapor(st.data, rapor, r);
                }
                Err(e) => {
                    loading_rapor.set(false);
                    error_rapor.set(Some(e));
                }
            }
        });
    });

    let rapor_now = rapor.read().clone();
    let loading_now = *loading_rapor.read();
    let error_now = error_rapor.read().clone();
    let minta_id_now = minta_id.read().clone();
    let minta_alasan_now = minta_alasan.read().clone();
    let minta_saving_now = *minta_saving.read();
    let minta_error_now = minta_error.read().clone();
    let minta_info_now = minta_info.read().clone();
    let sah_saving_now = *sah_saving.read();
    let sah_error_now = sah_error.read().clone();

    let selected_student = selected_now
        .as_deref()
        .and_then(|id| students.iter().find(|s| s.id == id).cloned());
    let selected_id = selected_now.clone().unwrap_or_default();
    let selected_absen = selected_now
        .as_deref()
        .and_then(|id| st.data.read().absensi_for(id).cloned());

    rsx! {
        div { class: "screen-stack",
            div { class: "screen-head",
                h2 { class: "screen-heading", "Kelas {kelas}" }
                p { class: "screen-sub",
                    "Rekap absensi, nilai semua mapel, dan pengesahan rapor kelas binaan."
                }
            }

            if students.is_empty() {
                div { class: "empty-state",
                    {Icon("users", 24)}
                    p { class: "empty-title", "Belum ada siswa di kelas ini." }
                    p { class: "empty-text", "Data siswa dari server akan tampil di sini." }
                }
            }

            section { class: "detail-section",
                div { class: "section-title-row",
                    h3 { class: "section-title", "Rekap absensi" }
                    span { class: "section-note num", "{students.len()} siswa" }
                }
                if students.is_empty() {
                    p { class: "section-empty", "Belum ada data absensi." }
                } else {
                    div { class: "card-list",
                        for s in students.clone() {
                            {
                                let sid = s.id.clone();
                                let absen = data.absensi_for(&sid).cloned();
                                let aktif = selected_now.as_deref() == Some(sid.as_str());
                                rsx! {
                                    article {
                                        key: "absen-{sid}",
                                        class: if aktif { "card absen-row absen-row--aktif" } else { "card absen-row" },
                                        div { class: "absen-row-main",
                                            span { class: "absen-nama", "{s.name}" }
                                            span { class: "section-note num", "No. {s.nomor_absen}" }
                                        }
                                        if let Some(a) = absen {
                                            div { class: "absen-counts num",
                                                span { "H {a.hadir}" }
                                                span { "I {a.izin}" }
                                                span { "S {a.sakit}" }
                                                span { "A {a.alpa}" }
                                            }
                                        } else {
                                            span { class: "section-empty", "Belum ada rekap" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "detail-section",
                h3 { class: "section-title", "Pilih siswa untuk rapor" }
                if students.is_empty() {
                    p { class: "section-empty", "Belum ada siswa." }
                } else {
                    div { class: "card-list",
                        for s in students.clone() {
                            {
                                let sid = s.id.clone();
                                let sid_click = s.id.clone();
                                let aktif = selected_now.as_deref() == Some(sid.as_str());
                                let initial_rapor = data.rapor_for(&sid).cloned();
                                let selected_cmp = selected_now.clone();
                                rsx! {
                                    button {
                                        key: "pilih-{sid}",
                                        r#type: "button",
                                        class: if aktif { "pilih-siswa pilih-siswa--aktif" } else { "pilih-siswa" },
                                        onclick: move |_| {
                                            if selected_cmp.as_deref() == Some(sid_click.as_str()) {
                                                selected.set(None);
                                                rapor.set(None);
                                            } else {
                                                selected.set(Some(sid_click.clone()));
                                                rapor.set(initial_rapor.clone());
                                            }
                                            minta_id.set(None);
                                            minta_error.set(None);
                                            minta_info.set(None);
                                            sah_error.set(None);
                                        },
                                        SiswaCard {
                                            nama: s.name.clone(),
                                            nomor_absen: s.nomor_absen,
                                            kelas: s.kelas.clone(),
                                            foto_url: s.foto_formal.clone(),
                                        }
                                        span { class: "pilih-chevron", {Icon("chevron_right", 20)} }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(s) = selected_student.clone() {
                section { class: "detail-section",
                    div { class: "section-title-row",
                        h3 { class: "section-title", "Rapor {s.name}" }
                        button {
                            class: "text-link",
                            r#type: "button",
                            onclick: {
                                let sid_open = selected_id.clone();
                                move |_| st.open_student(sid_open.clone())
                            },
                            "Buka profil"
                        }
                    }

                    if let Some(a) = selected_absen.clone() {
                        div { class: "card absen-detail",
                            p { class: "section-note", "Rekap absensi siswa" }
                            div { class: "stat-grid",
                                div { class: "stat-card",
                                    span { class: "stat-label", "Hadir" }
                                    span { class: "stat-value num", "{a.hadir}" }
                                }
                                div { class: "stat-card",
                                    span { class: "stat-label", "Izin" }
                                    span { class: "stat-value num", "{a.izin}" }
                                }
                                div { class: "stat-card",
                                    span { class: "stat-label", "Sakit" }
                                    span { class: "stat-value num", "{a.sakit}" }
                                }
                                div { class: "stat-card",
                                    span { class: "stat-label", "Alpa" }
                                    span { class: "stat-value num", "{a.alpa}" }
                                }
                            }
                        }
                    }

                    if loading_now {
                        div { class: "loading-line", role: "status", "aria-live": "polite",
                            span { class: "spinner", "aria-hidden": "true" }
                            span { "Memuat rapor..." }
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
                                    let n = *reload_rapor.read();
                                    reload_rapor.set(n + 1);
                                },
                                "Coba lagi"
                            }
                        }
                    }

                    if let Some(r) = rapor_now.clone() {
                        div { class: "card rapor-card",
                            div { class: "jadwal-card-head",
                                div { class: "nilai-title-wrap",
                                    span { class: "nilai-mapel", "Semester {r.semester}" }
                                    span { class: "section-note", "Kelas {r.kelas}" }
                                }
                                if r.disahkan {
                                    StatusBadge { label: "Sudah disahkan".to_string(), variant: "solid" }
                                } else {
                                    StatusBadge { label: "Belum disahkan".to_string(), variant: "dashed" }
                                }
                            }

                            if r.nilai.is_empty() {
                                p { class: "section-empty", "Belum ada nilai mapel." }
                            } else {
                                p { class: "section-hint",
                                    "Semua mapel ditampilkan baca saja. Minta koreksi ke guru mapel untuk nilai mapel lain."
                                }
                                div { class: "card-list",
                                    for n in r.nilai.clone() {
                                        {
                                            let nid = n.id.clone();
                                            let mapel = n.mapel.clone();
                                            let milik_sendiri = own_mapel.is_empty()
                                                || own_mapel.iter().any(|m| m.trim() == mapel.trim());
                                            let boleh_minta = !milik_sendiri;
                                            let sedang_minta = minta_id_now.as_deref() == Some(nid.as_str());
                                            let nid_kirim = nid.clone();
                                            rsx! {
                                                article { key: "nilai-{nid}", class: "card nilai-card",
                                                    div { class: "jadwal-card-head",
                                                        div { class: "nilai-title-wrap",
                                                            span { class: "nilai-mapel", "{n.mapel}" }
                                                            if !n.guru_nama.trim().is_empty() {
                                                                span { class: "section-note", "Guru: {n.guru_nama}" }
                                                            }
                                                        }
                                                        if milik_sendiri {
                                                            StatusBadge { label: "Mapel Anda".to_string(), variant: "outline" }
                                                        } else {
                                                            StatusBadge { label: "Baca saja".to_string(), variant: "dashed" }
                                                        }
                                                    }
                                                    div { class: "nilai-rows",
                                                        div { class: "nilai-row",
                                                            span { class: "nilai-row-label", "Tugas" }
                                                            span { class: "num", "{fmt_opsional(n.tugas)}" }
                                                        }
                                                        div { class: "nilai-row",
                                                            span { class: "nilai-row-label", "UTS" }
                                                            span { class: "num", "{fmt_opsional(n.uts)}" }
                                                        }
                                                        div { class: "nilai-row",
                                                            span { class: "nilai-row-label", "UAS" }
                                                            span { class: "num", "{fmt_opsional(n.uas)}" }
                                                        }
                                                        div { class: "nilai-row nilai-row--akhir",
                                                            span { class: "nilai-row-label", "Nilai akhir" }
                                                            span { class: "num", "{fmt_opsional(n.nilai_akhir)}" }
                                                        }
                                                    }
                                                    if !n.deskripsi.trim().is_empty() {
                                                        p { class: "nilai-deskripsi", "{n.deskripsi}" }
                                                    }
                                                    if boleh_minta {
                                                        if sedang_minta {
                                                            div { class: "form-stack",
                                                                div { class: "field",
                                                                    label { class: "field-label", r#for: "minta-{nid}", "Alasan minta koreksi" }
                                                                    textarea {
                                                                        id: "minta-{nid}",
                                                                        class: "field-input",
                                                                        rows: 2,
                                                                        placeholder: "Wajib diisi untuk guru mapel",
                                                                        value: "{minta_alasan_now}",
                                                                        oninput: move |evt| minta_alasan.set(evt.value()),
                                                                    }
                                                                }
                                                                if let Some(msg) = minta_error_now.clone() {
                                                                    p { class: "inline-error", role: "alert",
                                                                        {Icon("warning", 16)}
                                                                        span { "{msg}" }
                                                                    }
                                                                }
                                                                div { class: "form-actions",
                                                                    Button {
                                                                        variant: "ghost",
                                                                        disabled: minta_saving_now,
                                                                        on_click: move |_| {
                                                                            minta_id.set(None);
                                                                            minta_error.set(None);
                                                                        },
                                                                        "Batal"
                                                                    }
                                                                    Button {
                                                                        variant: "primary",
                                                                        disabled: minta_saving_now,
                                                                        on_click: move |_| {
                                                                            if *minta_saving.read() {
                                                                                return;
                                                                            }
                                                                            let alasan = minta_alasan.read().trim().to_string();
                                                                            if alasan.is_empty() {
                                                                                minta_error.set(Some("Alasan minta koreksi wajib diisi.".into()));
                                                                                return;
                                                                            }
                                                                            let base = st.base_url.read().clone();
                                                                            let token = st.token.read().clone();
                                                                            let nid_c = nid_kirim.clone();
                                                                            minta_error.set(None);
                                                                            minta_info.set(None);
                                                                            minta_saving.set(true);
                                                                            spawn(async move {
                                                                                match api::minta_koreksi_nilai(&base, &token, &nid_c, &alasan).await {
                                                                                    Ok(()) => {
                                                                                        minta_saving.set(false);
                                                                                        minta_id.set(None);
                                                                                        minta_alasan.set(String::new());
                                                                                        minta_info.set(Some("Permintaan koreksi terkirim ke guru mapel.".into()));
                                                                                    }
                                                                                    Err(e) => {
                                                                                        minta_saving.set(false);
                                                                                        minta_error.set(Some(e));
                                                                                    }
                                                                                }
                                                                            });
                                                                        },
                                                                        if minta_saving_now {
                                                                            span { class: "spinner", "aria-hidden": "true" }
                                                                            span { "Mengirim..." }
                                                                        } else {
                                                                            span { "Kirim permintaan" }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        } else {
                                                            Button {
                                                                variant: "ghost",
                                                                on_click: move |_| {
                                                                    minta_id.set(Some(nid.clone()));
                                                                    minta_alasan.set(String::new());
                                                                    minta_error.set(None);
                                                                },
                                                                "Minta koreksi"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            if let Some(msg) = minta_info_now.clone() {
                                p { class: "notice-box", role: "status",
                                    {Icon("check", 18)}
                                    span { "{msg}" }
                                }
                            }

                            if !r.deskripsi.trim().is_empty() {
                                p { class: "nilai-deskripsi", "{r.deskripsi}" }
                            }
                            if !r.catatan_wali.trim().is_empty() {
                                p { class: "nilai-deskripsi", "Catatan wali kelas: {r.catatan_wali}" }
                            }
                            if r.disahkan {
                                p { class: "section-note",
                                    "Disahkan oleh {r.disahkan_oleh} pada {r.disahkan_pada}."
                                }
                            }

                            if let Some(msg) = sah_error_now.clone() {
                                p { class: "inline-error", role: "alert",
                                    {Icon("warning", 16)}
                                    span { "{msg}" }
                                }
                            }

                            if !r.disahkan {
                                Button {
                                    variant: "primary",
                                    full_width: true,
                                    disabled: sah_saving_now,
                                    on_click: {
                                        let sid_sah = selected_id.clone();
                                        move |_| {
                                            if *sah_saving.read() {
                                                return;
                                            }
                                            let base = st.base_url.read().clone();
                                            let token = st.token.read().clone();
                                            let sid_c = sid_sah.clone();
                                            sah_error.set(None);
                                            sah_saving.set(true);
                                            spawn(async move {
                                                match api::sahkan_rapor(&base, &token, &sid_c).await {
                                                    Ok(updated) => {
                                                        sah_saving.set(false);
                                                        terapkan_rapor(st.data, rapor, updated);
                                                        st.show_toast("Rapor disahkan".into());
                                                    }
                                                    Err(e) => {
                                                        sah_saving.set(false);
                                                        sah_error.set(Some(e));
                                                    }
                                                }
                                            });
                                        }
                                    },
                                    if sah_saving_now {
                                        span { class: "spinner", "aria-hidden": "true" }
                                        span { "Mengesahkan..." }
                                    } else {
                                        {Icon("check", 18)}
                                        span { "Sahkan rapor" }
                                    }
                                }
                            }
                        }
                    } else if !loading_now && error_now.is_none() && selected_now.is_some() {
                        div { class: "empty-state",
                            {Icon("book", 24)}
                            p { class: "empty-title", "Rapor belum tersedia." }
                            p { class: "empty-text", "Server belum mengirim rapor untuk siswa ini." }
                        }
                    }
                }
            }

            p { class: "section-hint",
                "Ingin melihat riwayat siswa? Pilih siswa lalu buka profil."
            }
        }
    }
}

fn fmt_opsional(v: Option<f32>) -> String {
    v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "-".to_string())
}
