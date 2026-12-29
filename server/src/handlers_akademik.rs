//! Handler jadwal/sesi, absensi, profil siswa, nilai, dan rapor.

use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

use crate::agent;
use crate::auth::Session;
use crate::clock;
use crate::db;
use crate::model::*;
use crate::store::{self, JadwalInfo};
use crate::{db_err, ApiError, ApiResult, AppState};

fn require_own_jadwal(
    conn: &rusqlite::Connection,
    session: &Session,
    jadwal_id: &str,
) -> ApiResult<JadwalInfo> {
    let info = store::load_jadwal_info(conn, jadwal_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Jadwal tidak ditemukan."))?;
    if info.guru_id != session.guru_id {
        return Err(ApiError::forbidden(
            "Jadwal ini milik guru lain dan tidak bisa Anda buka.",
        ));
    }
    Ok(info)
}

fn visible_student(
    conn: &rusqlite::Connection,
    session: &Session,
    student_id: &str,
    now_unix: i64,
) -> ApiResult<Student> {
    let all = agent::load_students(conn, now_unix).map_err(db_err)?;
    let Some(student) = all.into_iter().find(|s| s.id == student_id) else {
        return Err(ApiError::not_found("Siswa tidak ditemukan."));
    };
    if !store::student_visible(conn, session, &student).map_err(db_err)? {
        return Err(ApiError::forbidden(
            "Anda tidak memiliki akses ke data siswa ini.",
        ));
    }
    Ok(student)
}

pub(crate) async fn get_sesi(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(jadwal_id): Path<String>,
) -> ApiResult<Json<SesiKelas>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let info = require_own_jadwal(&conn, &session, &jadwal_id)?;
    let sesi = store::load_sesi(&conn, &info, now).map_err(db_err)?;
    Ok(Json(sesi))
}

