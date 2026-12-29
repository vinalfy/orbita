//! Test Orbit Agent tool-calling: approval gate, tolak, idempotensi 409,
//! otorisasi peran, alias siswa, isolasi konseling, error Vikey, sentinel key,
//! fallback JSON, rate limit, dan batas ukuran rencana.

mod common;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use rusqlite::params;
use serde_json::{json, Value};

use common::{app_with, json, login, login_settled, send, send_with_headers, COUNSELING_MARKERS};
use starlord_server::{open_database, AppState};

#[derive(Clone, Debug)]
struct MockResponse {
    status: StatusCode,
    body: Value,
}

#[derive(Clone, Debug)]
struct Captured {
    auth: String,
    body: Value,
}

struct MockState {
    responses: Mutex<VecDeque<MockResponse>>,
    captured: Mutex<Vec<Captured>>,
}

async fn start_mock(responses: Vec<MockResponse>) -> (String, Arc<MockState>) {
    let state = Arc::new(MockState {
        responses: Mutex::new(responses.into_iter().collect()),
        captured: Mutex::new(Vec::new()),
    });
    let st = state.clone();
    let app = Router::new().route(
        "/chat/completions",
        post(move |headers: HeaderMap, Json(body): Json<Value>| {
            let st = st.clone();
            async move {
                let auth = headers
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                st.captured.lock().unwrap().push(Captured { auth, body });
                let resp = st
                    .responses
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or(MockResponse {
                        status: StatusCode::INTERNAL_SERVER_ERROR,
                        body: json!({ "error": "mock queue habis" }),
                    });
                (resp.status, Json(resp.body))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), state)
}

fn tool_calls(calls: &[(&str, Value)]) -> MockResponse {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let arr: Vec<Value> = calls
        .iter()
        .map(|(name, args)| {
            let id = NEXT.fetch_add(1, Ordering::SeqCst);
            json!({
                "id": format!("call_{id}"),
                "type": "function",
                "function": { "name": name, "arguments": args.to_string() }
            })
        })
        .collect();
    MockResponse {
        status: StatusCode::OK,
        body: json!({
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": Value::Null,
                    "tool_calls": arr
                },
                "finish_reason": "tool_calls"
            }]
        }),
    }
}

fn content_response(text: &str) -> MockResponse {
    MockResponse {
        status: StatusCode::OK,
        body: json!({
            "choices": [{
                "index": 0,
                "message": { "role": "assistant", "content": text },
                "finish_reason": "stop"
            }]
        }),
    }
}

fn raw_response(status: StatusCode, body: Value) -> MockResponse {
    MockResponse { status, body }
}

fn ai_state(base: String, key: &str) -> Arc<AppState> {
    let conn = open_database(":memory:").unwrap();
    let state = AppState::new_with_config(
        conn,
        Some(key.to_string()),
        "uji/model".to_string(),
        base,
        0,
        None,
    );
    state.clock.set_jam("08:00").unwrap();
    state
}

