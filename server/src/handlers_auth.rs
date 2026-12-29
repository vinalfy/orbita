//! Handler autentikasi, data awal, beranda, jadwal, dan endpoint admin.

use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::params;
use serde_json::{json, Value};

use crate::agent;
use crate::auth::{pin_enam_digit, verify_pin, Session};
use crate::clock;
use crate::db;
use crate::model::*;
use crate::store;
use crate::{db_err, ApiError, ApiResult, AppState};

pub(crate) async fn login(
    State(state): State<Arc<AppState>>,
    body: Result<Json<LoginReq>, JsonRejection>,
) -> ApiResult<Json<LoginRes>> {
    let body = store::json_body(body)?;
    let username = body.username.trim().to_lowercase();
    if username.is_empty() {
        return Err(ApiError::bad_request("Username wajib diisi."));
    }
    if !pin_enam_digit(&body.pin) {
        return Err(ApiError::bad_request("PIN harus 6 digit angka."));
    }
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let Some(user) = store::load_user(&conn, &username) else {
        return Err(ApiError::unauthorized_msg("Username atau PIN salah."));
    };

    if user.locked_until > now {
        let sisa = (user.locked_until - now + 59) / 60;
        return Err(ApiError::locked(format!(
            "Akun terkunci sementara karena 5 kali PIN salah. Coba lagi dalam {sisa} menit."
        )));
    }
    let mut failed_attempts = user.failed_attempts;
    if user.locked_until > 0 && user.locked_until <= now {
        failed_attempts = 0;
        conn.execute(
            "UPDATE users SET failed_attempts = 0, locked_until = 0 WHERE username = ?1",
            params![username],
        )
        .map_err(db_err)?;
    }

    if !verify_pin(&body.pin, &user.pin_hash) {
        let next_failed = failed_attempts + 1;
        if next_failed >= 5 {
            conn.execute(
                "UPDATE users SET failed_attempts = 0, locked_until = ?1 WHERE username = ?2",
                params![now + 5 * 60, username],
            )
            .map_err(db_err)?;
            return Err(ApiError::locked(
                "PIN salah 5 kali. Akun dikunci selama 5 menit.",
            ));
        }
        conn.execute(
            "UPDATE users SET failed_attempts = ?1 WHERE username = ?2",
            params![next_failed, username],
        )
        .map_err(db_err)?;
        return Err(ApiError::unauthorized_msg("Username atau PIN salah."));
    }

    conn.execute(
        "UPDATE users SET failed_attempts = 0, locked_until = 0 WHERE username = ?1",
        params![username],
    )
    .map_err(db_err)?;

    if user.roles.is_empty() {
        return Err(ApiError::forbidden(
            "Akun tidak memiliki peran yang dikenali server.",
        ));
    }
    let session = Session {
        username: user.username.clone(),
        guru_id: user.guru_id.clone(),
        nama: user.nama.clone(),
        gelar: user.gelar.clone(),
        roles: user.roles.clone(),
        wali_kelas: if user.wali_kelas.trim().is_empty() {
            None
        } else {
            Some(user.wali_kelas.trim().to_string())
        },
        must_change_pin: user.must_change_pin,
    };
    let must_change_pin = session.must_change_pin;
    let token = state.sessions.create(session);
    Ok(Json(LoginRes {
        token,
        username: user.username,
        nama: user.nama,
        gelar: user.gelar,
        roles: user.roles,
        must_change_pin,
    }))
}

pub(crate) async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (token, _session) = store::require_token(&state, &headers)?;
    state.sessions.remove(&token);
    Ok(Json(json!({ "ok": true })))
}

pub(crate) async fn change_pin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<ChangePinReq>, JsonRejection>,
) -> ApiResult<Json<Value>> {
    let (token, mut session) = store::require_token(&state, &headers)?;
    let body = store::json_body(body)?;
    if !pin_enam_digit(&body.pin_baru) {
        return Err(ApiError::bad_request("PIN baru harus 6 digit angka."));
    }
    let hash = db::hash_pin(&body.pin_baru);
    {
        let conn = state.db.lock().unwrap();
        let changed = conn
            .execute(
                "UPDATE users SET pin_hash = ?1, must_change_pin = 0,
                        failed_attempts = 0, locked_until = 0
                 WHERE username = ?2",
                params![hash, session.username],
            )
            .map_err(db_err)?;
        if changed == 0 {
            return Err(ApiError::unauthorized());
        }
    }
    session.must_change_pin = false;
    state.sessions.update(&token, session);
    Ok(Json(json!({ "ok": true })))
}