pub(crate) async fn simpan_absensi(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(jadwal_id): Path<String>,
    body: Result<Json<SimpanAbsensiReq>, JsonRejection>,
) -> ApiResult<Json<SesiKelas>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let body = store::json_body(body)?;
    let now = state.clock.now_unix();
    let tanggal_iso = clock::wib(now).iso_date;
    let mut conn = state.db.lock().unwrap();
    let info = require_own_jadwal(&conn, &session, &jadwal_id)?;
    let jadwal_mode = ModeSesi::parse(&info.mode).unwrap_or(ModeSesi::Mengajar);
    if body.mode != jadwal_mode {
        return Err(ApiError::bad_request(
            "Mode sesi tidak sesuai dengan mode jadwal.",
        ));
    }
    match body.mode {
        ModeSesi::Bk => {
            if !session.is_bk() {
                return Err(ApiError::forbidden(
                    "Hanya guru BK yang boleh mengisi sesi mode BK.",
                ));
            }
        }
        ModeSesi::Mengajar => {
            if !session.has(Role::GuruMapel) {
                return Err(ApiError::forbidden(
                    "Hanya guru mapel yang boleh mengisi sesi mengajar.",
                ));
            }
        }
    }
    match store::jadwal_status(&info, now) {
        StatusJadwal::AkanDatang => {
            return Err(ApiError::bad_request(
                "Sesi belum berlangsung. Absensi hanya bisa diisi saat sesi berlangsung.",
            ));
        }
        StatusJadwal::Selesai => {
            return Err(ApiError::bad_request(
                "Sesi sudah selesai. Gunakan koreksi absensi dengan alasan.",
            ));
        }
        StatusJadwal::Berlangsung => {}
    }
    if body.absensi.is_empty() {
        return Err(ApiError::bad_request("Data absensi wajib diisi."));
    }
    let catatan = body.catatan.trim().to_string();
    let materi_layanan = body.materi_layanan.trim().to_string();
    let catatan_umum = body.catatan_umum.trim().to_string();
    if catatan.chars().count() > 1000
        || materi_layanan.chars().count() > 1000
        || catatan_umum.chars().count() > 1000
    {
        return Err(ApiError::bad_request(
            "Catatan sesi maksimal 1000 karakter.",
        ));
    }
    for a in &body.absensi {
        let belongs: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM students WHERE id = ?1 AND kelas = ?2",
                params![a.student_id, info.kelas],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if belongs == 0 {
            return Err(ApiError::bad_request(
                "Ada siswa yang tidak terdaftar di kelas sesi ini.",
            ));
        }
        if a.catatan.chars().count() > 300 {
            return Err(ApiError::bad_request(
                "Catatan absensi siswa maksimal 300 karakter.",
            ));
        }
    }

    let aktor = session.nama_lengkap();
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO sesi_kelas (jadwal_id, tanggal_iso, mode, materi_layanan, catatan_umum,
                                 catatan, diisi_oleh, diisi_pada_unix)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(jadwal_id, tanggal_iso) DO UPDATE SET
            mode = excluded.mode,
            materi_layanan = excluded.materi_layanan,
            catatan_umum = excluded.catatan_umum,
            catatan = excluded.catatan,
            diisi_oleh = excluded.diisi_oleh,
            diisi_pada_unix = excluded.diisi_pada_unix",
        params![
            info.id,
            tanggal_iso,
            body.mode.as_str(),
            materi_layanan,
            catatan_umum,
            catatan,
            aktor,
            now
        ],
    )
    .map_err(db_err)?;
    for a in &body.absensi {
        tx.execute(
            "INSERT INTO absensi_sesi (jadwal_id, tanggal_iso, student_id, status, catatan,
                                       diisi_oleh, diisi_pada_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(jadwal_id, tanggal_iso, student_id) DO UPDATE SET
                status = excluded.status,
                catatan = excluded.catatan,
                diisi_oleh = excluded.diisi_oleh,
                diisi_pada_unix = excluded.diisi_pada_unix",
            params![
                info.id,
                tanggal_iso,
                a.student_id,
                a.status.as_str(),
                a.catatan.trim(),
                aktor,
                now
            ],
        )
        .map_err(db_err)?;
    }
    store::insert_audit(
        &tx,
        &aktor,
        "Menyimpan absensi",
        &info.id,
        now,
        &format!(
            "{} {} pukul {}-{}",
            info.mapel, info.kelas, info.jam_mulai, info.jam_selesai
        ),
        false,
    )
    .map_err(db_err)?;
    tx.commit().map_err(db_err)?;
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let sesi = store::load_sesi(&conn, &info, now).map_err(db_err)?;
    Ok(Json(sesi))
}

