//! Server Orbita: Axum + SQLite. Semua data fiktif, untuk jaringan lokal.
//!
//! Hak akses diperiksa di server:
//! - semua endpoint kecuali `/api/health` dan `/api/login` memerlukan Bearer token;
//! - akun dengan `must_change_pin` hanya boleh bootstrap, ganti PIN, dan logout;
//! - catatan konseling hanya dikirim ke peran BK dan tidak pernah ke prompt AI;
//! - Orbit Agent hanya menyusun draf; rencana dan rujukan dijalankan setelah
//!   saran disetujui atau disetujui dengan edit oleh guru yang dituju.

pub mod agent;
pub mod agent_ai;
pub mod ai;
pub mod auth;
pub mod clock;
pub mod db;
mod handlers_akademik;
mod handlers_agent;
mod handlers_auth;
mod handlers_orbit;
pub mod limit;
pub mod model;
pub mod service;
mod store;

use std::sync::{Arc, Mutex};

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::Connection;
use serde_json::{json, Value};

use crate::clock::DemoClock;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub sessions: auth::Sessions,
    pub http: reqwest::Client,
    /// Dibaca dari VIKEY_API_KEY saat server mulai. Tidak pernah dikirim ke klien/log.
    pub api_key: Option<String>,
    pub model: String,
    pub ai_base_url: String,
    /// Satu sumber waktu untuk jadwal, aturan 14 hari, dan evaluasi 2 minggu.
    pub clock: DemoClock,
    /// Token admin untuk reset PIN dan demo clock. Tidak pernah dicetak/dikembalikan.
    pub admin_token: Option<String>,
    /// Rate limit in-memory untuk endpoint AI/agen (akun + IP klien).
    pub limiter: limit::RateLimiter,
}

impl AppState {
    pub fn new(conn: Connection, api_key: Option<String>, model: String) -> Arc<Self> {
        Self::new_with_base_url(conn, api_key, model, ai::DEFAULT_BASE_URL.to_string())
    }

    pub fn new_with_base_url(
        conn: Connection,
        api_key: Option<String>,
        model: String,
        ai_base_url: String,
    ) -> Arc<Self> {
        Self::new_with_config(conn, api_key, model, ai_base_url, 0, None)
    }

    pub fn new_with_config(
        conn: Connection,
        api_key: Option<String>,
        model: String,
        ai_base_url: String,
        clock_offset_secs: i64,
        admin_token: Option<String>,
    ) -> Arc<Self> {
        Arc::new(Self {
            db: Mutex::new(conn),
            sessions: auth::Sessions::new(),
            http: reqwest::Client::new(),
            api_key,
            model,
            ai_base_url,
            clock: DemoClock::new(clock_offset_secs),
            admin_token,
            limiter: limit::RateLimiter::new(),
        })
    }
}

pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
    pub retry_after: Option<u64>,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            retry_after: None,
        }
    }
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, msg)
    }
    pub fn unauthorized() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "Sesi tidak valid. Silakan masuk lagi.",
        )
    }
    pub fn unauthorized_msg(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, msg)
    }
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, msg)
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, msg)
    }
    pub fn locked(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::LOCKED, msg)
    }
    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, msg)
    }
    pub fn too_many_requests(msg: impl Into<String>, retry_after: u64) -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            message: msg.into(),
            retry_after: Some(retry_after),
        }
    }
    pub fn service_unavailable(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, msg)
    }
    pub fn bad_gateway(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_GATEWAY, msg)
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, msg)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut resp = (self.status, Json(json!({ "error": self.message }))).into_response();
        if let Some(retry_after) = self.retry_after {
            if let Ok(value) = axum::http::HeaderValue::from_str(&retry_after.to_string()) {
                resp.headers_mut().insert(axum::http::header::RETRY_AFTER, value);
            }
        }
        resp
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

