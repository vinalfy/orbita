//! Test autentikasi, hak akses per peran, isolasi konseling, rapor/nilai,
//! sesi kelas, demo clock, endpoint admin, dan reset skema database lama.

mod common;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::{Method, StatusCode};
use rusqlite::Connection;
use serde_json::{json, Value};

use common::{
    app_with, assert_no_counseling, json, login, login_settled, login_value, send, send_raw_json,
    send_with_headers,
};
use starlord_server::{ai, db, open_database, test_state, AppState};

#[tokio::test]
async fn health_login_dan_akun_seed() {
    let state = test_state();
    let app = app_with(state);
    let (status, body) = send(&app, Method::GET, "/api/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json(&body)["ok"], true);

    for (u, pin, roles, must_change) in [
        ("siti", "111111", vec!["GuruMapel", "WaliKelas"], false),
        ("budi", "222222", vec!["GuruMapel"], true),
        ("sari", "333333", vec!["Bk"], false),
    ] {
        let v = login_value(&app, u, pin).await;
        assert_eq!(v["roles"], json!(roles), "roles {u}");
        assert_eq!(v["must_change_pin"], must_change, "must_change_pin {u}");
        assert!(v["token"].as_str().unwrap().len() >= 32);
        assert!(v.get("pin").is_none());
        assert!(!v.to_string().contains("pin_hash"));
    }

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/login",
        None,
        Some(json!({ "username": "siti", "pin": "000000" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(json(&body)["error"].as_str().unwrap().contains("salah"));

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/login",
        None,
        Some(json!({ "username": "siti", "pin": "123" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json(&body).get("error").is_some());
}

#[tokio::test]
async fn budi_wajib_ganti_pin_dan_bootstrap_tetap_boleh() {
    let app = app_with(test_state());
    let v = login_value(&app, "budi", "222222").await;
    let token = v["token"].as_str().unwrap().to_string();
    assert_eq!(v["must_change_pin"], true);

    let (status, body) = send(&app, Method::GET, "/api/bootstrap", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let boot = json(&body);
    assert_eq!(boot["must_change_pin"], true);
    assert_eq!(boot["roles"], json!(["GuruMapel"]));

    for (method, uri) in [
        (Method::GET, "/api/beranda"),
        (Method::GET, "/api/jadwal"),
        (Method::GET, "/api/saran-orbit"),
        (Method::GET, "/api/siswa/s1"),
    ] {
        let (status, body) = send(&app, method.clone(), uri, Some(&token), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}: {body}");
        assert!(json(&body)["error"].as_str().unwrap().contains("PIN"));
    }

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/change-pin",
        Some(&token),
        Some(json!({ "pin_baru": "12345" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/change-pin",
        Some(&token),
        Some(json!({ "pin_baru": "654321" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // Token yang sama langsung aktif setelah ganti PIN.
    let (status, body) = send(&app, Method::GET, "/api/beranda", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = send(&app, Method::POST, "/api/logout", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _) = send(&app, Method::GET, "/api/bootstrap", Some(&token), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn pin_salah_lima_kali_terkunci_dan_pulih_setelah_lima_menit() {
    let state = test_state();
    let app = app_with(state.clone());
    for attempt in 1..=4 {
        let (status, _) = send(
            &app,
            Method::POST,
            "/api/login",
            None,
            Some(json!({ "username": "budi", "pin": "000000" })),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "percobaan {attempt}");
    }
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/login",
        None,
        Some(json!({ "username": "budi", "pin": "000000" })),
    )
    .await;
    assert_eq!(status, StatusCode::LOCKED);
    assert!(json(&body)["error"].as_str().unwrap().to_lowercase().contains("kunci"));

    // PIN benar pun ditolak selama terkunci.
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/login",
        None,
        Some(json!({ "username": "budi", "pin": "222222" })),
    )
    .await;
    assert_eq!(status, StatusCode::LOCKED, "{body}");

    // Majukan demo clock 5 menit + 1 detik dari waktu demo saat ini.
    let base = state.clock.offset();
    state.clock.set_offset(base + 301);
    let v = login_value(&app, "budi", "222222").await;
    assert_eq!(v["must_change_pin"], true);
}

#[tokio::test]
async fn admin_reset_pin_dan_demo_clock() {
    let conn = open_database(":memory:").unwrap();
    let state = AppState::new_with_config(
        conn,
        None,
        String::new(),
        ai::DEFAULT_BASE_URL.to_string(),
        0,
        Some("admin-rahasia-uji".into()),
    );
    state.clock.set_jam("08:00").unwrap();
    let app = app_with(state.clone());

    let siti = login(&app, "siti", "111111").await;
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/admin/reset-pin",
        None,
        Some(json!({ "username": "budi", "pin_baru": "654321" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/admin/reset-pin",
        Some("token-salah"),
        Some(json!({ "username": "budi", "pin_baru": "654321" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/admin/reset-pin",
        Some("admin-rahasia-uji"),
        Some(json!({ "username": "budi", "pin_baru": "654321" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // Sesi lama siti tetap hidup; reset hanya mencabut sesi budi.
    let (status, _) = send(&app, Method::GET, "/api/bootstrap", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/login",
        None,
        Some(json!({ "username": "budi", "pin": "222222" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let v = login_value(&app, "budi", "654321").await;
    assert_eq!(v["must_change_pin"], true);
    let budi = v["token"].as_str().unwrap().to_string();
    let (status, body) = send(&app, Method::GET, "/api/bootstrap", Some(&budi), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // Demo clock admin mengubah jam WIB yang dipakai jadwal.
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/admin/demo-clock",
        Some("admin-rahasia-uji"),
        Some(json!({ "jam": "08:40" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let sari = login(&app, "sari", "333333").await;
    let (status, body) = send(&app, Method::GET, "/api/jadwal", Some(&sari), None).await;
    assert_eq!(status, StatusCode::OK);
    let jadwal = json(&body);
    assert_eq!(jadwal[0]["id"], "j2");
    assert_eq!(jadwal[0]["status"], "Berlangsung");

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/admin/demo-clock",
        Some("admin-rahasia-uji"),
        Some(json!({ "jam": "25:00" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json(&body)["error"].as_str().unwrap().contains("HH:MM"));

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/admin/demo-clock",
        Some("admin-rahasia-uji"),
        Some(json!({ "jam": "08:00", "offset_secs": 60 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json(&body)["error"].as_str().unwrap().contains("salah satu"));

    // Tanpa ORBITA_ADMIN_TOKEN endpoint admin 503.
    let app_tanpa_admin = app_with(test_state());
    let (status, body) = send(
        &app_tanpa_admin,
        Method::POST,
        "/api/admin/demo-clock",
        Some("apa-saja"),
        Some(json!({ "jam": "08:00" })),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(json(&body)["error"].as_str().unwrap().contains("ORBITA_ADMIN_TOKEN"));
}

#[tokio::test]
async fn seed_status_orbit_dan_rekap_nilai_absensi() {
    let app = app_with(test_state());
    let siti = login(&app, "siti", "111111").await;
    let (status, body) = send(&app, Method::GET, "/api/bootstrap", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let boot = json(&body);
    assert_eq!(boot["roles"], json!(["GuruMapel", "WaliKelas"]));
    assert_eq!(boot["kelas_wali"], "XI-2");
    assert_eq!(boot["guru"]["username"], "siti");
    assert_eq!(boot["students"].as_array().unwrap().len(), 8);
    assert_eq!(boot["nilai"].as_array().unwrap().len(), 16);
    assert_eq!(boot["jadwal"].as_array().unwrap().len(), 1);
    assert_eq!(boot["jadwal"][0]["id"], "j1");

    let find = |id: &str| -> Value {
        boot["students"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(find("s3")["name"], "Vino");
    assert_eq!(find("s3")["status_orbit"], "PerluTindakLanjut");
    assert_eq!(find("s4")["name"], "Kemal");
    assert_eq!(find("s4")["status_orbit"], "PerluPerhatian");
    assert_eq!(find("s1")["status_orbit"], "Stabil");
    assert_eq!(find("s2")["status_orbit"], "Stabil");
    assert!(find("s3")["alasan_orbit"].as_str().unwrap().contains("alpa"));

    let (status, body) = send(&app, Method::GET, "/api/siswa/s3", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK);
    let profile = json(&body);
    assert_eq!(profile["student"]["id"], "s3");
    assert_eq!(profile["absensi"]["alpa"], 3);
    assert_eq!(profile["kontak"]["nama"], "Orang Tua Vino");
    assert_eq!(profile["punya_konseling"], false);
    let tik = profile["nilai"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["mapel"] == "TIK")
        .unwrap()
        .clone();
    let akhir = tik["nilai_akhir"].as_f64().unwrap();
    assert!((akhir - 62.9).abs() < 0.01, "nilai akhir TIK {akhir}");
    assert_eq!(tik["label"], "Draf AI, periksa dulu");
    assert_no_counseling(&body);

    // Pemetaan bobot 40% tugas + 25% UTS + 35% UAS dihitung server.
    let expected = (0.40 * 62.0 + 0.25 * 60.0 + 0.35 * 66.0) as f64;
    assert!((expected - 62.9).abs() < 0.01);
}

#[tokio::test]
async fn isolasi_konseling_dan_ruang_bk() {
    let app = app_with(test_state());
    let siti = login(&app, "siti", "111111").await;
    let sari = login(&app, "sari", "333333").await;

    let (status, body) = send(&app, Method::GET, "/api/bootstrap", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK);
    let boot = json(&body);
    assert_eq!(boot["konseling"], json!([]));
    assert_eq!(boot["rujukan"], json!([]));
    let punya: Vec<&str> = boot["punya_konseling"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(punya.contains(&"s1") && punya.contains(&"s6"));
    assert_no_counseling(&body);
    let audit_teks = serde_json::to_string(&boot["audit_log"]).unwrap();
    assert!(!audit_teks.to_lowercase().contains("konseling"));

    let (status, body) = send(&app, Method::GET, "/api/siswa/s1", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json(&body)["punya_konseling"], true);
    assert_no_counseling(&body);

    let (status, body) = send(&app, Method::GET, "/api/ruang-bk", Some(&siti), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(json(&body)["error"].as_str().unwrap().contains("BK"));
    assert_no_counseling(&body);

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/bk/konseling",
        Some(&siti),
        Some(json!({ "student_id": "s2", "topik": "x", "isi": "y" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = send(&app, Method::GET, "/api/bootstrap", Some(&sari), None).await;
    assert_eq!(status, StatusCode::OK);
    let boot_bk = json(&body);
    assert_eq!(boot_bk["konseling"].as_array().unwrap().len(), 2);
    assert!(body.contains("kesulitan berkonsentrasi"));
    assert!(body.contains("kecemasan menjelang ujian"));
    assert_eq!(boot_bk["rujukan"], json!([]));

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/bk/konseling",
        Some(&sari),
        Some(json!({
            "student_id": "s2",
            "topik": "Topik rahasia uji",
            "isi": "Isi rahasia uji yang tidak boleh bocor"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let created = json(&body);
    assert_eq!(created["id"], "c3");
    assert_eq!(created["konselor"], "Bu Sari, S.Psi.");
    assert_eq!(created["student_id"], "s2");

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/bk/konseling",
        Some(&sari),
        Some(json!({ "student_id": "s2", "topik": "", "isi": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, body) = send(&app, Method::GET, "/api/bootstrap", Some(&siti), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!body.contains("Topik rahasia uji"));
    assert!(!body.contains("Isi rahasia uji"));
    assert!(!body.contains("Menambah catatan konseling"));
    assert_no_counseling(&body);

    let (status, body) = send(&app, Method::GET, "/api/ruang-bk", Some(&sari), None).await;
    assert_eq!(status, StatusCode::OK);
    let ruang = json(&body);
    assert_eq!(ruang["konseling"].as_array().unwrap().len(), 3);
    assert_eq!(ruang["konseling"][0]["id"], "c3");
    assert!(body.contains("Isi rahasia uji"));
    let audit = serde_json::to_string(&ruang["audit_log"]).unwrap();
    assert!(audit.contains("Menambah catatan konseling"));
}

#[tokio::test]
async fn otorisasi_peran_jadwal_nilai_dan_rapor() {
    let app = app_with(test_state());
    let siti = login(&app, "siti", "111111").await;
    let budi = login_settled(&app, "budi", "222222", "654321").await;
    let sari = login(&app, "sari", "333333").await;

    for (token, id) in [(&siti, "j1"), (&budi, "j3"), (&sari, "j2")] {
        let (status, body) = send(&app, Method::GET, "/api/jadwal", Some(token), None).await;
        assert_eq!(status, StatusCode::OK);
        let list = json(&body);
        assert_eq!(list.as_array().unwrap().len(), 1, "{id}");
        assert_eq!(list[0]["id"], id);
    }
    let (_, body) = send(&app, Method::GET, "/api/jadwal", Some(&siti), None).await;
    assert_eq!(json(&body)[0]["status"], "Berlangsung");
    let (_, body) = send(&app, Method::GET, "/api/jadwal", Some(&sari), None).await;
    assert_eq!(json(&body)[0]["mode"], "Bk");

    for (token, jid, expect) in [
        (&siti, "j1", StatusCode::OK),
        (&siti, "j3", StatusCode::FORBIDDEN),
        (&sari, "j2", StatusCode::OK),
        (&sari, "j1", StatusCode::FORBIDDEN),
        (&budi, "j3", StatusCode::OK),
        (&budi, "j1", StatusCode::FORBIDDEN),
    ] {
        let (status, body) = send(&app, Method::GET, &format!("/api/sesi/{jid}"), Some(token), None).await;
        assert_eq!(status, expect, "sesi {jid}: {body}");
    }

    // Nilai yang terlihat: wali melihat semua mapel, guru mapel hanya mapelnya.
    let (_, body) = send(&app, Method::GET, "/api/bootstrap", Some(&siti), None).await;
    assert_eq!(json(&body)["nilai"].as_array().unwrap().len(), 16);
    let (_, body) = send(&app, Method::GET, "/api/bootstrap", Some(&budi), None).await;
    let nilai_budi = json(&body)["nilai"].as_array().unwrap().clone();
    assert_eq!(nilai_budi.len(), 8);
    assert!(nilai_budi.iter().all(|n| n["mapel"] == "Matematika"));

    // Budi tidak boleh mengisi TIK; boleh mengisi Matematika dengan deskripsi template.
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/nilai",
        Some(&budi),
        Some(json!({
            "student_id": "s1", "mapel": "TIK",
            "tugas": 80, "uts": 80, "uas": 80, "deskripsi": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/nilai",
        Some(&budi),
        Some(json!({
            "student_id": "s1", "mapel": "Matematika",
            "tugas": 90, "uts": 90, "uas": 90, "deskripsi": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let nilai = json(&body);
    assert_eq!(nilai["nilai_akhir"], 90.0);
    assert_eq!(nilai["label"], "Draf AI, periksa dulu");
    assert!(nilai["deskripsi"].as_str().unwrap().contains("Matematika"));
    assert_eq!(nilai["deskripsi_disetujui"], false);
    let nilai_id = nilai["id"].as_str().unwrap().to_string();

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/nilai",
        Some(&siti),
        Some(json!({
            "student_id": "s1", "mapel": "Matematika",
            "tugas": 70, "uts": 70, "uas": 70, "deskripsi": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/nilai",
        Some(&siti),
        Some(json!({
            "student_id": "s1", "mapel": "TIK",
            "tugas": 80, "uts": 80, "uas": 80, "deskripsi": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["nilai_akhir"], 80.0);

    // Hanya guru pengampu yang boleh menyetujui deskripsi.
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/nilai/{nilai_id}/setujui-deskripsi"),
        Some(&siti),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/api/nilai/{nilai_id}/setujui-deskripsi"),
        Some(&budi),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["deskripsi_disetujui"], true);

    // Koreksi nilai wajib alasan.
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/nilai/{nilai_id}/koreksi"),
        Some(&budi),
        Some(json!({ "tugas": 80, "uts": 80, "uas": 80, "alasan": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/api/nilai/{nilai_id}/koreksi"),
        Some(&budi),
        Some(json!({ "tugas": 80, "uts": 80, "uas": 80, "alasan": "Salah input" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["nilai_akhir"], 80.0);

    // Wali kelas boleh meminta koreksi mapel guru lain, bukan mapelnya sendiri.
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/api/nilai/{nilai_id}/minta-koreksi"),
        Some(&siti),
        Some(json!({ "alasan": "Mohon dicek ulang" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/nilai/{nilai_id}/minta-koreksi"),
        Some(&budi),
        Some(json!({ "alasan": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, body) = send(&app, Method::GET, "/api/siswa/s1", Some(&siti), None).await;
    let tik_id = json(&body)["nilai"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["mapel"] == "TIK")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, _) = send(
        &app,
        Method::POST,
        &format!("/api/nilai/{tik_id}/minta-koreksi"),
        Some(&siti),
        Some(json!({ "alasan": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Rapor hanya wali kelas; setelah disahkan semua nilai terkunci.
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/siswa/s1/rapor/sahkan",
        Some(&budi),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/siswa/s1/rapor/sahkan",
        Some(&siti),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rapor = json(&body);
    assert_eq!(rapor["disahkan"], true);
    assert_eq!(rapor["disahkan_oleh"], "Bu Siti, S.Kom.");
    assert_eq!(rapor["nilai"].as_array().unwrap().len(), 2);
    assert!(rapor["disahkan_pada"].as_str().unwrap().contains("08:"));

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/nilai",
        Some(&budi),
        Some(json!({
            "student_id": "s1", "mapel": "Matematika",
            "tugas": 70, "uts": 70, "uas": 70, "deskripsi": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(json(&body)["error"].as_str().unwrap().contains("terkunci"));

    // Koreksi beralasan tetap boleh setelah rapor disahkan.
    let (status, body) = send(
        &app,
        Method::POST,
        &format!("/api/nilai/{nilai_id}/koreksi"),
        Some(&budi),
        Some(json!({ "tugas": 82, "uts": 82, "uas": 82, "alasan": "Perbaikan nilai" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(json(&body)["nilai_akhir"], 82.0);
}

#[tokio::test]
async fn sesi_absensi_dan_koreksi_mengikuti_status_jam() {
    let state = test_state();
    let app = app_with(state.clone());
    let siti = login(&app, "siti", "111111").await;
    let sari = login(&app, "sari", "333333").await;

    let (_, body) = send(&app, Method::GET, "/api/sesi/j1", Some(&siti), None).await;
    let sesi = json(&body);
    let siswa = sesi["siswa"].as_array().unwrap();
    assert_eq!(siswa.len(), 8);
    let absensi: Vec<Value> = siswa
        .iter()
        .map(|s| {
            json!({
                "student_id": s["student_id"],
                "status": "Hadir",
                "catatan": ""
            })
        })
        .collect();

    // Sesi berlangsung: isi absensi boleh.
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/sesi/j1/absensi",
        Some(&siti),
        Some(json!({
            "mode": "Mengajar",
            "absensi": absensi,
            "catatan": "Materi hari ini",
            "materi_layanan": "",
            "catatan_umum": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let sesi = json(&body);
    assert_eq!(sesi["mode"], "Mengajar");
    assert_eq!(sesi["catatan"], "Materi hari ini");
    assert!(sesi["siswa"].as_array().unwrap().iter().all(|s| s["status"] == "Hadir"));
    assert_eq!(sesi["diisi_oleh"], "Bu Siti, S.Kom.");

    // Sesi belum mulai: absensi ditolak.
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/sesi/j2/absensi",
        Some(&sari),
        Some(json!({ "mode": "Bk", "absensi": [], "catatan": "", "materi_layanan": "", "catatan_umum": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(json(&body)["error"].as_str().unwrap().contains("belum berlangsung"));

    // Majukan clock: j1 selesai, j2 berlangsung.
    state.clock.set_jam("08:40").unwrap();
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/sesi/j1/absensi",
        Some(&siti),
        Some(json!({ "mode": "Mengajar", "absensi": [], "catatan": "", "materi_layanan": "", "catatan_umum": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(json(&body)["error"].as_str().unwrap().contains("selesai"));

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/sesi/j1/koreksi",
        Some(&siti),
        Some(json!({ "student_id": "s1", "status": "Izin", "alasan": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/sesi/j1/koreksi",
        Some(&siti),
        Some(json!({ "student_id": "s1", "status": "Izin", "alasan": "Salah tap" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let sesi = json(&body);
    let s1 = sesi["siswa"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["student_id"] == "s1")
        .unwrap();
    assert_eq!(s1["status"], "Izin");

    // Sesi BK berlangsung: hanya mode Bk yang cocok dan tidak boleh koreksi sebelum selesai.
    let (_, body) = send(&app, Method::GET, "/api/sesi/j2", Some(&sari), None).await;
    let siswa_bk = json(&body)["siswa"].as_array().unwrap().clone();
    let absensi_bk: Vec<Value> = siswa_bk
        .iter()
        .map(|s| json!({ "student_id": s["student_id"], "status": "Hadir", "catatan": "" }))
        .collect();
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/sesi/j2/absensi",
        Some(&sari),
        Some(json!({
            "mode": "Mengajar",
            "absensi": absensi_bk,
            "catatan": "", "materi_layanan": "", "catatan_umum": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/sesi/j2/absensi",
        Some(&sari),
        Some(json!({
            "mode": "Bk",
            "absensi": absensi_bk,
            "catatan": "Layanan klasikal",
            "materi_layanan": "Topik belajar efektif",
            "catatan_umum": "Kelas kondusif"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let sesi_bk = json(&body);
    assert_eq!(sesi_bk["mode"], "Bk");
    assert_eq!(sesi_bk["materi_layanan"], "Topik belajar efektif");
    assert_eq!(sesi_bk["catatan_umum"], "Kelas kondusif");

    let (status, body) = send(
        &app,
        Method::POST,
        "/api/sesi/j2/koreksi",
        Some(&sari),
        Some(json!({ "student_id": "s1", "status": "Sakit", "alasan": "Koreksi" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(json(&body)["error"].as_str().unwrap().contains("selesai"));
}

#[tokio::test]
async fn route_lama_hilang_dan_semua_error_json() {
    let app = app_with(test_state());
    let siti = login(&app, "siti", "111111").await;

    for (method, uri) in [
        (Method::POST, "/api/kejadian"),
        (Method::GET, "/api/kasus"),
        (Method::GET, "/api/kasus/ks1"),
        (Method::POST, "/api/kasus/ks1/selesai"),
        (Method::POST, "/api/tindak-lanjut/t1/selesai"),
        (Method::POST, "/api/ai/ringkasan"),
        (Method::POST, "/api/ai/pesan-orang-tua"),
        (Method::GET, "/api/endpoint-tidak-ada"),
    ] {
        let (status, body) = send(&app, method.clone(), uri, Some(&siti), Some(json!({}))).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}: {body}");
        let v = json(&body);
        assert!(v["error"].as_str().is_some(), "error JSON {method} {uri}: {body}");
    }

    let (status, body) = send(&app, Method::GET, "/api/bootstrap", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(json(&body)["error"].is_string());
    let (status, body) = send(&app, Method::GET, "/api/bootstrap", Some("token-palsu"), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(json(&body)["error"].is_string());
    let (status, body) = send(&app, Method::GET, "/api/ruang-bk", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(json(&body)["error"].is_string());

    let (status, body) = send_raw_json(&app, Method::POST, "/api/login", None, "{bukan json").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json(&body)["error"].is_string());

    let (status, body) = send(&app, Method::GET, "/api/login", None, None).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(json(&body)["error"].is_string());
}

#[test]
fn database_lama_dengan_versi_berbeda_direset_dan_diseed() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orbita_reset_test_{}_{}.db",
        std::process::id(),
        nanos
    ));
    let path_s = path.to_string_lossy().to_string();
    {
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE users (username TEXT PRIMARY KEY);
             INSERT INTO users (username) VALUES ('guru');
             CREATE TABLE kasus (id TEXT PRIMARY KEY, isi TEXT);
             INSERT INTO kasus (id, isi) VALUES ('ks1', 'data lama');
             PRAGMA user_version = 0;",
        )
        .unwrap();
    }
    let conn = open_database(&path_s).unwrap();
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, db::SCHEMA_VERSION);
    let users: i64 = conn
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .unwrap();
    assert_eq!(users, 3);
    let students: i64 = conn
        .query_row("SELECT COUNT(*) FROM students", [], |r| r.get(0))
        .unwrap();
    assert_eq!(students, 8);
    let old_table: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='kasus'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(old_table, 0);
    let has_old_user: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM users WHERE username = 'guru'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(has_old_user, 0);
    drop(conn);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(format!("{path_s}-wal"));
    let _ = std::fs::remove_file(format!("{path_s}-shm"));
}

#[tokio::test]
async fn rate_limit_tanya_mengembalikan_429_dengan_retry_after() {
    let state = test_state();
    let app = app_with(state);
    let token = login(&app, "siti", "111111").await;
    let body = json!({ "pertanyaan": "Siapa yang perlu perhatian?" });

    // Test memakai state tanpa API key: 20 panggilan pertama lolos limiter lalu 503.
    for i in 0..starlord_server::limit::TANYA_PER_AKUN {
        let (status, _headers, resp) =
            send_with_headers(&app, Method::POST, "/api/orbit/tanya", Some(&token), Some(body.clone()))
                .await;
        assert_eq!(
            status,
            StatusCode::SERVICE_UNAVAILABLE,
            "panggilan ke-{} harusnya 503: {resp}",
            i + 1
        );
    }
    let (status, headers, resp) = send_with_headers(
        &app,
        Method::POST,
        "/api/orbit/tanya",
        Some(&token),
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "respons: {resp}");
    let retry = headers
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .expect("header Retry-After harus ada");
    assert!(retry >= 1 && retry <= starlord_server::limit::WINDOW_SECS);
    let v = json(&resp);
    assert_eq!(v["error"], "Terlalu banyak permintaan. Coba lagi nanti.");

    // Akun lain tidak ikut terkena limit akun siti.
    let token_budi = login_settled(&app, "budi", "222222", "222333").await;
    let (status, _headers, _resp) = send_with_headers(
        &app,
        Method::POST,
        "/api/orbit/tanya",
        Some(&token_budi),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}