fn count_rows(state: &AppState, table: &str) -> i64 {
    let conn = state.db.lock().unwrap();
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn nilai_tugas(state: &AppState, student_id: &str, mapel: &str) -> f64 {
    let conn = state.db.lock().unwrap();
    conn.query_row(
        "SELECT tugas FROM nilai WHERE student_id = ?1 AND mapel = ?2",
        params![student_id, mapel],
        |r| r.get(0),
    )
    .unwrap()
}

async fn mulai_agent(app: &Router, token: &str, perintah: &str) -> (StatusCode, Value) {
    let (status, body) = send(
        app,
        Method::POST,
        "/api/orbit/agent",
        Some(token),
        Some(json!({ "perintah": perintah })),
    )
    .await;
    (status, json(&body))
}

async fn setujui(app: &Router, token: &str, run_id: &str, step_id: &str) -> (StatusCode, String) {
    send(
        app,
        Method::POST,
        &format!("/api/orbit/agent/{run_id}/langkah/{step_id}/setujui"),
        Some(token),
        None,
    )
    .await
}

async fn tolak(
    app: &Router,
    token: &str,
    run_id: &str,
    step_id: &str,
    alasan: &str,
) -> (StatusCode, String) {
    send(
        app,
        Method::POST,
        &format!("/api/orbit/agent/{run_id}/langkah/{step_id}/tolak"),
        Some(token),
        Some(json!({ "alasan": alasan })),
    )
    .await
}

async fn edit(
    app: &Router,
    token: &str,
    run_id: &str,
    step_id: &str,
    argumen: Value,
    alasan: &str,
) -> (StatusCode, String) {
    send(
        app,
        Method::POST,
        &format!("/api/orbit/agent/{run_id}/langkah/{step_id}/edit"),
        Some(token),
        Some(json!({ "argumen": argumen, "alasan": alasan })),
    )
    .await
}

fn rencana_args(student: &str, judul: &str) -> Value {
    json!({
        "student_id": student,
        "judul": judul,
        "deskripsi": format!("Deskripsi {judul}")
    })
}

// 1. DB tidak berubah sebelum approval, berubah setelah approval.
#[tokio::test]
async fn approval_gate_menahan_perubahan_db_sampai_disetujui() {
    let (base, mock) = start_mock(vec![tool_calls(&[(
        "buat_rencana_pendampingan",
        rencana_args("S1", "Rencana uji"),
    )])])
    .await;
    let state = ai_state(base, "kunci-uji-rahasia");
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;

    let before = count_rows(&state, "rencana_pendampingan");
    let (status, v) = mulai_agent(&app, &siti, "Buat rencana pendampingan untuk Cynthia").await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "MenungguPersetujuan");
    assert_eq!(v["langkah"].as_array().unwrap().len(), 1);
    let l = &v["langkah"][0];
    assert_eq!(l["nama_tool"], "buat_rencana_pendampingan");
    assert_eq!(l["jenis"], "Tulis");
    assert_eq!(l["butuh_persetujuan"], true);
    assert_eq!(l["status"], "MenungguPersetujuan");
    assert_eq!(l["argumen"]["student_id"], "s1");
    assert_eq!(l["hasil"], Value::Null);
    let run_id = v["run_id"].as_str().unwrap().to_string();
    let step_id = l["id"].as_str().unwrap().to_string();
    assert_eq!(
        count_rows(&state, "rencana_pendampingan"),
        before,
        "tabel rencana tidak boleh berubah sebelum approval"
    );

    let (st, body) = send(
        &app,
        Method::GET,
        &format!("/api/orbit/agent/{run_id}"),
        Some(&siti),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let vg = json(&body);
    assert_eq!(vg["status"], "MenungguPersetujuan");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before);

    let (st, body) = setujui(&app, &siti, &run_id, &step_id).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let va = json(&body);
    assert_eq!(va["status"], "Selesai");
    assert_eq!(va["langkah"][0]["status"], "Selesai");
    assert!(va["langkah"][0]["hasil"]["rencana_id"].as_str().is_some());
    assert_eq!(va["persetujuan"][0]["keputusan"], "Setujui");
    assert_eq!(va["persetujuan"][0]["langkah_id"], step_id);
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before + 1);
    let tersimpan: i64 = {
        let conn = state.db.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM rencana_pendampingan WHERE student_id = 's1' AND judul = 'Rencana uji'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(tersimpan, 1);

    let audit: i64 = {
        let conn = state.db.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM audit_log
             WHERE detail LIKE ?1 AND detail LIKE ?2",
            params![
                format!("%run_id={run_id}%"),
                format!("%langkah_id={step_id}%")
            ],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert!(audit >= 1, "audit harus memuat run_id dan langkah_id");

    let cap = mock.captured.lock().unwrap();
    assert_eq!(cap.len(), 1);
    assert_eq!(cap[0].auth, "Bearer kunci-uji-rahasia");
}

// 2. Tolak tidak mengeksekusi apa pun, alasan wajib, run Ditolak.
#[tokio::test]
async fn tolak_wajib_alasan_dan_tidak_mengeksekusi() {
    let (base, _mock) = start_mock(vec![tool_calls(&[(
        "buat_rencana_pendampingan",
        rencana_args("S1", "Rencana ditolak"),
    )])])
    .await;
    let state = ai_state(base, "kunci-uji-rahasia");
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;
    let before = count_rows(&state, "rencana_pendampingan");

    let (status, v) = mulai_agent(&app, &siti, "Buat rencana lalu saya tolak").await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "MenungguPersetujuan");
    let run_id = v["run_id"].as_str().unwrap().to_string();
    let step_id = v["langkah"][0]["id"].as_str().unwrap().to_string();

    let (st, body) = tolak(&app, &siti, &run_id, &step_id, "   ").await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before);

    let (st, body) = tolak(&app, &siti, &run_id, &step_id, "Tidak sesuai kondisi").await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let vd = json(&body);
    assert_eq!(vd["status"], "Ditolak");
    assert_eq!(vd["langkah"][0]["status"], "Ditolak");
    assert_eq!(vd["persetujuan"][0]["keputusan"], "Tolak");
    assert_eq!(vd["persetujuan"][0]["alasan"], "Tidak sesuai kondisi");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before);
}

