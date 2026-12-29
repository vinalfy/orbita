//! Mesin Orbit Agent berbasis tool-calling.
//!
//! Alur: perintah guru -> planner (model + registry tool) -> daftar langkah
//! tersimpan -> langkah Baca dieksekusi otomatis, langkah Tulis menunggu
//! persetujuan pemilik run. Semua otorisasi dan validasi bisnis dijalankan
//! service layer terhadap `student_id` asli; alias `S1..` hanya untuk model.

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

use crate::agent;
use crate::ai::{self, AliasMap, ToolCall, VikeyCallError};
use crate::auth::Session;
use crate::clock;
use crate::limit::{MAX_RENCANA_LANGKAH, MAX_TOOL_ITERASI};
use crate::model::Role;
use crate::service::{self, Actor, ExecCtx};
use crate::{db_err, store, ApiError, ApiResult, AppState};

const PESAN_AI_GENERIK: &str = "Layanan AI sedang bermasalah. Coba lagi nanti.";
const PESAN_503: &str = "Fitur Orbit Agent belum dikonfigurasi di server. Isi VIKEY_API_KEY dan VIKEY_MODEL lalu jalankan ulang server.";
const FALLBACK_INSTRUCTION: &str = "Jawab HANYA dengan JSON valid berbentuk {\"langkah\":[{\"tool\":\"nama_tool\",\"argumen\":{...}}]}. Maksimal 8 langkah. Gunakan alias siswa S1, S2, ... pada argumen student_id. Jangan menambahkan teks lain.";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JenisTool {
    Baca,
    Tulis,
}

impl JenisTool {
    pub fn as_str(self) -> &'static str {
        match self {
            JenisTool::Baca => "Baca",
            JenisTool::Tulis => "Tulis",
        }
    }
}

/// Satu-satunya sumber kebenaran untuk daftar tool, peran, dan validasi skema.
pub struct ToolSpec {
    pub nama: &'static str,
    pub jenis: JenisTool,
    pub butuh_persetujuan: bool,
    pub aktif: bool,
    pub peran_diizinkan: &'static [Role],
    pub deskripsi: &'static str,
    pub skema: fn() -> Value,
    pub validasi: fn(&Value) -> Result<(), String>,
}

// ---------------------------------------------------------------------------
// Validasi skema argumen
// ---------------------------------------------------------------------------

fn objek(args: &Value) -> Result<&Map<String, Value>, String> {
    args.as_object()
        .ok_or_else(|| "Argumen harus berupa objek JSON.".to_string())
}

fn cek_field(obj: &Map<String, Value>, dikenal: &[&str]) -> Result<(), String> {
    for key in obj.keys() {
        if !dikenal.contains(&key.as_str()) {
            return Err(format!("Argumen tidak dikenal: {key}."));
        }
    }
    Ok(())
}

fn wajib_teks(obj: &Map<String, Value>, key: &str) -> Result<(), String> {
    match obj.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(()),
        Some(Value::String(_)) => Err(format!("Argumen {key} wajib diisi.")),
        Some(_) => Err(format!("Argumen {key} harus berupa teks.")),
        None => Err(format!("Argumen {key} wajib diisi.")),
    }
}

fn opsional_teks(obj: &Map<String, Value>, key: &str) -> Result<(), String> {
    match obj.get(key) {
        None | Some(Value::Null) | Some(Value::String(_)) => Ok(()),
        Some(_) => Err(format!("Argumen {key} harus berupa teks.")),
    }
}

fn opsional_angka(obj: &Map<String, Value>, key: &str) -> Result<(), String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(()),
        Some(Value::Number(n)) if n.as_f64().is_some() => Ok(()),
        Some(_) => Err(format!("Argumen {key} harus berupa angka.")),
    }
}

fn skema(kebutuhan: Value, properti: Value) -> Value {
    json!({
        "type": "object",
        "properties": properti,
        "required": kebutuhan,
        "additionalProperties": false
    })
}

fn skema_student_saja() -> Value {
    skema(json!(["student_id"]), json!({
        "student_id": { "type": "string", "description": "Alias siswa, misalnya S1" }
    }))
}

fn skema_student_opsional() -> Value {
    skema(json!([]), json!({
        "student_id": { "type": "string", "description": "Opsional, alias siswa misalnya S1" }
    }))
}

fn skema_cari_siswa() -> Value {
    skema(json!(["kata_kunci"]), json!({
        "kata_kunci": { "type": "string", "description": "Nama alias, id, atau kelas" }
    }))
}

fn skema_nilai_siswa() -> Value {
    skema(json!(["student_id"]), json!({
        "student_id": { "type": "string" },
        "mapel": { "type": "string", "description": "Opsional, nama mata pelajaran" }
    }))
}

fn skema_buat_rencana() -> Value {
    skema(json!(["student_id", "judul", "deskripsi"]), json!({
        "student_id": { "type": "string" },
        "judul": { "type": "string" },
        "deskripsi": { "type": "string" }
    }))
}

fn skema_kirim_rujukan() -> Value {
    skema(json!(["student_id", "alasan"]), json!({
        "student_id": { "type": "string" },
        "alasan": { "type": "string" },
        "catatan": { "type": "string" }
    }))
}

fn skema_koreksi_nilai() -> Value {
    skema(json!(["student_id", "mapel", "alasan"]), json!({
        "student_id": { "type": "string" },
        "mapel": { "type": "string" },
        "tugas": { "type": "number" },
        "uts": { "type": "number" },
        "uas": { "type": "number" },
        "alasan": { "type": "string" }
    }))
}

fn skema_koreksi_absensi() -> Value {
    skema(json!(["jadwal_id", "student_id", "status", "alasan"]), json!({
        "jadwal_id": { "type": "string" },
        "student_id": { "type": "string" },
        "status": { "type": "string", "enum": ["Hadir", "Izin", "Sakit", "Alpa"] },
        "alasan": { "type": "string" }
    }))
}

fn skema_catatan_konseling() -> Value {
    skema(json!(["student_id", "topik", "isi"]), json!({
        "student_id": { "type": "string" },
        "topik": { "type": "string" },
        "isi": { "type": "string" }
    }))
}

fn validasi_student_saja(args: &Value) -> Result<(), String> {
    let o = objek(args)?;
    cek_field(o, &["student_id"])?;
    wajib_teks(o, "student_id")
}

fn validasi_student_opsional(args: &Value) -> Result<(), String> {
    let o = objek(args)?;
    cek_field(o, &["student_id"])?;
    opsional_teks(o, "student_id")
}

fn validasi_cari_siswa(args: &Value) -> Result<(), String> {
    let o = objek(args)?;
    cek_field(o, &["kata_kunci"])?;
    wajib_teks(o, "kata_kunci")
}

