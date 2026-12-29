//! Layar Sesi Kelas: absensi dan catatan sesi untuk jadwal terpilih.
//! Akan datang: lihat daftar siswa. Berlangsung: isi absensi dan catatan.
//! Selesai: hanya lihat, koreksi wajib alasan. Mode BK: materi layanan dan catatan umum.

use dioxus::prelude::*;

use crate::api;
use crate::components::button::Button;
use crate::components::icons::Icon;
use crate::components::siswa_card::SiswaCard;
use crate::components::status_badge::StatusBadge;
use crate::model::{ModeSesi, StatusAbsensi, StatusJadwal};
use crate::state::use_app_state;

const OPSI_ABSENSI: [StatusAbsensi; 5] = [
    StatusAbsensi::BelumDicek,
    StatusAbsensi::Hadir,
    StatusAbsensi::Izin,
    StatusAbsensi::Sakit,
    StatusAbsensi::Alpa,
];

#[component]
pub fn SesiKelas() -> Element {
    let mut st = use_app_state();
    let jadwal = st.selected_jadwal.read().clone();
    let Some(jadwal) = jadwal else {
        return rsx! {
            div { class: "empty-state",
                {Icon("calendar", 24)}
                p { class: "empty-title", "Belum ada jadwal yang dipilih." }
                p { class: "empty-text", "Kembali ke daftar Jadwal lalu pilih sesi." }
            }
        };
    };

    let jadwal_id = jadwal.id.clone();
    let mode = if jadwal.mode == ModeSesi::Bk {
        ModeSesi::Bk
    } else {
        *st.mode.read()
    };
    let status = jadwal.status;
    let mode_variant: &'static str = if mode == ModeSesi::Bk {
        "double"
    } else {
        "outline"
    };

    let jadwal_id_simpan = jadwal_id.clone();
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| Option::<String>::None);
    let mut reload = use_signal(|| 0u32);
    let mut saving = use_signal(|| false);
    let mut action_error = use_signal(|| Option::<String>::None);
    let mut materi = use_signal(String::new);
    let mut catatan_umum = use_signal(String::new);
    let mut catatan = use_signal(String::new);

    let mut koreksi_student = use_signal(|| Option::<String>::None);
    let mut koreksi_status = use_signal(|| StatusAbsensi::Hadir);
    let mut koreksi_alasan = use_signal(String::new);
    let mut koreksi_saving = use_signal(|| false);
    let mut koreksi_error = use_signal(|| Option::<String>::None);

    let jid_fetch = jadwal_id.clone();
    use_effect(move || {
        let _ = *reload.read();
        loading.set(true);
        error.set(None);
        let base = st.base_url.read().clone();
        let token = st.token.read().clone();
        let jid = jid_fetch.clone();
        spawn(async move {
            match api::sesi(&base, &token, &jid).await {
                Ok(sesi) => {
                    loading.set(false);
                    materi.set(sesi.materi_layanan.clone());
                    catatan_umum.set(sesi.catatan_umum.clone());
                    catatan.set(sesi.catatan.clone());
                    st.sesi_aktif.set(Some(sesi.clone()));
                    st.draft_absensi.set(sesi.siswa.clone());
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
    let draft = st.draft_absensi.read().clone();
    let data_snapshot = st.data.read().clone();
    let siswa_saving = *saving.read();
    let action_error_now = action_error.read().clone();
    let koreksi_id = koreksi_student.read().clone();
    let koreksi_status_now = *koreksi_status.read();
    let koreksi_alasan_now = koreksi_alasan.read().clone();
    let koreksi_busy = *koreksi_saving.read();
    let koreksi_error_now = koreksi_error.read().clone();
    let materi_now = materi.read().clone();
    let catatan_umum_now = catatan_umum.read().clone();
    let catatan_now = catatan.read().clone();
    let belum_dicek = draft
        .iter()
        .filter(|a| a.status == StatusAbsensi::BelumDicek)
        .count();

    // Helper data siswa dari bootstrap bila field sesi kosong.
    let resolve = |a: &crate::model::AbsensiSiswa| -> (String, u32, String, String) {
        let base_student = data_snapshot.student(&a.student_id);
        let nama = if !a.nama.trim().is_empty() {
            a.nama.clone()
        } else {
            base_student
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "Siswa".to_string())
        };
        let nomor = if a.nomor_absen != 0 {
            a.nomor_absen
        } else {
            base_student.map(|s| s.nomor_absen).unwrap_or(0)
        };
        let kelas = if !a.kelas.trim().is_empty() {
            a.kelas.clone()
        } else {
            jadwal.kelas.clone()
        };
        let foto = if !a.foto_formal.trim().is_empty() {
            a.foto_formal.clone()
        } else {
            base_student.map(|s| s.foto_formal.clone()).unwrap_or_default()
        };
        (nama, nomor, kelas, foto)
    };

    rsx! {
        div { class: "detail-stack",
            section { class: "card sesi-head",
                div { class: "jadwal-card-head",
                    h2 { class: "screen-heading", "{jadwal.mapel}" }
                    StatusBadge {
                        label: status.label().to_string(),
                        variant: status.badge_variant(),
                    }
                }
                div { class: "jadwal-meta",
                    span { "Kelas {jadwal.kelas}" }
                    if !jadwal.ruang.trim().is_empty() {
                        span { class: "dot-sep", "·" }
                        span { "{jadwal.ruang}" }
                    }
                    span { class: "dot-sep", "·" }
                    span { class: "num", "{jadwal.jam()}" }
                }
                div { class: "sesi-mode-row",
                    StatusBadge {
                        label: mode.label().to_string(),
                        variant: mode_variant,
                    }
                    span { class: "section-note num", "{draft.len()} siswa" }
                }
            }

            if busy {
                div { class: "loading-line", role: "status", "aria-live": "polite",
                    span { class: "spinner", "aria-hidden": "true" }
                    span { "Memuat sesi kelas..." }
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

            if !busy && draft.is_empty() && error_now.is_none() {
                div { class: "empty-state",
                    {Icon("users", 24)}
                    p { class: "empty-title", "Belum ada siswa di sesi ini." }
                    p { class: "empty-text", "Server tidak mengirim daftar siswa untuk sesi ini." }
                }
            }

            if status == StatusJadwal::AkanDatang && !draft.is_empty() {
                p { class: "notice-box",
                    {Icon("info", 18)}
                    span { "Sesi belum berlangsung. Daftar siswa hanya bisa dilihat." }
                }
                div { class: "card-list",
                    for (idx, a) in draft.iter().enumerate() {
                        {
                            let (nama, nomor, kelas, foto) = resolve(a);
                            rsx! {
                                article { key: "{a.student_id}-{idx}", class: "sesi-siswa",
                                    SiswaCard { nama: nama.clone(), nomor_absen: nomor, kelas: kelas.clone(), foto_url: foto.clone() }
                                    div { class: "sesi-siswa-status",
                                        StatusBadge {
                                            label: a.status.label().to_string(),
                                            variant: a.status.badge_variant(),
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if status == StatusJadwal::Berlangsung {
                div { class: "sesi-toolbar",
                    Button {
                        variant: "ghost",
                        disabled: draft.is_empty() || siswa_saving,
                        on_click: move |_| {
                            let mut w = st.draft_absensi.write();
                            for a in w.iter_mut() {
                                a.status = StatusAbsensi::Hadir;
                            }
                        },
                        {Icon("check", 18)}
                        span { "Tandai semua hadir" }
                    }
                }

                if !draft.is_empty() {
                    p { class: "form-hint",
                        if belum_dicek == 0 {
                            "Semua siswa sudah dicek."
                        } else {
                            "Masih ada {belum_dicek} siswa berstatus Belum dicek."
                        }
                    }
                    div { class: "card-list",
                        for (idx, a) in draft.iter().enumerate() {
                            {
                                let (nama, nomor, kelas, foto) = resolve(a);
                                let status_now = a.status;
                                let sid = a.student_id.clone();
                                rsx! {
                                    article { key: "{sid}-{idx}", class: "sesi-siswa",
                                        SiswaCard { nama: nama.clone(), nomor_absen: nomor, kelas: kelas.clone(), foto_url: foto.clone() }
                                        div { class: "segmented-absensi", role: "group", "aria-label": "Status absensi {a.nama}" ,
                                            for opt in OPSI_ABSENSI {
                                                {
                                                    let active = status_now == opt;
                                                    rsx! {
                                                        button {
                                                            key: "{opt.label()}",
                                                            class: if active { "seg-btn seg-btn--on" } else { "seg-btn" },
                                                            r#type: "button",
                                                            "aria-pressed": if active { "true" } else { "false" },
                                                            disabled: siswa_saving,
                                                            onclick: move |_| {
                                                                if let Some(row) = st.draft_absensi.write().get_mut(idx) {
                                                                    row.status = opt;
                                                                }
                                                            },
                                                            "{opt.label()}"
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

                    if mode == ModeSesi::Bk {
                        div { class: "form-stack",
                            div { class: "field",
                                label { class: "field-label", r#for: "materi-layanan", "Materi layanan" }
                                textarea {
                                    id: "materi-layanan",
                                    class: "field-input",
                                    rows: 3,
                                    placeholder: "Tulis materi layanan BK",
                                    value: "{materi_now}",
                                    oninput: move |evt| materi.set(evt.value()),
                                }
                            }
                            div { class: "field",
                                label { class: "field-label", r#for: "catatan-umum", "Catatan umum kelas" }
                                textarea {
                                    id: "catatan-umum",
                                    class: "field-input",
                                    rows: 3,
                                    placeholder: "Catatan umum kelas",
                                    value: "{catatan_umum_now}",
                                    oninput: move |evt| catatan_umum.set(evt.value()),
                                }
                            }
                        }
                        p { class: "field-help",
                            "Mode BK tidak memuat UTS atau UAS. Hanya absensi, materi layanan, dan catatan umum."
                        }
                    } else {
                        div { class: "field",
                            label { class: "field-label", r#for: "catatan-sesi", "Catatan kelas" }
                            textarea {
                                id: "catatan-sesi",
                                class: "field-input",
                                rows: 3,
                                placeholder: "Catatan jalannya sesi kelas",
                                value: "{catatan_now}",
                                oninput: move |evt| catatan.set(evt.value()),
                            }
                        }
                    }

                    if let Some(msg) = action_error_now.clone() {
                        p { class: "inline-error", role: "alert",
                            {Icon("warning", 16)}
                            span { "{msg}" }
                        }
                    }

                    Button {
                        variant: "primary",
                        full_width: true,
                        disabled: siswa_saving,
                        on_click: move |_| {
                            if *saving.read() {
                                return;
                            }
                            let base = st.base_url.read().clone();
                            let token = st.token.read().clone();
                            let jid = jadwal_id_simpan.clone();
                            let absensi = st.draft_absensi.read().clone();
                            let catatan_v = catatan.read().clone();
                            let materi_v = materi.read().clone();
                            let umum_v = catatan_umum.read().clone();
                            action_error.set(None);
                            saving.set(true);
                            spawn(async move {
                                match api::simpan_absensi(
                                    &base,
                                    &token,
                                    &jid,
                                    mode,
                                    &absensi,
                                    &catatan_v,
                                    &materi_v,
                                    &umum_v,
                                )
                                .await
                                {
                                    Ok(updated) => {
                                        saving.set(false);
                                        st.sesi_aktif.set(Some(updated.clone()));
                                        st.draft_absensi.set(updated.siswa.clone());
                                        if !updated.materi_layanan.is_empty() {
                                            materi.set(updated.materi_layanan.clone());
                                        }
                                        if !updated.catatan_umum.is_empty() {
                                            catatan_umum.set(updated.catatan_umum.clone());
                                        }
                                        if !updated.catatan.is_empty() {
                                            catatan.set(updated.catatan.clone());
                                        }
                                        st.show_toast("Absensi dan catatan tersimpan".into());
                                    }
                                    Err(e) => {
                                        saving.set(false);
                                        action_error.set(Some(e));
                                    }
                                }
                            });
                        },
                        if siswa_saving {
                            span { class: "spinner", "aria-hidden": "true" }
                            span { "Menyimpan..." }
                        } else {
                            {Icon("check", 18)}
                            span { "Simpan absensi dan catatan" }
                        }
                    }
                }
            }

            if status == StatusJadwal::Selesai {
                p { class: "notice-box",
                    {Icon("lock", 18)}
                    span { "Sesi selesai. Hanya lihat. Koreksi absensi wajib menyertakan alasan." }
                }

                if !catatan_now.trim().is_empty() {
                    section { class: "detail-section",
                        h3 { class: "section-title", "Catatan kelas" }
                        p { class: "card card-text", "{catatan_now}" }
                    }
                }
                if !materi_now.trim().is_empty() {
                    section { class: "detail-section",
                        h3 { class: "section-title", "Materi layanan" }
                        p { class: "card card-text", "{materi_now}" }
                    }
                }
                if !catatan_umum_now.trim().is_empty() {
                    section { class: "detail-section",
                        h3 { class: "section-title", "Catatan umum kelas" }
                        p { class: "card card-text", "{catatan_umum_now}" }
                    }
                }

                if !draft.is_empty() {
                    div { class: "card-list",
                        for (idx, a) in draft.iter().enumerate() {
                            {
                                let (nama, nomor, kelas, foto) = resolve(a);
                                let sid = a.student_id.clone();
                                let jid_koreksi = jadwal_id.clone();
                                let sedang = koreksi_id.as_deref() == Some(sid.as_str());
                                rsx! {
                                    article { key: "{sid}-{idx}", class: "sesi-siswa",
                                        SiswaCard { nama: nama.clone(), nomor_absen: nomor, kelas: kelas.clone(), foto_url: foto.clone() }
                                        div { class: "sesi-siswa-status",
                                            StatusBadge {
                                                label: a.status.label().to_string(),
                                                variant: a.status.badge_variant(),
                                            }
                                            if !sedang {
                                                Button {
                                                    variant: "ghost",
                                                    on_click: {
                                                        let sid_open = sid.clone();
                                                        let status_awal = a.status;
                                                        move |_| {
                                                            koreksi_student.set(Some(sid_open.clone()));
                                                            koreksi_status.set(if status_awal == StatusAbsensi::BelumDicek {
                                                                StatusAbsensi::Hadir
                                                            } else {
                                                                status_awal
                                                            });
                                                            koreksi_alasan.set(String::new());
                                                            koreksi_error.set(None);
                                                        }
                                                    },
                                                    "Koreksi"
                                                }
                                            }
                                        }

                                        if sedang {
                                            div { class: "koreksi-box",
                                                h4 { class: "section-title", "Koreksi absensi" }
                                                div { class: "segmented-absensi", role: "group", "aria-label": "Status koreksi {nama}",
                                                    for opt in OPSI_ABSENSI {
                                                        {
                                                            let active = koreksi_status_now == opt;
                                                            rsx! {
                                                                button {
                                                                    key: "{opt.label()}",
                                                                    class: if active { "seg-btn seg-btn--on" } else { "seg-btn" },
                                                                    r#type: "button",
                                                                    "aria-pressed": if active { "true" } else { "false" },
                                                                    disabled: koreksi_busy,
                                                                    onclick: move |_| koreksi_status.set(opt),
                                                                    "{opt.label()}"
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                div { class: "field",
                                                    label { class: "field-label", r#for: "alasan-koreksi-{sid}", "Alasan koreksi" }
                                                    textarea {
                                                        id: "alasan-koreksi-{sid}",
                                                        class: "field-input",
                                                        rows: 2,
                                                        placeholder: "Wajib diisi, contoh: salah tap saat sesi berlangsung",
                                                        value: "{koreksi_alasan_now}",
                                                        oninput: move |evt| koreksi_alasan.set(evt.value()),
                                                    }
                                                }
                                                if let Some(msg) = koreksi_error_now.clone() {
                                                    p { class: "inline-error", role: "alert",
                                                        {Icon("warning", 16)}
                                                        span { "{msg}" }
                                                    }
                                                }
                                                div { class: "form-actions",
                                                    Button {
                                                        variant: "ghost",
                                                        disabled: koreksi_busy,
                                                        on_click: move |_| {
                                                            koreksi_student.set(None);
                                                            koreksi_error.set(None);
                                                        },
                                                        "Batal"
                                                    }
                                                    Button {
                                                        variant: "primary",
                                                        disabled: koreksi_busy,
                                                        on_click: {
                                                            let sid_save = sid.clone();
                                                            move |_| {
                                                                if *koreksi_saving.read() {
                                                                    return;
                                                                }
                                                                let alasan = koreksi_alasan.read().trim().to_string();
                                                                if alasan.is_empty() {
                                                                    koreksi_error.set(Some("Alasan koreksi wajib diisi.".into()));
                                                                    return;
                                                                }
                                                                let base = st.base_url.read().clone();
                                                                let token = st.token.read().clone();
                                                                let jid = jid_koreksi.clone();
                                                                let sid_save = sid_save.clone();
                                                                let st_baru = koreksi_status.read().to_owned();
                                                                koreksi_error.set(None);
                                                                koreksi_saving.set(true);
                                                                spawn(async move {
                                                                    match api::koreksi_absensi(
                                                                        &base,
                                                                        &token,
                                                                        &jid,
                                                                        &sid_save,
                                                                        st_baru,
                                                                        &alasan,
                                                                    )
                                                                    .await
                                                                    {
                                                                        Ok(updated) => {
                                                                            koreksi_saving.set(false);
                                                                            st.sesi_aktif.set(Some(updated.clone()));
                                                                            st.draft_absensi.set(updated.siswa.clone());
                                                                            koreksi_student.set(None);
                                                                            st.show_toast("Koreksi absensi tersimpan".into());
                                                                        }
                                                                        Err(e) => {
                                                                            koreksi_saving.set(false);
                                                                            koreksi_error.set(Some(e));
                                                                        }
                                                                    }
                                                                });
                                                            }
                                                        },
                                                        if koreksi_busy {
                                                            span { class: "spinner", "aria-hidden": "true" }
                                                            span { "Menyimpan..." }
                                                        } else {
                                                            span { "Simpan koreksi" }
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
}