// 3. Approval ulang / edit setelah diputuskan / setujui langkah ditolak -> 409.
#[tokio::test]
async fn keputusan_ulang_409_dan_tidak_menambah_baris() {
    let (base, _mock) = start_mock(vec![
        tool_calls(&[(
            "buat_rencana_pendampingan",
            rencana_args("S1", "Rencana idempoten"),
        )]),
        tool_calls(&[(
            "buat_rencana_pendampingan",
            rencana_args("S2", "Rencana ditolak"),
        )]),
    ])
    .await;
    let state = ai_state(base, "kunci-uji-rahasia");
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;
    let before = count_rows(&state, "rencana_pendampingan");

    let (st, v) = mulai_agent(&app, &siti, "Rencana pertama").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let run1 = v["run_id"].as_str().unwrap().to_string();
    let step1 = v["langkah"][0]["id"].as_str().unwrap().to_string();
    let (st, body) = setujui(&app, &siti, &run1, &step1).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before + 1);

    let (st, body) = setujui(&app, &siti, &run1, &step1).await;
    assert_eq!(st, StatusCode::CONFLICT, "{body}");
    assert_eq!(json(&body)["error"], "Langkah sudah diputuskan.");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before + 1);

    let (st, body) = edit(
        &app,
        &siti,
        &run1,
        &step1,
        rencana_args("S1", "Edit terlambat"),
        "coba edit",
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{body}");
    assert_eq!(json(&body)["error"], "Langkah sudah diputuskan.");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before + 1);

    let (st, v2) = mulai_agent(&app, &siti, "Rencana kedua").await;
    assert_eq!(st, StatusCode::OK, "{v2}");
    let run2 = v2["run_id"].as_str().unwrap().to_string();
    let step2 = v2["langkah"][0]["id"].as_str().unwrap().to_string();
    let (st, body) = tolak(&app, &siti, &run2, &step2, "Tidak perlu").await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["status"], "Ditolak");

    let (st, body) = setujui(&app, &siti, &run2, &step2).await;
    assert_eq!(st, StatusCode::CONFLICT, "{body}");
    assert_eq!(json(&body)["error"], "Langkah sudah diputuskan.");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before + 1);

    let persetujuan: i64 = {
        let conn = state.db.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM agent_persetujuan WHERE run_id = ?1",
            params![run1],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(persetujuan, 1, "approval ulang tidak boleh menambah riwayat");
}

