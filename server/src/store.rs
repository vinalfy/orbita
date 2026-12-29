//! Helper pembacaan data dan otorisasi yang dipakai beberapa handler.
//! Tidak ada helper di sini yang mengirim data konseling ke peran non-BK.

use std::collections::HashSet;

use axum::extract::rejection::JsonRejection;
use axum::http::HeaderMap;
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};

use crate::agent;
use crate::auth::{bearer_token, Session};
use crate::clock;
use crate::model::*;
use crate::{db_err, ApiError, ApiResult, AppState};

pub(crate) fn require_token(state: &AppState, headers: &HeaderMap) -> ApiResult<(String, Session)> {
    let token = bearer_token(headers).ok_or_else(ApiError::unauthorized)?;
    let session = state.sessions.get(&token).ok_or_else(ApiError::unauthorized)?;
    Ok((token, session))
}

/// Endpoint terautentikasi biasa: sesi valid dan PIN wajib sudah diganti.
pub(crate) fn require_active(state: &AppState, headers: &HeaderMap) -> ApiResult<(String, Session)> {
    let (token, session) = require_token(state, headers)?;
    if session.must_change_pin {
        return Err(ApiError::forbidden(
            "Wajib mengganti PIN terlebih dahulu sebelum membuka data lain.",
        ));
    }
    Ok((token, session))
}

pub(crate) fn require_admin(state: &AppState, headers: &HeaderMap) -> ApiResult<()> {
    let configured = state
        .admin_token
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            ApiError::service_unavailable(
                "Endpoint admin belum dikonfigurasi: set ORBITA_ADMIN_TOKEN di server.",
            )
        })?;
    let token = bearer_token(headers)
        .ok_or_else(|| ApiError::unauthorized_msg("Token admin diperlukan."))?;
    if !constant_time_eq(token.as_bytes(), configured.as_bytes()) {
        return Err(ApiError::unauthorized_msg("Token admin tidak valid."));
    }
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub(crate) fn json_body<T>(body: Result<Json<T>, JsonRejection>) -> ApiResult<T> {
    body.map(|Json(v)| v)
        .map_err(|e| ApiError::bad_request(format!("Permintaan tidak valid: {}", e.body_text())))
}

pub(crate) fn parse_roles(raw: &str) -> Vec<Role> {
    let mut out = Vec::new();
    if let Ok(list) = serde_json::from_str::<Vec<String>>(raw) {
        for r in list {
            if let Some(role) = Role::parse(&r) {
                if !out.contains(&role) {
                    out.push(role);
                }
            }
        }
    }
    Role::canonical_list(&out)
}

pub(crate) fn next_id(conn: &Connection, prefix: &str, table: &str) -> rusqlite::Result<String> {
    let start = prefix.len() + 1;
    let sql = format!(
        "SELECT COALESCE(MAX(CAST(SUBSTR(id, {start}) AS INTEGER)), 0) FROM {table} WHERE id LIKE ?1"
    );
    let last: i64 = conn.query_row(&sql, params![format!("{prefix}%")], |r| r.get(0))?;
    Ok(format!("{prefix}{}", last + 1))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_audit(
    conn: &Connection,
    aktor: &str,
    aksi: &str,
    target: &str,
    now_unix: i64,
    detail: &str,
    bk_only: bool,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO audit_log (aktor, aksi, target, waktu_unix, detail, bk_only)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![aktor, aksi, target, now_unix, detail, bk_only as i32],
    )?;
    Ok(())
}

pub(crate) struct UserRow {
    pub username: String,
    pub guru_id: String,
    pub nama: String,
    pub gelar: String,
    pub roles: Vec<Role>,
    pub wali_kelas: String,
    pub pin_hash: String,
    pub must_change_pin: bool,
    pub failed_attempts: i64,
    pub locked_until: i64,
}