pub(crate) async fn koreksi_absensi(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(jadwal_id): Path<String>,
    body: Result<Json<KoreksiAbsensiReq>, JsonRejection>,
) -> ApiResult<Json<SesiKelas>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let body = store::json_body(body)?;
    let alasan = body.alasan.trim().to_string();
    if alasan.is_empty() {
        return Err(ApiError::bad_request("Alasan koreksi wajib diisi."));
    }
    if alasan.chars().count() > 300 {
        return Err(ApiError::bad_request(
            "Alasan koreksi maksimal 300 karakter.",
        ));
    }
    if matches!(body.status, StatusAbsensi::BelumDicek) {
        return Err(ApiError::bad_request(
            "Status koreksi harus Hadir, Izin, Sakit, atau Alpa.",
        ));
    }
    let now = state.clock.now_unix();
    let tanggal_iso = clock::wib(now).iso_date;
    let mut conn = state.db.lock().unwrap();
    let info = require_own_jadwal(&conn, &session, &jadwal_id)?;
    let jadwal_mode = ModeSesi::parse(&info.mode).unwrap_or(ModeSesi::Mengajar);
    match jadwal_mode {
        ModeSesi::Bk => {
            if !session.is_bk() {
                return Err(ApiError::forbidden(
                    "Hanya guru BK yang boleh mengoreksi sesi mode BK.",
                ));
            }
        }
        ModeSesi::Mengajar => {
            if !session.has(Role::GuruMapel) {
                return Err(ApiError::forbidden(
                    "Hanya guru mapel yang boleh mengoreksi sesi mengajar.",
                ));
            }
        }
    }
    if store::jadwal_status(&info, now) != StatusJadwal::Selesai {
        return Err(ApiError::bad_request(
            "Koreksi absensi hanya untuk sesi yang sudah selesai.",
        ));
    }
    let belongs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM students WHERE id = ?1 AND kelas = ?2",
            params![body.student_id, info.kelas],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if belongs == 0 {
        return Err(ApiError::bad_request(
            "Siswa tidak terdaftar di kelas sesi ini.",
        ));
    }
    let old: Option<(String, String)> = conn
        .query_row(
            "SELECT status, catatan FROM absensi_sesi
             WHERE jadwal_id = ?1 AND tanggal_iso = ?2 AND student_id = ?3",
            params![info.id, tanggal_iso, body.student_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (old_status, old_catatan) = old.unwrap_or_else(|| ("BelumDicek".to_string(), String::new()));
    let aktor = session.nama_lengkap();
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT INTO sesi_kelas (jadwal_id, tanggal_iso, mode, diisi_oleh, diisi_pada_unix)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(jadwal_id, tanggal_iso) DO UPDATE SET
            diisi_oleh = excluded.diisi_oleh,
            diisi_pada_unix = excluded.diisi_pada_unix",
        params![
            info.id,
            tanggal_iso,
            jadwal_mode.as_str(),
            aktor,
            now
        ],
    )
    .map_err(db_err)?;
    tx.execute(
        "INSERT INTO absensi_sesi (jadwal_id, tanggal_iso, student_id, status, catatan,
                                   diisi_oleh, diisi_pada_unix)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(jadwal_id, tanggal_iso, student_id) DO UPDATE SET
            status = excluded.status,
            catatan = excluded.catatan,
            diisi_oleh = excluded.diisi_oleh,
            diisi_pada_unix = excluded.diisi_pada_unix",
        params![
            info.id,
            tanggal_iso,
            body.student_id,
            body.status.as_str(),
            old_catatan,
            aktor,
            now
        ],
    )
    .map_err(db_err)?;
    store::insert_audit(
        &tx,
        &aktor,
        "Koreksi absensi",
        &body.student_id,
        now,
        &format!(
            "{} {}: {} → {}. Alasan: {}",
            info.mapel, info.kelas, old_status, body.status.as_str(), alasan
        ),
        false,
    )
    .map_err(db_err)?;
    tx.commit().map_err(db_err)?;
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let sesi = store::load_sesi(&conn, &info, now).map_err(db_err)?;
    Ok(Json(sesi))
}

pub(crate) async fn profil_siswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(student_id): Path<String>,
) -> ApiResult<Json<ProfilSiswaRes>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let student = visible_student(&conn, &session, &student_id, now)?;
    let absensi = agent::ambil_absensi(&conn, &student.id).map_err(db_err)?;
    let nilai = store::load_nilai_visible_for(&conn, &session, &student).map_err(db_err)?;
    let rapor = store::load_rapor_visible(&conn, &session, &student).map_err(db_err)?;
    let rencana_pendampingan = agent::load_rencana(&conn, Some(&student.id)).map_err(db_err)?;
    let kontak: Option<KontakOrangTua> = conn
        .query_row(
            "SELECT student_id, nama, telp FROM kontak WHERE student_id = ?1",
            params![student.id],
            |r| {
                Ok(KontakOrangTua {
                    student_id: r.get(0)?,
                    nama: r.get(1)?,
                    telp: r.get(2)?,
                })
            },
        )
        .optional()
        .map_err(db_err)?;
    let punya_konseling: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM konseling WHERE student_id = ?1",
            params![student.id],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    Ok(Json(ProfilSiswaRes {
        student: Some(student),
        absensi: Some(absensi),
        nilai,
        rapor,
        rencana_pendampingan,
        kontak,
        punya_konseling: punya_konseling > 0,
    }))
}

fn validate_skor(
    tugas: Option<f64>,
    uts: Option<f64>,
    uas: Option<f64>,
) -> ApiResult<(f64, f64, f64)> {
    let (Some(t), Some(u), Some(a)) = (tugas, uts, uas) else {
        return Err(ApiError::bad_request("Tugas, UTS, dan UAS wajib diisi."));
    };
    for v in [t, u, a] {
        if !v.is_finite() || !(0.0..=100.0).contains(&v) {
            return Err(ApiError::bad_request(
                "Nilai tugas, UTS, dan UAS harus di antara 0 dan 100.",
            ));
        }
    }
    Ok((t, u, a))
}

