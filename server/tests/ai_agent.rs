//! Test Tanya Orbit (Vikey mock, privasi, error), Orbit Agent (persetujuan,
//! edit/tolak, dedupe, evaluasi 2 minggu, penjaga kelengkapan), dan demo clock.

mod common;

use std::sync::{Arc, Mutex};

use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};

use common::{
    app_with, assert_no_counseling, json, login, login_settled, send, COUNSELING_MARKERS,
};
use starlord_server::{ai, open_database, test_state, AppState};

#[derive(Clone)]
struct Captured {
    auth: String,
    body: Value,
}

async fn start_mock_vikey(
    response_status: StatusCode,
    content: &'static str,
) -> (String, Arc<Mutex<Option<Captured>>>) {
    let captured: Arc<Mutex<Option<Captured>>> = Arc::new(Mutex::new(None));
    let cap = captured.clone();
    let app = Router::new().route(
        "/chat/completions",
        post(move |headers: HeaderMap, Json(body): Json<Value>| {
            let cap = cap.clone();
            async move {
                let auth = headers
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                *cap.lock().unwrap() = Some(Captured { auth, body });
                (
                    response_status,
                    Json(json!({
                        "id": "chatcmpl-uji",
                        "object": "chat.completion",
                        "model": "uji/model",
                        "choices": [{
                            "index": 0,
                            "message": { "role": "assistant", "content": content },
                            "finish_reason": "stop"
                        }]
                    })),
                )
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), captured)
}

fn ai_state(base: String) -> Arc<AppState> {
    let conn = open_database(":memory:").unwrap();
    let state = AppState::new_with_config(
        conn,
        Some("kunci-uji-rahasia".into()),
        "uji/model".into(),
        base,
        0,
        None,
    );
    state.clock.set_jam("08:00").unwrap();
    state
}

#[tokio::test]
async fn ai_tanpa_env_503_dan_deterministik_tetap_jalan() {
    let app = app_with(test_state());
    assert!(ai::DEFAULT_MODEL.trim().is_empty());

    let siti = login(&app, "siti", "111111").await;
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/orbit/tanya",
        Some(&siti),
        Some(json!({ "pertanyaan": "Siapa yang perlu perhatian?", "student_id": "s3" })),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let err = json(&body);
    assert!(err["error"].as_str().unwrap().contains("VIKEY_API_KEY"));
    assert!(err["error"].as_str().unwrap().contains("VIKEY_MODEL"));

    // Saran Orbit hasil template deterministik tetap tersedia tanpa AI.
    let (status, body) = send(&app, Method::GET, "/api/saran-orbit", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK);
    let list = json(&body);
    assert!(list.as_array().unwrap().iter().any(|s| s["id"] == "so1"));

    // Deskripsi template nilai juga tetap dibuat tanpa AI.
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/nilai",
        Some(&siti),
        Some(json!({
            "student_id": "s1", "mapel": "TIK",
            "tugas": 70, "uts": 70, "uas": 70, "deskripsi": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let nilai = json(&body);
    assert_eq!(nilai["label"], "Draf AI, periksa dulu");
    assert!(nilai["deskripsi"].as_str().unwrap().contains("TIK"));

    // Pertanyaan kosong ditolak validasi.
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/orbit/tanya",
        Some(&siti),
        Some(json!({ "pertanyaan": "   ", "student_id": null })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json(&body)["error"].as_str().unwrap().contains("Pertanyaan"));
}

#[tokio::test]
async fn ai_mock_anonim_nama_tanpa_konseling_dan_restore_nama() {
    let (base, captured) = start_mock_vikey(
        StatusCode::OK,
        "Siswa membutuhkan pendampingan belajar yang teratur.",
    )
    .await;
    let state = ai_state(base);
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;
    let hitung_tabel = |tables: &[&str]| -> Vec<i64> {
        let conn = state.db.lock().unwrap();
        tables
            .iter()
            .map(|t| {
                conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
                    .unwrap()
            })
            .collect()
    };
    let tabel_ubah = [
        "saran_orbit",
        "saran_riwayat",
        "rencana_pendampingan",
        "rujukan",
        "konseling",
        "absensi_sesi",
        "nilai",
        "nilai_riwayat",
    ];
    let sebelum_tanya = hitung_tabel(&tabel_ubah);

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/orbit/tanya",
        Some(&siti),
        Some(json!({
            "pertanyaan": "Bagaimana kondisi Cynthia dan apa yang bisa saya lakukan?",
            "student_id": "s1"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        hitung_tabel(&tabel_ubah),
        sebelum_tanya,
        "Tanya Orbit harus read-only tanpa mengubah tabel aplikasi"
    );
    let res = json(&body);
    assert_eq!(res["label"], "Draf AI, periksa dulu");
    let jawaban = res["jawaban"].as_str().unwrap();
    assert!(jawaban.contains("Cynthia"), "nama harus dikembalikan: {jawaban}");
    assert!(!jawaban.contains("Siswa"), "placeholder harus diganti: {jawaban}");
    assert_no_counseling(&body);

    let cap = captured.lock().unwrap().clone().expect("mock Vikey dipanggil");
    assert_eq!(cap.auth, "Bearer kunci-uji-rahasia");
    assert_eq!(cap.body["model"], "uji/model");
    assert_eq!(cap.body["messages"][0]["role"], "system");
    assert_eq!(cap.body["messages"][1]["role"], "user");
    let user = cap.body["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("Nama siswa: Siswa"), "{user}");
    assert!(user.contains("Kelas: XI-2"), "{user}");
    assert!(user.contains("Status Orbit"), "{user}");
    assert!(!user.contains("Cynthia"), "nama siswa tidak boleh dikirim: {user}");
    for marker in COUNSELING_MARKERS {
        assert!(!user.contains(marker), "catatan konseling bocor ke prompt: {marker}");
    }
    assert!(!user.to_lowercase().contains("penyesuaian belajar"));
}

#[tokio::test]
async fn ai_vikey_http_gagal_jadi_502_tanpa_membocorkan_kunci() {
    let (base, _) = start_mock_vikey(StatusCode::UNAUTHORIZED, "tidak dipakai").await;
    let app = app_with(ai_state(base));
    let siti = login(&app, "siti", "111111").await;
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/orbit/tanya",
        Some(&siti),
        Some(json!({ "pertanyaan": "Ringkas kondisi Vino", "student_id": "s3" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert!(body.contains("VIKEY_API_KEY"));
    assert!(!body.contains("kunci-uji-rahasia"));
    assert_prime_error_json(&body);
}

fn assert_prime_error_json(body: &str) {
    let v = json(body);
    assert!(v["error"].is_string(), "body harus error JSON: {body}");
}

#[tokio::test]
async fn orbit_agent_setujui_membuat_rencana_dan_rujukan_tanpa_duplikat() {
    let app = app_with(test_state());
    let siti = login(&app, "siti", "111111").await;
    let sari = login(&app, "sari", "333333").await;

    let (status, body) = send(&app, Method::GET, "/api/saran-orbit", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK);
    let list = json(&body);
    let ids: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["so1"]);

    let (status, body) = send(&app, Method::GET, "/api/beranda", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK);
    let beranda = json(&body);
    assert_eq!(beranda["saran_orbit"][0]["id"], "so1");
    assert_eq!(beranda["ringkasan_pagi"]["label"], "Ringkasan Orbit Agent");
    assert!(beranda["ringkasan_pagi"]["siswa_perlu_dicek"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s == "Vino"));

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/saran-orbit/so1/setujui",
        Some(&siti),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let saran = json(&body);
    assert_eq!(saran["status"], "Disetujui");
    assert_eq!(saran["riwayat"].as_array().unwrap().len(), 1);
    assert_eq!(saran["riwayat"][0]["aksi"], "Disetujui");
    assert_eq!(saran["riwayat"][0]["oleh"], "Bu Siti, S.Kom.");

    let (status, body) = send(&app, Method::POST, "/api/saran-orbit/so1/setujui", Some(&siti), Some(json!({}))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, body) = send(&app, Method::GET, "/api/siswa/s3", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK);
    let profil = json(&body);
    let plans = profil["rencana_pendampingan"].as_array().unwrap();
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0]["judul"], "Pendampingan Vino 2 minggu");
    assert_eq!(plans[0]["status"], "Berjalan");
    assert_eq!(plans[0]["selesai"], false);
    assert_eq!(plans[0]["dibuat_oleh"], "Bu Siti, S.Kom.");

    // Rujukan baru ada setelah persetujuan, dan hanya terlihat BK.
    let (_, body) = send(&app, Method::GET, "/api/ruang-bk", Some(&sari), None).await;
    let ruang = json(&body);
    let rujukan = ruang["rujukan"].as_array().unwrap();
    assert_eq!(rujukan.len(), 1);
    assert_eq!(rujukan[0]["student_id"], "s3");
    assert_eq!(rujukan[0]["student_nama"], "Vino");
    assert_eq!(rujukan[0]["pengirim"], "Bu Siti, S.Kom.");
    assert_eq!(rujukan[0]["alasan"], "Alpa berulang dan nilai turun");
    assert_eq!(rujukan[0]["status"], "Baru");
    assert_eq!(ruang["rencana_pendampingan"].as_array().unwrap().len(), 1);

    // Tick agen berulang tidak membuat saran/rencana duplikat.
    for _ in 0..2 {
        let (_, body) = send(&app, Method::GET, "/api/saran-orbit", Some(&siti), None).await;
        let list = json(&body);
        assert_eq!(
            list.as_array().unwrap().iter().filter(|s| s["student_id"] == "s3").count(),
            1
        );
    }
    let (_, body) = send(&app, Method::GET, "/api/siswa/s3", Some(&siti), None).await;
    assert_eq!(json(&body)["rencana_pendampingan"].as_array().unwrap().len(), 1);

    // Siti tidak boleh memutuskan saran untuk mapel yang bukan miliknya.
    let (status, body) = send(&app, Method::POST, "/api/saran-orbit/so2/setujui", Some(&siti), Some(json!({}))).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    // Budi (GuruMapel Matematika) melihat dan menyetujui so2; tanpa rujukan.
    let budi = login_settled(&app, "budi", "222222", "654321").await;
    let (status, body) = send(&app, Method::GET, "/api/saran-orbit", Some(&budi), None).await;
    assert_eq!(status, StatusCode::OK);
    let list = json(&body);
    let ids: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["so2"]);
    let (status, body) = send(&app, Method::POST, "/api/saran-orbit/so2/setujui", Some(&budi), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["status"], "Disetujui");

    let (_, body) = send(&app, Method::GET, "/api/siswa/s4", Some(&budi), None).await;
    let profil_kemal = json(&body);
    let plans = profil_kemal["rencana_pendampingan"].as_array().unwrap();
    assert_eq!(plans.len(), 1);
    assert!(plans[0]["judul"].as_str().unwrap().contains("Kemal"));
    let (_, body) = send(&app, Method::GET, "/api/ruang-bk", Some(&sari), None).await;
    assert_eq!(json(&body)["rujukan"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn orbit_agent_edit_dan_tolak_dengan_riwayat() {
    let app = app_with(test_state());
    let siti = login(&app, "siti", "111111").await;
    let sari = login(&app, "sari", "333333").await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/saran-orbit/so1/edit",
        Some(&siti),
        Some(json!({ "ringkasan": "   ", "alasan": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/saran-orbit/so1/edit",
        Some(&siti),
        Some(json!({ "ringkasan": "Ringkasan hasil edit wali", "alasan": "Disesuaikan wali" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let edited = json(&body);
    assert_eq!(edited["status"], "Diedit");
    assert_eq!(edited["ringkasan"], "Ringkasan hasil edit wali");
    assert_eq!(edited["alasan_keputusan"], "Disesuaikan wali");
    assert_eq!(edited["riwayat"][0]["aksi"], "Diedit");
    assert_eq!(edited["riwayat"][0]["teks"], "Ringkasan hasil edit wali");
    assert_eq!(edited["riwayat"][0]["alasan"], "Disesuaikan wali");

    let (_, body) = send(&app, Method::GET, "/api/siswa/s3", Some(&siti), None).await;
    assert_eq!(json(&body)["rencana_pendampingan"].as_array().unwrap().len(), 1);
    let (_, body) = send(&app, Method::GET, "/api/ruang-bk", Some(&sari), None).await;
    assert_eq!(json(&body)["rujukan"].as_array().unwrap().len(), 1);

    // Penolakan wajib alasan dan tidak membuat rencana/rujukan.
    let app2 = app_with(test_state());
    let siti2 = login(&app2, "siti", "111111").await;
    let (status, body) = send(
        &app2,
        Method::POST,
        "/api/saran-orbit/so1/tolak",
        Some(&siti2),
        Some(json!({ "alasan": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, body) = send(
        &app2,
        Method::POST,
        "/api/saran-orbit/so1/tolak",
        Some(&siti2),
        Some(json!({ "alasan": "Belum perlu saat ini" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rejected = json(&body);
    assert_eq!(rejected["status"], "Ditolak");
    assert_eq!(rejected["alasan_keputusan"], "Belum perlu saat ini");
    assert_eq!(rejected["riwayat"][0]["aksi"], "Ditolak");
    assert_eq!(rejected["riwayat"][0]["alasan"], "Belum perlu saat ini");

    let (_, body) = send(&app2, Method::GET, "/api/siswa/s3", Some(&siti2), None).await;
    assert_eq!(json(&body)["rencana_pendampingan"].as_array().unwrap().len(), 0);
    let sari2 = login(&app2, "sari", "333333").await;
    let (_, body) = send(&app2, Method::GET, "/api/ruang-bk", Some(&sari2), None).await;
    assert_eq!(json(&body)["rujukan"].as_array().unwrap().len(), 0);

    // Dedupe: tick berikut tidak langsung membuat saran baru untuk siswa yang sama.
    for _ in 0..2 {
        let (_, body) = send(&app2, Method::GET, "/api/saran-orbit", Some(&siti2), None).await;
        assert_eq!(json(&body).as_array().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn orbit_agent_evaluasi_dua_minggu_dan_selesai_rencana() {
    let state = test_state();
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;

    let (status, body) = send(&app, Method::POST, "/api/saran-orbit/so1/setujui", Some(&siti), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // Majukan demo clock 14 hari + 1 menit dari waktu demo saat ini.
    let base = state.clock.offset();
    state.clock.set_offset(base + 14 * 86_400 + 60);

    let (status, body) = send(&app, Method::GET, "/api/saran-orbit", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let list = json(&body);
    let evaluasi: Vec<Value> = list
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| {
            s["student_id"] == "s3"
                && s["ringkasan"].as_str().unwrap_or("").contains("Evaluasi 2 minggu")
        })
        .cloned()
        .collect();
    assert_eq!(evaluasi.len(), 1, "evaluasi harus dibuat sekali: {body}");
    let eval_id = evaluasi[0]["id"].as_str().unwrap().to_string();
    assert_eq!(evaluasi[0]["status"], "Menunggu");
    assert_eq!(evaluasi[0]["kelas"], "XI-2");

    // Tick idempoten: tidak membuat evaluasi kedua.
    let (_, body) = send(&app, Method::GET, "/api/saran-orbit", Some(&siti), None).await;
    let again = json(&body);
    let count = again
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["ringkasan"].as_str().unwrap_or("").contains("Evaluasi 2 minggu"))
        .count();
    assert_eq!(count, 1);

    // Menyetujui evaluasi yang merekomendasikan selesai menutup rencana lama.
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/api/saran-orbit/{eval_id}/setujui"),
        Some(&siti),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, body) = send(&app, Method::GET, "/api/siswa/s3", Some(&siti), None).await;
    let plans = json(&body)["rencana_pendampingan"].as_array().unwrap().clone();
    let old_plan = plans
        .iter()
        .find(|p| p["judul"] == "Pendampingan Vino 2 minggu")
        .unwrap();
    assert_eq!(old_plan["selesai"], true);
    assert_eq!(old_plan["status"], "Selesai");
}

#[tokio::test]
async fn orbit_agent_penjaga_kelengkapan_dan_dedupe_guru_sekaligus_wali() {
    let state = test_state();
    state.clock.set_jam("11:00").unwrap();
    let app = app_with(state);
    let siti = login(&app, "siti", "111111").await;
    let sari = login(&app, "sari", "333333").await;
    let budi = login_settled(&app, "budi", "222222", "654321").await;

    // Semua sesi hari ini sudah selesai tanpa absensi -> pengingat kelengkapan
    // untuk masing-masing guru, sekali saja.
    for (token, mapel) in [(&siti, "TIK"), (&sari, "Bimbingan Konseling"), (&budi, "Matematika")] {
        let (status, body) = send(&app, Method::GET, "/api/saran-orbit", Some(token), None).await;
        assert_eq!(status, StatusCode::OK);
        let list = json(&body);
        let count = list
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| {
                s["ringkasan"]
                    .as_str()
                    .unwrap_or("")
                    .contains(&format!("Absensi {mapel}"))
            })
            .count();
        assert_eq!(count, 1, "{mapel}: {body}");
        let (_, body2) = send(&app, Method::GET, "/api/saran-orbit", Some(token), None).await;
        let count2 = json(&body2)
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| {
                s["ringkasan"]
                    .as_str()
                    .unwrap_or("")
                    .contains(&format!("Absensi {mapel}"))
            })
            .count();
        assert_eq!(count2, 1, "pengingat {mapel} tidak boleh dobel");
    }

    // Dedupe saat guru mapel sekaligus wali kelas: penurunan satu mapel
    // menghasilkan satu saran yang tetap terlihat oleh guru yang sama.
    let app2 = app_with(test_state());
    let siti2 = login(&app2, "siti", "111111").await;
    let (status, body) = send(
        &app2,
        Method::POST,
        "/api/nilai",
        Some(&siti2),
        Some(json!({
            "student_id": "s1", "mapel": "TIK",
            "tugas": 60, "uts": 60, "uas": 60, "deskripsi": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    for _ in 0..2 {
        let (_, body) = send(&app2, Method::GET, "/api/saran-orbit", Some(&siti2), None).await;
        let list = json(&body);
        let count = list
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| {
                s["student_id"] == "s1"
                    && s["ringkasan"]
                        .as_str()
                        .unwrap_or("")
                        .contains("penurunan nilai TIK")
            })
            .count();
        assert_eq!(count, 1, "saran mapel tidak boleh dobel: {body}");
    }
}