pub(crate) fn load_user(conn: &Connection, username: &str) -> Option<UserRow> {
    conn.query_row(
        "SELECT username, guru_id, nama, gelar, roles, wali_kelas, pin_hash,
                must_change_pin, failed_attempts, locked_until
         FROM users WHERE username = ?1",
        params![username],
        |r| {
            let roles_raw: String = r.get(4)?;
            Ok(UserRow {
                username: r.get(0)?,
                guru_id: r.get(1)?,
                nama: r.get(2)?,
                gelar: r.get(3)?,
                roles: parse_roles(&roles_raw),
                wali_kelas: r.get(5)?,
                pin_hash: r.get(6)?,
                must_change_pin: r.get::<_, i64>(7)? != 0,
                failed_attempts: r.get(8)?,
                locked_until: r.get(9)?,
            })
        },
    )
    .ok()
}

pub(crate) fn student_visible(
    conn: &Connection,
    session: &Session,
    student: &Student,
) -> rusqlite::Result<bool> {
    if session.is_bk() {
        return Ok(true);
    }
    if session.has(Role::WaliKelas) {
        if let Some(kelas) = session.wali_kelas.as_deref() {
            if !kelas.is_empty() && student.kelas == kelas {
                return Ok(true);
            }
        }
    }
    if session.has(Role::GuruMapel) {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM jadwal
             WHERE guru_id = ?1 AND kelas = ?2 AND mode = 'Mengajar'",
            params![session.guru_id, student.kelas],
            |r| r.get(0),
        )?;
        if count > 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn load_students_visible(
    conn: &Connection,
    session: &Session,
    now_unix: i64,
) -> ApiResult<Vec<Student>> {
    let all = agent::load_students(conn, now_unix).map_err(db_err)?;
    let mut out = Vec::new();
    for s in all {
        if student_visible(conn, session, &s).map_err(db_err)? {
            out.push(s);
        }
    }
    Ok(out)
}

pub(crate) fn load_student_basic(
    conn: &Connection,
    student_id: &str,
) -> rusqlite::Result<Option<(String, String, String)>> {
    conn.query_row(
        "SELECT id, name, kelas FROM students WHERE id = ?1",
        params![student_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
}

pub(crate) fn own_mapel(conn: &Connection, session: &Session) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT mapel FROM jadwal
         WHERE guru_id = ?1 AND mode = 'Mengajar' ORDER BY mapel",
    )?;
    let rows = stmt.query_map(params![session.guru_id], |r| r.get::<_, String>(0))?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub(crate) fn guru_teaches(
    conn: &Connection,
    guru_id: &str,
    kelas: &str,
    mapel: &str,
) -> rusqlite::Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM jadwal
         WHERE guru_id = ?1 AND kelas = ?2 AND mode = 'Mengajar'
           AND lower(mapel) = lower(?3)",
        params![guru_id, kelas, mapel],
        |r| r.get(0),
    )?;
    Ok(count > 0)
}

