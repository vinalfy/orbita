//! Jalankan server STARLORD di laptop:
//!   cargo run --manifest-path server/Cargo.toml
//! Env opsional:
//!   STARLORD_ADDR  (default 0.0.0.0:8787)
//!   STARLORD_DB    (default server/starlord.db)
//!   VIKEY_API_KEY  (wajib untuk fitur AI; hanya dari env, tidak pernah dicetak)
//!   VIKEY_MODEL    (wajib untuk fitur AI; ID dari GET https://api.vikey.ai/v1/models)
//!   VIKEY_BASE_URL (opsional, default https://api.vikey.ai/v1)

use std::net::SocketAddr;

use starlord_server::{ai, open_database, router, AppState};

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
    let api_key = std::env::var("VIKEY_API_KEY").ok().filter(|k| !k.trim().is_empty());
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
        (Some(_), false) => format!("aktif (model {model}, base {ai_base_url})"),
        (Some(_), true) => {
            "nonaktif (VIKEY_MODEL belum diatur; lihat GET https://api.vikey.ai/v1/models)".to_string()
        }
        (None, _) => "nonaktif (VIKEY_API_KEY belum diatur)".to_string(),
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
