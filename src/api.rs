//! Klien HTTP ke server STARLORD lokal (Axum + SQLite di laptop).
//! Alamat server diatur pengguna di layar masuk (mis. http://10.0.2.2:8787 di emulator
//! atau http://<IP-Wi-Fi-laptop>:8787 di HP). Semua panggilan memakai token dari login.

use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use serde_json::json;

use crate::model::{AppData, Kasus, Kejadian, TindakLanjut};

pub const DEFAULT_SERVER_ANDROID: &str = "http://10.0.2.2:8787";
pub const DEFAULT_SERVER_DESKTOP: &str = "http://127.0.0.1:8787";

pub fn default_server_url() -> &'static str {
    if cfg!(target_os = "android") {
        DEFAULT_SERVER_ANDROID
    } else {
        DEFAULT_SERVER_DESKTOP
    }
}

/// Rapikan alamat server: tanpa spasi, ada skema http, tanpa garis miring di akhir.
pub fn normalize_base(input: &str) -> String {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    }
}

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct LoginRes {
    pub token: String,
    pub username: String,
    pub nama: String,
    pub role: String,
}

#[derive(Clone, Debug, Deserialize)]
#[allow(dead_code)]
pub struct BootstrapRes {
    pub role: String,
    pub nama: String,
    #[serde(default)]
    pub hari_ini: String,
    #[serde(flatten)]
    pub data: AppData,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AiRes {
    pub draft: String,
    pub label: String,
}

fn client(timeout_secs: u64) -> Client {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .unwrap_or_else(|_| Client::new())
}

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
    format!("Server menolak permintaan (HTTP {}).", status.as_u16())
}

async fn read_json<T: serde::de::DeserializeOwned>(resp: reqwest::Response) -> Result<T, String> {
    resp.json::<T>()
        .await
        .map_err(|_| "Jawaban server tidak bisa dibaca.".to_string())
}

pub async fn login(base: &str, username: &str, pin: &str) -> Result<LoginRes, String> {
    let base = normalize_base(base);
    if base.is_empty() {
        return Err("Alamat server belum diisi.".into());
    }
    let resp = client(15)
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
    let base = normalize_base(base);
    let _ = client(5)
        .post(format!("{base}/api/logout"))
        .bearer_auth(token)
        .send()
        .await;
}

pub async fn bootstrap(base: &str, token: &str) -> Result<BootstrapRes, String> {
    let base = normalize_base(base);
    let resp = client(15)
        .get(format!("{base}/api/bootstrap"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    if !resp.status().is_success() {
        return Err(error_text(resp).await);
    }
    read_json(resp).await
}

pub async fn create_kejadian(
    base: &str,
    token: &str,
    student_id: &str,
    jenis: &str,
    catatan: &str,
    perlu_tindak_lanjut: bool,
) -> Result<Kejadian, String> {
    let base = normalize_base(base);
    let resp = client(15)
        .post(format!("{base}/api/kejadian"))
        .bearer_auth(token)
        .json(&json!({
            "student_id": student_id,
            "jenis": jenis,
            "catatan": catatan,
            "perlu_tindak_lanjut": perlu_tindak_lanjut,
        }))
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    if !resp.status().is_success() {
        return Err(error_text(resp).await);
    }
    read_json(resp).await
}

pub async fn selesai_tindak_lanjut(base: &str, token: &str, id: &str) -> Result<TindakLanjut, String> {
    let base = normalize_base(base);
    let resp = client(15)
        .post(format!("{base}/api/tindak-lanjut/{id}/selesai"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    if !resp.status().is_success() {
        return Err(error_text(resp).await);
    }
    read_json(resp).await
}

pub async fn selesai_kasus(base: &str, token: &str, id: &str) -> Result<Kasus, String> {
    let base = normalize_base(base);
    let resp = client(15)
        .post(format!("{base}/api/kasus/{id}/selesai"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    if !resp.status().is_success() {
        return Err(error_text(resp).await);
    }
    read_json(resp).await
}

async fn ai_call(path: &str, base: &str, token: &str, student_id: &str) -> Result<AiRes, String> {
    let base = normalize_base(base);
    // AI bisa butuh beberapa detik; batas waktu lebih longgar dari panggilan biasa.
    let resp = client(70)
        .post(format!("{base}{path}"))
        .bearer_auth(token)
        .json(&json!({ "student_id": student_id }))
        .send()
        .await
        .map_err(|_| net_err(&base))?;
    if !resp.status().is_success() {
        return Err(error_text(resp).await);
    }
    read_json(resp).await
}

pub async fn ai_ringkasan(base: &str, token: &str, student_id: &str) -> Result<AiRes, String> {
    ai_call("/api/ai/ringkasan", base, token, student_id).await
}

pub async fn ai_pesan_orang_tua(base: &str, token: &str, student_id: &str) -> Result<AiRes, String> {
    ai_call("/api/ai/pesan-orang-tua", base, token, student_id).await
}
