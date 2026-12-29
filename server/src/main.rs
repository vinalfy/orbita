//! Jalankan server STARLORD di laptop:
//!   cargo run --manifest-path server/Cargo.toml
//! Env opsional:
//!   STARLORD_ADDR  (default 0.0.0.0:8787)
//!   STARLORD_DB    (default server/starlord.db)
//!   ANTHROPIC_API_KEY, ANTHROPIC_MODEL (untuk fitur AI)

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
    let api_key = std::env::var("ANTHROPIC_API_KEY").ok().filter(|k| !k.trim().is_empty());
    let model = std::env::var("ANTHROPIC_MODEL")
        .ok()
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| ai::DEFAULT_MODEL.to_string());

    println!("STARLORD server: http://{addr}");
    println!("Database: {db_path}");
    println!(
        "AI: {}",
        if api_key.is_some() {
            format!("aktif (model {model})")
        } else {
            "nonaktif (ANTHROPIC_API_KEY belum diatur)".to_string()
        }
    );
    println!("Akun contoh: guru/1111 (Guru Mapel), wali/2222 (Wali Kelas), bk/3333 (BK)");

    let state = AppState::new(conn, api_key, model);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("gagal bind alamat");
    axum::serve(listener, router(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server berhenti dengan error");
}
