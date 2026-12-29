//! Jalankan server Orbita di laptop:
//!   cargo run --manifest-path server/Cargo.toml
//! Env opsional:
//!   ORBITA_ADDR / STARLORD_ADDR   (default 0.0.0.0:8787)
//!   STARLORD_DB / ORBITA_DB       (default server/starlord.db)
//!   VIKEY_API_KEY                 (wajib untuk Tanya Orbit; tidak pernah dicetak)
//!   VIKEY_MODEL                   (wajib untuk Tanya Orbit; tanpa default)
//!   VIKEY_BASE_URL                (opsional, default https://api.vikey.ai/v1)
//!   ORBITA_ADMIN_TOKEN            (wajib untuk endpoint admin reset PIN/demo clock)
//!   ORBITA_DEMO_OFFSET_SECS       (opsional, offset demo clock dalam detik; default 0)

use std::net::SocketAddr;

use starlord_server::{ai, clock, open_database_at, router, AppState};

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

#[tokio::main]
async fn main() {
    let raw_addr = env_nonempty("ORBITA_ADDR")
        .or_else(|| env_nonempty("STARLORD_ADDR"))
        .unwrap_or_else(|| "0.0.0.0:8787".to_string());
    let addr: SocketAddr = raw_addr
        .parse()
        .expect("ORBITA_ADDR/STARLORD_ADDR tidak valid");
    let db_path = env_nonempty("ORBITA_DB")
        .or_else(|| env_nonempty("STARLORD_DB"))
        .unwrap_or_else(|| {
            let exe_dir = std::env::current_dir().unwrap_or_default();
            exe_dir.join("server").join("starlord.db").to_string_lossy().to_string()
        });

    let offset_secs: i64 = env_nonempty("ORBITA_DEMO_OFFSET_SECS")
        .map(|v| v.parse().expect("ORBITA_DEMO_OFFSET_SECS harus angka bulat"))
        .unwrap_or(0);
    let admin_token = env_nonempty("ORBITA_ADMIN_TOKEN");

    let seed_now = clock::real_now_unix().saturating_add(offset_secs);
    let conn = open_database_at(&db_path, seed_now).expect("gagal membuka database");
    let api_key = env_nonempty("VIKEY_API_KEY");
    let model = env_nonempty("VIKEY_MODEL").unwrap_or_else(|| ai::DEFAULT_MODEL.to_string());
    let ai_base_url = env_nonempty("VIKEY_BASE_URL").unwrap_or_else(|| ai::DEFAULT_BASE_URL.to_string());

    println!("Orbita server: http://{addr}");
    println!("Database: {db_path}");
    let ai_status = match (&api_key, model.trim().is_empty()) {
        (Some(_), false) => format!("aktif (model {model}, base {ai_base_url})"),
        (Some(_), true) => {
            "nonaktif (VIKEY_MODEL belum diatur; lihat GET https://api.vikey.ai/v1/models)".to_string()
        }
        (None, _) => "nonaktif (VIKEY_API_KEY belum diatur)".to_string(),
    };
    println!("AI: {ai_status}");
    println!(
        "Endpoint admin: {}",
        if admin_token.is_some() {
            "aktif (token dari env, tidak dicetak)"
        } else {
            "nonaktif (ORBITA_ADMIN_TOKEN belum diatur)"
        }
    );
    println!("Demo clock offset: {offset_secs} detik");
    println!("Akun contoh: siti/111111 (GuruMapel+WaliKelas), budi/222222 (GuruMapel, wajib ganti PIN), sari/333333 (BK)");

    let state = AppState::new_with_config(
        conn,
        api_key,
        model,
        ai_base_url,
        offset_secs,
        admin_token,
    );
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("gagal bind alamat");
    axum::serve(
        listener,
        router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server berhenti dengan error");
}