pub(crate) async fn simpan_nilai(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<NilaiReq>, JsonRejection>,
) -> ApiResult<Json<Nilai>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let body = store::json_body(body)?;
    if !session.has(Role::GuruMapel) {
        return Err(ApiError::forbidden(
            "Hanya guru mapel yang boleh mengisi nilai.",
        ));
    }
    let mapel = body.mapel.trim().to_string();
    if mapel.is_empty() {
        return Err(ApiError::bad_request("Mata pelajaran wajib diisi."));
    }
    let (tugas, uts, uas) = validate_skor(body.tugas, body.uts, body.uas)?;
    let akhir = db::hitung_nilai_akhir(Some(tugas), Some(uts), Some(uas)).unwrap_or(0.0);
    let deskripsi = if body.deskripsi.trim().is_empty() {
        db::template_deskripsi(&mapel, akhir)
    } else {
        body.deskripsi.trim().to_string()
    };
    if deskripsi.chars().count() > 600 {
        return Err(ApiError::bad_request(
            "Deskripsi maksimal 600 karakter.",
        ));
    }
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let Some((student_id, _nama, kelas)) = store::load_student_basic(&conn, &body.student_id).map_err(db_err)? else {
        return Err(ApiError::not_found("Siswa tidak ditemukan."));
    };
    if !store::guru_teaches(&conn, &session.guru_id, &kelas, &mapel).map_err(db_err)? {
        return Err(ApiError::forbidden(
            "Anda tidak mengajar mata pelajaran ini di kelas siswa.",
        ));
    }
    let existing: Option<(String, i64)> = conn
        .query_row(
            "SELECT id, terkunci FROM nilai
             WHERE student_id = ?1 AND lower(mapel) = lower(?2)",
            params![student_id, mapel],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    if let Some((_, terkunci)) = &existing {
        if *terkunci != 0 {
            return Err(ApiError::bad_request(
                "Nilai terkunci karena rapor sudah disahkan. Gunakan koreksi nilai dengan alasan.",
            ));
        }
    }
    let nilai_id = match existing {
        Some((id, _)) => {
            conn.execute(
                "UPDATE nilai SET tugas = ?1, uts = ?2, uas = ?3, nilai_akhir = ?4,
                        deskripsi = ?5, deskripsi_disetujui = 0,
                        diperbarui_unix = ?6 WHERE id = ?7",
                params![tugas, uts, uas, akhir, deskripsi, now, id],
            )
            .map_err(db_err)?;
            id
        }
        None => {
            let id = store::next_id(&conn, "n", "nilai").map_err(db_err)?;
            conn.execute(
                "INSERT INTO nilai (id, student_id, mapel, guru_id, tugas, uts, uas,
                                    nilai_akhir, deskripsi, deskripsi_disetujui,
                                    terkunci, diperbarui_unix)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, 0, ?10)",
                params![id, student_id, mapel, session.guru_id, tugas, uts, uas, akhir, deskripsi, now],
            )
            .map_err(db_err)?;
            id
        }
    };
    conn.execute(
        "INSERT INTO nilai_riwayat (student_id, mapel, nilai_akhir, dicatat_pada_unix)
         VALUES (?1, ?2, ?3, ?4)",
        params![student_id, mapel, akhir, now],
    )
    .map_err(db_err)?;
    store::insert_audit(
        &conn,
        &session.nama_lengkap(),
        "Menyimpan nilai",
        &student_id,
        now,
        &format!("{}: nilai akhir {:.1}", mapel, akhir),
        false,
    )
    .map_err(db_err)?;
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let nilai = store::load_nilai_by_id(&conn, &nilai_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::internal("Nilai yang disimpan tidak ditemukan."))?;
    Ok(Json(nilai))
}