pub(crate) fn build_bootstrap(
    conn: &rusqlite::Connection,
    session: &Session,
    now_unix: i64,
) -> ApiResult<Bootstrap> {
    agent::tick_agent(conn, now_unix).map_err(db_err)?;
    let students = store::load_students_visible(conn, session, now_unix)?;
    let absensi = students
        .iter()
        .map(|s| agent::ambil_absensi(conn, &s.id))
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_err)?;
    let kontak = store::load_kontak_visible(conn, &students).map_err(db_err)?;
    let jadwal = agent::ambil_jadwal(conn, &session.guru_id, now_unix).map_err(db_err)?;
    let nilai = store::load_nilai_visible_all(conn, session, &students).map_err(db_err)?;
    let rapor = store::load_rapor_visible_all(conn, session, &students).map_err(db_err)?;
    let saran_orbit = store::load_saran_visible(conn, session, now_unix)?;
    let rencana_pendampingan = store::load_rencana_visible(conn, &students).map_err(db_err)?;
    let punya_konseling = store::load_punya_konseling(conn).map_err(db_err)?;

    let (rujukan, konseling, audit_log) = if session.is_bk() {
        (
            store::load_rujukan_all(conn).map_err(db_err)?,
            store::load_konseling_all(conn).map_err(db_err)?,
            store::load_audit_all(conn, true).map_err(db_err)?,
        )
    } else {
        (
            Vec::new(),
            Vec::new(),
            store::load_audit_all(conn, false).map_err(db_err)?,
        )
    };

    let wib = clock::wib(now_unix);
    Ok(Bootstrap {
        roles: session.roles.clone(),
        nama: session.nama.clone(),
        gelar: session.gelar.clone(),
        must_change_pin: session.must_change_pin,
        guru: Guru {
            id: session.guru_id.clone(),
            nama: session.nama.clone(),
            gelar: session.gelar.clone(),
            username: session.username.clone(),
            roles: session.roles.clone(),
        },
        hari_ini: wib.tanggal,
        students,
        absensi,
        kontak,
        jadwal,
        nilai,
        rapor,
        saran_orbit,
        rencana_pendampingan,
        rujukan,
        konseling,
        audit_log,
        punya_konseling,
        kelas_wali: if session.has(Role::WaliKelas) {
            session.wali_kelas.clone()
        } else {
            None
        },
    })
}

