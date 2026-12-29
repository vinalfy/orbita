//! Layar "Detail Siswa" dengan 5 tab: Ringkasan, Absensi, Nilai, Rapor, Catatan.
//! Isi tab dan aksi mengikuti peran akun + konteks aktif (mode mengajar vs BK).
//! Catatan konseling tidak pernah dirender di sini; hanya di Ruang BK.

use dioxus::prelude::*;

use crate::api::{self, ProfilSiswaRes};
use crate::components::button::Button;
use crate::components::demo_note::DemoNote;
use crate::components::icons::Icon;
use crate::components::nilai_chart::NilaiChart;
use crate::components::siswa_card::SiswaCard;
use crate::components::status_badge::StatusBadge;
use crate::components::tab_bar::TabBar;
use crate::model::{
    AppData, ModeSesi, Nilai, Rapor, RencanaPendampingan, Student,
};
use crate::state::{use_app_state, Peran, TabProfil};

fn fmt0(v: Option<f32>) -> String {
    v.map(|x| format!("{x:.0}")).unwrap_or_else(|| "-".to_string())
}

fn fmt1(v: Option<f32>) -> String {
    v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "-".to_string())
}

fn parse_opsional(raw: &str, label: &str) -> Result<Option<f32>, String> {
    let t = raw.trim().replace(',', ".");
    if t.is_empty() {
        return Ok(None);
    }
    let v: f32 = t
        .parse()
        .map_err(|_| format!("{label} harus berupa angka."))?;
    if !(0.0..=100.0).contains(&v) {
        return Err(format!("{label} harus di antara 0 dan 100."));
    }
    Ok(Some(v))
}

fn profil_awal(data: &AppData, id: &str) -> Option<ProfilSiswaRes> {
    let student = data.student(id)?.clone();
    Some(ProfilSiswaRes {
        absensi: data.absensi_for(id).cloned(),
        nilai: data
            .nilai
            .iter()
            .filter(|n| n.student_id == id)
            .cloned()
            .collect(),
        rapor: data.rapor_for(id).cloned(),
        rencana_pendampingan: data
            .rencana_pendampingan
            .iter()
            .filter(|r| r.student_id == id)
            .cloned()
            .collect(),
        kontak: data.kontak_for(id).cloned(),
        punya_konseling: data.punya_catatan_konseling(id),
        student: Some(student),
    })
}

fn terapkan_nilai(
    mut profil: Signal<Option<ProfilSiswaRes>>,
    mut data: Signal<AppData>,
    updated: Nilai,
) {
    if let Some(pr) = profil.write().as_mut() {
        if let Some(item) = pr.nilai.iter_mut().find(|x| x.id == updated.id) {
            *item = updated.clone();
        } else {
            pr.nilai.push(updated.clone());
        }
    }
    let mut d = data.write();
    if let Some(item) = d.nilai.iter_mut().find(|x| x.id == updated.id) {
        *item = updated;
    } else {
        d.nilai.push(updated);
    }
}

