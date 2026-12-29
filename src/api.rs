//! Klien HTTP ke server Orbita lokal (Axum + SQLite di laptop).
//! Alamat server diatur pengguna di layar masuk. Semua panggilan memakai token dari login.
//! Kontrak endpoint baru yang belum ada di server dicatat di docs/api-contract.md.

use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use serde_json::json;

use crate::model::{
    AbsensiSiswa, AgentResponse, AppData, AuditLog, Jadwal, Konseling, ModeSesi, Nilai, Peran,
    Rapor, RencanaPendampingan, Rujukan, SaranOrbit, SesiKelas, StatusAbsensi,
};

// GANTI dengan domain hosting Anda
pub const DEFAULT_SERVER_URL: &str = "https://orbita.example.com";

pub fn default_server_url() -> &'static str {
    DEFAULT_SERVER_URL
}

fn host_diizinkan_http(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "10.0.2.2")
}

fn host_dari_authority(authority: &str) -> &str {
    let tanpa_path = authority
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if let Some(stripped) = tanpa_path.strip_prefix('[') {
        return stripped.split(']').next().unwrap_or(stripped);
    }
    tanpa_path.split(':').next().unwrap_or(tanpa_path)
}

/// Normalisasi alamat server:
/// - kosong -> default hosting HTTPS
/// - tanpa skema -> dianggap https://
/// - http:// hanya untuk 127.0.0.1, localhost, 10.0.2.2 (dev lokal)
pub fn normalize_base(input: &str) -> Result<String, String> {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(DEFAULT_SERVER_URL.to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("https://") {
        let authority = &trimmed["https://".len()..];
        if host_dari_authority(authority).is_empty() {
            return Err("Alamat server belum lengkap.".into());
        }
        return Ok(trimmed.to_string());
    }
    if lower.starts_with("http://") {
        let authority = &trimmed["http://".len()..];
        let host = host_dari_authority(authority).to_ascii_lowercase();
        if host.is_empty() {
            return Err("Alamat server belum lengkap.".into());
        }
        if !host_diizinkan_http(&host) {
            return Err("Koneksi publik wajib HTTPS.".into());
        }
        return Ok(trimmed.to_string());
    }
    if trimmed.contains("://") {
        return Err("Koneksi publik wajib HTTPS.".into());
    }
    Ok(format!("https://{trimmed}"))
}

#[derive(Clone, Debug, Deserialize, Default)]
pub struct LoginRes {
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub gelar: String,
    #[serde(default)]
    pub roles: Vec<String>,
    /// Kompatibilitas respons server lama yang mengirim satu peran.
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub must_change_pin: bool,
}

impl LoginRes {
    pub fn peran_list(&self) -> Result<Vec<Peran>, String> {
        Peran::parse_list(&self.roles, self.role.as_deref())
    }
}

#[derive(Clone, Debug, Deserialize, Default)]
pub struct BootstrapRes {
    #[serde(default)]
    pub roles: Vec<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub gelar: String,
    #[serde(default)]
    pub must_change_pin: bool,
    #[serde(flatten)]
    pub data: AppData,
}

impl BootstrapRes {
    pub fn peran_list(&self) -> Option<Result<Vec<Peran>, String>> {
        let raw = if !self.roles.is_empty() {
            &self.roles
        } else {
            match &self.data.guru {
                Some(g) if !g.roles.is_empty() => return Some(Ok(g.roles.clone())),
                _ => return None,
            }
        };
        Some(Peran::parse_list(raw, self.role.as_deref()))
    }
}

#[derive(Clone, Debug, Deserialize, Default)]
pub struct BerandaRes {
    #[serde(default)]
    pub jadwal_hari_ini: Vec<Jadwal>,
    #[serde(default)]
    pub saran_orbit: Vec<SaranOrbit>,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
pub struct ProfilSiswaRes {
    pub student: Option<crate::model::Student>,
    pub absensi: Option<crate::model::Absensi>,
    pub nilai: Vec<Nilai>,
    pub rapor: Option<Rapor>,
    pub rencana_pendampingan: Vec<RencanaPendampingan>,
    pub kontak: Option<crate::model::KontakOrangTua>,
    pub punya_konseling: bool,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
pub struct RuangBkRes {
    pub rujukan: Vec<Rujukan>,
    pub konseling: Vec<Konseling>,
    pub rencana_pendampingan: Vec<RencanaPendampingan>,
    pub audit_log: Vec<AuditLog>,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
pub struct TanyaOrbitRes {
    pub jawaban: String,
    pub label: String,
}

fn client(timeout_secs: u64) -> Client {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .unwrap_or_else(|_| Client::new())
}

const NORMAL_TIMEOUT: u64 = 15;
/// Panggilan AI bisa lama; batas waktu minimal 70 detik sesuai kebutuhan.
const AI_TIMEOUT: u64 = 90;

fn net_err(base: &str) -> String {
    format!("Tidak bisa terhubung ke server {base}. Pastikan server berjalan dan alamatnya benar.")
}

async fn error_text(resp: reqwest::Response) -> String {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&body) {
        if let Some(msg) = value.get("error").and_then(|e| e.as_str()) {
            return msg.to_string();
        }
    }
    match status.as_u16() {
        423 => "Akun terkunci. Coba lagi nanti atau hubungi admin sekolah.".to_string(),
        429 => "Terlalu banyak percobaan. Coba lagi nanti.".to_string(),
        code => format!("Server menolak permintaan (HTTP {code})."),
    }
}

async fn read_json<T: serde::de::DeserializeOwned>(resp: reqwest::Response) -> Result<T, String> {
    resp.json::<T>()
        .await
        .map_err(|_| "Jawaban server tidak bisa dibaca.".to_string())
}

async fn get_json<T: serde::de::DeserializeOwned>(
    base: &str,
    token: &str,
    path: &str,
    timeout: u64,
) -> Result<T, String> {
    let base = normalize_base(base)?;
    let resp = client(timeout)
        .get(format!("{base}{path}"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    if !resp.status().is_success() {
        return Err(error_text(resp).await);
    }
    read_json(resp).await
}

async fn post_json<B: serde::Serialize, T: serde::de::DeserializeOwned>(
    base: &str,
    token: &str,
    path: &str,
    body: &B,
    timeout: u64,
) -> Result<T, String> {
    let base = normalize_base(base)?;
    let resp = client(timeout)
        .post(format!("{base}{path}"))
        .bearer_auth(token)
        .json(body)
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    if !resp.status().is_success() {
        return Err(error_text(resp).await);
    }
    read_json(resp).await
}

pub async fn login(base: &str, username: &str, pin: &str) -> Result<LoginRes, String> {
    let base = normalize_base(base)?;
    let resp = client(NORMAL_TIMEOUT)
        .post(format!("{base}/api/login"))
        .json(&json!({ "username": username, "pin": pin }))
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    if !resp.status().is_success() {
        return Err(error_text(resp).await);
    }
    read_json(resp).await
}

pub async fn logout(base: &str, token: &str) {
    let Ok(base) = normalize_base(base) else {
        return;
    };
    let _ = client(5)
        .post(format!("{base}/api/logout"))
        .bearer_auth(token)
        .send()
        .await;
}

pub async fn change_pin(base: &str, token: &str, pin_baru: &str) -> Result<(), String> {
    let body = json!({ "pin_baru": pin_baru });
    post_empty_with_body(base, token, "/api/change-pin", &body).await
}

pub async fn bootstrap(base: &str, token: &str) -> Result<BootstrapRes, String> {
    get_json(base, token, "/api/bootstrap", NORMAL_TIMEOUT).await
}

pub async fn beranda(base: &str, token: &str) -> Result<BerandaRes, String> {
    get_json(base, token, "/api/beranda", NORMAL_TIMEOUT).await
}

pub async fn jadwal(base: &str, token: &str) -> Result<Vec<Jadwal>, String> {
    get_json(base, token, "/api/jadwal", NORMAL_TIMEOUT).await
}

pub async fn sesi(base: &str, token: &str, jadwal_id: &str) -> Result<SesiKelas, String> {
    get_json(
        base,
        token,
        &format!("/api/sesi/{jadwal_id}"),
        NORMAL_TIMEOUT,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn simpan_absensi(
    base: &str,
    token: &str,
    jadwal_id: &str,
    mode: ModeSesi,
    absensi: &[AbsensiSiswa],
    catatan: &str,
    materi_layanan: &str,
    catatan_umum: &str,
) -> Result<SesiKelas, String> {
    let body = json!({
        "mode": mode,
        "absensi": absensi,
        "catatan": catatan,
        "materi_layanan": materi_layanan,
        "catatan_umum": catatan_umum,
    });
    post_json(
        base,
        token,
        &format!("/api/sesi/{jadwal_id}/absensi"),
        &body,
        NORMAL_TIMEOUT,
    )
    .await
}

pub async fn koreksi_absensi(
    base: &str,
    token: &str,
    jadwal_id: &str,
    student_id: &str,
    status: StatusAbsensi,
    alasan: &str,
) -> Result<SesiKelas, String> {
    let body = json!({
        "student_id": student_id,
        "status": status,
        "alasan": alasan,
    });
    post_json(
        base,
        token,
        &format!("/api/sesi/{jadwal_id}/koreksi"),
        &body,
        NORMAL_TIMEOUT,
    )
    .await
}

pub async fn profil_siswa(base: &str, token: &str, id: &str) -> Result<ProfilSiswaRes, String> {
    get_json(base, token, &format!("/api/siswa/{id}"), NORMAL_TIMEOUT).await
}

#[allow(clippy::too_many_arguments)]
pub async fn simpan_nilai(
    base: &str,
    token: &str,
    student_id: &str,
    mapel: &str,
    tugas: Option<f32>,
    uts: Option<f32>,
    uas: Option<f32>,
    deskripsi: &str,
) -> Result<Nilai, String> {
    let body = json!({
        "student_id": student_id,
        "mapel": mapel,
        "tugas": tugas,
        "uts": uts,
        "uas": uas,
        "deskripsi": deskripsi,
    });
    post_json(base, token, "/api/nilai", &body, NORMAL_TIMEOUT).await
}

pub async fn setujui_deskripsi(base: &str, token: &str, nilai_id: &str) -> Result<Nilai, String> {
    post_json(
        base,
        token,
        &format!("/api/nilai/{nilai_id}/setujui-deskripsi"),
        &json!({}),
        NORMAL_TIMEOUT,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn koreksi_nilai(
    base: &str,
    token: &str,
    nilai_id: &str,
    tugas: Option<f32>,
    uts: Option<f32>,
    uas: Option<f32>,
    alasan: &str,
) -> Result<Nilai, String> {
    let body = json!({
        "tugas": tugas,
        "uts": uts,
        "uas": uas,
        "alasan": alasan,
    });
    post_json(
        base,
        token,
        &format!("/api/nilai/{nilai_id}/koreksi"),
        &body,
        NORMAL_TIMEOUT,
    )
    .await
}

pub async fn minta_koreksi_nilai(base: &str, token: &str, nilai_id: &str, alasan: &str) -> Result<(), String> {
    let body = json!({ "alasan": alasan });
    post_empty_with_body(
        base,
        token,
        &format!("/api/nilai/{nilai_id}/minta-koreksi"),
        &body,
    )
    .await
}

async fn post_empty_with_body<B: serde::Serialize>(
    base: &str,
    token: &str,
    path: &str,
    body: &B,
) -> Result<(), String> {
    let base = normalize_base(base)?;
    let resp = client(NORMAL_TIMEOUT)
        .post(format!("{base}{path}"))
        .bearer_auth(token)
        .json(body)
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    if !resp.status().is_success() {
        return Err(error_text(resp).await);
    }
    Ok(())
}

pub async fn rapor(base: &str, token: &str, student_id: &str) -> Result<Rapor, String> {
    get_json(
        base,
        token,
        &format!("/api/siswa/{student_id}/rapor"),
        NORMAL_TIMEOUT,
    )
    .await
}

pub async fn sahkan_rapor(base: &str, token: &str, student_id: &str) -> Result<Rapor, String> {
    post_json(
        base,
        token,
        &format!("/api/siswa/{student_id}/rapor/sahkan"),
        &json!({}),
        NORMAL_TIMEOUT,
    )
    .await
}

pub async fn saran_orbit(base: &str, token: &str) -> Result<Vec<SaranOrbit>, String> {
    get_json(base, token, "/api/saran-orbit", NORMAL_TIMEOUT).await
}

pub async fn setujui_saran(base: &str, token: &str, id: &str) -> Result<SaranOrbit, String> {
    post_json(
        base,
        token,
        &format!("/api/saran-orbit/{id}/setujui"),
        &json!({}),
        NORMAL_TIMEOUT,
    )
    .await
}

pub async fn edit_saran(
    base: &str,
    token: &str,
    id: &str,
    ringkasan: &str,
    alasan: &str,
) -> Result<SaranOrbit, String> {
    let body = json!({ "ringkasan": ringkasan, "alasan": alasan });
    post_json(
        base,
        token,
        &format!("/api/saran-orbit/{id}/edit"),
        &body,
        NORMAL_TIMEOUT,
    )
    .await
}

pub async fn tolak_saran(base: &str, token: &str, id: &str, alasan: &str) -> Result<SaranOrbit, String> {
    let body = json!({ "alasan": alasan });
    post_json(
        base,
        token,
        &format!("/api/saran-orbit/{id}/tolak"),
        &body,
        NORMAL_TIMEOUT,
    )
    .await
}

pub async fn tanya_orbit(
    base: &str,
    token: &str,
    pertanyaan: &str,
    student_id: Option<&str>,
) -> Result<TanyaOrbitRes, String> {
    let body = json!({ "pertanyaan": pertanyaan, "student_id": student_id });
    post_json(base, token, "/api/orbit/tanya", &body, AI_TIMEOUT).await
}

/// Panggilan agen bisa memakan beberapa iterasi tool-calling di server.
const AGENT_TIMEOUT: u64 = 120;

fn agent_error_message(status: u16) -> String {
    match status {
        503 => "AI belum dikonfigurasi. Hubungi admin untuk mengatur layanan AI.".to_string(),
        429 => "Batas permintaan tercapai. Coba lagi nanti.".to_string(),
        _ => "Permintaan Orbit Agent gagal diproses. Coba lagi.".to_string(),
    }
}

async fn agent_json_response(resp: reqwest::Response) -> Result<AgentResponse, String> {
    let status = resp.status();
    if status.is_success() {
        return read_json(resp).await;
    }
    let _ = resp.text().await;
    Err(agent_error_message(status.as_u16()))
}

async fn agent_post(
    base: &str,
    token: &str,
    path: &str,
    body: &serde_json::Value,
) -> Result<AgentResponse, String> {
    let base = normalize_base(base)?;
    let resp = client(AGENT_TIMEOUT)
        .post(format!("{base}{path}"))
        .bearer_auth(token)
        .json(body)
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    agent_json_response(resp).await
}

pub async fn agent_mulai(
    base: &str,
    token: &str,
    perintah: &str,
) -> Result<AgentResponse, String> {
    let body = json!({ "perintah": perintah });
    agent_post(base, token, "/api/orbit/agent", &body).await
}

pub async fn agent_status(
    base: &str,
    token: &str,
    run_id: &str,
) -> Result<AgentResponse, String> {
    let base = normalize_base(base)?;
    let resp = client(AGENT_TIMEOUT)
        .get(format!("{base}/api/orbit/agent/{run_id}"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    agent_json_response(resp).await
}

pub async fn agent_setujui(
    base: &str,
    token: &str,
    run_id: &str,
    step_id: &str,
) -> Result<AgentResponse, String> {
    agent_post(
        base,
        token,
        &format!("/api/orbit/agent/{run_id}/langkah/{step_id}/setujui"),
        &json!({}),
    )
    .await
}

pub async fn agent_edit(
    base: &str,
    token: &str,
    run_id: &str,
    step_id: &str,
    argumen: serde_json::Value,
    alasan: &str,
) -> Result<AgentResponse, String> {
    let body = json!({ "argumen": argumen, "alasan": alasan });
    agent_post(
        base,
        token,
        &format!("/api/orbit/agent/{run_id}/langkah/{step_id}/edit"),
        &body,
    )
    .await
}

pub async fn agent_tolak(
    base: &str,
    token: &str,
    run_id: &str,
    step_id: &str,
    alasan: &str,
) -> Result<AgentResponse, String> {
    let body = json!({ "alasan": alasan });
    agent_post(
        base,
        token,
        &format!("/api/orbit/agent/{run_id}/langkah/{step_id}/tolak"),
        &body,
    )
    .await
}

pub async fn ruang_bk(base: &str, token: &str) -> Result<RuangBkRes, String> {
    get_json(base, token, "/api/ruang-bk", NORMAL_TIMEOUT).await
}

pub async fn selesai_rencana(base: &str, token: &str, id: &str) -> Result<RencanaPendampingan, String> {
    post_json(
        base,
        token,
        &format!("/api/rencana-pendampingan/{id}/selesai"),
        &json!({}),
        NORMAL_TIMEOUT,
    )
    .await
}