fn validasi_nilai_siswa(args: &Value) -> Result<(), String> {
    let o = objek(args)?;
    cek_field(o, &["student_id", "mapel"])?;
    wajib_teks(o, "student_id")?;
    opsional_teks(o, "mapel")
}

fn validasi_buat_rencana(args: &Value) -> Result<(), String> {
    let o = objek(args)?;
    cek_field(o, &["student_id", "judul", "deskripsi"])?;
    wajib_teks(o, "student_id")?;
    wajib_teks(o, "judul")?;
    wajib_teks(o, "deskripsi")
}

fn validasi_kirim_rujukan(args: &Value) -> Result<(), String> {
    let o = objek(args)?;
    cek_field(o, &["student_id", "alasan", "catatan"])?;
    wajib_teks(o, "student_id")?;
    wajib_teks(o, "alasan")?;
    opsional_teks(o, "catatan")
}

fn validasi_koreksi_nilai(args: &Value) -> Result<(), String> {
    let o = objek(args)?;
    cek_field(o, &["student_id", "mapel", "tugas", "uts", "uas", "alasan"])?;
    wajib_teks(o, "student_id")?;
    wajib_teks(o, "mapel")?;
    wajib_teks(o, "alasan")?;
    opsional_angka(o, "tugas")?;
    opsional_angka(o, "uts")?;
    opsional_angka(o, "uas")?;
    let ada = ["tugas", "uts", "uas"]
        .iter()
        .any(|k| matches!(o.get(*k), Some(Value::Number(_))));
    if !ada {
        return Err("Isi minimal satu dari tugas, uts, atau uas.".to_string());
    }
    Ok(())
}

fn validasi_koreksi_absensi(args: &Value) -> Result<(), String> {
    let o = objek(args)?;
    cek_field(o, &["jadwal_id", "student_id", "status", "alasan"])?;
    wajib_teks(o, "jadwal_id")?;
    wajib_teks(o, "student_id")?;
    wajib_teks(o, "status")?;
    wajib_teks(o, "alasan")
}

fn validasi_catatan_konseling(args: &Value) -> Result<(), String> {
    let o = objek(args)?;
    cek_field(o, &["student_id", "topik", "isi"])?;
    wajib_teks(o, "student_id")?;
    wajib_teks(o, "topik")?;
    wajib_teks(o, "isi")
}

fn validasi_nonaktif(args: &Value) -> Result<(), String> {
    objek(args)?;
    Err("Tool belum tersedia.".to_string())
}

// ---------------------------------------------------------------------------
// Registry tool
// ---------------------------------------------------------------------------

const SEMUA_PERAN: &[Role] = &[Role::GuruMapel, Role::WaliKelas, Role::Bk];
const GURU_PENGAMPU: &[Role] = &[Role::GuruMapel, Role::WaliKelas];
const GURU_MAPEL: &[Role] = &[Role::GuruMapel];
const GURU_ATAU_BK: &[Role] = &[Role::GuruMapel, Role::Bk];
const HANYA_BK: &[Role] = &[Role::Bk];

pub static TOOLS: &[ToolSpec] = &[
    ToolSpec {
        nama: "cari_siswa",
        jenis: JenisTool::Baca,
        butuh_persetujuan: false,
        aktif: true,
        peran_diizinkan: SEMUA_PERAN,
        deskripsi: "Cari siswa dalam cakupan peran berdasarkan alias, id, atau kelas.",
        skema: skema_cari_siswa,
        validasi: validasi_cari_siswa,
    },
    ToolSpec {
        nama: "ringkasan_siswa",
        jenis: JenisTool::Baca,
        butuh_persetujuan: false,
        aktif: true,
        peran_diizinkan: SEMUA_PERAN,
        deskripsi: "Ringkasan profil, kehadiran, nilai, status Orbit, dan rencana siswa.",
        skema: skema_student_saja,
        validasi: validasi_student_saja,
    },
    ToolSpec {
        nama: "rekap_absensi",
        jenis: JenisTool::Baca,
        butuh_persetujuan: false,
        aktif: true,
        peran_diizinkan: SEMUA_PERAN,
        deskripsi: "Rekap kehadiran siswa.",
        skema: skema_student_saja,
        validasi: validasi_student_saja,
    },
    ToolSpec {
        nama: "nilai_siswa",
        jenis: JenisTool::Baca,
        butuh_persetujuan: false,
        aktif: true,
        peran_diizinkan: SEMUA_PERAN,
        deskripsi: "Nilai siswa yang boleh diakses, opsional difilter mata pelajaran.",
        skema: skema_nilai_siswa,
        validasi: validasi_nilai_siswa,
    },
    ToolSpec {
        nama: "status_orbit",
        jenis: JenisTool::Baca,
        butuh_persetujuan: false,
        aktif: true,
        peran_diizinkan: SEMUA_PERAN,
        deskripsi: "Status Orbit siswa beserta alasan, Alpa 14 hari, dan penurunan nilai.",
        skema: skema_student_saja,
        validasi: validasi_student_saja,
    },
    ToolSpec {
        nama: "daftar_rencana",
        jenis: JenisTool::Baca,
        butuh_persetujuan: false,
        aktif: true,
        peran_diizinkan: SEMUA_PERAN,
        deskripsi: "Daftar rencana pendampingan dalam cakupan, opsional untuk satu siswa.",
        skema: skema_student_opsional,
        validasi: validasi_student_opsional,
    },
    ToolSpec {
        nama: "daftar_rujukan",
        jenis: JenisTool::Baca,
        butuh_persetujuan: false,
        aktif: true,
        peran_diizinkan: SEMUA_PERAN,
        deskripsi: "Daftar rujukan BK dalam cakupan, opsional untuk satu siswa.",
        skema: skema_student_opsional,
        validasi: validasi_student_opsional,
    },
    ToolSpec {
        nama: "buat_rencana_pendampingan",
        jenis: JenisTool::Tulis,
        butuh_persetujuan: true,
        aktif: true,
        peran_diizinkan: SEMUA_PERAN,
        deskripsi: "Membuat rencana pendampingan baru untuk siswa. Menunggu persetujuan.",
        skema: skema_buat_rencana,
        validasi: validasi_buat_rencana,
    },
    ToolSpec {
        nama: "kirim_rujukan_bk",
        jenis: JenisTool::Tulis,
        butuh_persetujuan: true,
        aktif: true,
        peran_diizinkan: GURU_PENGAMPU,
        deskripsi: "Mengirim rujukan ke BK untuk siswa yang diajar atau diwalikan. Menunggu persetujuan.",
        skema: skema_kirim_rujukan,
        validasi: validasi_kirim_rujukan,
    },
    ToolSpec {
        nama: "usul_koreksi_nilai",
        jenis: JenisTool::Tulis,
        butuh_persetujuan: true,
        aktif: true,
        peran_diizinkan: GURU_MAPEL,
        deskripsi: "Mengusulkan koreksi nilai mapel yang diajar pada siswa. Menunggu persetujuan.",
        skema: skema_koreksi_nilai,
        validasi: validasi_koreksi_nilai,
    },
    ToolSpec {
        nama: "usul_koreksi_absensi",
        jenis: JenisTool::Tulis,
        butuh_persetujuan: true,
        aktif: true,
        peran_diizinkan: GURU_ATAU_BK,
        deskripsi: "Mengusulkan koreksi absensi pada sesi milik guru yang sudah berlangsung. Menunggu persetujuan.",
        skema: skema_koreksi_absensi,
        validasi: validasi_koreksi_absensi,
    },
    ToolSpec {
        nama: "usul_catatan_konseling",
        jenis: JenisTool::Tulis,
        butuh_persetujuan: true,
        aktif: true,
        peran_diizinkan: HANYA_BK,
        deskripsi: "Menambah usulan catatan konseling baru. Hanya guru BK dan menunggu persetujuan.",
        skema: skema_catatan_konseling,
        validasi: validasi_catatan_konseling,
    },
    ToolSpec {
        nama: "buat_permintaan_koreksi",
        jenis: JenisTool::Tulis,
        butuh_persetujuan: true,
        aktif: false,
        peran_diizinkan: SEMUA_PERAN,
        deskripsi: "Belum tersedia pada tahap ini.",
        skema: skema_student_opsional,
        validasi: validasi_nonaktif,
    },
];