fn terapkan_rapor(
    mut profil: Signal<Option<ProfilSiswaRes>>,
    mut data: Signal<AppData>,
    updated: Rapor,
) {
    if let Some(pr) = profil.write().as_mut() {
        pr.rapor = Some(updated.clone());
    }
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

fn terapkan_rencana(
    mut profil: Signal<Option<ProfilSiswaRes>>,
    mut data: Signal<AppData>,
    updated: RencanaPendampingan,
) {
    if let Some(pr) = profil.write().as_mut() {
        if let Some(item) = pr
            .rencana_pendampingan
            .iter_mut()
            .find(|x| x.id == updated.id)
        {
            *item = updated.clone();
        }
    }
    let mut d = data.write();
    if let Some(item) = d
        .rencana_pendampingan
        .iter_mut()
        .find(|x| x.id == updated.id)
    {
        *item = updated;
    }
}

#[component]
pub fn SiswaDetail() -> Element {
    let mut st = use_app_state();
    let selected = st.selected_student.read().clone();
    let Some(student_id) = selected else {
        return rsx! {
            div { class: "empty-state",
                p { class: "empty-title", "Siswa belum dipilih." }
                p { class: "empty-text", "Kembali ke daftar siswa lalu pilih siswa." }
            }
        };
    };

    let roles = st.roles.read().clone();
    let is_guru = roles.contains(&Peran::GuruMapel);
    let is_wali = roles.contains(&Peran::WaliKelas);
    let is_bk = roles.contains(&Peran::Bk);
    let mode = *st.mode.read();
    let mode_mengajar = mode == ModeSesi::Mengajar;
    let own_mapel = st.data.read().mapel_dari_jadwal();

    let initial = profil_awal(&st.data.read(), &student_id);
    let mut profil = use_signal(|| initial);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| Option::<String>::None);
    let mut reload = use_signal(|| 0u32);

    let mut editing = use_signal(|| Option::<String>::None);
    let mut f_tugas = use_signal(String::new);
    let mut f_uts = use_signal(String::new);
    let mut f_uas = use_signal(String::new);
    let mut f_deskripsi = use_signal(String::new);
    let mut f_alasan = use_signal(String::new);
    let mut saving = use_signal(|| false);
    let mut action_error = use_signal(|| Option::<String>::None);

    let mut minta_id = use_signal(|| Option::<String>::None);
    let mut minta_alasan = use_signal(String::new);
    let mut minta_saving = use_signal(|| false);
    let mut minta_error = use_signal(|| Option::<String>::None);

    let mut rapor_saving = use_signal(|| false);
    let mut rapor_error = use_signal(|| Option::<String>::None);

    let mut selesai_saving = use_signal(|| Option::<String>::None);
    let mut selesai_error = use_signal(|| Option::<String>::None);

    let sid_fetch = student_id.clone();
    use_effect(move || {
        let _ = *reload.read();
        loading.set(true);
        error.set(None);
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        let sid = sid_fetch.clone();
        spawn(async move {
            match api::profil_siswa(&base, &token, &sid).await {
                Ok(res) => {
                    loading.set(false);
                    profil.set(Some(res));
                }
                Err(e) => {
                    loading.set(false);
                    error.set(Some(e));
                }
            }
        });
    });

    let p: ProfilSiswaRes = profil.read().clone().unwrap_or_default();
    let student: Option<Student> = p.student.clone();
    let absensi = p.absensi.clone();
    let nilai_list = p.nilai.clone();
    let rapor_opt = p.rapor.clone();
    let rencana_list = p.rencana_pendampingan.clone();
    let kontak = p.kontak.clone();
    let busy = *loading.read();
    let error_now = error.read().clone();

    let tab_now = *st.tab_profil_aktif.read();
    let boleh_catatan = is_wali || is_bk;
    let aktif = if tab_now == TabProfil::Catatan && !boleh_catatan {
        TabProfil::Ringkasan
    } else {
        tab_now
    };
    let mut tab_labels = vec!["Ringkasan", "Absensi", "Nilai", "Rapor"];
    if boleh_catatan {
        tab_labels.push("Catatan");
    }
    let tabs: Vec<String> = tab_labels.iter().map(|s| s.to_string()).collect();

    let editing_now = editing.read().clone();
    let saving_now = *saving.read();
    let action_error_now = action_error.read().clone();
    let minta_id_now = minta_id.read().clone();
    let minta_alasan_now = minta_alasan.read().clone();
    let minta_saving_now = *minta_saving.read();
    let minta_error_now = minta_error.read().clone();
    let rapor_saving_now = *rapor_saving.read();
    let rapor_error_now = rapor_error.read().clone();
    let selesai_saving_now = selesai_saving.read().clone();
    let selesai_error_now = selesai_error.read().clone();
    let f_tugas_now = f_tugas.read().clone();
    let f_uts_now = f_uts.read().clone();
    let f_uas_now = f_uas.read().clone();
    let f_deskripsi_now = f_deskripsi.read().clone();
    let f_alasan_now = f_alasan.read().clone();

    let student_id_rapor = student_id.clone();
    let header = match &student {
        Some(s) => rsx! {
            section { class: "card student-head",
                SiswaCard {
                    nama: s.name.clone(),
                    nomor_absen: s.nomor_absen,
                    kelas: s.kelas.clone(),
                    foto_url: s.foto_formal.clone(),
                }
            }
        },
        None => rsx! {},
    };

    rsx! {
        div { class: "detail-stack",
            {header}

            if busy {
                div { class: "loading-line", role: "status", "aria-live": "polite",
                    span { class: "spinner", "aria-hidden": "true" }
                    span { "Memuat profil siswa..." }
                }
            }

            if let Some(msg) = error_now {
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

            TabBar {
                active: aktif.label().to_string(),
                tabs,
                on_select: move |name: String| {
                    let t = match name.as_str() {
                        "Absensi" => TabProfil::Absensi,
                        "Nilai" => TabProfil::Nilai,
                        "Rapor" => TabProfil::Rapor,
                        "Catatan" => TabProfil::Catatan,
                        _ => TabProfil::Ringkasan,
                    };
                    *st.tab_profil_aktif.write() = t;
                },
            }

            if mode == ModeSesi::Bk {
                p { class: "notice-box", role: "status",
                    {Icon("shield", 18)}
                    span { "Mode BK: nilai dan rapor tidak diubah dari profil ini. Catatan konseling hanya ada di Ruang BK." }
                }
            }

            // ---------------- Ringkasan ----------------
            if aktif == TabProfil::Ringkasan {
                section { class: "detail-section",
                    h3 { class: "section-title", "Status Orbit" }
                    if let Some(s) = student.as_ref() {
                        if let Some(status) = s.status_orbit {
                            div { class: "card orbit-card",
                                StatusBadge {
                                    label: status.label().to_string(),
                                    variant: status.badge_variant(),
                                }
                                p { class: "orbit-reason",
                                    if s.alasan_orbit.trim().is_empty() {
                                        "Belum ada alasan dari server."
                                    } else {
                                        "{s.alasan_orbit}"
                                    }
                                }
                            }
                        } else {
                            div { class: "empty-state",
                                p { class: "empty-title", "Status Orbit belum tersedia." }
                                p { class: "empty-text", "Server belum mengirim status Orbit untuk siswa ini." }
                            }
                        }
                    } else if !busy {
                        p { class: "section-empty", "Data siswa belum tersedia." }
                    }
                }

                section { class: "detail-section",
                    h3 { class: "section-title", "Kontak orang tua" }
                    if let Some(k) = kontak.clone() {
                        div { class: "card contact-card",
                            span { class: "contact-icon", {Icon("phone", 20)} }
                            div { class: "contact-main",
                                span { class: "contact-name", "{k.nama}" }
                                span { class: "contact-phone num", "{k.telp}" }
                            }
                        }
                    } else if !busy {
                        p { class: "section-empty", "Kontak orang tua belum tersedia." }
                    }
                }

                if p.punya_konseling {
                    p { class: "notice-box",
                        {Icon("shield", 18)}
                        span { "Ada catatan konseling (rahasia). Isi catatan hanya bisa dibaca BK di Ruang BK." }
                    }
                }

                DemoNote {}
            }

            // ---------------- Absensi ----------------
            if aktif == TabProfil::Absensi {
                section { class: "detail-section",
                    h3 { class: "section-title", "Rekap absensi" }
                    if let Some(a) = absensi.clone() {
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
                        p { class: "section-hint num", "Total tercatat: {a.total()} sesi. Tidak hadir: {a.tidak_hadir}." }
                    } else if !busy {
                        div { class: "empty-state",
                            {Icon("calendar", 24)}
                            p { class: "empty-title", "Belum ada rekap absensi." }
                            p { class: "empty-text", "Data absensi siswa belum dikirim server." }
                        }
                    }
                }
            }

            // ---------------- Nilai ----------------
            if aktif == TabProfil::Nilai {
                section { class: "detail-section",
                    h3 { class: "section-title", "Nilai" }
                    if nilai_list.is_empty() {
                        if !busy {
                            div { class: "empty-state",
                                {Icon("chart", 24)}
                                p { class: "empty-title", "Belum ada nilai." }
                                p { class: "empty-text", "Nilai yang dikirim server akan tampil di sini." }
                            }
                        }
                    } else {
                        if !mode_mengajar || !is_guru {
                            p { class: "section-hint",
                                if is_wali && mode_mengajar {
                                    "Nilai mapel lain bersifat baca saja. Minta koreksi ke guru mapel bila ada yang keliru."
                                } else {
                                    "Nilai hanya bisa dilihat pada konteks ini."
                                }
                            }
                        }
                        div { class: "card-list",
                            for n in nilai_list.clone() {
                                {
                                    let nid = n.id.clone();
                                    let mapel = n.mapel.clone();
                                    let sid_loop = student_id.clone();
                                    let milik_sendiri = own_mapel.is_empty()
                                        || own_mapel.iter().any(|m| m.trim() == mapel.trim());
                                    let boleh_nilai = is_guru && mode_mengajar && milik_sendiri;
                                    let boleh_minta = is_wali && mode_mengajar && !boleh_nilai;
                                    let sedang_edit = editing_now.as_deref() == Some(nid.as_str());
                                    let sedang_minta = minta_id_now.as_deref() == Some(nid.as_str());
                                    let n_edit1 = n.clone();
                                    let n_minta = n.clone();
                                    let nid_save = nid.clone();
                                    let mapel_save = mapel.clone();
                                    let terkunci_save = n.terkunci;
                                    let nid_minta_kirim = nid.clone();
                                    let nid_setuju = nid.clone();
                                    rsx! {
                                        article { key: "{nid}", class: "card nilai-card",
                                            div { class: "jadwal-card-head",
                                                div { class: "nilai-title-wrap",
                                                    span { class: "nilai-mapel", "{n.mapel}" }
                                                    if !n.guru_nama.trim().is_empty() {
                                                        span { class: "section-note", "Guru: {n.guru_nama}" }
                                                    }
                                                }
                                                if n.terkunci {
                                                    StatusBadge { label: "Terkunci".to_string(), variant: "dashed" }
                                                }
                                            }

                                            NilaiChart { nilai: n.clone() }

                                            if !n.deskripsi.trim().is_empty() {
                                                p { class: "nilai-deskripsi", "{n.deskripsi}" }
                                            }
                                            div { class: "badge-row",
                                                if n.deskripsi_disetujui {
                                                    StatusBadge { label: "Deskripsi disetujui".to_string(), variant: "solid" }
                                                } else {
                                                    StatusBadge { label: "Deskripsi belum disetujui".to_string(), variant: "outline" }
                                                }
                                            }

                                            if sedang_edit {
                                                div { class: "form-stack",
                                                    div { class: "nilai-input-row",
                                                        div { class: "field",
                                                            label { class: "field-label", r#for: "tugas-{nid}", "Tugas" }
                                                            input {
                                                                id: "tugas-{nid}",
                                                                class: "field-input field-input--single num",
                                                                r#type: "text",
                                                                inputmode: "decimal",
                                                                value: "{f_tugas_now}",
                                                                oninput: move |evt| f_tugas.set(evt.value()),
                                                            }
                                                        }
                                                        div { class: "field",
                                                            label { class: "field-label", r#for: "uts-{nid}", "UTS" }
                                                            input {
                                                                id: "uts-{nid}",
                                                                class: "field-input field-input--single num",
                                                                r#type: "text",
                                                                inputmode: "decimal",
                                                                value: "{f_uts_now}",
                                                                oninput: move |evt| f_uts.set(evt.value()),
                                                            }
                                                        }
                                                        div { class: "field",
                                                            label { class: "field-label", r#for: "uas-{nid}", "UAS" }
                                                            input {
                                                                id: "uas-{nid}",
                                                                class: "field-input field-input--single num",
                                                                r#type: "text",
                                                                inputmode: "decimal",
                                                                value: "{f_uas_now}",
                                                                oninput: move |evt| f_uas.set(evt.value()),
                                                            }
                                                        }
                                                    }
                                                    if !terkunci_save {
                                                        div { class: "field",
                                                            label { class: "field-label", r#for: "deskripsi-{nid}", "Deskripsi rapor" }
                                                            textarea {
                                                                id: "deskripsi-{nid}",
                                                                class: "field-input",
                                                                rows: 3,
                                                                placeholder: "Deskripsi capaian siswa",
                                                                value: "{f_deskripsi_now}",
                                                                oninput: move |evt| f_deskripsi.set(evt.value()),
                                                            }
                                                        }
                                                    } else {
                                                        div { class: "notice-box",
                                                            {Icon("lock", 18)}
                                                            span { "Nilai terkunci. Koreksi wajib menyertakan alasan." }
                                                        }
                                                        div { class: "field",
                                                            label { class: "field-label", r#for: "alasan-nilai-{nid}", "Alasan koreksi" }
                                                            textarea {
                                                                id: "alasan-nilai-{nid}",
                                                                class: "field-input",
                                                                rows: 2,
                                                                placeholder: "Wajib diisi",
                                                                value: "{f_alasan_now}",
                                                                oninput: move |evt| f_alasan.set(evt.value()),
                                                            }
                                                        }
                                                    }
                                                    if let Some(msg) = action_error_now.clone() {
                                                        p { class: "inline-error", role: "alert",
                                                            {Icon("warning", 16)}
                                                            span { "{msg}" }
                                                        }
                                                    }
                                                    div { class: "form-actions",
                                                        Button {
                                                            variant: "ghost",
                                                            disabled: saving_now,
                                                            on_click: move |_| {
                                                                editing.set(None);
                                                                action_error.set(None);
                                                            },
                                                            "Batal"
                                                        }
                                                        Button {
                                                            variant: "primary",
                                                            disabled: saving_now,
                                                            on_click: move |_| {
                                                                if *saving.read() {
                                                                    return;
                                                                }
                                                                let tugas = match parse_opsional(&f_tugas.read(), "Nilai tugas") {
                                                                    Ok(v) => v,
                                                                    Err(e) => {
                                                                        action_error.set(Some(e));
                                                                        return;
                                                                    }
                                                                };
                                                                let uts = match parse_opsional(&f_uts.read(), "Nilai UTS") {
                                                                    Ok(v) => v,
                                                                    Err(e) => {
                                                                        action_error.set(Some(e));
                                                                        return;
                                                                    }
                                                                };
                                                                let uas = match parse_opsional(&f_uas.read(), "Nilai UAS") {
                                                                    Ok(v) => v,
                                                                    Err(e) => {
                                                                        action_error.set(Some(e));
                                                                        return;
                                                                    }
                                                                };
                                                                let alasan = f_alasan.read().trim().to_string();
                                                                if terkunci_save && alasan.is_empty() {
                                                                    action_error.set(Some("Alasan koreksi nilai wajib diisi.".into()));
                                                                    return;
                                                                }
                                                                let base = st.base_url.read().clone();
                                                                let token = st.token.read().clone();
                                                                let sid_c = sid_loop.clone();
                                                                let nid_c = nid_save.clone();
                                                                let mapel_c = mapel_save.clone();
                                                                let deskripsi_c = f_deskripsi.read().trim().to_string();
                                                                action_error.set(None);
                                                                saving.set(true);
                                                                spawn(async move {
                                                                    let res = if terkunci_save {
                                                                        api::koreksi_nilai(&base, &token, &nid_c, tugas, uts, uas, &alasan).await
                                                                    } else {
                                                                        api::simpan_nilai(&base, &token, &sid_c, &mapel_c, tugas, uts, uas, &deskripsi_c).await
                                                                    };
                                                                    match res {
                                                                        Ok(updated) => {
                                                                            saving.set(false);
                                                                            terapkan_nilai(profil, st.data, updated);
                                                                            editing.set(None);
                                                                            st.show_toast("Nilai tersimpan".into());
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
                                                                span { "Simpan nilai" }
                                                            }
                                                        }
                                                    }
                                                }
                                            } else if boleh_nilai {
                                                div { class: "form-actions",
                                                    Button {
                                                        variant: "ghost",
                                                        on_click: move |_| {
                                                            editing.set(Some(n_edit1.id.clone()));
                                                            f_tugas.set(n_edit1.tugas.map(|v| format!("{v:.0}")).unwrap_or_default());
                                                            f_uts.set(n_edit1.uts.map(|v| format!("{v:.0}")).unwrap_or_default());
                                                            f_uas.set(n_edit1.uas.map(|v| format!("{v:.0}")).unwrap_or_default());
                                                            f_deskripsi.set(n_edit1.deskripsi.clone());
                                                            f_alasan.set(String::new());
                                                            action_error.set(None);
                                                        },
                                                        {Icon("edit", 18)}
                                                        span { "Edit nilai" }
                                                    }
                                                    if !n.deskripsi_disetujui && !n.deskripsi.trim().is_empty() {
                                                        Button {
                                                            variant: "ghost",
                                                            disabled: saving_now,
                                                            on_click: move |_| {
                                                                if *saving.read() {
                                                                    return;
                                                                }
                                                                let base = st.base_url.read().clone();
                                                                let token = st.token.read().clone();
                                                                let nid_c = nid_setuju.clone();
                                                                action_error.set(None);
                                                                saving.set(true);
                                                                spawn(async move {
                                                                    match api::setujui_deskripsi(&base, &token, &nid_c).await {
                                                                        Ok(updated) => {
                                                                            saving.set(false);
                                                                            terapkan_nilai(profil, st.data, updated);
                                                                            st.show_toast("Deskripsi disetujui".into());
                                                                        }
                                                                        Err(e) => {
                                                                            saving.set(false);
                                                                            action_error.set(Some(e));
                                                                        }
                                                                    }
                                                                });
                                                            },
                                                            "Setujui deskripsi"
                                                        }
                                                    }
                                                }
                                                if let Some(msg) = action_error_now.clone() {
                                                    p { class: "inline-error", role: "alert",
                                                        {Icon("warning", 16)}
                                                        span { "{msg}" }
                                                    }
                                                }
                                            } else if boleh_minta {
                                                if sedang_minta {
                                                    div { class: "form-stack",
                                                        div { class: "field",
                                                            label { class: "field-label", r#for: "minta-alasan-{nid}", "Alasan minta koreksi" }
                                                            textarea {
                                                                id: "minta-alasan-{nid}",
                                                                class: "field-input",
                                                                rows: 2,
                                                                placeholder: "Wajib diisi, jelaskan nilai yang perlu dikoreksi",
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
                                                                    let nid_c = nid_minta_kirim.clone();
                                                                    minta_error.set(None);
                                                                    minta_saving.set(true);
                                                                    spawn(async move {
                                                                        match api::minta_koreksi_nilai(&base, &token, &nid_c, &alasan).await {
                                                                            Ok(()) => {
                                                                                minta_saving.set(false);
                                                                                minta_id.set(None);
                                                                                minta_alasan.set(String::new());
                                                                                st.show_toast("Permintaan koreksi terkirim".into());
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
                                                            minta_id.set(Some(n_minta.id.clone()));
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
                }
            }

            // ---------------- Rapor ----------------
            if aktif == TabProfil::Rapor {
                section { class: "detail-section",
                    h3 { class: "section-title", "Rapor" }
                    if let Some(r) = rapor_opt.clone() {
                        div { class: "card rapor-card",
                            div { class: "jadwal-card-head",
                                div { class: "nilai-title-wrap",
                                    span { class: "nilai-mapel", "Semester {r.semester}" }
                                    if !r.kelas.trim().is_empty() {
                                        span { class: "section-note", "Kelas {r.kelas}" }
                                    }
                                }
                                if r.disahkan {
                                    StatusBadge { label: "Disahkan".to_string(), variant: "solid" }
                                } else {
                                    StatusBadge { label: "Belum disahkan".to_string(), variant: "dashed" }
                                }
                            }
                            if r.nilai.is_empty() {
                                p { class: "section-empty", "Belum ada nilai rapor." }
                            } else {
                                div { class: "rapor-list",
                                    for n in r.nilai.clone() {
                                        {
                                            let skor = format!(
                                                "Tugas {} · UTS {} · UAS {}",
                                                fmt0(n.tugas),
                                                fmt0(n.uts),
                                                fmt0(n.uas)
                                            );
                                            let akhir = fmt1(n.nilai_akhir);
                                            rsx! {
                                                div { key: "{n.id}-{n.mapel}", class: "rapor-row",
                                                    span { class: "rapor-mapel", "{n.mapel}" }
                                                    span { class: "rapor-scores num", "{skor}" }
                                                    span { class: "rapor-akhir num", "{akhir}" }
                                                }
                                            }
                                        }
                                    }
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
                            if let Some(msg) = rapor_error_now.clone() {
                                p { class: "inline-error", role: "alert",
                                    {Icon("warning", 16)}
                                    span { "{msg}" }
                                }
                            }
                            if is_wali && mode_mengajar && !r.disahkan {
                                Button {
                                    variant: "primary",
                                    full_width: true,
                                    disabled: rapor_saving_now,
                                    on_click: move |_| {
                                        if *rapor_saving.read() {
                                            return;
                                        }
                                        let base = st.base_url.read().clone();
                                        let token = st.token.read().clone();
                                        let sid_c = student_id_rapor.clone();
                                        rapor_error.set(None);
                                        rapor_saving.set(true);
                                        spawn(async move {
                                            match api::sahkan_rapor(&base, &token, &sid_c).await {
                                                Ok(updated) => {
                                                    rapor_saving.set(false);
                                                    terapkan_rapor(profil, st.data, updated);
                                                    st.show_toast("Rapor disahkan".into());
                                                }
                                                Err(e) => {
                                                    rapor_saving.set(false);
                                                    rapor_error.set(Some(e));
                                                }
                                            }
                                        });
                                    },
                                    if rapor_saving_now {
                                        span { class: "spinner", "aria-hidden": "true" }
                                        span { "Mengesahkan..." }
                                    } else {
                                        {Icon("check", 18)}
                                        span { "Sahkan rapor" }
                                    }
                                }
                            }
                        }
                    } else if !busy {
                        div { class: "empty-state",
                            {Icon("book", 24)}
                            p { class: "empty-title", "Rapor belum tersedia." }
                            p { class: "empty-text", "Rapor siswa belum dikirim server." }
                        }
                    }
                }
            }

            // ---------------- Catatan (tindak lanjut, bukan konseling) ----------------
            if aktif == TabProfil::Catatan && boleh_catatan {
                section { class: "detail-section",
                    h3 { class: "section-title", "Tindak lanjut" }
                    p { class: "section-hint",
                        "Catatan konseling tidak ditampilkan di sini. Isi konseling hanya bisa dibaca BK di Ruang BK."
                    }
                    if let Some(msg) = selesai_error_now.clone() {
                        p { class: "inline-error", role: "alert",
                            {Icon("warning", 16)}
                            span { "{msg}" }
                        }
                    }
                    if rencana_list.is_empty() {
                        div { class: "empty-state",
                            p { class: "empty-title", "Belum ada tindak lanjut." }
                            p { class: "empty-text", "Rencana pendampingan dari server akan tampil di sini." }
                        }
                    } else {
                        div { class: "card-list",
                            for r in rencana_list.clone() {
                                {
                                    let rid = r.id.clone();
                                    let rid_btn = r.id.clone();
                                    let selesai = r.selesai_tampil();
                                    let sedang = selesai_saving_now.as_deref() == Some(rid.as_str());
                                    rsx! {
                                        article { key: "{rid}", class: "card tindak-card",
                                            div { class: "jadwal-card-head",
                                                span { class: "tindak-judul", "{r.judul_tampil()}" }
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
                                            if !selesai {
                                                Button {
                                                    variant: "ghost",
                                                    full_width: true,
                                                    disabled: selesai_saving_now.is_some(),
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
                                                                    terapkan_rencana(profil, st.data, updated);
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
            }
        }
    }
}