pub(crate) async fn setujui_deskripsi(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(nilai_id): Path<String>,
) -> ApiResult<Json<Nilai>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let record = store::load_nilai_record(&conn, &nilai_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Nilai tidak ditemukan."))?;
    if !session.has(Role::GuruMapel) || record.guru_id != session.guru_id {
        return Err(ApiError::forbidden(
            "Hanya guru mapel pengampu yang boleh menyetujui deskripsi ini.",
        ));
    }
    if !record.deskripsi_disetujui {
        let deskripsi = if record.deskripsi.trim().is_empty() {
            db::template_deskripsi(&record.mapel, record.nilai_akhir.unwrap_or(0.0))
        } else {
            record.deskripsi.clone()
        };
        conn.execute(
            "UPDATE nilai SET deskripsi = ?1, deskripsi_disetujui = 1, diperbarui_unix = ?2
             WHERE id = ?3",
            params![deskripsi, now, nilai_id],
        )
        .map_err(db_err)?;
        store::insert_audit(
            &conn,
            &session.nama_lengkap(),
            "Menyetujui deskripsi nilai",
            &record.student_id,
            now,
            &format!("{}: deskripsi disetujui", record.mapel),
            false,
        )
        .map_err(db_err)?;
    }
    let nilai = store::load_nilai_by_id(&conn, &nilai_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Nilai tidak ditemukan."))?;
    Ok(Json(nilai))
}

pub(crate) async fn koreksi_nilai(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(nilai_id): Path<String>,
    body: Result<Json<KoreksiNilaiReq>, JsonRejection>,
) -> ApiResult<Json<Nilai>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let body = store::json_body(body)?;
    let alasan = body.alasan.trim().to_string();
    if alasan.is_empty() {
        return Err(ApiError::bad_request("Alasan koreksi nilai wajib diisi."));
    }
    if alasan.chars().count() > 300 {
        return Err(ApiError::bad_request(
            "Alasan koreksi maksimal 300 karakter.",
        ));
    }
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let record = store::load_nilai_record(&conn, &nilai_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Nilai tidak ditemukan."))?;
    if !session.has(Role::GuruMapel) || record.guru_id != session.guru_id {
        return Err(ApiError::forbidden(
            "Hanya guru mapel pengampu yang boleh mengoreksi nilai ini.",
        ));
    }
    let (tugas, uts, uas) = validate_skor(
        body.tugas.or(record.tugas),
        body.uts.or(record.uts),
        body.uas.or(record.uas),
    )?;
    let akhir = db::hitung_nilai_akhir(Some(tugas), Some(uts), Some(uas)).unwrap_or(0.0);
    let deskripsi = if record.deskripsi.trim().is_empty() {
        db::template_deskripsi(&record.mapel, akhir)
    } else {
        record.deskripsi.clone()
    };
    conn.execute(
        "UPDATE nilai SET tugas = ?1, uts = ?2, uas = ?3, nilai_akhir = ?4,
                deskripsi = ?5, deskripsi_disetujui = 0, diperbarui_unix = ?6
         WHERE id = ?7",
        params![tugas, uts, uas, akhir, deskripsi, now, nilai_id],
    )
    .map_err(db_err)?;
    conn.execute(
        "INSERT INTO nilai_riwayat (student_id, mapel, nilai_akhir, dicatat_pada_unix)
         VALUES (?1, ?2, ?3, ?4)",
        params![record.student_id, record.mapel, akhir, now],
    )
    .map_err(db_err)?;
    store::insert_audit(
        &conn,
        &session.nama_lengkap(),
        "Koreksi nilai",
        &record.student_id,
        now,
        &format!(
            "{}: {:.1} → {:.1}. Alasan: {}",
            record.mapel,
            record.nilai_akhir.unwrap_or(0.0),
            akhir,
            alasan
        ),
        false,
    )
    .map_err(db_err)?;
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let nilai = store::load_nilai_by_id(&conn, &nilai_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Nilai tidak ditemukan."))?;
    Ok(Json(nilai))
}

pub(crate) async fn minta_koreksi_nilai(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(nilai_id): Path<String>,
    body: Result<Json<AlasanReq>, JsonRejection>,
) -> ApiResult<Json<Value>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let body = store::json_body(body)?;
    let alasan = body.alasan.trim().to_string();
    if alasan.is_empty() {
        return Err(ApiError::bad_request("Alasan minta koreksi wajib diisi."));
    }
    if alasan.chars().count() > 300 {
        return Err(ApiError::bad_request(
            "Alasan minta koreksi maksimal 300 karakter.",
        ));
    }
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let record = store::load_nilai_record(&conn, &nilai_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Nilai tidak ditemukan."))?;
    let Some((_, _, kelas)) = store::load_student_basic(&conn, &record.student_id).map_err(db_err)? else {
        return Err(ApiError::not_found("Siswa tidak ditemukan."));
    };
    if !session.has(Role::WaliKelas) || session.wali_kelas.as_deref() != Some(kelas.as_str()) {
        return Err(ApiError::forbidden(
            "Hanya wali kelas siswa yang boleh meminta koreksi nilai.",
        ));
    }
    if session.has(Role::GuruMapel) && record.guru_id == session.guru_id {
        return Err(ApiError::forbidden(
            "Anda mengampu mapel ini. Gunakan koreksi nilai langsung.",
        ));
    }
    conn.execute(
        "INSERT INTO permintaan_koreksi (nilai_id, student_id, mapel, dari_username, alasan, dibuat_pada_unix)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            nilai_id,
            record.student_id,
            record.mapel,
            session.username,
            alasan,
            now
        ],
    )
    .map_err(db_err)?;
    store::insert_audit(
        &conn,
        &session.nama_lengkap(),
        "Meminta koreksi nilai",
        &record.student_id,
        now,
        &format!("{}: {}", record.mapel, alasan),
        false,
    )
    .map_err(db_err)?;
    Ok(Json(json!({ "ok": true })))
}

pub(crate) async fn get_rapor(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(student_id): Path<String>,
) -> ApiResult<Json<Rapor>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let student = visible_student(&conn, &session, &student_id, now)?;
    let rapor = store::load_rapor_visible(&conn, &session, &student)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Rapor siswa tidak ditemukan."))?;
    Ok(Json(rapor))
}