pub fn cari_spec(nama: &str) -> Option<&'static ToolSpec> {
    TOOLS.iter().find(|t| t.nama == nama)
}

fn peran_diizinkan(actor: &Actor, spec: &ToolSpec) -> bool {
    spec.peran_diizinkan.iter().any(|r| actor.has(*r))
}

/// Definisi tool untuk parameter `tools` Vikey (format OpenAI-compatible).
fn tools_json() -> Value {
    Value::Array(
        TOOLS
            .iter()
            .filter(|t| t.aktif)
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t.nama,
                        "description": t.deskripsi,
                        "parameters": (t.skema)()
                    }
                })
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// Konfigurasi AI & error aman
// ---------------------------------------------------------------------------

pub fn ai_config(state: &AppState) -> ApiResult<(String, String)> {
    let api_key = state
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string);
    let model = state.model.trim().to_string();
    match (api_key, model.is_empty()) {
        (Some(key), false) => Ok((key, model)),
        _ => Err(ApiError::service_unavailable(PESAN_503)),
    }
}

fn map_ai_error(_e: VikeyCallError) -> ApiError {
    ApiError::bad_gateway(PESAN_AI_GENERIK)
}

fn error_aman(e: ApiError) -> ApiError {
    if e.status.is_server_error()
        && e.status != axum::http::StatusCode::BAD_GATEWAY
        && e.status != axum::http::StatusCode::SERVICE_UNAVAILABLE
    {
        ApiError::internal("Operasi gagal diproses.")
    } else {
        e
    }
}

// ---------------------------------------------------------------------------
// Utilitas database agen
// ---------------------------------------------------------------------------

fn buat_run(
    conn: &Connection,
    actor: &Actor,
    perintah: &str,
    now: i64,
) -> ApiResult<String> {
    let id = store::next_id(conn, "run", "agent_run").map_err(db_err)?;
    conn.execute(
        "INSERT INTO agent_run (id, perintah, user_id, status, ringkasan, dibuat_pada_unix, selesai_pada_unix)
         VALUES (?1, ?2, ?3, 'Berjalan', '', ?4, NULL)",
        params![id, perintah, actor.user_id, now],
    )
    .map_err(db_err)?;
    Ok(id)
}

fn insert_langkah(
    conn: &Connection,
    run_id: &str,
    urutan: i64,
    spec: &ToolSpec,
    args: &Value,
    status: &str,
    now: i64,
) -> ApiResult<String> {
    let id = store::next_id(conn, "stp", "agent_langkah").map_err(db_err)?;
    let argumen = serde_json::to_string(args).unwrap_or_else(|_| "{}".to_string());
    conn.execute(
        "INSERT INTO agent_langkah (id, run_id, urutan, nama_tool, argumen_json, jenis, status,
                                    hasil_json, butuh_persetujuan, dibuat_pada_unix, diperbarui_pada_unix)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8, ?9, ?9)",
        params![
            id,
            run_id,
            urutan,
            spec.nama,
            argumen,
            spec.jenis.as_str(),
            status,
            spec.butuh_persetujuan as i32,
            now
        ],
    )
    .map_err(db_err)?;
    Ok(id)
}

fn simpan_hasil_langkah(
    conn: &Connection,
    step_id: &str,
    status: &str,
    hasil: Option<&Value>,
    now: i64,
) -> ApiResult<()> {
    let hasil_json = hasil.map(|v| v.to_string());
    conn.execute(
        "UPDATE agent_langkah SET status = ?1, hasil_json = ?2, diperbarui_pada_unix = ?3
         WHERE id = ?4",
        params![status, hasil_json, now, step_id],
    )
    .map_err(db_err)?;
    Ok(())
}

fn set_status_run(
    conn: &Connection,
    run_id: &str,
    status: &str,
    ringkasan: &str,
    now: i64,
    selesai: bool,
) -> ApiResult<()> {
    if selesai {
        conn.execute(
            "UPDATE agent_run SET status = ?1, ringkasan = ?2, selesai_pada_unix = ?3 WHERE id = ?4",
            params![status, ringkasan, now, run_id],
        )
        .map_err(db_err)?;
    } else {
        conn.execute(
            "UPDATE agent_run SET status = ?1, ringkasan = ?2 WHERE id = ?3",
            params![status, ringkasan, run_id],
        )
        .map_err(db_err)?;
    }
    Ok(())
}

