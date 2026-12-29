//! Logika bisnis bersama untuk handler HTTP dan tool Orbit Agent.
//!
//! Semua fungsi menerima `Actor` (identitas sesi asli) dan selalu memeriksa
//! peran/cakupan siswa di server. Tool agen tidak pernah menjalankan SQL bebas,
//! akses file, atau shell. Data konseling tidak pernah dibaca oleh tool baca;
//! `usul_catatan_konseling` hanya menulis catatan baru oleh peran BK.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::agent;
use crate::auth::Session;
use crate::clock;
use crate::db;
use crate::model::*;
use crate::store;
use crate::{db_err, ApiError, ApiResult};

/// Identitas pemanggil layanan. `user_id` adalah username login (pemilik run agen).
#[derive(Clone, Debug)]
pub struct Actor {
    pub user_id: String,
    pub username: String,
    pub guru_id: String,
    pub nama: String,
    pub gelar: String,
    pub roles: Vec<Role>,
    pub wali_kelas: Option<String>,
}

impl Actor {
    pub fn from_session(s: &Session) -> Self {
        Self {
            user_id: s.username.clone(),
            username: s.username.clone(),
            guru_id: s.guru_id.clone(),
            nama: s.nama.clone(),
            gelar: s.gelar.clone(),
            roles: s.roles.clone(),
            wali_kelas: s.wali_kelas.clone(),
        }
    }

    pub fn as_session(&self) -> Session {
        Session {
            username: self.username.clone(),
            guru_id: self.guru_id.clone(),
            nama: self.nama.clone(),
            gelar: self.gelar.clone(),
            roles: self.roles.clone(),
            wali_kelas: self.wali_kelas.clone(),
            must_change_pin: false,
        }
    }

    pub fn has(&self, role: Role) -> bool {
        self.roles.contains(&role)
    }

    pub fn is_bk(&self) -> bool {
        self.has(Role::Bk)
    }

    pub fn nama_lengkap(&self) -> String {
        format_nama_gelar(&self.nama, &self.gelar)
    }
}

/// Konteks eksekusi langkah agen untuk dicatat di `audit_log`.
#[derive(Clone, Copy, Debug)]
pub struct ExecCtx<'a> {
    pub run_id: &'a str,
    pub langkah_id: &'a str,
}

fn audit_detail(ctx: Option<&ExecCtx>, detail: &str) -> String {
    match ctx {
        Some(c) => format!("run_id={}; langkah_id={}; {detail}", c.run_id, c.langkah_id),
        None => detail.to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn catat(
    conn: &Connection,
    actor: &Actor,
    aksi: &str,
    target: &str,
    now: i64,
    ctx: Option<&ExecCtx>,
    detail: &str,
    bk_only: bool,
) -> ApiResult<()> {
    store::insert_audit(
        conn,
        &actor.nama_lengkap(),
        aksi,
        target,
        now,
        &audit_detail(ctx, detail),
        bk_only,
    )
    .map_err(db_err)
}

/// Pastikan siswa ada (404) dan berada dalam cakupan peran aktor (403).
pub fn siswa_terlihat(
    conn: &Connection,
    actor: &Actor,
    student_id: &str,
    now: i64,
) -> ApiResult<Student> {
    let sid = student_id.trim();
    let all = agent::load_students(conn, now).map_err(db_err)?;
    let Some(student) = all.into_iter().find(|s| s.id == sid) else {
        return Err(ApiError::not_found("Siswa tidak ditemukan."));
    };
    if !store::student_visible(conn, &actor.as_session(), &student).map_err(db_err)? {
        return Err(ApiError::forbidden(
            "Anda tidak memiliki akses ke data siswa ini.",
        ));
    }
    Ok(student)
}

fn arg_str(args: &Value, key: &str) -> ApiResult<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .ok_or_else(|| ApiError::bad_request(format!("Argumen {key} wajib berupa teks.")))
}

fn arg_opt_str(args: &Value, key: &str) -> ApiResult<Option<String>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim().to_string())),
        Some(_) => Err(ApiError::bad_request(format!(
            "Argumen {key} harus berupa teks."
        ))),
    }
}

