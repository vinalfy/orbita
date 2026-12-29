//! Jalankan server STARLORD di laptop:
//!   cargo run --manifest-path server/Cargo.toml
//! Env opsional:
//!   STARLORD_ADDR  (default 0.0.0.0:8787)
//!   STARLORD_DB    (default server/starlord.db)
//!   VIKEY_API_KEY, VIKEY_MODEL (untuk fitur AI; key tidak pernah dicetak)
//!   VIKEY_BASE_URL (opsional, default https://api.vikey.ai/v1)

use std::net::SocketAddr;

use starlord_server::{ai, open_database, router, AppState};

/// Lokasi config opencode di Windows/macOS/Linux: `~/.config/opencode/opencode.json`.
fn opencode_config_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from)?;
    let path = home.join(".config").join("opencode").join("opencode.json");
    if path.is_file() {
        Some(path)
    } else {
        None
    }
}

#[tokio::main]
async fn main() {
    let addr: SocketAddr = std::env::var("STARLORD_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:8787".to_string())
        .parse()
        .expect("STARLORD_ADDR tidak valid");
    let db_path = std::env::var("STARLORD_DB").unwrap_or_else(|_| {
        let exe_dir = std::env::current_dir().unwrap_or_default();
        exe_dir.join("server").join("starlord.db").to_string_lossy().to_string()
    });

    let conn = open_database(&db_path).expect("gagal membuka database");
    let env_key = std::env::var("VIKEY_API_KEY").ok().filter(|k| !k.trim().is_empty());
    let (api_key, key_source) = match env_key {
        Some(k) => (Some(k), "env VIKEY_API_KEY"),
        None => {
            let cfg_path = opencode_config_path();
            let key = cfg_path
                .as_ref()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|s| ai::opencode_api_key(&s));
            let source = if key.is_some() { "config opencode" } else { "tidak ada" };
            (key, source)
        }
    };
    let model = std::env::var("VIKEY_MODEL")
        .ok()
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| ai::DEFAULT_MODEL.to_string());
    let ai_base_url = std::env::var("VIKEY_BASE_URL")
        .ok()
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| ai::DEFAULT_BASE_URL.to_string());

    println!("STARLORD server: http://{addr}");
    println!("Database: {db_path}");
    let ai_status = match (&api_key, model.trim().is_empty()) {
        (Some(_), false) => format!("aktif (model {model}, base {ai_base_url}, key dari {key_source})"),
        (Some(_), true) => {
            "nonaktif (VIKEY_MODEL belum diatur; lihat GET https://api.vikey.ai/v1/models)".to_string()
        }
        (None, _) => "nonaktif (VIKEY_API_KEY belum diatur dan config opencode tidak ditemukan)".to_string(),
    };
    println!("AI: {ai_status}");
    println!("Akun contoh: guru/1111 (Guru Mapel), wali/2222 (Wali Kelas), bk/3333 (BK)");

    let state = AppState::new_with_base_url(conn, api_key, model, ai_base_url);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("gagal bind alamat");
    axum::serve(listener, router(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server berhenti dengan error");
}