// 4. Otorisasi peran dan cakupan tiap tool tulis.
#[tokio::test]
async fn otorisasi_peran_dan_cakupan_tool_tulis() {
    let responses = vec![
        // 0 siti: koreksi nilai Matematika (bukan mapel yang diajar)
        tool_calls(&[(
            "usul_koreksi_nilai",
            json!({
                "student_id": "S1",
                "mapel": "Matematika",
                "tugas": 91,
                "alasan": "Uji otorisasi mapel"
            }),
        )]),
        // 1 siti: koreksi absensi sesi j1 miliknya (berlangsung 08:00)
        tool_calls(&[(
            "usul_koreksi_absensi",
            json!({
                "jadwal_id": "j1",
                "student_id": "S2",
                "status": "Sakit",
                "alasan": "Koreksi absensi uji"
            }),
        )]),
        // 2 siti: catatan konseling (bukan BK)
        tool_calls(&[(
            "usul_catatan_konseling",
            json!({
                "student_id": "S1",
                "topik": "Topik terlarang",
                "isi": "Isi terlarang"
            }),
        )]),
        // 3 siti: kirim rujukan BK untuk siswa kelas walinya
        tool_calls(&[(
            "kirim_rujukan_bk",
            json!({
                "student_id": "S3",
                "alasan": "Perlu rujukan uji",
                "catatan": "Catatan rujukan uji"
            }),
        )]),
        // 4 budi: koreksi nilai Matematika (pengampu)
        tool_calls(&[(
            "usul_koreksi_nilai",
            json!({
                "student_id": "S4",
                "mapel": "Matematika",
                "tugas": 95,
                "alasan": "Koreksi nilai uji"
            }),
        )]),
        // 5 budi: koreksi absensi sesi j1 milik siti
        tool_calls(&[(
            "usul_koreksi_absensi",
            json!({
                "jadwal_id": "j1",
                "student_id": "S2",
                "status": "Izin",
                "alasan": "Coba sesi guru lain"
            }),
        )]),
        // 6 sari: koreksi nilai (bukan GuruMapel)
        tool_calls(&[(
            "usul_koreksi_nilai",
            json!({
                "student_id": "S1",
                "mapel": "Matematika",
                "tugas": 99,
                "alasan": "BK tidak boleh"
            }),
        )]),
        // 7 sari: catatan konseling (BK)
        tool_calls(&[(
            "usul_catatan_konseling",
            json!({
                "student_id": "S1",
                "topik": "Topik baru uji",
                "isi": "Isi baru uji"
            }),
        )]),
        // 8 sari: kirim rujukan BK (bukan pengampu/wali)
        tool_calls(&[(
            "kirim_rujukan_bk",
            json!({
                "student_id": "S1",
                "alasan": "BK bukan pengampu"
            }),
        )]),
        // 9 sari: buat rencana pendampingan (BK semua siswa)
        tool_calls(&[(
            "buat_rencana_pendampingan",
            rencana_args("S1", "Rencana BK uji"),
        )]),
    ];
    let (base, _mock) = start_mock(responses).await;
    let state = ai_state(base, "kunci-uji-rahasia");
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;
    let budi = login_settled(&app, "budi", "222222", "222333").await;
    let sari = login(&app, "sari", "333333").await;

    // 0. siti koreksi nilai Matematika: peran GuruMapel lolos planner, cakupan gagal saat eksekusi.
    let tugas_s4_awal = nilai_tugas(&state, "s4", "Matematika");
    let (st, v) = mulai_agent(&app, &siti, "Koreksi nilai Matematika S1").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "MenungguPersetujuan");
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][0]["id"].as_str().unwrap().to_string();
    let (st, body) = setujui(&app, &siti, &run, &step).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(nilai_tugas(&state, "s4", "Matematika"), tugas_s4_awal);
    let (st, body) = send(
        &app,
        Method::GET,
        &format!("/api/orbit/agent/{run}"),
        Some(&siti),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let vr = json(&body);
    assert_eq!(vr["status"], "Gagal");
    assert_eq!(vr["langkah"][0]["status"], "Gagal");

    // 1. siti koreksi absensi j1 berhasil.
    let absensi_awal = count_rows(&state, "absensi_sesi");
    let (st, v) = mulai_agent(&app, &siti, "Koreksi absensi j1 S2").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][0]["id"].as_str().unwrap().to_string();
    let (st, body) = setujui(&app, &siti, &run, &step).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["status"], "Selesai");
    assert_eq!(count_rows(&state, "absensi_sesi"), absensi_awal + 1);

    // 2. siti catatan konseling: ditolak peran di planner, 403, tidak ada perubahan.
    let konseling_awal = count_rows(&state, "konseling");
    let (st, body) = send(
        &app,
        Method::POST,
        "/api/orbit/agent",
        Some(&siti),
        Some(json!({ "perintah": "Tambah catatan konseling S1" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(count_rows(&state, "konseling"), konseling_awal);

    // 3. siti kirim rujukan BK untuk siswa walinya berhasil.
    let rujukan_awal = count_rows(&state, "rujukan");
    let (st, v) = mulai_agent(&app, &siti, "Rujuk S3 ke BK").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][0]["id"].as_str().unwrap().to_string();
    let (st, body) = setujui(&app, &siti, &run, &step).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(count_rows(&state, "rujukan"), rujukan_awal + 1);

    // 4. budi koreksi nilai Matematika S4 berhasil.
    let (st, v) = mulai_agent(&app, &budi, "Koreksi nilai Matematika S4").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][0]["id"].as_str().unwrap().to_string();
    let (st, body) = setujui(&app, &budi, &run, &step).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["status"], "Selesai");
    assert_eq!(nilai_tugas(&state, "s4", "Matematika"), 95.0);

    // 5. budi koreksi absensi j1 (milik siti): 403, tabel absensi tidak berubah.
    let absensi_sebelum = count_rows(&state, "absensi_sesi");
    let (st, v) = mulai_agent(&app, &budi, "Koreksi absensi j1 S2").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][0]["id"].as_str().unwrap().to_string();
    let (st, body) = setujui(&app, &budi, &run, &step).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(count_rows(&state, "absensi_sesi"), absensi_sebelum);

    // 6. sari koreksi nilai: 403 di planner, nilai tidak berubah.
    let (st, body) = send(
        &app,
        Method::POST,
        "/api/orbit/agent",
        Some(&sari),
        Some(json!({ "perintah": "Koreksi nilai S1" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(nilai_tugas(&state, "s4", "Matematika"), 95.0);

    // 7. sari catatan konseling berhasil.
    let konseling_sebelum = count_rows(&state, "konseling");
    let (st, v) = mulai_agent(&app, &sari, "Tambah catatan konseling S1").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][0]["id"].as_str().unwrap().to_string();
    let (st, body) = setujui(&app, &sari, &run, &step).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(count_rows(&state, "konseling"), konseling_sebelum + 1);
    let topik_baru: i64 = {
        let conn = state.db.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM konseling WHERE student_id = 's1' AND topik = 'Topik baru uji'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(topik_baru, 1);

    // 8. sari kirim rujukan BK: 403 di planner.
    let rujukan_sebelum = count_rows(&state, "rujukan");
    let (st, body) = send(
        &app,
        Method::POST,
        "/api/orbit/agent",
        Some(&sari),
        Some(json!({ "perintah": "Rujuk S1 ke BK" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(count_rows(&state, "rujukan"), rujukan_sebelum);

    // 9. sari buat rencana pendampingan berhasil.
    let rencana_sebelum = count_rows(&state, "rencana_pendampingan");
    let (st, v) = mulai_agent(&app, &sari, "Buat rencana pendampingan S1").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][0]["id"].as_str().unwrap().to_string();
    let (st, body) = setujui(&app, &sari, &run, &step).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(
        count_rows(&state, "rencana_pendampingan"),
        rencana_sebelum + 1
    );
}

// 5. Nama siswa tidak bocor ke prompt Vikey; alias S1 dipetakan ke student_id asli.
#[tokio::test]
async fn alias_siswa_tidak_membocorkan_nama_dan_tetap_eksekusi() {
    let (base, mock) = start_mock(vec![
        tool_calls(&[("cari_siswa", json!({ "kata_kunci": "S1" }))]),
        tool_calls(&[(
            "buat_rencana_pendampingan",
            rencana_args("S1", "Rencana alias"),
        )]),
    ])
    .await;
    let state = ai_state(base, "kunci-uji-rahasia");
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;
    let rencana_awal = count_rows(&state, "rencana_pendampingan");

    let (st, v) = mulai_agent(&app, &siti, "Cari Cynthia lalu buat rencana untuknya").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "MenungguPersetujuan");
    assert_eq!(v["langkah"].as_array().unwrap().len(), 2);
    assert_eq!(v["langkah"][0]["nama_tool"], "cari_siswa");
    assert_eq!(v["langkah"][0]["status"], "Selesai");
    assert_eq!(v["langkah"][1]["argumen"]["student_id"], "s1");
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][1]["id"].as_str().unwrap().to_string();

    let nama_siswa = [
        "Cynthia", "Villa", "Vino", "Kemal", "Aisyah", "Bima", "Citra", "Dimas",
    ];
    {
        let cap = mock.captured.lock().unwrap();
        assert_eq!(cap.len(), 2, "harus ada dua panggilan model");
        for c in cap.iter() {
            assert!(c.body.get("tools").is_some());
            let teks = c.body.to_string();
            for nama in nama_siswa {
                assert!(!teks.contains(nama), "nama {nama} bocor ke Vikey: {teks}");
            }
            assert!(teks.contains("S1"), "alias S1 harus dipakai: {teks}");
        }
        let kedua = cap[1].body.to_string();
        assert!(kedua.contains("tool"), "hasil tool harus dikirim balik");
    }

    let (st, body) = setujui(&app, &siti, &run, &step).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["status"], "Selesai");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), rencana_awal + 1);
    let tersimpan: i64 = {
        let conn = state.db.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM rencana_pendampingan WHERE student_id = 's1' AND judul = 'Rencana alias'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(tersimpan, 1);
}

// 6. Data konseling tidak pernah masuk prompt Vikey.
#[tokio::test]
async fn konseling_tidak_pernah_masuk_prompt_vikey() {
    let (base, mock) = start_mock(vec![
        tool_calls(&[("ringkasan_siswa", json!({ "student_id": "S1" }))]),
        content_response("Ringkasan selesai."),
    ])
    .await;
    let state = ai_state(base, "kunci-uji-rahasia");
    let app = app_with(state.clone());
    let sari = login(&app, "sari", "333333").await;

    let (st, v) = mulai_agent(&app, &sari, "Ringkas kondisi siswa S1").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Selesai");
    assert_eq!(v["langkah"][0]["status"], "Selesai");

    let cap = mock.captured.lock().unwrap();
    assert_eq!(cap.len(), 2);
    for c in cap.iter() {
        let teks = c.body.to_string();
        for marker in COUNSELING_MARKERS {
            assert!(
                !teks.contains(marker),
                "konten konseling bocor ke Vikey: {marker}"
            );
        }
        assert!(!teks.contains("Penyesuaian belajar"));
    }
}

// 7. Error Vikey 500/401 -> 502 generik tanpa key; tanpa env -> 503 untuk tanya & semua endpoint agen.
#[tokio::test]
async fn error_vikey_502_dan_tanpa_env_503() {
    // Bagian A: tanpa env AI.
    let app = app_with(starlord_server::test_state());
    let siti = login(&app, "siti", "111111").await;
    let (st, body) = send(
        &app,
        Method::POST,
        "/api/orbit/tanya",
        Some(&siti),
        Some(json!({ "pertanyaan": "Apa kabar?" })),
    )
    .await;
    assert_eq!(st, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let checks = [
        (
            Method::POST,
            "/api/orbit/agent".to_string(),
            Some(json!({ "perintah": "Cari siswa" })),
        ),
        (
            Method::GET,
            "/api/orbit/agent/run1".to_string(),
            None,
        ),
        (
            Method::POST,
            "/api/orbit/agent/run1/langkah/stp1/setujui".to_string(),
            None,
        ),
        (
            Method::POST,
            "/api/orbit/agent/run1/langkah/stp1/edit".to_string(),
            Some(json!({ "argumen": {}, "alasan": "" })),
        ),
        (
            Method::POST,
            "/api/orbit/agent/run1/langkah/stp1/tolak".to_string(),
            Some(json!({ "alasan": "x" })),
        ),
    ];
    for (method, uri, body) in checks {
        let (st, b) = send(&app, method, &uri, Some(&siti), body).await;
        assert_eq!(st, StatusCode::SERVICE_UNAVAILABLE, "{uri}: {b}");
        assert!(!b.is_empty());
    }

    // Bagian B: Vikey HTTP 500 lalu 401 dengan sentinel di body error upstream.
    let sentinel = "kunci-rahasia-XYZ-987";
    let (base, mock) = start_mock(vec![
        raw_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "error": format!("upstream error {sentinel}") }),
        ),
        raw_response(
            StatusCode::UNAUTHORIZED,
            json!({ "error": format!("unauthorized {sentinel}") }),
        ),
    ])
    .await;
    let state = ai_state(base, sentinel);
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;
    for _ in 0..2 {
        let (st, headers, body) = send_with_headers(
            &app,
            Method::POST,
            "/api/orbit/agent",
            Some(&siti),
            Some(json!({ "perintah": "Cari siswa S1" })),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_GATEWAY, "{body}");
        assert!(body.contains("Layanan AI sedang bermasalah"), "{body}");
        assert!(!body.contains(sentinel), "kunci bocor di body: {body}");
        let header_teks = format!("{headers:?}");
        assert!(!header_teks.contains(sentinel), "kunci bocor di header");
        assert_eq!(json(&body)["error"], "Layanan AI sedang bermasalah. Coba lagi nanti.");
    }
    let cap = mock.captured.lock().unwrap();
    assert_eq!(cap.len(), 2);
    assert_eq!(cap[0].auth, format!("Bearer {sentinel}"));
}