pub(crate) async fn sahkan_rapor(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(student_id): Path<String>,
) -> ApiResult<Json<Rapor>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let student = visible_student(&conn, &session, &student_id, now)?;
    if !session.has(Role::WaliKelas) || session.wali_kelas.as_deref() != Some(student.kelas.as_str()) {
        return Err(ApiError::forbidden(
            "Hanya wali kelas siswa yang boleh mengesahkan rapor.",
        ));
    }
    let current = store::load_rapor_visible(&conn, &session, &student)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Rapor siswa tidak ditemukan."))?;
    if current.disahkan {
        return Ok(Json(current));
    }
    let deskripsi = if current.deskripsi.trim().is_empty() {
        format!(
            "Rapor semester {} kelas {} telah disahkan wali kelas. Nilai dan kehadiran mengikuti data yang tercatat di Orbita.",
            current.semester, current.kelas
        )
    } else {
        current.deskripsi.clone()
    };
    let waktu = clock::wib(now).tanggal_jam;
    let tx = conn.unchecked_transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE rapor SET deskripsi = ?1, disahkan = 1, disahkan_oleh = ?2, disahkan_pada = ?3
         WHERE student_id = ?4",
        params![deskripsi, session.nama_lengkap(), waktu, student.id],
    )
    .map_err(db_err)?;
    tx.execute(
        "UPDATE nilai SET terkunci = 1 WHERE student_id = ?1",
        params![student.id],
    )
    .map_err(db_err)?;
    store::insert_audit(
        &tx,
        &session.nama_lengkap(),
        "Mengesahkan rapor",
        &student.id,
        now,
        &format!("Rapor {} kelas {} disahkan", current.semester, current.kelas),
        false,
    )
    .map_err(db_err)?;
    tx.commit().map_err(db_err)?;
    let rapor = store::load_rapor_visible(&conn, &session, &student)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Rapor siswa tidak ditemukan."))?;
    Ok(Json(rapor))
}
