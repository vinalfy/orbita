//! Server STARLORD: Axum + SQLite. Semua data fiktif.
//! Hak akses diperiksa di server: peran selain BK tidak pernah menerima isi,
//! topik, atau tanggal catatan konseling dari endpoint mana pun.

pub mod ai;
pub mod auth;
pub mod db;
pub mod model;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection};
use serde_json::json;

use crate::auth::{bearer_token, verify_pin, Session, Sessions};
use crate::model::{
    Absensi, AiRes, Bootstrap, Kasus, Kejadian, KejadianReq, KontakOrangTua, Konseling, LoginReq,
    LoginRes, Role, Student, StudentReq, TindakLanjut,
};

pub struct AppState {
    pub db: Mutex<Connection>,
    pub sessions: Sessions,
    pub http: reqwest::Client,
    /// Dibaca dari VIKEY_API_KEY saat server mulai. Tidak pernah dikirim ke klien/log.
    pub api_key: Option<String>,
    pub model: String,
    pub ai_base_url: String,
}

impl AppState {
    pub fn new(conn: Connection, api_key: Option<String>, model: String) -> Arc<Self> {
        Self::new_with_base_url(conn, api_key, model, ai::DEFAULT_BASE_URL.to_string())
    }

    /// Sama seperti `new`, tetapi base URL AI bisa diarahkan ke server tiruan saat test.
    pub fn new_with_base_url(
        conn: Connection,
        api_key: Option<String>,
        model: String,
        ai_base_url: String,
    ) -> Arc<Self> {
        Arc::new(Self {
            db: Mutex::new(conn),
            sessions: Sessions::new(),
            http: reqwest::Client::new(),
            api_key,
            model,
            ai_base_url,
        })
    }
}

pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::BAD_REQUEST, message: msg.into() }
    }
    pub fn unauthorized() -> Self {
        Self { status: StatusCode::UNAUTHORIZED, message: "Sesi tidak valid. Silakan masuk lagi.".into() }
    }
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::FORBIDDEN, message: msg.into() }
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::NOT_FOUND, message: msg.into() }
    }
    pub fn service_unavailable(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::SERVICE_UNAVAILABLE, message: msg.into() }
    }
    pub fn bad_gateway(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::BAD_GATEWAY, message: msg.into() }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/bootstrap", get(bootstrap))
        .route("/api/kejadian", post(create_kejadian))
        .route("/api/tindak-lanjut/{id}/selesai", post(selesai_tindak_lanjut))
        .route("/api/kasus", get(list_kasus))
        .route("/api/kasus/{id}", get(detail_kasus))
        .route("/api/kasus/{id}/selesai", post(selesai_kasus))
        .route("/api/ai/ringkasan", post(ai_ringkasan))
        .route("/api/ai/pesan-orang-tua", post(ai_pesan_orang_tua))
        .with_state(state)
}

fn require(state: &AppState, headers: &HeaderMap) -> ApiResult<Session> {
    let token = bearer_token(headers).ok_or_else(ApiError::unauthorized)?;
    state.sessions.get(&token).ok_or_else(ApiError::unauthorized)
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "ok": true, "app": "starlord-server" }))
}