// 8. Sentinel key tidak pernah muncul di body/header respons mana pun.
#[tokio::test]
async fn sentinel_key_tidak_pernah_muncul_di_respons() {
    let sentinel = "test-key-SENTINEL-123";
    let (base, mock) = start_mock(vec![
        tool_calls(&[(
            "buat_rencana_pendampingan",
            rencana_args("S1", "Rencana sentinel"),
        )]),
        content_response("Jawaban uji."),
        raw_response(
            StatusCode::UNAUTHORIZED,
            json!({ "error": format!("gagal {sentinel}") }),
        ),
    ])
    .await;
    let state = ai_state(base, sentinel);
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;

    let cek = |body: &str, headers: &axum::http::HeaderMap| {
        assert!(!body.contains(sentinel), "sentinel bocor di body: {body}");
        let ht = format!("{headers:?}");
        assert!(!ht.contains(sentinel), "sentinel bocor di header");
    };

    let (st, h, body) = send_with_headers(
        &app,
        Method::POST,
        "/api/orbit/agent",
        Some(&siti),
        Some(json!({ "perintah": "Buat rencana untuk S1" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    cek(&body, &h);
    let v = json(&body);
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][0]["id"].as_str().unwrap().to_string();

    let (st, h, body) = send_with_headers(
        &app,
        Method::POST,
        &format!("/api/orbit/agent/{run}/langkah/{step}/setujui"),
        Some(&siti),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    cek(&body, &h);

    let (st, h, body) = send_with_headers(
        &app,
        Method::GET,
        &format!("/api/orbit/agent/{run}"),
        Some(&siti),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    cek(&body, &h);

    let (st, h, body) = send_with_headers(
        &app,
        Method::POST,
        "/api/orbit/tanya",
        Some(&siti),
        Some(json!({ "pertanyaan": "Bagaimana kondisi siswa?" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    cek(&body, &h);

    let (st, h, body) = send_with_headers(
        &app,
        Method::POST,
        "/api/orbit/agent",
        Some(&siti),
        Some(json!({ "perintah": "Cari siswa S1" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_GATEWAY, "{body}");
    cek(&body, &h);

    let cap = mock.captured.lock().unwrap();
    assert_eq!(cap.len(), 3);
    for c in cap.iter() {
        assert_eq!(c.auth, format!("Bearer {sentinel}"));
    }
}

// 9. Fallback JSON terstruktur ketika Vikey menolak tools.
#[tokio::test]
async fn fallback_json_terstruktur_saat_tools_ditolak() {
    let rencana = json!({
        "langkah": [{
            "tool": "buat_rencana_pendampingan",
            "argumen": {
                "student_id": "S1",
                "judul": "Rencana fallback",
                "deskripsi": "Dibuat lewat JSON terstruktur"
            }
        }]
    })
    .to_string();
    let (base, mock) = start_mock(vec![
        raw_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": "tools are not supported for this model" }),
        ),
        content_response(&rencana),
    ])
    .await;
    let state = ai_state(base, "kunci-uji-rahasia");
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;
    let before = count_rows(&state, "rencana_pendampingan");

    let (st, v) = mulai_agent(&app, &siti, "Buat rencana pendampingan S1").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "MenungguPersetujuan");
    assert_eq!(v["langkah"].as_array().unwrap().len(), 1);
    assert_eq!(v["langkah"][0]["nama_tool"], "buat_rencana_pendampingan");
    assert_eq!(v["langkah"][0]["argumen"]["student_id"], "s1");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before);
    let run = v["run_id"].as_str().unwrap().to_string();
    let step = v["langkah"][0]["id"].as_str().unwrap().to_string();

    {
        let cap = mock.captured.lock().unwrap();
        assert_eq!(cap.len(), 2);
        assert!(cap[0].body.get("tools").is_some());
        assert!(
            cap[1].body.get("tools").is_none(),
            "panggilan fallback tidak boleh membawa tools"
        );
    }

    let (st, body) = setujui(&app, &siti, &run, &step).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["status"], "Selesai");
    assert_eq!(count_rows(&state, "rencana_pendampingan"), before + 1);
}

// 10. Rate limit 429, perintah > 1000 karakter 400, rencana > 8 langkah 400.
#[tokio::test]
async fn rate_limit_dan_batas_perintah_dan_langkah() {
    // a) Perintah > 1000 karakter -> 400.
    let app = app_with(starlord_server::test_state());
    let siti = login(&app, "siti", "111111").await;
    let panjang = "a".repeat(1001);
    let (st, body) = send(
        &app,
        Method::POST,
        "/api/orbit/agent",
        Some(&siti),
        Some(json!({ "perintah": panjang })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert!(json(&body)["error"]
        .as_str()
        .unwrap()
        .contains("Perintah maksimal 1000 karakter"));

    // b) Rate limit: 10 panggilan pertama lolos limiter (lalu 400 validasi),
    //    panggilan ke-11 -> 429 + Retry-After.
    let app2 = app_with(starlord_server::test_state());
    let siti2 = login(&app2, "siti", "111111").await;
    for i in 0..10 {
        let (st, body) = send(
            &app2,
            Method::POST,
            "/api/orbit/agent",
            Some(&siti2),
            Some(json!({ "perintah": panjang })),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "panggilan {i}: {body}");
    }
    let (st, headers, body) = send_with_headers(
        &app2,
        Method::POST,
        "/api/orbit/agent",
        Some(&siti2),
        Some(json!({ "perintah": panjang })),
    )
    .await;
    assert_eq!(st, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert!(headers.contains_key("retry-after"));
    let retry: u64 = headers
        .get("retry-after")
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(retry >= 1);
    assert!(json(&body)["error"]
        .as_str()
        .unwrap()
        .contains("Terlalu banyak permintaan"));

    // c) Rencana lebih dari 8 langkah -> 400 "Perintah terlalu kompleks."
    let calls: Vec<(&str, Value)> = (0..9)
        .map(|_| ("cari_siswa", json!({ "kata_kunci": "S1" })))
        .collect();
    let (base, _mock) = start_mock(vec![tool_calls(&calls)]).await;
    let state = ai_state(base, "kunci-uji-rahasia");
    let app3 = app_with(state.clone());
    let siti3 = login(&app3, "siti", "111111").await;
    let (st, body) = send(
        &app3,
        Method::POST,
        "/api/orbit/agent",
        Some(&siti3),
        Some(json!({ "perintah": "Lakukan sembilan langkah" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(json(&body)["error"], "Perintah terlalu kompleks.");
    assert_eq!(count_rows(&state, "agent_langkah"), 0);
}