fn arg_opt_f64(args: &Value, key: &str) -> ApiResult<Option<f64>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_f64()
            .filter(|v| v.is_finite())
            .map(Some)
            .ok_or_else(|| ApiError::bad_request(format!("Argumen {key} harus berupa angka."))),
        Some(_) => Err(ApiError::bad_request(format!(
            "Argumen {key} harus berupa angka."
        ))),
    }
}

fn nilai_json(nilai: &[Nilai]) -> Vec<Value> {
    nilai
        .iter()
        .map(|n| {
            json!({
                "id": n.id,
                "mapel": n.mapel,
                "tugas": n.tugas,
                "uts": n.uts,
                "uas": n.uas,
                "nilai_akhir": n.nilai_akhir,
                "deskripsi": n.deskripsi,
                "deskripsi_disetujui": n.deskripsi_disetujui,
                "terkunci": n.terkunci,
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Tool baca (otomatis, tanpa persetujuan)
// ---------------------------------------------------------------------------

pub fn tool_cari_siswa(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let kw = arg_str(args, "kata_kunci")?;
    if kw.is_empty() {
        return Err(ApiError::bad_request("Kata kunci wajib diisi."));
    }
    if kw.chars().count() > 60 {
        return Err(ApiError::bad_request("Kata kunci maksimal 60 karakter."));
    }
    let visible =
        store::load_students_visible(conn, &actor.as_session(), now)?;
    let lower = kw.to_lowercase();
    let mut hasil = Vec::new();
    for s in visible {
        let cocok = s.id.eq_ignore_ascii_case(&kw)
            || s.name.to_lowercase().contains(&lower)
            || s.kelas.to_lowercase().contains(&lower);
        if cocok {
            hasil.push(json!({
                "student_id": s.id,
                "nama": s.name,
                "kelas": s.kelas,
                "nomor_absen": s.nomor_absen,
                "status_orbit": s.status_orbit.map(|x| x.as_str()),
            }));
            if hasil.len() >= 20 {
                break;
            }
        }
    }
    catat(
        conn,
        actor,
        "Membaca daftar siswa (Orbit agen)",
        "",
        now,
        ctx,
        &format!("tool=cari_siswa; kata_kunci={kw}"),
        false,
    )?;
    Ok(json!({ "hasil": hasil }))
}

pub fn tool_ringkasan_siswa(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let sid = arg_str(args, "student_id")?;
    let student = siswa_terlihat(conn, actor, &sid, now)?;
    let sig = agent::compute_student_status(conn, &student.id, now).map_err(db_err)?;
    let absensi = agent::ambil_absensi(conn, &student.id).map_err(db_err)?;
    let nilai = store::load_nilai_visible_for(conn, &actor.as_session(), &student)
        .map_err(db_err)?;
    let rencana = agent::load_rencana(conn, Some(&student.id)).map_err(db_err)?;
    catat(
        conn,
        actor,
        "Membaca ringkasan siswa (Orbit agen)",
        &student.id,
        now,
        ctx,
        "tool=ringkasan_siswa",
        false,
    )?;
    Ok(json!({
        "student_id": student.id,
        "nama": student.name,
        "kelas": student.kelas,
        "nomor_absen": student.nomor_absen,
        "status_orbit": sig.status.as_str(),
        "alasan_orbit": sig.alasan,
        "alpa_14": sig.alpa_14,
        "absensi": {
            "hadir": absensi.hadir,
            "izin": absensi.izin,
            "sakit": absensi.sakit,
            "alpa": absensi.alpa,
            "tidak_hadir": absensi.tidak_hadir,
        },
        "nilai": nilai_json(&nilai),
        "rencana": rencana,
    }))
}

pub fn tool_rekap_absensi(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let sid = arg_str(args, "student_id")?;
    let student = siswa_terlihat(conn, actor, &sid, now)?;
    let absensi = agent::ambil_absensi(conn, &student.id).map_err(db_err)?;
    catat(
        conn,
        actor,
        "Membaca rekap absensi (Orbit agen)",
        &student.id,
        now,
        ctx,
        "tool=rekap_absensi",
        false,
    )?;
    Ok(json!({
        "student_id": student.id,
        "nama": student.name,
        "kelas": student.kelas,
        "hadir": absensi.hadir,
        "izin": absensi.izin,
        "sakit": absensi.sakit,
        "alpa": absensi.alpa,
        "tidak_hadir": absensi.tidak_hadir,
    }))
}

pub fn tool_nilai_siswa(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let sid = arg_str(args, "student_id")?;
    let mapel = arg_opt_str(args, "mapel")?.unwrap_or_default();
    let student = siswa_terlihat(conn, actor, &sid, now)?;
    let mut nilai = store::load_nilai_visible_for(conn, &actor.as_session(), &student)
        .map_err(db_err)?;
    if !mapel.is_empty() {
        nilai.retain(|n| n.mapel.eq_ignore_ascii_case(&mapel));
    }
    catat(
        conn,
        actor,
        "Membaca nilai siswa (Orbit agen)",
        &student.id,
        now,
        ctx,
        &format!(
            "tool=nilai_siswa; mapel={}",
            if mapel.is_empty() { "-" } else { &mapel }
        ),
        false,
    )?;
    Ok(json!({
        "student_id": student.id,
        "nama": student.name,
        "kelas": student.kelas,
        "nilai": nilai_json(&nilai),
    }))
}

pub fn tool_status_orbit(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let sid = arg_str(args, "student_id")?;
    let student = siswa_terlihat(conn, actor, &sid, now)?;
    let sig = agent::compute_student_status(conn, &student.id, now).map_err(db_err)?;
    let alpa_by_mapel: Vec<Value> = sig
        .alpa_by_mapel
        .iter()
        .map(|(m, c)| json!({ "mapel": m, "jumlah": c }))
        .collect();
    let nilai_turun: Vec<Value> = sig
        .grade_drops
        .iter()
        .map(|d| {
            json!({
                "mapel": d.mapel,
                "sebelum": d.sebelum,
                "sekarang": d.sekarang,
                "turun": d.turun,
            })
        })
        .collect();
    catat(
        conn,
        actor,
        "Membaca status Orbit (Orbit agen)",
        &student.id,
        now,
        ctx,
        "tool=status_orbit",
        false,
    )?;
    Ok(json!({
        "student_id": student.id,
        "nama": student.name,
        "kelas": student.kelas,
        "status": sig.status.as_str(),
        "alasan": sig.alasan,
        "alpa_14": sig.alpa_14,
        "alpa_by_mapel": alpa_by_mapel,
        "nilai_turun": nilai_turun,
    }))
}

pub fn tool_daftar_rencana(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let filter = arg_opt_str(args, "student_id")?.filter(|s| !s.is_empty());
    let rencana = if let Some(sid) = filter.as_deref() {
        let student = siswa_terlihat(conn, actor, sid, now)?;
        agent::load_rencana(conn, Some(&student.id)).map_err(db_err)?
    } else {
        let visible =
            store::load_students_visible(conn, &actor.as_session(), now)?;
        store::load_rencana_visible(conn, &visible).map_err(db_err)?
    };
    catat(
        conn,
        actor,
        "Membaca daftar rencana pendampingan (Orbit agen)",
        "",
        now,
        ctx,
        "tool=daftar_rencana",
        false,
    )?;
    Ok(json!({ "rencana": rencana }))
}

pub fn tool_daftar_rujukan(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let filter = arg_opt_str(args, "student_id")?.filter(|s| !s.is_empty());
    let all = store::load_rujukan_all(conn).map_err(db_err)?;
    let out: Vec<Rujukan> = if let Some(sid) = filter.as_deref() {
        let student = siswa_terlihat(conn, actor, sid, now)?;
        all.into_iter()
            .filter(|r| r.student_id == student.id)
            .collect()
    } else if actor.is_bk() {
        all
    } else {
        let visible =
            store::load_students_visible(conn, &actor.as_session(), now)?;
        let ids: HashSet<&str> = visible.iter().map(|s| s.id.as_str()).collect();
        all.into_iter()
            .filter(|r| ids.contains(r.student_id.as_str()))
            .collect()
    };
    catat(
        conn,
        actor,
        "Membaca daftar rujukan BK (Orbit agen)",
        "",
        now,
        ctx,
        "tool=daftar_rujukan",
        false,
    )?;
    Ok(json!({ "rujukan": out }))
}

// ---------------------------------------------------------------------------
// Tool tulis (dieksekusi setelah persetujuan guru)
// ---------------------------------------------------------------------------

pub fn tool_buat_rencana_pendampingan(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let sid = arg_str(args, "student_id")?;
    let judul = arg_str(args, "judul")?;
    let deskripsi = arg_str(args, "deskripsi")?;
    if judul.is_empty() || judul.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "Judul rencana wajib diisi (maksimal 200 karakter).",
        ));
    }
    if deskripsi.is_empty() || deskripsi.chars().count() > 1000 {
        return Err(ApiError::bad_request(
            "Deskripsi rencana wajib diisi (maksimal 1000 karakter).",
        ));
    }
    let student = siswa_terlihat(conn, actor, &sid, now)?;
    let id = agent::simpan_rencana(
        conn,
        &student.id,
        &judul,
        &deskripsi,
        &actor.nama_lengkap(),
        now,
        "",
    )
    .map_err(db_err)?;
    catat(
        conn,
        actor,
        "Orbit agen: buat_rencana_pendampingan",
        &student.id,
        now,
        ctx,
        &format!("tool=buat_rencana_pendampingan; rencana_id={id}; judul={judul}"),
        false,
    )?;
    Ok(json!({
        "rencana_id": id,
        "student_id": student.id,
        "judul": judul,
    }))
}

pub fn tool_kirim_rujukan_bk(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let sid = arg_str(args, "student_id")?;
    let alasan = arg_str(args, "alasan")?;
    let catatan = arg_opt_str(args, "catatan")?.unwrap_or_default();
    if alasan.is_empty() || alasan.chars().count() > 300 {
        return Err(ApiError::bad_request(
            "Alasan rujukan wajib diisi (maksimal 300 karakter).",
        ));
    }
    if catatan.chars().count() > 1000 {
        return Err(ApiError::bad_request(
            "Catatan rujukan maksimal 1000 karakter.",
        ));
    }
    let student = siswa_terlihat(conn, actor, &sid, now)?;
    let is_pengampu = if actor.has(Role::GuruMapel) {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM jadwal
                 WHERE guru_id = ?1 AND kelas = ?2 AND mode = 'Mengajar'",
                params![actor.guru_id, student.kelas],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        count > 0
    } else {
        false
    };
    let is_wali = actor.has(Role::WaliKelas)
        && actor.wali_kelas.as_deref() == Some(student.kelas.as_str());
    if !is_pengampu && !is_wali {
        return Err(ApiError::forbidden(
            "Hanya guru pengampu atau wali kelas siswa yang boleh mengirim rujukan BK.",
        ));
    }
    let id = agent::kirim_rujukan(
        conn,
        &student.id,
        &student.kelas,
        &actor.nama_lengkap(),
        &alasan,
        &catatan,
        now,
    )
    .map_err(db_err)?;
    catat(
        conn,
        actor,
        "Orbit agen: kirim_rujukan_bk",
        &student.id,
        now,
        ctx,
        &format!("tool=kirim_rujukan_bk; rujukan_id={id}; alasan={alasan}"),
        false,
    )?;
    Ok(json!({
        "rujukan_id": id,
        "student_id": student.id,
        "alasan": alasan,
    }))
}

/// Inti koreksi nilai yang dipakai handler HTTP `/api/nilai/{id}/koreksi`
/// dan tool agen `usul_koreksi_nilai`.
#[allow(clippy::too_many_arguments)]
pub fn koreksi_nilai_inti(
    conn: &Connection,
    actor: &Actor,
    nilai_id: &str,
    tugas: Option<f64>,
    uts: Option<f64>,
    uas: Option<f64>,
    alasan: &str,
    now: i64,
    ctx: Option<&ExecCtx>,
    aksi_audit: &str,
) -> ApiResult<Nilai> {
    let alasan = alasan.trim();
    if alasan.is_empty() {
        return Err(ApiError::bad_request("Alasan koreksi nilai wajib diisi."));
    }
    if alasan.chars().count() > 300 {
        return Err(ApiError::bad_request(
            "Alasan koreksi maksimal 300 karakter.",
        ));
    }
    let record = store::load_nilai_record(conn, nilai_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Nilai tidak ditemukan."))?;
    if !actor.has(Role::GuruMapel) || record.guru_id != actor.guru_id {
        return Err(ApiError::forbidden(
            "Hanya guru mapel pengampu yang boleh mengoreksi nilai ini.",
        ));
    }
    let new_t = tugas.or(record.tugas);
    let new_u = uts.or(record.uts);
    let new_a = uas.or(record.uas);
    let (Some(t), Some(u), Some(a)) = (new_t, new_u, new_a) else {
        return Err(ApiError::bad_request("Tugas, UTS, dan UAS wajib diisi."));
    };
    for v in [t, u, a] {
        if !v.is_finite() || !(0.0..=100.0).contains(&v) {
            return Err(ApiError::bad_request(
                "Nilai tugas, UTS, dan UAS harus di antara 0 dan 100.",
            ));
        }
    }
    let akhir = db::hitung_nilai_akhir(Some(t), Some(u), Some(a)).unwrap_or(0.0);
    let deskripsi = if record.deskripsi.trim().is_empty() {
        db::template_deskripsi(&record.mapel, akhir)
    } else {
        record.deskripsi.clone()
    };
    conn.execute(
        "UPDATE nilai SET tugas = ?1, uts = ?2, uas = ?3, nilai_akhir = ?4,
                deskripsi = ?5, deskripsi_disetujui = 0, diperbarui_unix = ?6
         WHERE id = ?7",
        params![t, u, a, akhir, deskripsi, now, nilai_id],
    )
    .map_err(db_err)?;
    conn.execute(
        "INSERT INTO nilai_riwayat (student_id, mapel, nilai_akhir, dicatat_pada_unix)
         VALUES (?1, ?2, ?3, ?4)",
        params![record.student_id, record.mapel, akhir, now],
    )
    .map_err(db_err)?;
    catat(
        conn,
        actor,
        aksi_audit,
        &record.student_id,
        now,
        ctx,
        &format!(
            "{}: {:.1} → {:.1}. Alasan: {}",
            record.mapel,
            record.nilai_akhir.unwrap_or(0.0),
            akhir,
            alasan
        ),
        false,
    )?;
    agent::tick_agent(conn, now).map_err(db_err)?;
    let nilai = store::load_nilai_by_id(conn, nilai_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Nilai tidak ditemukan."))?;
    Ok(nilai)
}

pub fn tool_usul_koreksi_nilai(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    if !actor.has(Role::GuruMapel) {
        return Err(ApiError::forbidden(
            "Hanya guru mapel pengampu yang boleh mengoreksi nilai ini.",
        ));
    }
    let sid = arg_str(args, "student_id")?;
    let mapel = arg_str(args, "mapel")?;
    let alasan = arg_str(args, "alasan")?;
    if mapel.is_empty() {
        return Err(ApiError::bad_request("Mata pelajaran wajib diisi."));
    }
    let tugas = arg_opt_f64(args, "tugas")?;
    let uts = arg_opt_f64(args, "uts")?;
    let uas = arg_opt_f64(args, "uas")?;
    if tugas.is_none() && uts.is_none() && uas.is_none() {
        return Err(ApiError::bad_request(
            "Isi minimal satu dari tugas, UTS, atau UAS.",
        ));
    }
    let student = siswa_terlihat(conn, actor, &sid, now)?;
    if !store::guru_teaches(conn, &actor.guru_id, &student.kelas, &mapel).map_err(db_err)? {
        return Err(ApiError::forbidden(
            "Anda tidak mengajar mata pelajaran ini di kelas siswa.",
        ));
    }
    let nilai_id: Option<String> = conn
        .query_row(
            "SELECT id FROM nilai WHERE student_id = ?1 AND lower(mapel) = lower(?2)",
            params![student.id, mapel],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?;
    let Some(nilai_id) = nilai_id else {
        return Err(ApiError::not_found(
            "Nilai siswa untuk mata pelajaran ini belum ada.",
        ));
    };
    let nilai = koreksi_nilai_inti(
        conn,
        actor,
        &nilai_id,
        tugas,
        uts,
        uas,
        &alasan,
        now,
        ctx,
        "Orbit agen: usul_koreksi_nilai",
    )?;
    Ok(json!({
        "nilai_id": nilai.id,
        "student_id": nilai.student_id,
        "mapel": nilai.mapel,
        "tugas": nilai.tugas,
        "uts": nilai.uts,
        "uas": nilai.uas,
        "nilai_akhir": nilai.nilai_akhir,
    }))
}

/// Inti koreksi absensi yang dipakai handler HTTP `/api/sesi/{id}/koreksi`
/// dan tool agen `usul_koreksi_absensi`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn koreksi_absensi_inti(
    conn: &Connection,
    actor: &Actor,
    jadwal_id: &str,
    student_id: &str,
    status: StatusAbsensi,
    alasan: &str,
    now: i64,
    ctx: Option<&ExecCtx>,
    aksi_audit: &str,
    wajib_selesai: bool,
) -> ApiResult<(store::JadwalInfo, SesiKelas)> {
    let alasan = alasan.trim();
    if alasan.is_empty() {
        return Err(ApiError::bad_request("Alasan koreksi wajib diisi."));
    }
    if alasan.chars().count() > 300 {
        return Err(ApiError::bad_request(
            "Alasan koreksi maksimal 300 karakter.",
        ));
    }
    if matches!(status, StatusAbsensi::BelumDicek) {
        return Err(ApiError::bad_request(
            "Status koreksi harus Hadir, Izin, Sakit, atau Alpa.",
        ));
    }
    let info = store::load_jadwal_info(conn, jadwal_id)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Jadwal tidak ditemukan."))?;
    if info.guru_id != actor.guru_id {
        return Err(ApiError::forbidden(
            "Jadwal ini milik guru lain dan tidak bisa Anda buka.",
        ));
    }
    let jadwal_mode = ModeSesi::parse(&info.mode).unwrap_or(ModeSesi::Mengajar);
    match jadwal_mode {
        ModeSesi::Bk => {
            if !actor.is_bk() {
                return Err(ApiError::forbidden(
                    "Hanya guru BK yang boleh mengoreksi sesi mode BK.",
                ));
            }
        }
        ModeSesi::Mengajar => {
            if !actor.has(Role::GuruMapel) {
                return Err(ApiError::forbidden(
                    "Hanya guru mapel yang boleh mengoreksi sesi mengajar.",
                ));
            }
        }
    }
    match store::jadwal_status(&info, now) {
        StatusJadwal::AkanDatang => {
            if wajib_selesai {
                return Err(ApiError::bad_request(
                    "Koreksi absensi hanya untuk sesi yang sudah selesai.",
                ));
            }
            return Err(ApiError::bad_request(
                "Sesi belum berlangsung. Koreksi absensi hanya untuk sesi yang sudah berlangsung.",
            ));
        }
        StatusJadwal::Berlangsung => {
            if wajib_selesai {
                return Err(ApiError::bad_request(
                    "Koreksi absensi hanya untuk sesi yang sudah selesai.",
                ));
            }
        }
        StatusJadwal::Selesai => {}
    }
    let belongs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM students WHERE id = ?1 AND kelas = ?2",
            params![student_id, info.kelas],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    if belongs == 0 {
        return Err(ApiError::bad_request(
            "Siswa tidak terdaftar di kelas sesi ini.",
        ));
    }
    let tanggal_iso = clock::wib(now).iso_date;
    let old: Option<(String, String)> = conn
        .query_row(
            "SELECT status, catatan FROM absensi_sesi
             WHERE jadwal_id = ?1 AND tanggal_iso = ?2 AND student_id = ?3",
            params![info.id, tanggal_iso, student_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    let (old_status, old_catatan) =
        old.unwrap_or_else(|| ("BelumDicek".to_string(), String::new()));
    let aktor = actor.nama_lengkap();
    conn.execute(
        "INSERT INTO sesi_kelas (jadwal_id, tanggal_iso, mode, diisi_oleh, diisi_pada_unix)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(jadwal_id, tanggal_iso) DO UPDATE SET
            diisi_oleh = excluded.diisi_oleh,
            diisi_pada_unix = excluded.diisi_pada_unix",
        params![info.id, tanggal_iso, jadwal_mode.as_str(), aktor, now],
    )
    .map_err(db_err)?;
    conn.execute(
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
            student_id,
            status.as_str(),
            old_catatan,
            aktor,
            now
        ],
    )
    .map_err(db_err)?;
    catat(
        conn,
        actor,
        aksi_audit,
        student_id,
        now,
        ctx,
        &format!(
            "{} {}: {} → {}. Alasan: {}",
            info.mapel,
            info.kelas,
            old_status,
            status.as_str(),
            alasan
        ),
        false,
    )?;
    agent::tick_agent(conn, now).map_err(db_err)?;
    let sesi = store::load_sesi(conn, &info, now).map_err(db_err)?;
    Ok((info, sesi))
}

pub fn tool_usul_koreksi_absensi(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let jadwal_id = arg_str(args, "jadwal_id")?;
    let sid = arg_str(args, "student_id")?;
    let status_raw = arg_str(args, "status")?;
    let alasan = arg_str(args, "alasan")?;
    let status = match StatusAbsensi::parse(&status_raw) {
        Some(s) if !matches!(s, StatusAbsensi::BelumDicek) => s,
        _ => {
            return Err(ApiError::bad_request(
                "Status koreksi harus Hadir, Izin, Sakit, atau Alpa.",
            ))
        }
    };
    let (info, _sesi) = koreksi_absensi_inti(
        conn,
        actor,
        &jadwal_id,
        &sid,
        status,
        &alasan,
        now,
        ctx,
        "Orbit agen: usul_koreksi_absensi",
        false,
    )?;
    Ok(json!({
        "jadwal_id": info.id,
        "mapel": info.mapel,
        "kelas": info.kelas,
        "student_id": sid,
        "status": status.as_str(),
        "tanggal": clock::wib(now).iso_date,
    }))
}

/// Inti penambahan catatan konseling: hanya BK, dipakai handler HTTP
/// `/api/bk/konseling` dan tool agen `usul_catatan_konseling`.
#[allow(clippy::too_many_arguments)]
pub fn tambah_konseling_inti(
    conn: &Connection,
    actor: &Actor,
    student_id: &str,
    topik: &str,
    isi: &str,
    now: i64,
    ctx: Option<&ExecCtx>,
    aksi_audit: &str,
) -> ApiResult<Konseling> {
    if !actor.is_bk() {
        return Err(ApiError::forbidden(
            "Catatan konseling hanya dapat ditambah oleh guru BK.",
        ));
    }
    let topik = topik.trim().to_string();
    let isi = isi.trim().to_string();
    if topik.is_empty() {
        return Err(ApiError::bad_request("Topik konseling wajib diisi."));
    }
    if isi.is_empty() {
        return Err(ApiError::bad_request("Isi konseling wajib diisi."));
    }
    if topik.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "Topik konseling maksimal 200 karakter.",
        ));
    }
    if isi.chars().count() > 2000 {
        return Err(ApiError::bad_request(
            "Isi konseling maksimal 2000 karakter.",
        ));
    }
    let Some((student_id, _nama, _kelas)) =
        store::load_student_basic(conn, student_id.trim()).map_err(db_err)?
    else {
        return Err(ApiError::not_found("Siswa tidak ditemukan."));
    };
    let id = store::next_id(conn, "c", "konseling").map_err(db_err)?;
    let konselor = actor.nama_lengkap();
    conn.execute(
        "INSERT INTO konseling (id, student_id, tanggal_unix, topik, isi, konselor)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, student_id, now, topik, isi, konselor],
    )
    .map_err(db_err)?;
    catat(
        conn,
        actor,
        aksi_audit,
        &student_id,
        now,
        ctx,
        &format!("Catatan konseling baru: {topik}"),
        true,
    )?;
    Ok(Konseling {
        id,
        student_id,
        tanggal: clock::wib(now).tanggal_jam,
        isi,
        topik,
        konselor,
    })
}

pub fn tool_usul_catatan_konseling(
    conn: &Connection,
    actor: &Actor,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    let sid = arg_str(args, "student_id")?;
    let topik = arg_str(args, "topik")?;
    let isi = arg_str(args, "isi")?;
    let konseling = tambah_konseling_inti(
        conn,
        actor,
        &sid,
        &topik,
        &isi,
        now,
        ctx,
        "Orbit agen: usul_catatan_konseling",
    )?;
    // Hasil untuk model tidak memuat isi catatan.
    Ok(json!({
        "konseling_id": konseling.id,
        "student_id": konseling.student_id,
        "topik": konseling.topik,
    }))
}

pub fn tool_buat_permintaan_koreksi(
    _conn: &Connection,
    _actor: &Actor,
    _args: &Value,
    _now: i64,
    _ctx: Option<&ExecCtx>,
) -> ApiResult<Value> {
    Err(ApiError::bad_request("Tool belum tersedia."))
}