async fn login(State(state): State<Arc<AppState>>, Json(body): Json<LoginReq>) -> ApiResult<Json<LoginRes>> {
    let username = body.username.trim().to_lowercase();
    let found: Option<(String, String, String)> = {
        let conn = state.db.lock().unwrap();
        conn.query_row(
            "SELECT pin_hash, role, nama FROM users WHERE username = ?1",
            params![username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok()
    };
    let Some((pin_hash, role_str, nama)) = found else {
        return Err(ApiError {
            status: StatusCode::UNAUTHORIZED,
            message: "Username atau PIN salah.".into(),
        });
    };
    if !verify_pin(&body.pin, &pin_hash) {
        return Err(ApiError {
            status: StatusCode::UNAUTHORIZED,
            message: "Username atau PIN salah.".into(),
        });
    }
    let role = Role::parse(&role_str).ok_or_else(ApiError::unauthorized)?;
    let token = state.sessions.create(Session { username: username.clone(), role, nama: nama.clone() });
    Ok(Json(LoginRes { token, username, nama, role: role.as_str().to_string() }))
}

async fn logout(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Json<serde_json::Value>> {
    if let Some(token) = bearer_token(&headers) {
        state.sessions.remove(&token);
    }
    Ok(Json(json!({ "ok": true })))
}

async fn bootstrap(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Json<Bootstrap>> {
    let session = require(&state, &headers)?;
    let conn = state.db.lock().unwrap();
    let data = load_bootstrap(&conn, session.role, &session.nama).map_err(|e| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: format!("Gagal membaca data: {e}"),
    })?;
    Ok(Json(data))
}

fn load_bootstrap(conn: &Connection, role: Role, nama: &str) -> rusqlite::Result<Bootstrap> {
    let students = load_students(conn)?;
    let kejadian = load_kejadian(conn, None)?;
    let tindak_lanjut = load_tindak_lanjut(conn, None)?;
    let absensi = load_absensi(conn)?;
    let kontak = load_kontak(conn)?;

    // Keberadaan catatan konseling boleh diketahui semua peran (hanya id siswa).
    let mut stmt = conn.prepare("SELECT DISTINCT student_id FROM konseling")?;
    let punya_konseling: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .filter_map(|r| r.ok())
        .collect();

    // Isi konseling dan kasus hanya untuk BK. Peran lain tidak pernah menerimanya.
    let (konseling, kasus) = if role.can_read_konseling() {
        (load_konseling(conn)?, load_kasus(conn)?)
    } else {
        (Vec::new(), Vec::new())
    };

    Ok(Bootstrap {
        role: role.as_str().to_string(),
        nama: nama.to_string(),
        hari_ini: db::HARI_INI.to_string(),
        students,
        kejadian,
        tindak_lanjut,
        konseling,
        kasus,
        absensi,
        kontak,
        punya_konseling,
        kelas_wali: if matches!(role, Role::WaliKelas) { Some("7A".to_string()) } else { None },
    })
}

fn load_students(conn: &Connection) -> rusqlite::Result<Vec<Student>> {
    let mut stmt = conn.prepare("SELECT id, name, kelas FROM students ORDER BY rowid")?;
    let rows = stmt.query_map([], |r| {
        Ok(Student { id: r.get(0)?, name: r.get(1)?, kelas: r.get(2)? })
    })?;
    rows.collect()
}

fn load_kejadian(conn: &Connection, student_id: Option<&str>) -> rusqlite::Result<Vec<Kejadian>> {
    let mut out = Vec::new();
    let map = |r: &rusqlite::Row| -> rusqlite::Result<Kejadian> {
        Ok(Kejadian {
            id: r.get(0)?,
            student_id: r.get(1)?,
            jenis: r.get(2)?,
            catatan: r.get(3)?,
            waktu: r.get(4)?,
            pencatat: r.get(5)?,
            perlu_tindak_lanjut: r.get::<_, i64>(6)? != 0,
        })
    };
    match student_id {
        Some(sid) => {
            let mut stmt = conn.prepare(
                "SELECT id, student_id, jenis, catatan, waktu, pencatat, perlu_tindak_lanjut
                 FROM kejadian WHERE student_id = ?1 ORDER BY rowid DESC",
            )?;
            for row in stmt.query_map(params![sid], map)? {
                out.push(row?);
            }
        }
        None => {
            let mut stmt = conn.prepare(
                "SELECT id, student_id, jenis, catatan, waktu, pencatat, perlu_tindak_lanjut
                 FROM kejadian ORDER BY rowid DESC",
            )?;
            for row in stmt.query_map([], map)? {
                out.push(row?);
            }
        }
    }
    Ok(out)
}

fn load_tindak_lanjut(conn: &Connection, student_id: Option<&str>) -> rusqlite::Result<Vec<TindakLanjut>> {
    let mut out = Vec::new();
    let map = |r: &rusqlite::Row| -> rusqlite::Result<TindakLanjut> {
        Ok(TindakLanjut {
            id: r.get(0)?,
            student_id: r.get(1)?,
            deskripsi: r.get(2)?,
            selesai: r.get::<_, i64>(3)? != 0,
        })
    };
    match student_id {
        Some(sid) => {
            let mut stmt = conn.prepare(
                "SELECT id, student_id, deskripsi, selesai FROM tindak_lanjut
                 WHERE student_id = ?1 ORDER BY rowid",
            )?;
            for row in stmt.query_map(params![sid], map)? {
                out.push(row?);
            }
        }
        None => {
            let mut stmt = conn.prepare(
                "SELECT id, student_id, deskripsi, selesai FROM tindak_lanjut ORDER BY rowid",
            )?;
            for row in stmt.query_map([], map)? {
                out.push(row?);
            }
        }
    }
    Ok(out)
}

fn load_konseling(conn: &Connection) -> rusqlite::Result<Vec<Konseling>> {
    let mut stmt = conn.prepare("SELECT id, student_id, tanggal, isi FROM konseling ORDER BY rowid")?;
    let rows = stmt.query_map([], |r| {
        Ok(Konseling { id: r.get(0)?, student_id: r.get(1)?, tanggal: r.get(2)?, isi: r.get(3)? })
    })?;
    rows.collect()
}

fn load_kasus(conn: &Connection) -> rusqlite::Result<Vec<Kasus>> {
    let mut stmt = conn.prepare("SELECT id, student_id, judul, status, sesi_json FROM kasus ORDER BY rowid")?;
    let rows = stmt.query_map([], |r| {
        let sesi_json: String = r.get(4)?;
        let sesi_konseling: Vec<String> = serde_json::from_str(&sesi_json).unwrap_or_default();
        Ok(Kasus {
            id: r.get(0)?,
            student_id: r.get(1)?,
            judul: r.get(2)?,
            status: r.get(3)?,
            sesi_konseling,
        })
    })?;
    rows.collect()
}

fn load_absensi(conn: &Connection) -> rusqlite::Result<Vec<Absensi>> {
    let mut stmt = conn.prepare("SELECT student_id, hadir, tidak_hadir FROM absensi ORDER BY rowid")?;
    let rows = stmt.query_map([], |r| {
        Ok(Absensi { student_id: r.get(0)?, hadir: r.get(1)?, tidak_hadir: r.get(2)? })
    })?;
    rows.collect()
}

fn load_kontak(conn: &Connection) -> rusqlite::Result<Vec<KontakOrangTua>> {
    let mut stmt = conn.prepare("SELECT student_id, nama, telp FROM kontak ORDER BY rowid")?;
    let rows = stmt.query_map([], |r| {
        Ok(KontakOrangTua { student_id: r.get(0)?, nama: r.get(1)?, telp: r.get(2)? })
    })?;
    rows.collect()
}

fn jam_wib() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let wib = (secs + 7 * 3600) % 86_400;
    format!("{:02}:{:02}", wib / 3600, (wib % 3600) / 60)
}

async fn create_kejadian(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<KejadianReq>, axum::extract::rejection::JsonRejection>,
) -> ApiResult<(StatusCode, Json<Kejadian>)> {
    let session = require(&state, &headers)?;
    let Json(body) = body.map_err(|e| ApiError::bad_request(e.body_text()))?;
    let catatan = body.catatan.trim().to_string();
    if !["Pelanggaran", "Prestasi", "Lainnya"].contains(&body.jenis.as_str()) {
        return Err(ApiError::bad_request("Jenis kejadian tidak dikenal."));
    }
    if catatan.is_empty() || catatan.chars().count() > 300 {
        return Err(ApiError::bad_request("Catatan wajib diisi (maksimal 300 karakter)."));
    }
    let conn = state.db.lock().unwrap();
    let exists: i64 = conn
        .query_row("SELECT COUNT(*) FROM students WHERE id = ?1", params![body.student_id], |r| r.get(0))
        .unwrap_or(0);
    if exists == 0 {
        return Err(ApiError::bad_request("Siswa tidak ditemukan."));
    }
    let last: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(CAST(SUBSTR(id, 2) AS INTEGER)), 0) FROM kejadian WHERE id LIKE 'k%'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let kejadian = Kejadian {
        id: format!("k{}", last + 1),
        student_id: body.student_id,
        jenis: body.jenis,
        catatan,
        waktu: format!("{} {}", db::HARI_INI, jam_wib()),
        pencatat: session.role.pencatat().to_string(),
        perlu_tindak_lanjut: body.perlu_tindak_lanjut,
    };
    conn.execute(
        "INSERT INTO kejadian (id, student_id, jenis, catatan, waktu, pencatat, perlu_tindak_lanjut)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            kejadian.id,
            kejadian.student_id,
            kejadian.jenis,
            kejadian.catatan,
            kejadian.waktu,
            kejadian.pencatat,
            kejadian.perlu_tindak_lanjut as i32
        ],
    )
    .map_err(|e| ApiError { status: StatusCode::INTERNAL_SERVER_ERROR, message: format!("Gagal menyimpan: {e}") })?;
    Ok((StatusCode::CREATED, Json(kejadian)))
}