pub(crate) fn db_err(e: impl std::fmt::Display) -> ApiError {
    ApiError::internal(format!("Gagal memproses data di server: {e}"))
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/login", post(handlers_auth::login))
        .route("/api/logout", post(handlers_auth::logout))
        .route("/api/change-pin", post(handlers_auth::change_pin))
        .route("/api/bootstrap", get(handlers_auth::bootstrap))
        .route("/api/beranda", get(handlers_auth::beranda))
        .route("/api/jadwal", get(handlers_auth::jadwal))
        .route("/api/sesi/{jadwal_id}", get(handlers_akademik::get_sesi))
        .route(
            "/api/sesi/{jadwal_id}/absensi",
            post(handlers_akademik::simpan_absensi),
        )
        .route(
            "/api/sesi/{jadwal_id}/koreksi",
            post(handlers_akademik::koreksi_absensi),
        )
        .route("/api/siswa/{student_id}", get(handlers_akademik::profil_siswa))
        .route(
            "/api/siswa/{student_id}/rapor",
            get(handlers_akademik::get_rapor),
        )
        .route(
            "/api/siswa/{student_id}/rapor/sahkan",
            post(handlers_akademik::sahkan_rapor),
        )
        .route("/api/nilai", post(handlers_akademik::simpan_nilai))
        .route(
            "/api/nilai/{nilai_id}/setujui-deskripsi",
            post(handlers_akademik::setujui_deskripsi),
        )
        .route(
            "/api/nilai/{nilai_id}/koreksi",
            post(handlers_akademik::koreksi_nilai),
        )
        .route(
            "/api/nilai/{nilai_id}/minta-koreksi",
            post(handlers_akademik::minta_koreksi_nilai),
        )
        .route("/api/saran-orbit", get(handlers_orbit::list_saran))
        .route(
            "/api/saran-orbit/{id}/setujui",
            post(handlers_orbit::setujui_saran),
        )
        .route("/api/saran-orbit/{id}/edit", post(handlers_orbit::edit_saran))
        .route(
            "/api/saran-orbit/{id}/tolak",
            post(handlers_orbit::tolak_saran),
        )
        .route("/api/orbit/tanya", post(handlers_orbit::tanya_orbit))
        .route("/api/orbit/agent", post(handlers_agent::mulai))
        .route("/api/orbit/agent/{run_id}", get(handlers_agent::status))
        .route(
            "/api/orbit/agent/{run_id}/langkah/{step_id}/setujui",
            post(handlers_agent::setujui),
        )
        .route(
            "/api/orbit/agent/{run_id}/langkah/{step_id}/edit",
            post(handlers_agent::edit),
        )
        .route(
            "/api/orbit/agent/{run_id}/langkah/{step_id}/tolak",
            post(handlers_agent::tolak),
        )
        .route("/api/ruang-bk", get(handlers_orbit::ruang_bk))
        .route(
            "/api/rencana-pendampingan/{id}/selesai",
            post(handlers_orbit::selesai_rencana),
        )
        .route(
            "/api/bk/konseling",
            post(handlers_orbit::tambah_konseling),
        )
        .route(
            "/api/admin/reset-pin",
            post(handlers_auth::admin_reset_pin),
        )
        .route(
            "/api/admin/demo-clock",
            post(handlers_auth::admin_demo_clock),
        )
        .method_not_allowed_fallback(method_not_allowed)
        .fallback(route_not_found)
        .with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({ "ok": true, "app": "orbita-server" }))
}

async fn method_not_allowed() -> ApiError {
    ApiError::new(
        StatusCode::METHOD_NOT_ALLOWED,
        "Metode HTTP tidak didukung untuk endpoint ini.",
    )
}

async fn route_not_found() -> ApiError {
    ApiError::not_found("Endpoint tidak ditemukan.")
}

/// Buka database di path tertentu (atau `:memory:`), buat skema, dan seed data fiktif.
/// Database lama dengan versi skema berbeda akan direset otomatis lalu di-seed ulang.
pub fn open_database(path: &str) -> rusqlite::Result<Connection> {
    open_database_at(path, clock::real_now_unix())
}

/// Sama seperti `open_database`, tetapi waktu acuan seed bisa ditentukan (demo clock).
pub fn open_database_at(path: &str, now_unix: i64) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    db::init_schema(&conn)?;
    db::seed_if_empty(&mut conn, now_unix)?;
    Ok(conn)
}

/// Helper untuk test: database in-memory, jam demo 08:00 WIB, tanpa kunci AI.
pub fn test_state() -> Arc<AppState> {
    let conn = open_database(":memory:").expect("db");
    let state = AppState::new(conn, None, ai::DEFAULT_MODEL.to_string());
    state.clock.set_jam("08:00").expect("jam demo");
    state
}
