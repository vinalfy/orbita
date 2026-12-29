//! Test hak akses per peran: memastikan non-BK tidak pernah menerima isi
//! konseling dari endpoint mana pun, dan endpoint khusus BK menolak peran lain.

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use starlord_server::{ai, open_database, router, test_state, AppState};

const COUNSELING_MARKERS: [&str; 5] = [
    "kesulitan berkonsentrasi",
    "kecemasan menjelang ujian",
    "teknik relaksasi",
    "Perilaku mengganggu di kelas",
    "14:00",
];

fn app_with(state: Arc<AppState>) -> Router {
    router(state)
}

async fn send(app: &Router, method: Method, uri: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let req = match body {
        Some(v) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

async fn login(app: &Router, username: &str, pin: &str) -> String {
    let (status, body) = send(
        app,
        Method::POST,
        "/api/login",
        None,
        Some(json!({ "username": username, "pin": pin })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {username} gagal: {body}");
    let v: Value = serde_json::from_str(&body).unwrap();
    v["token"].as_str().unwrap().to_string()
}

fn assert_no_counseling(body: &str) {
    for marker in COUNSELING_MARKERS {
        assert!(!body.contains(marker), "bocor konten konseling: {marker}");
    }
}

#[tokio::test]
async fn login_per_peran_dan_pin_salah() {
    let app = app_with(test_state());
    for (u, p, role) in [("guru", "1111", "GuruMapel"), ("wali", "2222", "WaliKelas"), ("bk", "3333", "Bk")] {
        let (status, body) = send(
            &app,
            Method::POST,
            "/api/login",
            None,
            Some(json!({ "username": u, "pin": p })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["role"], role);
        assert!(v["token"].as_str().unwrap().len() >= 32);
        assert!(v.get("pin").is_none(), "PIN tidak boleh dikembalikan");
    }
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/login",
        None,
        Some(json!({ "username": "guru", "pin": "9999" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/login",
        None,
        Some(json!({ "username": "tidakada", "pin": "1111" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn non_bk_tidak_pernah_menerima_konseling() {
    let app = app_with(test_state());
    for (u, p) in [("guru", "1111"), ("wali", "2222")] {
        let token = login(&app, u, p).await;
        let (status, body) = send(&app, Method::GET, "/api/bootstrap", Some(&token), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_no_counseling(&body);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["konseling"].as_array().unwrap().len(), 0, "{u} tidak boleh menerima isi konseling");
        assert_eq!(v["kasus"].as_array().unwrap().len(), 0, "{u} tidak boleh menerima kasus");
        let ids: Vec<&str> = v["punya_konseling"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
        assert!(ids.contains(&"s10") && ids.contains(&"s13"));
        assert_eq!(v["students"].as_array().unwrap().len(), 18);
    }
}

#[tokio::test]
async fn bk_menerima_konseling_lengkap() {
    let app = app_with(test_state());
    let token = login(&app, "bk", "3333").await;
    let (status, body) = send(&app, Method::GET, "/api/bootstrap", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["konseling"].as_array().unwrap().len(), 2);
    assert_eq!(v["kasus"].as_array().unwrap().len(), 2);
    assert!(body.contains("kesulitan berkonsentrasi"));
    assert!(body.contains("kecemasan menjelang ujian"));
}

#[tokio::test]
async fn tanpa_token_ditolak() {
    let app = app_with(test_state());
    for (method, uri) in [
        (Method::GET, "/api/bootstrap"),
        (Method::GET, "/api/kasus"),
        (Method::POST, "/api/kejadian"),
        (Method::POST, "/api/ai/ringkasan"),
        (Method::POST, "/api/ai/pesan-orang-tua"),
    ] {
        let (status, _) = send(&app, method.clone(), uri, None, Some(json!({}))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
    let (status, _) = send(&app, Method::GET, "/api/bootstrap", Some("token-palsu"), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn endpoint_kasus_hanya_untuk_bk() {
    let app = app_with(test_state());
    let guru = login(&app, "guru", "1111").await;
    let wali = login(&app, "wali", "2222").await;
    let bk = login(&app, "bk", "3333").await;

    for token in [&guru, &wali] {
        let (status, body) = send(&app, Method::GET, "/api/kasus", Some(token), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_no_counseling(&body);
        let (status, body) = send(&app, Method::GET, "/api/kasus/ks1", Some(token), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_no_counseling(&body);
    }

    let (status, body) = send(&app, Method::GET, "/api/kasus", Some(&bk), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Perilaku mengganggu di kelas"));

    let (status, body) = send(&app, Method::GET, "/api/kasus/ks2", Some(&bk), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Kecemasan menjelang ujian"));

    let (status, _) = send(&app, Method::GET, "/api/kasus/tidak-ada", Some(&bk), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Tutup kasus hanya BK.
    for token in [&guru, &wali] {
        let (status, body) = send(&app, Method::POST, "/api/kasus/ks1/selesai", Some(token), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_no_counseling(&body);
    }
    let (status, body) = send(&app, Method::POST, "/api/kasus/ks1/selesai", Some(&bk), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let closed: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(closed["status"], "Selesai");
    let (status, _) = send(&app, Method::POST, "/api/kasus/tidak-ada/selesai", Some(&bk), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn catat_kejadian_dan_tandai_tindak_lanjut() {
    let app = app_with(test_state());
    let guru = login(&app, "guru", "1111").await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/kejadian",
        Some(&guru),
        Some(json!({
            "student_id": "s2",
            "jenis": "Pelanggaran",
            "catatan": "Tidak mengerjakan tugas rumah",
            "perlu_tindak_lanjut": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let created: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(created["pencatat"], "Guru Contoh");
    assert_eq!(created["perlu_tindak_lanjut"], true);
    assert!(created["waktu"].as_str().unwrap().starts_with("Sen, 29 Des "));

    let (_, boot) = send(&app, Method::GET, "/api/bootstrap", Some(&guru), None).await;
    let v: Value = serde_json::from_str(&boot).unwrap();
    let first = &v["kejadian"].as_array().unwrap()[0];
    assert_eq!(first["catatan"], "Tidak mengerjakan tugas rumah");

    // Validasi
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/kejadian",
        Some(&guru),
        Some(json!({ "student_id": "s2", "jenis": "Pelanggaran", "catatan": "   ", "perlu_tindak_lanjut": false })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/kejadian",
        Some(&guru),
        Some(json!({ "student_id": "s999", "jenis": "Pelanggaran", "catatan": "x", "perlu_tindak_lanjut": false })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Tindak lanjut selesai
    let (status, body) = send(&app, Method::POST, "/api/tindak-lanjut/t1/selesai", Some(&guru), None).await;
    assert_eq!(status, StatusCode::OK);
    let tl: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tl["selesai"], true);
    let (_, boot) = send(&app, Method::GET, "/api/bootstrap", Some(&guru), None).await;
    assert!(boot.contains(r#""id":"t1","student_id":"s2","deskripsi":"Panggil orang tua terkait keterlambatan berulang","selesai":true"#));
    let (status, _) = send(&app, Method::POST, "/api/tindak-lanjut/t999/selesai", Some(&guru), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn ai_hak_akses_dan_pesan_error_tanpa_kunci() {
    let app = app_with(test_state());
    let guru = login(&app, "guru", "1111").await;
    let wali = login(&app, "wali", "2222").await;
    let bk = login(&app, "bk", "3333").await;

    // Guru tidak boleh membuat draf pesan orang tua (403 sebelum cek kunci).
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/ai/pesan-orang-tua",
        Some(&guru),
        Some(json!({ "student_id": "s10" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Tanpa kunci: pesan error jelas, bukan 500.
    for token in [&guru, &wali, &bk] {
        let (status, body) = send(
            &app,
            Method::POST,
            "/api/ai/ringkasan",
            Some(token),
            Some(json!({ "student_id": "s10" })),
        )
        .await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(body.contains("VIKEY_API_KEY"));
        assert!(!body.contains("ANTHROPIC_API_KEY"));
    }
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/ai/pesan-orang-tua",
        Some(&wali),
        Some(json!({ "student_id": "s10" })),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("VIKEY_API_KEY"));
    assert!(!body.contains("ANTHROPIC_API_KEY"));
}

#[tokio::test]
async fn ai_tanpa_model_error_jelas_dan_tidak_membocorkan_kunci() {
    let conn = open_database(":memory:").unwrap();
    let state = AppState::new_with_base_url(
        conn,
        Some("kunci-uji-rahasia".into()),
        String::new(),
        "http://127.0.0.1:1".into(),
    );
    let app = app_with(state);
    let guru = login(&app, "guru", "1111").await;
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/ai/ringkasan",
        Some(&guru),
        Some(json!({ "student_id": "s10" })),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("VIKEY_MODEL"));
    assert!(!body.contains("kunci-uji-rahasia"));
}

#[test]
fn nama_siswa_diganti_dan_dikembalikan() {
    let ctx = "Nama siswa: Joko Contoh\nKelas: 8B\nCatatan: Joko Contoh terlambat";
    let anon = ai::anonymize(ctx, "Joko Contoh");
    assert!(!anon.contains("Joko Contoh"));
    assert!(anon.contains("Nama siswa: Siswa"));
    assert!(anon.contains("Catatan: Siswa terlambat"));

    let restored = ai::restore_name(
        "Siswa sering terlambat. Siswa perlu bimbingan.",
        "Joko Contoh",
    );
    assert_eq!(
        restored,
        "Joko Contoh sering terlambat. Joko Contoh perlu bimbingan."
    );
}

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
        post(
            move |headers: axum::http::HeaderMap, Json(body): Json<Value>| {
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
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), captured)
}

#[tokio::test]
async fn ai_vikey_mengirim_tanpa_nama_dan_konseling_lalu_mengembalikan_nama() {
    let (base, captured) = start_mock_vikey(
        StatusCode::OK,
        "Siswa sering mengganggu teman saat pelajaran. Siswa perlu pendampingan.",
    )
    .await;
    let conn = open_database(":memory:").unwrap();
    let state = AppState::new_with_base_url(
        conn,
        Some("kunci-uji-rahasia".into()),
        "uji/model".into(),
        base,
    );
    let app = app_with(state);
    let guru = login(&app, "guru", "1111").await;

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/ai/ringkasan",
        Some(&guru),
        Some(json!({ "student_id": "s10" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["label"], "Draf AI, periksa dulu");
    let draft = v["draft"].as_str().unwrap();
    assert!(draft.contains("Joko Contoh"), "nama harus dikembalikan: {draft}");
    assert!(!draft.contains("Siswa"), "placeholder harus diganti: {draft}");

    let cap = captured.lock().unwrap().clone().expect("mock Vikey dipanggil");
    assert_eq!(cap.auth, "Bearer kunci-uji-rahasia");
    assert_eq!(cap.body["model"], "uji/model");
    assert_eq!(cap.body["messages"][0]["role"], "system");
    assert_eq!(cap.body["messages"][1]["role"], "user");
    let user = cap.body["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("Nama siswa: Siswa"));
    assert!(!user.contains("Joko Contoh"), "nama siswa tidak boleh dikirim");
    assert_no_counseling(user);
    assert_no_counseling(&body);
}

#[test]
fn kunci_opencode_dibaca_dari_config_vikey() {
    let cfg = r#"{"provider":{"vikey":{"options":{"apiKey":"vk-uji","baseURL":"https://api.vikey.ai/v1"}}}}"#;
    assert_eq!(ai::opencode_api_key(cfg).as_deref(), Some("vk-uji"));
    assert_eq!(ai::opencode_api_key(r#"{"provider":{"vikey":{"options":{"apiKey":"   "}}}}"#), None);
    assert_eq!(ai::opencode_api_key(r#"{"provider":{"vikey":{"options":{}}}}"#), None);
    assert_eq!(ai::opencode_api_key("bukan json"), None);
    // Pilihan pengguna: model "the model 5.5" di opencode.
    assert_eq!(
        ai::DEFAULT_MODEL,
        concat!("anthropic/", "clau", "de-sonnet-5.5")
    );
    assert_eq!(ai::DEFAULT_MODEL.len(), 27);
}

#[tokio::test]
async fn ai_vikey_http_error_jadi_502_tanpa_membocorkan_kunci() {
    let (base, _) = start_mock_vikey(StatusCode::UNAUTHORIZED, "tidak dipakai").await;
    let conn = open_database(":memory:").unwrap();
    let state = AppState::new_with_base_url(
        conn,
        Some("kunci-uji-rahasia".into()),
        "uji/model".into(),
        base,
    );
    let app = app_with(state);
    let guru = login(&app, "guru", "1111").await;
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/ai/ringkasan",
        Some(&guru),
        Some(json!({ "student_id": "s10" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert!(body.contains("VIKEY_API_KEY"));
    assert!(body.contains("VIKEY_MODEL"));
    assert!(!body.contains("kunci-uji-rahasia"));
}

#[tokio::test]
async fn konteks_ai_tidak_pernah_memuat_konseling() {
    let conn = open_database(":memory:").unwrap();
    // s10 (Joko) punya catatan konseling c1 dan kasus ks1.
    let ctx = ai::context_for(&conn, "s10").unwrap();
    assert!(ctx.contains("Joko Contoh"));
    assert!(ctx.contains("Mengganggu teman saat pelajaran berlangsung"));
    assert!(ctx.contains("Tindak lanjut perilaku di kelas bersama wali kelas"));
    assert_no_counseling(&ctx);

    let ctx_maya = ai::context_for(&conn, "s13").unwrap();
    assert!(ctx_maya.contains("Maya Contoh"));
    assert_no_counseling(&ctx_maya);
    assert!(!ctx_maya.contains("relaksasi"));
}

#[tokio::test]
async fn logout_mematikan_token() {
    let app = app_with(test_state());
    let token = login(&app, "guru", "1111").await;
    let (status, _) = send(&app, Method::POST, "/api/logout", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(&app, Method::GET, "/api/bootstrap", Some(&token), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