async fn selesai_tindak_lanjut(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<TindakLanjut>> {
    let _session = require(&state, &headers)?;
    let conn = state.db.lock().unwrap();
    let changed = conn
        .execute("UPDATE tindak_lanjut SET selesai = 1 WHERE id = ?1", params![id])
        .map_err(|e| ApiError { status: StatusCode::INTERNAL_SERVER_ERROR, message: format!("Gagal menyimpan: {e}") })?;
    if changed == 0 {
        return Err(ApiError::not_found("Tindak lanjut tidak ditemukan."));
    }
    let row = conn
        .query_row(
            "SELECT id, student_id, deskripsi, selesai FROM tindak_lanjut WHERE id = ?1",
            params![id],
            |r| {
                Ok(TindakLanjut {
                    id: r.get(0)?,
                    student_id: r.get(1)?,
                    deskripsi: r.get(2)?,
                    selesai: r.get::<_, i64>(3)? != 0,
                })
            },
        )
        .map_err(|_| ApiError::not_found("Tindak lanjut tidak ditemukan."))?;
    Ok(Json(row))
}

async fn list_kasus(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Json<Vec<Kasus>>> {
    let session = require(&state, &headers)?;
    if !session.role.can_read_konseling() {
        return Err(ApiError::forbidden("Hanya BK yang boleh membuka daftar kasus."));
    }
    let conn = state.db.lock().unwrap();
    let data = load_kasus(&conn).map_err(|e| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: format!("Gagal membaca kasus: {e}"),
    })?;
    Ok(Json(data))
}

async fn detail_kasus(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Kasus>> {
    let session = require(&state, &headers)?;
    if !session.role.can_read_konseling() {
        return Err(ApiError::forbidden("Hanya BK yang boleh membuka detail kasus."));
    }
    let conn = state.db.lock().unwrap();
    let data = load_kasus(&conn).map_err(|e| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: format!("Gagal membaca kasus: {e}"),
    })?;
    data.into_iter()
        .find(|k| k.id == id)
        .map(Json)
        .ok_or_else(|| ApiError::not_found("Kasus tidak ditemukan."))
}

async fn selesai_kasus(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Kasus>> {
    let session = require(&state, &headers)?;
    if !session.role.can_read_konseling() {
        return Err(ApiError::forbidden("Hanya BK yang boleh menutup kasus."));
    }
    let conn = state.db.lock().unwrap();
    let changed = conn
        .execute("UPDATE kasus SET status = 'Selesai' WHERE id = ?1", params![id])
        .map_err(|e| ApiError { status: StatusCode::INTERNAL_SERVER_ERROR, message: format!("Gagal menyimpan: {e}") })?;
    if changed == 0 {
        return Err(ApiError::not_found("Kasus tidak ditemukan."));
    }
    let data = load_kasus(&conn).map_err(|e| ApiError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: format!("Gagal membaca kasus: {e}"),
    })?;
    data.into_iter()
        .find(|k| k.id == id)
        .map(Json)
        .ok_or_else(|| ApiError::not_found("Kasus tidak ditemukan."))
}

async fn run_ai(state: Arc<AppState>, session: Session, student_id: String, kind: ai::AiKind) -> ApiResult<Json<AiRes>> {
    if matches!(kind, ai::AiKind::PesanOrangTua) && !matches!(session.role, Role::WaliKelas | Role::Bk) {
        return Err(ApiError::forbidden(
            "Hanya wali kelas dan BK yang bisa membuat draf pesan orang tua.",
        ));
    }
    let api_key = state
        .api_key
        .clone()
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| {
            ApiError::service_unavailable(
                "AI belum dikonfigurasi: set VIKEY_API_KEY di server lalu jalankan ulang server.",
            )
        })?;
    if state.model.trim().is_empty() {
        return Err(ApiError::service_unavailable(
            "AI belum dikonfigurasi: set VIKEY_MODEL di server (pilih ID dari GET https://api.vikey.ai/v1/models) lalu jalankan ulang server.",
        ));
    }
    let (name, context) = {
        let conn = state.db.lock().unwrap();
        let name = ai::student_name(&conn, &student_id).map_err(ApiError::not_found)?;
        let context = ai::context_for(&conn, &student_id).map_err(ApiError::not_found)?;
        (name, context)
    };
    // Nama siswa tidak ikut dikirim ke Vikey; konseling juga tidak pernah ada di context.
    let prompt_context = ai::anonymize(&context, &name);
    let text = ai::call_vikey(
        &state.http,
        &state.ai_base_url,
        &api_key,
        &state.model,
        ai::system_prompt(kind),
        &ai::user_prompt(kind, &prompt_context),
    )
    .await
    .map_err(ApiError::bad_gateway)?;
    let draft = ai::restore_name(&text, &name);
    Ok(Json(AiRes { draft, label: ai::AI_LABEL }))
}