fn muat_run(conn: &Connection, run_id: &str) -> ApiResult<Value> {
    let run: Option<(String, String, String)> = conn
        .query_row(
            "SELECT id, status, ringkasan FROM agent_run WHERE id = ?1",
            params![run_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    let Some((id, status, ringkasan)) = run else {
        return Err(ApiError::not_found("Proses agen tidak ditemukan."));
    };

    let mut langkah = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, urutan, nama_tool, argumen_json, jenis, butuh_persetujuan, status, hasil_json
                 FROM agent_langkah WHERE run_id = ?1 ORDER BY urutan",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![run_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, Option<String>>(7)?,
                ))
            })
            .map_err(db_err)?;
        for row in rows {
            let (sid, urutan, nama_tool, arg_json, jenis, butuh, st, hasil_json) =
                row.map_err(db_err)?;
            let argumen: Value =
                serde_json::from_str(&arg_json).unwrap_or_else(|_| json!({}));
            let hasil: Value = hasil_json
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or(Value::Null);
            langkah.push(json!({
                "id": sid,
                "urutan": urutan,
                "nama_tool": nama_tool,
                "argumen": argumen,
                "jenis": jenis,
                "butuh_persetujuan": butuh != 0,
                "status": st,
                "hasil": hasil
            }));
        }
    }

    let mut persetujuan = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, langkah_id, keputusan, alasan, argumen_json, oleh_user_id, waktu_unix
                 FROM agent_persetujuan WHERE run_id = ?1 ORDER BY waktu_unix, id",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![run_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            })
            .map_err(db_err)?;
        for row in rows {
            let (pid, langkah_id, keputusan, alasan, arg_json, oleh, waktu) =
                row.map_err(db_err)?;
            let argumen: Value = arg_json
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or(Value::Null);
            persetujuan.push(json!({
                "id": pid,
                "langkah_id": langkah_id,
                "keputusan": keputusan,
                "alasan": alasan.unwrap_or_default(),
                "argumen": argumen,
                "oleh_user_id": oleh,
                "waktu": clock::wib(waktu).tanggal_jam
            }));
        }
    }

    Ok(json!({
        "run_id": id,
        "status": status,
        "ringkasan": ringkasan,
        "langkah": langkah,
        "persetujuan": persetujuan
    }))
}

fn ambil_run_actor(
    conn: &Connection,
    actor: &Actor,
    run_id: &str,
) -> ApiResult<(String, String, String)> {
    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT user_id, status, ringkasan FROM agent_run WHERE id = ?1",
            params![run_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    let Some((user_id, status, ringkasan)) = row else {
        return Err(ApiError::not_found("Proses agen tidak ditemukan."));
    };
    if user_id != actor.user_id {
        return Err(ApiError::forbidden("Anda bukan pemilik proses agen ini."));
    }
    Ok((status, ringkasan, user_id))
}

struct LangkahRow {
    urutan: i64,
    nama_tool: String,
    argumen_json: String,
    #[allow(dead_code)]
    jenis: String,
    status: String,
}

fn ambil_langkah(
    conn: &Connection,
    run_id: &str,
    step_id: &str,
) -> ApiResult<LangkahRow> {
    let row: Option<(i64, String, String, String, String)> = conn
        .query_row(
            "SELECT urutan, nama_tool, argumen_json, jenis, status
             FROM agent_langkah WHERE id = ?1 AND run_id = ?2",
            params![step_id, run_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                ))
            },
        )
        .optional()
        .map_err(db_err)?;
    let Some((urutan, nama_tool, argumen_json, jenis, status)) = row else {
        return Err(ApiError::not_found("Langkah agen tidak ditemukan."));
    };
    Ok(LangkahRow {
        urutan,
        nama_tool,
        argumen_json,
        jenis,
        status,
    })
}

fn parse_args(json_text: &str) -> Value {
    serde_json::from_str(json_text).unwrap_or_else(|_| json!({}))
}