pub(crate) async fn bootstrap(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Bootstrap>> {
    // Bootstrap tetap boleh sebelum PIN diganti agar klien bisa menampilkan
    // profil dan status must_change_pin; endpoint lain diblokir 403.
    let (_, session) = store::require_token(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    Ok(Json(build_bootstrap(&conn, &session, now)?))
}

fn sapaan_waktu(hour: u32) -> &'static str {
    match hour {
        4..=10 => "pagi",
        11..=14 => "siang",
        15..=17 => "sore",
        _ => "malam",
    }
}

pub(crate) async fn beranda(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<BerandaRes>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let jadwal = agent::ambil_jadwal(&conn, &session.guru_id, now).map_err(db_err)?;
    let saran_orbit = store::load_saran_visible(&conn, &session, now)?;
    let students = store::load_students_visible(&conn, &session, now)?;

    let wib = clock::wib(now);
    let sapaan = format!(
        "Selamat {}, {}",
        sapaan_waktu(wib.hour),
        session.nama_lengkap()
    );
    let tanggal_iso = wib.iso_date.clone();
    let mut absensi_belum_lengkap = Vec::new();
    for j in &jadwal {
        if j.status != StatusJadwal::Selesai {
            continue;
        }
        let total: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM students WHERE kelas = ?1",
                params![j.kelas],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let filled: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM absensi_sesi
                 WHERE jadwal_id = ?1 AND tanggal_iso = ?2 AND status != 'BelumDicek'",
                params![j.id, tanggal_iso],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if total > 0 && filled < total {
            absensi_belum_lengkap.push(format!(
                "{} {} ({}–{}) belum lengkap",
                j.mapel, j.kelas, j.jam_mulai, j.jam_selesai
            ));
        }
    }
    let siswa_perlu_dicek: Vec<String> = students
        .iter()
        .filter(|s| {
            matches!(
                s.status_orbit,
                Some(StatusOrbit::PerluPerhatian) | Some(StatusOrbit::PerluTindakLanjut)
            )
        })
        .map(|s| s.name.clone())
        .collect();
    let sesi_berlangsung = jadwal
        .iter()
        .filter(|j| j.status == StatusJadwal::Berlangsung)
        .count();

    Ok(Json(BerandaRes {
        ringkasan_pagi: RingkasanPagi {
            sapaan,
            jumlah_jadwal: jadwal.len(),
            sesi_berlangsung,
            absensi_belum_lengkap,
            siswa_perlu_dicek,
            label: "Ringkasan Orbit Agent".to_string(),
        },
        jadwal_hari_ini: jadwal,
        saran_orbit,
    }))
}

pub(crate) async fn jadwal(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<Jadwal>>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let list = agent::ambil_jadwal(&conn, &session.guru_id, now).map_err(db_err)?;
    Ok(Json(list))
}

pub(crate) async fn admin_reset_pin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<AdminResetPinReq>, JsonRejection>,
) -> ApiResult<Json<Value>> {
    store::require_admin(&state, &headers)?;
    let body = store::json_body(body)?;
    let username = body.username.trim().to_lowercase();
    if username.is_empty() {
        return Err(ApiError::bad_request("Username wajib diisi."));
    }
    if !pin_enam_digit(&body.pin_baru) {
        return Err(ApiError::bad_request("PIN baru harus 6 digit angka."));
    }
    let now = state.clock.now_unix();
    let hash = db::hash_pin(&body.pin_baru);
    {
        let conn = state.db.lock().unwrap();
        let changed = conn
            .execute(
                "UPDATE users SET pin_hash = ?1, must_change_pin = 1,
                        failed_attempts = 0, locked_until = 0
                 WHERE username = ?2",
                params![hash, username],
            )
            .map_err(db_err)?;
        if changed == 0 {
            return Err(ApiError::not_found("Akun tidak ditemukan."));
        }
        store::insert_audit(
            &conn,
            "Admin",
            "Reset PIN",
            &username,
            now,
            "PIN direset admin; pengguna wajib mengganti PIN saat login berikutnya.",
            false,
        )
        .map_err(db_err)?;
    }
    state.sessions.remove_user(&username);
    Ok(Json(json!({ "ok": true, "username": username })))
}

pub(crate) async fn admin_demo_clock(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<DemoClockReq>, JsonRejection>,
) -> ApiResult<Json<Value>> {
    store::require_admin(&state, &headers)?;
    let body = store::json_body(body)?;
    if body.offset_secs.is_some() && body.jam.is_some() {
        return Err(ApiError::bad_request(
            "Isi salah satu saja: offset_secs atau jam.",
        ));
    }
    if body.offset_secs.is_none() && body.jam.is_none() {
        return Err(ApiError::bad_request(
            "Isi offset_secs (detik) atau jam (HH:MM WIB).",
        ));
    }
    if let Some(jam) = body.jam.as_deref() {
        if clock::parse_hhmm(jam).is_none() {
            return Err(ApiError::bad_request("Format jam harus HH:MM."));
        }
        state.clock.set_jam(jam).map_err(ApiError::bad_request)?;
    }
    if let Some(offset) = body.offset_secs {
        state.clock.set_offset(offset);
    }
    let now = state.clock.now_unix();
    let wib = clock::wib(now);
    Ok(Json(json!({
        "ok": true,
        "offset_secs": state.clock.offset(),
        "now_unix": now,
        "tanggal": wib.tanggal,
        "hari": wib.hari,
        "jam": format!("{:02}:{:02}", wib.hour, wib.minute)
    })))
}

#[allow(dead_code)]
pub(crate) fn _status_ok() -> StatusCode {
    StatusCode::OK
}