pub(crate) fn nilai_visible(
    conn: &Connection,
    session: &Session,
    student: &Student,
    n: &Nilai,
) -> rusqlite::Result<bool> {
    if session.is_bk() {
        return Ok(true);
    }
    if session.has(Role::WaliKelas) {
        if session.wali_kelas.as_deref() == Some(student.kelas.as_str()) {
            return Ok(true);
        }
    }
    if session.has(Role::GuruMapel) {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM jadwal
             WHERE guru_id = ?1 AND kelas = ?2 AND mode = 'Mengajar'
               AND lower(mapel) = lower(?3)",
            params![session.guru_id, student.kelas, n.mapel],
            |r| r.get(0),
        )?;
        if count > 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn load_nilai_visible_for(
    conn: &Connection,
    session: &Session,
    student: &Student,
) -> rusqlite::Result<Vec<Nilai>> {
    let all = agent::ambil_nilai(conn, &student.id, None)?;
    let mut out = Vec::new();
    for n in all {
        if nilai_visible(conn, session, student, &n)? {
            out.push(n);
        }
    }
    Ok(out)
}

pub(crate) fn load_nilai_visible_all(
    conn: &Connection,
    session: &Session,
    students: &[Student],
) -> rusqlite::Result<Vec<Nilai>> {
    let mut out = Vec::new();
    for s in students {
        out.extend(load_nilai_visible_for(conn, session, s)?);
    }
    Ok(out)
}

pub(crate) fn load_nilai_by_id(conn: &Connection, nilai_id: &str) -> rusqlite::Result<Option<Nilai>> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT student_id, mapel FROM nilai WHERE id = ?1",
            params![nilai_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((student_id, mapel)) = row else {
        return Ok(None);
    };
    let list = agent::ambil_nilai(conn, &student_id, None)?;
    let found = list
        .into_iter()
        .find(|n| n.id == nilai_id || n.mapel.eq_ignore_ascii_case(&mapel));
    Ok(found)
}

pub(crate) struct NilaiRecord {
    pub student_id: String,
    pub mapel: String,
    pub guru_id: String,
    pub tugas: Option<f64>,
    pub uts: Option<f64>,
    pub uas: Option<f64>,
    pub nilai_akhir: Option<f64>,
    pub deskripsi: String,
    pub deskripsi_disetujui: bool,
}

pub(crate) fn load_nilai_record(
    conn: &Connection,
    nilai_id: &str,
) -> rusqlite::Result<Option<NilaiRecord>> {
    conn.query_row(
        "SELECT student_id, mapel, guru_id, tugas, uts, uas, nilai_akhir,
                deskripsi, deskripsi_disetujui
         FROM nilai WHERE id = ?1",
        params![nilai_id],
        |r| {
            Ok(NilaiRecord {
                student_id: r.get(0)?,
                mapel: r.get(1)?,
                guru_id: r.get(2)?,
                tugas: r.get(3)?,
                uts: r.get(4)?,
                uas: r.get(5)?,
                nilai_akhir: r.get(6)?,
                deskripsi: r.get(7)?,
                deskripsi_disetujui: r.get::<_, i64>(8)? != 0,
            })
        },
    )
    .optional()
}

pub(crate) fn load_rapor_visible(
    conn: &Connection,
    session: &Session,
    student: &Student,
) -> rusqlite::Result<Option<Rapor>> {
    let base: Option<Rapor> = conn
        .query_row(
            "SELECT id, student_id, kelas, semester, deskripsi, disahkan,
                    disahkan_oleh, disahkan_pada, catatan_wali
             FROM rapor WHERE student_id = ?1",
            params![student.id],
            |r| {
                Ok(Rapor {
                    id: r.get(0)?,
                    student_id: r.get(1)?,
                    kelas: r.get(2)?,
                    semester: r.get(3)?,
                    nilai: Vec::new(),
                    deskripsi: r.get(4)?,
                    disahkan: r.get::<_, i64>(5)? != 0,
                    disahkan_oleh: r.get(6)?,
                    disahkan_pada: r.get(7)?,
                    catatan_wali: r.get(8)?,
                })
            },
        )
        .optional()?;
    match base {
        Some(mut r) => {
            r.nilai = load_nilai_visible_for(conn, session, student)?;
            Ok(Some(r))
        }
        None => Ok(None),
    }
}

pub(crate) fn load_rapor_visible_all(
    conn: &Connection,
    session: &Session,
    students: &[Student],
) -> rusqlite::Result<Vec<Rapor>> {
    let mut out = Vec::new();
    for s in students {
        if let Some(r) = load_rapor_visible(conn, session, s)? {
            out.push(r);
        }
    }
    Ok(out)
}

pub(crate) fn load_kontak_visible(
    conn: &Connection,
    students: &[Student],
) -> rusqlite::Result<Vec<KontakOrangTua>> {
    let ids: HashSet<&str> = students.iter().map(|s| s.id.as_str()).collect();
    let mut stmt = conn.prepare("SELECT student_id, nama, telp FROM kontak ORDER BY student_id")?;
    let rows = stmt.query_map([], |r| {
        Ok(KontakOrangTua {
            student_id: r.get(0)?,
            nama: r.get(1)?,
            telp: r.get(2)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        let k = row?;
        if ids.contains(k.student_id.as_str()) {
            out.push(k);
        }
    }
    Ok(out)
}

pub(crate) fn load_punya_konseling(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT DISTINCT student_id FROM konseling ORDER BY student_id")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

#[derive(Clone)]
pub(crate) struct SaranRow {
    pub data: SaranOrbit,
    pub target_peran: String,
    pub target_username: String,
    pub mapel: String,
    pub payload: String,
}

pub(crate) fn load_saran_rows(conn: &Connection, now_unix: i64) -> rusqlite::Result<Vec<SaranRow>> {
    let _ = now_unix;
    let mut stmt = conn.prepare(
        "SELECT s.id, s.student_id, COALESCE(st.name, ''),
                COALESCE(NULLIF(s.kelas, ''), st.kelas, ''),
                s.target_peran, s.target_username, s.mapel,
                s.ringkasan, s.alasan, s.data_pendukung_json, s.status,
                s.alasan_keputusan, s.dibuat_pada_unix, s.payload_json, s.label
         FROM saran_orbit s LEFT JOIN students st ON st.id = s.student_id
         ORDER BY s.dibuat_pada_unix DESC, s.id DESC",
    )?;
    let raw: Vec<(SaranRow, i64)> = stmt
        .query_map([], |r| {
            let data_pendukung_json: String = r.get(9)?;
            let data_pendukung: Vec<String> =
                serde_json::from_str(&data_pendukung_json).unwrap_or_default();
            let status_raw: String = r.get(10)?;
            let dibuat_unix: i64 = r.get(12)?;
            Ok((
                SaranRow {
                    data: SaranOrbit {
                        id: r.get(0)?,
                        student_id: r.get(1)?,
                        student_nama: r.get(2)?,
                        kelas: r.get(3)?,
                        ringkasan: r.get(7)?,
                        alasan: r.get(8)?,
                        data_pendukung,
                        status: StatusSaran::parse(&status_raw).unwrap_or(StatusSaran::Menunggu),
                        alasan_keputusan: r.get(11)?,
                        dibuat_pada: clock::wib(dibuat_unix).tanggal,
                        riwayat: Vec::new(),
                        label: r.get(14)?,
                    },
                    target_peran: r.get(4)?,
                    target_username: r.get(5)?,
                    mapel: r.get(6)?,
                    payload: r.get(13)?,
                },
                dibuat_unix,
            ))
        })?
        .filter_map(|r| r.ok())
        .collect();

    let mut out = Vec::new();
    for (mut row, _) in raw {
        let mut stmt = conn.prepare(
            "SELECT tanggal_unix, aksi, oleh, alasan, teks
             FROM saran_riwayat WHERE saran_id = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![row.data.id], |r| {
            let unix: i64 = r.get(0)?;
            Ok(KeputusanSaran {
                tanggal: clock::wib(unix).tanggal_jam,
                aksi: r.get(1)?,
                oleh: r.get(2)?,
                alasan: r.get(3)?,
                teks: r.get(4)?,
            })
        })?;
        for r in rows {
            row.data.riwayat.push(r?);
        }
        out.push(row);
    }
    Ok(out)
}

pub(crate) fn load_saran_by_id(
    conn: &Connection,
    id: &str,
    now_unix: i64,
) -> rusqlite::Result<Option<SaranRow>> {
    Ok(load_saran_rows(conn, now_unix)?
        .into_iter()
        .find(|r| r.data.id == id))
}

pub(crate) fn saran_visible(
    conn: &Connection,
    session: &Session,
    row: &SaranRow,
) -> rusqlite::Result<bool> {
    if row
        .target_username
        .trim()
        .eq_ignore_ascii_case(&session.username)
        && !row.target_username.trim().is_empty()
    {
        return Ok(true);
    }
    match row.target_peran.trim() {
        "GuruMapel" => {
            if !row.target_username.trim().is_empty() {
                return Ok(false);
            }
            if !session.has(Role::GuruMapel) {
                return Ok(false);
            }
            if row.mapel.trim().is_empty() {
                return Ok(true);
            }
            let mapel = own_mapel(conn, session)?;
            Ok(mapel.iter().any(|m| m.eq_ignore_ascii_case(row.mapel.trim())))
        }
        "WaliKelas" => {
            if !row.target_username.trim().is_empty() {
                return Ok(false);
            }
            if !session.has(Role::WaliKelas) {
                return Ok(false);
            }
            let kelas = row.data.kelas.trim();
            if kelas.is_empty() {
                return Ok(true);
            }
            Ok(session.wali_kelas.as_deref() == Some(kelas))
        }
        "GuruPengampu" | "Bk" | "BK" => Ok(false),
        _ => Ok(false),
    }
}

pub(crate) fn load_saran_visible(
    conn: &Connection,
    session: &Session,
    now_unix: i64,
) -> ApiResult<Vec<SaranOrbit>> {
    let rows = load_saran_rows(conn, now_unix).map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        if saran_visible(conn, session, &row).map_err(db_err)? {
            out.push(row.data);
        }
    }
    Ok(out)
}

pub(crate) fn load_rencana_visible(
    conn: &Connection,
    students: &[Student],
) -> rusqlite::Result<Vec<RencanaPendampingan>> {
    let ids: HashSet<&str> = students.iter().map(|s| s.id.as_str()).collect();
    let all = agent::load_rencana_all(conn)?;
    Ok(all
        .into_iter()
        .filter(|r| r.student_id.is_empty() || ids.contains(r.student_id.as_str()))
        .collect())
}

pub(crate) fn load_rujukan_all(conn: &Connection) -> rusqlite::Result<Vec<Rujukan>> {
    let mut stmt = conn.prepare(
        "SELECT r.id, r.student_id, COALESCE(s.name, ''), r.kelas, r.pengirim,
                r.alasan, r.catatan, r.status, r.tanggal_unix
         FROM rujukan r LEFT JOIN students s ON s.id = r.student_id
         ORDER BY r.tanggal_unix DESC, r.id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        let unix: i64 = r.get(8)?;
        Ok(Rujukan {
            id: r.get(0)?,
            student_id: r.get(1)?,
            student_nama: r.get(2)?,
            kelas: r.get(3)?,
            pengirim: r.get(4)?,
            alasan: r.get(5)?,
            catatan: r.get(6)?,
            status: r.get(7)?,
            tanggal: clock::wib(unix).tanggal_jam,
        })
    })?;
    rows.collect()
}

pub(crate) fn load_konseling_all(conn: &Connection) -> rusqlite::Result<Vec<Konseling>> {
    let mut stmt = conn.prepare(
        "SELECT id, student_id, tanggal_unix, topik, isi, konselor
         FROM konseling ORDER BY tanggal_unix DESC, id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        let unix: i64 = r.get(2)?;
        Ok(Konseling {
            id: r.get(0)?,
            student_id: r.get(1)?,
            tanggal: clock::wib(unix).tanggal_jam,
            isi: r.get(4)?,
            topik: r.get(3)?,
            konselor: r.get(5)?,
        })
    })?;
    rows.collect()
}

pub(crate) fn load_audit_all(
    conn: &Connection,
    include_bk_only: bool,
) -> rusqlite::Result<Vec<AuditLog>> {
    let mut stmt = conn.prepare(
        "SELECT id, aktor, aksi, target, waktu_unix, detail
         FROM audit_log WHERE (?1 = 1 OR bk_only = 0)
         ORDER BY waktu_unix DESC, id DESC",
    )?;
    let rows = stmt.query_map(params![include_bk_only as i32], |r| {
        let id: i64 = r.get(0)?;
        let unix: i64 = r.get(4)?;
        Ok(AuditLog {
            id: id.to_string(),
            aktor: r.get(1)?,
            aksi: r.get(2)?,
            target: r.get(3)?,
            waktu: clock::wib(unix).tanggal_jam,
            detail: r.get(5)?,
        })
    })?;
    rows.collect()
}

pub(crate) struct JadwalInfo {
    pub id: String,
    pub guru_id: String,
    pub mapel: String,
    pub kelas: String,
    pub jam_mulai: String,
    pub jam_selesai: String,
    pub mode: String,
}

pub(crate) fn load_jadwal_info(
    conn: &Connection,
    jadwal_id: &str,
) -> rusqlite::Result<Option<JadwalInfo>> {
    conn.query_row(
        "SELECT id, guru_id, mapel, kelas, jam_mulai, jam_selesai, mode
         FROM jadwal WHERE id = ?1",
        params![jadwal_id],
        |r| {
            Ok(JadwalInfo {
                id: r.get(0)?,
                guru_id: r.get(1)?,
                mapel: r.get(2)?,
                kelas: r.get(3)?,
                jam_mulai: r.get(4)?,
                jam_selesai: r.get(5)?,
                mode: r.get(6)?,
            })
        },
    )
    .optional()
}

pub(crate) fn jadwal_status(info: &JadwalInfo, now_unix: i64) -> StatusJadwal {
    let wib = clock::wib(now_unix);
    let now_min = wib.hour * 60 + wib.minute;
    let start = clock::parse_hhmm(&info.jam_mulai).unwrap_or(0);
    let end = clock::parse_hhmm(&info.jam_selesai).unwrap_or(start);
    if now_min < start {
        StatusJadwal::AkanDatang
    } else if now_min < end {
        StatusJadwal::Berlangsung
    } else {
        StatusJadwal::Selesai
    }
}

pub(crate) fn load_sesi(
    conn: &Connection,
    info: &JadwalInfo,
    now_unix: i64,
) -> rusqlite::Result<SesiKelas> {
    let tanggal_iso = clock::wib(now_unix).iso_date;
    let sesi: Option<(String, String, String, String, String, i64)> = conn
        .query_row(
            "SELECT mode, materi_layanan, catatan_umum, catatan, diisi_oleh, diisi_pada_unix
             FROM sesi_kelas WHERE jadwal_id = ?1 AND tanggal_iso = ?2",
            params![info.id, tanggal_iso],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?;
    let (mode_raw, materi_layanan, catatan_umum, catatan, diisi_oleh, diisi_pada_unix) =
        match sesi {
            Some((m, mat, umum, cat, oleh, unix)) => (m, mat, umum, cat, oleh, unix),
            None => (
                info.mode.clone(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                0,
            ),
        };

    let mut stmt = conn.prepare(
        "SELECT id, name, kelas, nomor_absen, foto_formal
         FROM students WHERE kelas = ?1 ORDER BY nomor_absen, id",
    )?;
    let students: Vec<(String, String, String, u32, String)> = stmt
        .query_map(params![info.kelas], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .filter_map(|r| r.ok())
        .collect();

    let mut siswa = Vec::new();
    for (id, nama, kelas, nomor_absen, foto_formal) in students {
        let abs: Option<(String, String)> = conn
            .query_row(
                "SELECT status, catatan FROM absensi_sesi
                 WHERE jadwal_id = ?1 AND tanggal_iso = ?2 AND student_id = ?3",
                params![info.id, tanggal_iso, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (status, catatan_siswa) = match abs {
            Some((s, c)) => (
                StatusAbsensi::parse(&s).unwrap_or(StatusAbsensi::BelumDicek),
                c,
            ),
            None => (StatusAbsensi::BelumDicek, String::new()),
        };
        siswa.push(AbsensiSiswa {
            student_id: id,
            nama,
            kelas,
            nomor_absen,
            foto_formal,
            status,
            catatan: catatan_siswa,
        });
    }

    Ok(SesiKelas {
        jadwal_id: info.id.clone(),
        mode: ModeSesi::parse(&mode_raw).unwrap_or(ModeSesi::Mengajar),
        siswa,
        materi_layanan,
        catatan_umum,
        catatan,
        diisi_oleh,
        diisi_pada: if diisi_pada_unix > 0 {
            clock::wib(diisi_pada_unix).tanggal_jam
        } else {
            String::new()
        },
    })
}