fn target_audit(args: &Value) -> String {
    args.get("student_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

// ---------------------------------------------------------------------------
// Konteks prompt (tanpa nama siswa & tanpa konseling)
// ---------------------------------------------------------------------------

fn bangun_konteks(
    conn: &Connection,
    actor: &Actor,
    alias: &AliasMap,
    now: i64,
) -> ApiResult<String> {
    let visible = store::load_students_visible(conn, &actor.as_session(), now)?;
    let mut out = String::from("Daftar siswa yang dapat diakses (gunakan alias pada student_id):\n");
    if visible.is_empty() {
        out.push_str("- (tidak ada)\n");
    }
    for s in &visible {
        let a = alias.alias_for_id(&s.id).unwrap_or("?");
        let sig = agent::compute_student_status(conn, &s.id, now).map_err(db_err)?;
        out.push_str(&format!(
            "- {a}: kelas {}, absen {}, status Orbit {}, Alpa 14 hari {}\n",
            s.kelas,
            s.nomor_absen,
            sig.status.as_str(),
            sig.alpa_14
        ));
    }
    let mapel = store::own_mapel(conn, &actor.as_session()).map_err(db_err)?;
    if !mapel.is_empty() {
        out.push_str(&format!("\nMata pelajaran yang Anda ajar: {}\n", mapel.join(", ")));
    }
    let jadwal = agent::ambil_jadwal(conn, &actor.guru_id, now).map_err(db_err)?;
    if !jadwal.is_empty() {
        out.push_str("\nJadwal milik Anda:\n");
        for j in &jadwal {
            out.push_str(&format!(
                "- jadwal_id {}: {} kelas {} mode {}\n",
                j.id,
                j.mapel,
                j.kelas,
                j.mode.as_str()
            ));
        }
    }
    Ok(out)
}

fn system_prompt_agen(konteks: &str) -> String {
    format!(
        "Anda adalah Orbit Agent untuk guru di aplikasi Orbita. Susun rencana langkah memakai tool yang tersedia.\n\
Aturan:\n\
- Nama siswa selalu memakai alias S1, S2, ...; jangan pernah menulis nama asli siswa.\n\
- Rencana maksimal 8 langkah. Gunakan tool baca dulu bila perlu data pendukung.\n\
- Langkah tulis tidak dijalankan sebelum disetujui guru; jangan mengklaim sudah selesai.\n\
- Data konseling tidak tersedia dan tidak boleh dikarang.\n\
- Semua data bersifat fiktif. Jawab dalam Bahasa Indonesia.\n\n{konteks}"
    )
}

// ---------------------------------------------------------------------------
// Eksekusi tool
// ---------------------------------------------------------------------------

fn eksekusi_tool(
    conn: &Connection,
    actor: &Actor,
    spec: &ToolSpec,
    args: &Value,
    now: i64,
    ctx: Option<&ExecCtx<'_>>,
) -> ApiResult<Value> {
    match spec.nama {
        "cari_siswa" => service::tool_cari_siswa(conn, actor, args, now, ctx),
        "ringkasan_siswa" => service::tool_ringkasan_siswa(conn, actor, args, now, ctx),
        "rekap_absensi" => service::tool_rekap_absensi(conn, actor, args, now, ctx),
        "nilai_siswa" => service::tool_nilai_siswa(conn, actor, args, now, ctx),
        "status_orbit" => service::tool_status_orbit(conn, actor, args, now, ctx),
        "daftar_rencana" => service::tool_daftar_rencana(conn, actor, args, now, ctx),
        "daftar_rujukan" => service::tool_daftar_rujukan(conn, actor, args, now, ctx),
        "buat_rencana_pendampingan" => {
            service::tool_buat_rencana_pendampingan(conn, actor, args, now, ctx)
        }
        "kirim_rujukan_bk" => service::tool_kirim_rujukan_bk(conn, actor, args, now, ctx),
        "usul_koreksi_nilai" => service::tool_usul_koreksi_nilai(conn, actor, args, now, ctx),
        "usul_koreksi_absensi" => {
            service::tool_usul_koreksi_absensi(conn, actor, args, now, ctx)
        }
        "usul_catatan_konseling" => {
            service::tool_usul_catatan_konseling(conn, actor, args, now, ctx)
        }
        "buat_permintaan_koreksi" => {
            service::tool_buat_permintaan_koreksi(conn, actor, args, now, ctx)
        }
        _ => Err(ApiError::bad_request("Tool tidak dikenal.")),
    }
}

// ---------------------------------------------------------------------------
// Planner
// ---------------------------------------------------------------------------

enum HasilBatch {
    Lanjut,
    Menunggu,
    Gagal,
}

struct Planner<'a> {
    run_id: &'a str,
    actor: &'a Actor,
    alias: &'a AliasMap,
    now: i64,
    urutan: i64,
}

impl<'a> Planner<'a> {
    fn tool_mulai_401(&self) -> ApiError {
        ApiError::bad_request("Tool belum tersedia.")
    }

    /// Proses satu batch panggilan tool dari model. Mengembalikan hasil batch
    /// plus pesan tambahan untuk percakapan model (bila lanjut).
    fn proses_batch(
        &mut self,
        conn: &Connection,
        calls: &[ToolCall],
        konten_asisten: Option<&str>,
        iterasi: usize,
    ) -> ApiResult<(HasilBatch, Vec<Value>)> {
        if self.urutan as usize + calls.len() > MAX_RENCANA_LANGKAH {
            return Err(ApiError::bad_request("Perintah terlalu kompleks."));
        }
        let mut menunggu = false;
        let mut tool_msgs = Vec::new();
        let mut id_panggilan = Vec::new();

        for (idx, tc) in calls.iter().enumerate() {
            let urutan = self.urutan + 1;
            let Some(spec) = cari_spec(&tc.name) else {
                set_status_run(
                    conn,
                    self.run_id,
                    "Gagal",
                    "Rencana agen memuat tool yang tidak dikenal.",
                    self.now,
                    true,
                )?;
                return Ok((HasilBatch::Gagal, Vec::new()));
            };
            if !spec.aktif {
                return Err(self.tool_mulai_401());
            }
            let raw: Value = if tc.arguments.trim().is_empty() {
                json!({})
            } else {
                match serde_json::from_str(&tc.arguments) {
                    Ok(v) => v,
                    Err(_) => {
                        set_status_run(
                            conn,
                            self.run_id,
                            "Gagal",
                            "Argumen rencana agen tidak valid.",
                            self.now,
                            true,
                        )?;
                        return Ok((HasilBatch::Gagal, Vec::new()));
                    }
                }
            };
            if !raw.is_object() {
                set_status_run(
                    conn,
                    self.run_id,
                    "Gagal",
                    "Argumen rencana agen harus berupa objek.",
                    self.now,
                    true,
                )?;
                return Ok((HasilBatch::Gagal, Vec::new()));
            }
            let args = self.alias.resolve_args(&raw);
            if let Err(msg) = (spec.validasi)(&args) {
                set_status_run(
                    conn,
                    self.run_id,
                    "Gagal",
                    &format!("Argumen tool {} tidak valid: {msg}", spec.nama),
                    self.now,
                    true,
                )?;
                return Ok((HasilBatch::Gagal, Vec::new()));
            }
            if !peran_diizinkan(self.actor, spec) {
                return Err(ApiError::forbidden(
                    "Peran Anda tidak diizinkan memakai tool ini.",
                ));
            }

            let call_id = if tc.id.trim().is_empty() {
                format!("call_{}_{}", iterasi, idx)
            } else {
                tc.id.clone()
            };
            id_panggilan.push(call_id.clone());

            if !menunggu && spec.jenis == JenisTool::Baca {
                let step_id = insert_langkah(
                    conn,
                    self.run_id,
                    urutan,
                    spec,
                    &args,
                    "Menunggu",
                    self.now,
                )?;
                self.urutan = urutan;
                let ctx = ExecCtx {
                    run_id: self.run_id,
                    langkah_id: &step_id,
                };
                match eksekusi_tool(conn, self.actor, spec, &args, self.now, Some(&ctx)) {
                    Ok(hasil) => {
                        simpan_hasil_langkah(conn, &step_id, "Selesai", Some(&hasil), self.now)?;
                        let aman = self.alias.to_alias_value(&hasil);
                        tool_msgs.push(json!({
                            "role": "tool",
                            "tool_call_id": call_id,
                            "name": spec.nama,
                            "content": aman.to_string()
                        }));
                    }
                    Err(e) => {
                        simpan_hasil_langkah(conn, &step_id, "Gagal", None, self.now)?;
                        set_status_run(
                            conn,
                            self.run_id,
                            "Gagal",
                            "Langkah baca gagal dijalankan.",
                            self.now,
                            true,
                        )?;
                        return Err(e);
                    }
                }
            } else {
                let status = if !menunggu && spec.butuh_persetujuan {
                    menunggu = true;
                    "MenungguPersetujuan"
                } else {
                    menunggu = true;
                    "Menunggu"
                };
                insert_langkah(conn, self.run_id, urutan, spec, &args, status, self.now)?;
                self.urutan = urutan;
            }
        }

        if menunggu {
            let ringkasan = konten_asisten
                .map(|s| self.alias.restore_text(s))
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Menunggu persetujuan guru.".to_string());
            set_status_run(
                conn,
                self.run_id,
                "MenungguPersetujuan",
                &ringkasan,
                self.now,
                false,
            )?;
            return Ok((HasilBatch::Menunggu, Vec::new()));
        }

        // Semua panggilan adalah baca: kirim hasil ber-alias kembali ke model.
        let tool_calls_json: Vec<Value> = calls
            .iter()
            .zip(id_panggilan.iter())
            .map(|(tc, id)| {
                json!({
                    "id": id,
                    "type": "function",
                    "function": { "name": tc.name, "arguments": tc.arguments }
                })
            })
            .collect();
        let mut tambahan = vec![json!({
            "role": "assistant",
            "content": konten_asisten.unwrap_or(""),
            "tool_calls": tool_calls_json
        })];
        tambahan.extend(tool_msgs);
        Ok((HasilBatch::Lanjut, tambahan))
    }

    fn proses_rencana_json(
        &mut self,
        conn: &Connection,
        rencana: &[(String, Value)],
    ) -> ApiResult<HasilBatch> {
        if rencana.len() > MAX_RENCANA_LANGKAH {
            return Err(ApiError::bad_request("Perintah terlalu kompleks."));
        }
        if rencana.is_empty() {
            set_status_run(
                conn,
                self.run_id,
                "Gagal",
                "Model tidak menghasilkan langkah.",
                self.now,
                true,
            )?;
            return Ok(HasilBatch::Gagal);
        }
        let mut menunggu = false;
        for (tool, args_raw) in rencana {
            let urutan = self.urutan + 1;
            let Some(spec) = cari_spec(tool) else {
                set_status_run(
                    conn,
                    self.run_id,
                    "Gagal",
                    "Rencana agen memuat tool yang tidak dikenal.",
                    self.now,
                    true,
                )?;
                return Ok(HasilBatch::Gagal);
            };
            if !spec.aktif {
                return Err(self.tool_mulai_401());
            }
            let args = self.alias.resolve_args(args_raw);
            if let Err(msg) = (spec.validasi)(&args) {
                set_status_run(
                    conn,
                    self.run_id,
                    "Gagal",
                    &format!("Argumen tool {} tidak valid: {msg}", spec.nama),
                    self.now,
                    true,
                )?;
                return Ok(HasilBatch::Gagal);
            }
            if !peran_diizinkan(self.actor, spec) {
                return Err(ApiError::forbidden(
                    "Peran Anda tidak diizinkan memakai tool ini.",
                ));
            }
            if !menunggu && spec.jenis == JenisTool::Baca {
                let step_id = insert_langkah(conn, self.run_id, urutan, spec, &args, "Menunggu", self.now)?;
                self.urutan = urutan;
                let ctx = ExecCtx {
                    run_id: self.run_id,
                    langkah_id: &step_id,
                };
                match eksekusi_tool(conn, self.actor, spec, &args, self.now, Some(&ctx)) {
                    Ok(hasil) => {
                        simpan_hasil_langkah(conn, &step_id, "Selesai", Some(&hasil), self.now)?;
                    }
                    Err(e) => {
                        simpan_hasil_langkah(conn, &step_id, "Gagal", None, self.now)?;
                        set_status_run(
                            conn,
                            self.run_id,
                            "Gagal",
                            "Langkah baca gagal dijalankan.",
                            self.now,
                            true,
                        )?;
                        return Err(e);
                    }
                }
            } else {
                let status = if !menunggu && spec.butuh_persetujuan {
                    menunggu = true;
                    "MenungguPersetujuan"
                } else {
                    menunggu = true;
                    "Menunggu"
                };
                insert_langkah(conn, self.run_id, urutan, spec, &args, status, self.now)?;
                self.urutan = urutan;
            }
        }
        if menunggu {
            set_status_run(
                conn,
                self.run_id,
                "MenungguPersetujuan",
                "Menunggu persetujuan guru.",
                self.now,
                false,
            )?;
            Ok(HasilBatch::Menunggu)
        } else {
            set_status_run(
                conn,
                self.run_id,
                "Selesai",
                "Semua langkah selesai dijalankan.",
                self.now,
                true,
            )?;
            Ok(HasilBatch::Lanjut)
        }
    }
}

async fn panggil_fallback(
    state: &AppState,
    api_key: &str,
    model: &str,
    messages: &[Value],
) -> ApiResult<Vec<(String, Value)>> {
    let mut msgs = messages.to_vec();
    msgs.push(json!({ "role": "user", "content": FALLBACK_INSTRUCTION }));
    let turn = ai::chat_completion(
        &state.http,
        &state.ai_base_url,
        api_key,
        model,
        &msgs,
        None,
    )
    .await
    .map_err(map_ai_error)?;
    let content = turn
        .content
        .ok_or_else(|| ApiError::bad_gateway(PESAN_AI_GENERIK))?;
    ai::parse_structured_plan(&content).map_err(|_| ApiError::bad_gateway(PESAN_AI_GENERIK))
}

#[allow(clippy::too_many_arguments)]
async fn jalankan_planner(
    state: &AppState,
    run_id: &str,
    actor: &Actor,
    alias: &AliasMap,
    perintah_anon: &str,
    konteks: &str,
    api_key: &str,
    model: &str,
    now: i64,
) -> ApiResult<()> {
    let mut planner = Planner {
        run_id,
        actor,
        alias,
        now,
        urutan: 0,
    };
    let system = system_prompt_agen(konteks);
    let mut messages = vec![
        json!({ "role": "system", "content": system }),
        json!({ "role": "user", "content": perintah_anon }),
    ];
    let tools = tools_json();
    let mut fallback_dicoba = false;
    let mut langkah_tercatat = 0usize;

    for iterasi in 0..MAX_TOOL_ITERASI {
        let hasil = ai::chat_completion(
            &state.http,
            &state.ai_base_url,
            api_key,
            model,
            &messages,
            Some(&tools),
        )
        .await;

        let turn = match hasil {
            Ok(t) => t,
            Err(VikeyCallError::ToolsUnsupported) if !fallback_dicoba && langkah_tercatat == 0 => {
                let rencana = panggil_fallback(state, api_key, model, &messages).await?;
                let conn = state.db.lock().unwrap();
                planner.proses_rencana_json(&conn, &rencana)?;
                return Ok(());
            }
            Err(e) => return Err(map_ai_error(e)),
        };

        if turn.tool_calls.is_empty() {
            if langkah_tercatat == 0 && !fallback_dicoba {
                fallback_dicoba = true;
                let _ = fallback_dicoba;
                let rencana = panggil_fallback(state, api_key, model, &messages).await?;
                let conn = state.db.lock().unwrap();
                planner.proses_rencana_json(&conn, &rencana)?;
                return Ok(());
            }
            let teks = turn
                .content
                .map(|c| alias.restore_text(&c))
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Selesai.".to_string());
            let conn = state.db.lock().unwrap();
            set_status_run(&conn, run_id, "Selesai", &teks, now, true)?;
            return Ok(());
        }

        let (status_batch, tambahan) = {
            let conn = state.db.lock().unwrap();
            planner.proses_batch(
                &conn,
                &turn.tool_calls,
                turn.content.as_deref(),
                iterasi,
            )?
        };
        match status_batch {
            HasilBatch::Lanjut => {
                langkah_tercatat += turn.tool_calls.len();
                messages.extend(tambahan);
            }
            HasilBatch::Menunggu | HasilBatch::Gagal => return Ok(()),
        }
    }

    // Batas iterasi tercapai.
    let conn = state.db.lock().unwrap();
    set_status_run(
        &conn,
        run_id,
        "Gagal",
        "Batas iterasi AI tercapai.",
        now,
        true,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// API internal untuk handler
// ---------------------------------------------------------------------------

pub async fn mulai(state: &AppState, session: &Session, perintah: &str) -> ApiResult<Value> {
    let (api_key, model) = ai_config(state)?;
    let now = state.clock.now_unix();
    let (run_id, actor, alias, perintah_anon, konteks) = {
        let conn = state.db.lock().unwrap();
        agent::tick_agent(&conn, now).map_err(db_err)?;
        let actor = Actor::from_session(session);
        let alias = AliasMap::from_db(&conn).map_err(db_err)?;
        let konteks = bangun_konteks(&conn, &actor, &alias, now)?;
        let perintah_anon = alias.anonymize_text(perintah.trim());
        let run_id = buat_run(&conn, &actor, perintah.trim(), now)?;
        (run_id, actor, alias, perintah_anon, konteks)
    };

    let hasil = jalankan_planner(
        state,
        &run_id,
        &actor,
        &alias,
        &perintah_anon,
        &konteks,
        &api_key,
        &model,
        now,
    )
    .await;
    if let Err(e) = hasil {
        let conn = state.db.lock().unwrap();
        let _ = set_status_run(
            &conn,
            &run_id,
            "Gagal",
            "Rencana agen tidak dapat dijalankan.",
            now,
            true,
        );
        return Err(error_aman(e));
    }
    let conn = state.db.lock().unwrap();
    muat_run(&conn, &run_id)
}

pub fn status(state: &AppState, session: &Session, run_id: &str) -> ApiResult<Value> {
    ai_config(state)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let _ = now;
    let actor = Actor::from_session(session);
    ambil_run_actor(&conn, &actor, run_id)?;
    muat_run(&conn, run_id)
}


fn siapkan_keputusan(
    conn: &Connection,
    actor: &Actor,
    run_id: &str,
    step_id: &str,
) -> ApiResult<(i64, &'static ToolSpec, Value)> {
    let (run_status, _ringkasan, _user_id) = ambil_run_actor(conn, actor, run_id)?;
    let langkah = ambil_langkah(conn, run_id, step_id)?;
    if run_status != "MenungguPersetujuan" || langkah.status != "MenungguPersetujuan" {
        return Err(ApiError::conflict("Langkah sudah diputuskan."));
    }
    let spec = cari_spec(&langkah.nama_tool)
        .ok_or_else(|| ApiError::bad_request("Tool tidak dikenal."))?;
    if !spec.aktif {
        return Err(ApiError::bad_request("Tool belum tersedia."));
    }
    let args = parse_args(&langkah.argumen_json);
    Ok((langkah.urutan, spec, args))
}

#[allow(clippy::too_many_arguments)]
fn catat_persetujuan(
    conn: &Connection,
    run_id: &str,
    step_id: &str,
    keputusan: &str,
    alasan: Option<&str>,
    argumen: Option<&Value>,
    oleh: &str,
    now: i64,
) -> ApiResult<()> {
    let id = store::next_id(conn, "prs", "agent_persetujuan").map_err(db_err)?;
    let alasan = alasan.map(str::trim).filter(|s| !s.is_empty());
    let arg_json = argumen.map(|v| v.to_string());
    conn.execute(
        "INSERT INTO agent_persetujuan (id, run_id, langkah_id, keputusan, alasan, argumen_json, oleh_user_id, waktu_unix)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, run_id, step_id, keputusan, alasan, arg_json, oleh, now],
    )
    .map_err(db_err)?;
    Ok(())
}

fn tandai_gagal(conn: &Connection, run_id: &str, step_id: &str, now: i64) -> ApiResult<()> {
    conn.execute(
        "UPDATE agent_langkah SET status = 'Gagal', diperbarui_pada_unix = ?1 WHERE id = ?2",
        params![now, step_id],
    )
    .map_err(db_err)?;
    set_status_run(
        conn,
        run_id,
        "Gagal",
        "Langkah gagal dijalankan.",
        now,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn eksekusi_langkah_tulis(
    conn: &Connection,
    actor: &Actor,
    run_id: &str,
    step_id: &str,
    spec: &ToolSpec,
    args: &Value,
    keputusan: &str,
    alasan: Option<&str>,
    argumen_edit: Option<&Value>,
    now: i64,
) -> ApiResult<()> {
    let tx = conn.unchecked_transaction().map_err(db_err)?;
    let ctx = ExecCtx {
        run_id,
        langkah_id: step_id,
    };
    let hasil = match eksekusi_tool(&tx, actor, spec, args, now, Some(&ctx)) {
        Ok(v) => v,
        Err(e) => {
            let _ = tx.rollback();
            tandai_gagal(conn, run_id, step_id, now)?;
            return Err(error_aman(e));
        }
    };
    let hasil_json = hasil.to_string();
    let arg_json = serde_json::to_string(args).unwrap_or_else(|_| "{}".to_string());
    tx.execute(
        "UPDATE agent_langkah SET status = 'Selesai', argumen_json = ?1, hasil_json = ?2,
                diperbarui_pada_unix = ?3 WHERE id = ?4",
        params![arg_json, hasil_json, now, step_id],
    )
    .map_err(db_err)?;
    catat_persetujuan(
        &tx,
        run_id,
        step_id,
        keputusan,
        alasan,
        argumen_edit,
        &actor.user_id,
        now,
    )?;
    let aksi = if keputusan == "Edit" {
        "Orbit agen: mengedit lalu menyetujui langkah"
    } else {
        "Orbit agen: menyetujui langkah"
    };
    let target = target_audit(args);
    let detail = format!(
        "run_id={run_id}; langkah_id={step_id}; tool={}; keputusan={keputusan}",
        spec.nama
    );
    let bk_only = spec.nama == "usul_catatan_konseling";
    store::insert_audit(
        &tx,
        &actor.nama_lengkap(),
        aksi,
        &target,
        now,
        &detail,
        bk_only,
    )
    .map_err(db_err)?;
    if let Err(e) = tx.commit() {
        let _ = tandai_gagal(conn, run_id, step_id, now);
        return Err(db_err(e));
    }
    Ok(())
}

fn lanjutkan_setelah(
    conn: &Connection,
    actor: &Actor,
    run_id: &str,
    setelah_urutan: i64,
    now: i64,
) -> ApiResult<()> {
    let rows: Vec<(String, String, String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, nama_tool, argumen_json, status FROM agent_langkah
                 WHERE run_id = ?1 AND urutan > ?2 ORDER BY urutan",
            )
            .map_err(db_err)?;
        let mapped = stmt
            .query_map(params![run_id, setelah_urutan], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(db_err)?;
        let mut v = Vec::new();
        for row in mapped {
            v.push(row.map_err(db_err)?);
        }
        v
    };

    for (step_id, nama_tool, arg_json, status) in rows {
        if status != "Menunggu" {
            continue;
        }
        let Some(spec) = cari_spec(&nama_tool) else {
            tandai_gagal(conn, run_id, &step_id, now)?;
            return Ok(());
        };
        if spec.jenis == JenisTool::Tulis || spec.butuh_persetujuan {
            conn.execute(
                "UPDATE agent_langkah SET status = 'MenungguPersetujuan', diperbarui_pada_unix = ?1
                 WHERE id = ?2",
                params![now, step_id],
            )
            .map_err(db_err)?;
            set_status_run(
                conn,
                run_id,
                "MenungguPersetujuan",
                "Menunggu persetujuan guru.",
                now,
                false,
            )?;
            return Ok(());
        }
        let args = parse_args(&arg_json);
        let ctx = ExecCtx {
            run_id,
            langkah_id: &step_id,
        };
        match eksekusi_tool(conn, actor, spec, &args, now, Some(&ctx)) {
            Ok(hasil) => {
                simpan_hasil_langkah(conn, &step_id, "Selesai", Some(&hasil), now)?;
            }
            Err(_) => {
                simpan_hasil_langkah(conn, &step_id, "Gagal", None, now)?;
                set_status_run(
                    conn,
                    run_id,
                    "Gagal",
                    "Langkah otomatis gagal dijalankan.",
                    now,
                    true,
                )?;
                return Ok(());
            }
        }
    }
    set_status_run(
        conn,
        run_id,
        "Selesai",
        "Semua langkah selesai dijalankan.",
        now,
        true,
    )?;
    Ok(())
}

pub fn setujui(
    state: &AppState,
    session: &Session,
    run_id: &str,
    step_id: &str,
) -> ApiResult<Value> {
    ai_config(state)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let actor = Actor::from_session(session);
    let (urutan, spec, args) = siapkan_keputusan(&conn, &actor, run_id, step_id)?;
    if spec.jenis != JenisTool::Tulis {
        return Err(ApiError::bad_request("Langkah ini bukan langkah tulis."));
    }
    if !peran_diizinkan(&actor, spec) {
        return Err(ApiError::forbidden(
            "Peran Anda tidak diizinkan memakai tool ini.",
        ));
    }
    if let Err(msg) = (spec.validasi)(&args) {
        return Err(ApiError::bad_request(format!(
            "Argumen tidak valid: {msg}"
        )));
    }
    eksekusi_langkah_tulis(
        &conn, &actor, run_id, step_id, spec, &args, "Setujui", None, None, now,
    )?;
    lanjutkan_setelah(&conn, &actor, run_id, urutan, now)?;
    muat_run(&conn, run_id)
}

pub fn edit(
    state: &AppState,
    session: &Session,
    run_id: &str,
    step_id: &str,
    argumen: &Value,
    alasan: &str,
) -> ApiResult<Value> {
    ai_config(state)?;
    let alasan = alasan.trim();
    if alasan.chars().count() > 300 {
        return Err(ApiError::bad_request(
            "Alasan edit maksimal 300 karakter.",
        ));
    }
    if !argumen.is_object() {
        return Err(ApiError::bad_request(
            "Argumen harus berupa objek JSON.",
        ));
    }
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let actor = Actor::from_session(session);
    let (urutan, spec, _args_lama) = siapkan_keputusan(&conn, &actor, run_id, step_id)?;
    if spec.jenis != JenisTool::Tulis {
        return Err(ApiError::bad_request("Langkah ini bukan langkah tulis."));
    }
    if !peran_diizinkan(&actor, spec) {
        return Err(ApiError::forbidden(
            "Peran Anda tidak diizinkan memakai tool ini.",
        ));
    }
    let alias = AliasMap::from_db(&conn).map_err(db_err)?;
    let args = alias.resolve_args(argumen);
    if let Err(msg) = (spec.validasi)(&args) {
        return Err(ApiError::bad_request(msg));
    }
    eksekusi_langkah_tulis(
        &conn,
        &actor,
        run_id,
        step_id,
        spec,
        &args,
        "Edit",
        Some(alasan),
        Some(&args),
        now,
    )?;
    lanjutkan_setelah(&conn, &actor, run_id, urutan, now)?;
    muat_run(&conn, run_id)
}

pub fn tolak(
    state: &AppState,
    session: &Session,
    run_id: &str,
    step_id: &str,
    alasan: &str,
) -> ApiResult<Value> {
    ai_config(state)?;
    let alasan = alasan.trim();
    if alasan.is_empty() {
        return Err(ApiError::bad_request(
            "Alasan penolakan wajib diisi.",
        ));
    }
    if alasan.chars().count() > 500 {
        return Err(ApiError::bad_request(
            "Alasan penolakan maksimal 500 karakter.",
        ));
    }
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let actor = Actor::from_session(session);
    let (_urutan, spec, args) = siapkan_keputusan(&conn, &actor, run_id, step_id)?;
    let tx = conn.unchecked_transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE agent_langkah SET status = 'Ditolak', diperbarui_pada_unix = ?1 WHERE id = ?2",
        params![now, step_id],
    )
    .map_err(db_err)?;
    set_status_run(
        &tx,
        run_id,
        "Ditolak",
        "Langkah ditolak oleh guru.",
        now,
        true,
    )?;
    catat_persetujuan(
        &tx,
        run_id,
        step_id,
        "Tolak",
        Some(alasan),
        None,
        &actor.user_id,
        now,
    )?;
    let target = target_audit(&args);
    let detail = format!(
        "run_id={run_id}; langkah_id={step_id}; tool={}; keputusan=Tolak; alasan={alasan}",
        spec.nama
    );
    let bk_only = spec.nama == "usul_catatan_konseling";
    store::insert_audit(
        &tx,
        &actor.nama_lengkap(),
        "Orbit agen: menolak langkah",
        &target,
        now,
        &detail,
        bk_only,
    )
    .map_err(db_err)?;
    tx.commit().map_err(db_err)?;
    muat_run(&conn, run_id)
}