async fn ai_ringkasan(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<StudentReq>, axum::extract::rejection::JsonRejection>,
) -> ApiResult<Json<AiRes>> {
    let session = require(&state, &headers)?;
    let Json(body) = body.map_err(|e| ApiError::bad_request(e.body_text()))?;
    run_ai(state, session, body.student_id, ai::AiKind::Ringkasan).await
}

async fn ai_pesan_orang_tua(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<StudentReq>, axum::extract::rejection::JsonRejection>,
) -> ApiResult<Json<AiRes>> {
    let session = require(&state, &headers)?;
    let Json(body) = body.map_err(|e| ApiError::bad_request(e.body_text()))?;
    run_ai(state, session, body.student_id, ai::AiKind::PesanOrangTua).await
}

/// Buka database di path tertentu (atau `:memory:`), buat skema, dan seed data fiktif.
pub fn open_database(path: &str) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    db::init_schema(&conn)?;
    db::seed_if_empty(&mut conn)?;
    Ok(conn)
}

/// Helper untuk test: state dengan database in-memory tanpa kunci AI.
pub fn test_state() -> Arc<AppState> {
    let conn = open_database(":memory:").expect("db");
    AppState::new(conn, None, ai::DEFAULT_MODEL.to_string())
}

#[allow(dead_code)]
pub type SessionMap = HashMap<String, Session>;
