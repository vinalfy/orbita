//! Handler Saran Orbit, Tanya Orbit (AI), Ruang BK, rencana pendampingan,
//! dan catatan konseling. Isi konseling hanya keluar lewat peran BK.

use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::agent;
use crate::ai;
use crate::auth::Session;
use crate::model::*;
use crate::store::{self, SaranRow};
use crate::{db_err, ApiError, ApiResult, AppState};

fn require_student_exists(conn: &Connection, student_id: &str) -> ApiResult<(String, String, String)> {
    let row = conn
        .query_row(
            "SELECT id, name, kelas FROM students WHERE id = ?1",
            params![student_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    row.ok_or_else(|| ApiError::not_found("Siswa tidak ditemukan."))
}

fn load_visible_saran(
    conn: &Connection,
    session: &Session,
    id: &str,
    now_unix: i64,
) -> ApiResult<SaranRow> {
    let row = store::load_saran_by_id(conn, id, now_unix)
        .map_err(db_err)?
        .ok_or_else(|| ApiError::not_found("Saran Orbit tidak ditemukan."))?;
    if !store::saran_visible(conn, session, &row).map_err(db_err)? {
        return Err(ApiError::forbidden(
            "Saran ini ditujukan untuk guru lain.",
        ));
    }
    Ok(row)
}

fn insert_riwayat(
    conn: &Connection,
    saran_id: &str,
    now_unix: i64,
    aksi: &str,
    oleh: &str,
    alasan: &str,
    teks: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO saran_riwayat (saran_id, tanggal_unix, aksi, oleh, alasan, teks)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![saran_id, now_unix, aksi, oleh, alasan, teks],
    )?;
    Ok(())
}

/// Jalankan aksi yang tertunda di payload saran setelah guru memutuskan
/// (setujui atau setujui dengan edit). Agen sendiri tidak pernah menjalankan ini.
fn execute_payload(
    conn: &Connection,
    session: &Session,
    row: &SaranRow,
    now_unix: i64,
) -> rusqlite::Result<()> {
    let payload: Value = serde_json::from_str(&row.payload).unwrap_or_else(|_| json!({}));
    let aksi = payload["jenis_aksi"].as_str().unwrap_or("");
    if aksi == "evaluasi"
        && payload["rekomendasi"].as_str().unwrap_or("") == "selesai"
    {
        if let Some(plan_id) = payload["plan_id"].as_str().filter(|s| !s.is_empty()) {
            conn.execute(
                "UPDATE rencana_pendampingan
                 SET selesai = 1, status = 'Selesai', selesai_pada_unix = ?1
                 WHERE id = ?2 AND selesai = 0",
                params![now_unix, plan_id],
            )?;
        }
        return Ok(());
    }
    if aksi == "rencana" || aksi == "evaluasi" {
        let judul = payload["judul"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if row.data.student_nama.is_empty() {
                    "Pendampingan siswa 2 minggu".to_string()
                } else {
                    format!("Pendampingan {} 2 minggu", row.data.student_nama)
                }
            });
        let deskripsi = payload["deskripsi"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| row.data.ringkasan.clone());
        let _plan_id = agent::simpan_rencana(
            conn,
            &row.data.student_id,
            judul.trim(),
            deskripsi.trim(),
            &session.nama_lengkap(),
            now_unix,
            &row.data.id,
        )?;
        let kirim_rujukan = payload["kirim_rujukan"].as_bool().unwrap_or(false);
        if kirim_rujukan && !row.data.student_id.is_empty() {
            let alasan = payload["rujukan_alasan"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Saran pendampingan disetujui guru.");
            let catatan = payload["rujukan_catatan"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Rujukan dibuat setelah saran Orbit disetujui.");
            agent::kirim_rujukan(
                conn,
                &row.data.student_id,
                &row.data.kelas,
                &session.nama_lengkap(),
                alasan,
                catatan,
                now_unix,
            )?;
        }
    }
    Ok(())
}

pub(crate) async fn list_saran(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<SaranOrbit>>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    agent::tick_agent(&conn, now).map_err(db_err)?;
    let list = store::load_saran_visible(&conn, &session, now)?;
    Ok(Json(list))
}

pub(crate) async fn setujui_saran(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<SaranOrbit>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let mut conn = state.db.lock().unwrap();
    let row = load_visible_saran(&conn, &session, &id, now)?;
    if row.data.status != StatusSaran::Menunggu {
        return Err(ApiError::bad_request(
            "Saran ini sudah diputuskan sebelumnya.",
        ));
    }
    let aktor = session.nama_lengkap();
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE saran_orbit SET status = 'Disetujui', alasan_keputusan = '' WHERE id = ?1",
        params![id],
    )
    .map_err(db_err)?;
    insert_riwayat(
        &tx,
        &id,
        now,
        "Disetujui",
        &aktor,
        "",
        &row.data.ringkasan,
    )
    .map_err(db_err)?;
    execute_payload(&tx, &session, &row, now).map_err(db_err)?;
    store::insert_audit(
        &tx,
        &aktor,
        "Menyetujui saran Orbit",
        if row.data.student_id.is_empty() {
            &row.data.kelas
        } else {
            &row.data.student_id
        },
        now,
        &row.data.ringkasan,
        false,
    )
    .map_err(db_err)?;
    tx.commit().map_err(db_err)?;
    let saran = store::load_saran_by_id(&conn, &id, now)
        .map_err(db_err)?
        .map(|r| r.data)
        .ok_or_else(|| ApiError::not_found("Saran Orbit tidak ditemukan."))?;
    Ok(Json(saran))
}

pub(crate) async fn edit_saran(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Result<Json<EditSaranReq>, JsonRejection>,
) -> ApiResult<Json<SaranOrbit>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let body = store::json_body(body)?;
    let ringkasan = body.ringkasan.trim().to_string();
    if ringkasan.is_empty() {
        return Err(ApiError::bad_request("Ringkasan saran wajib diisi."));
    }
    if ringkasan.chars().count() > 1000 {
        return Err(ApiError::bad_request(
            "Ringkasan saran maksimal 1000 karakter.",
        ));
    }
    let alasan = body.alasan.trim().to_string();
    if alasan.chars().count() > 300 {
        return Err(ApiError::bad_request(
            "Alasan edit maksimal 300 karakter.",
        ));
    }
    let now = state.clock.now_unix();
    let mut conn = state.db.lock().unwrap();
    let row = load_visible_saran(&conn, &session, &id, now)?;
    if row.data.status != StatusSaran::Menunggu {
        return Err(ApiError::bad_request(
            "Saran ini sudah diputuskan sebelumnya.",
        ));
    }
    let aktor = session.nama_lengkap();
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE saran_orbit SET ringkasan = ?1, status = 'Diedit', alasan_keputusan = ?2
         WHERE id = ?3",
        params![ringkasan, alasan, id],
    )
    .map_err(db_err)?;
    insert_riwayat(
        &tx,
        &id,
        now,
        "Diedit",
        &aktor,
        &alasan,
        &ringkasan,
    )
    .map_err(db_err)?;
    execute_payload(&tx, &session, &row, now).map_err(db_err)?;
    store::insert_audit(
        &tx,
        &aktor,
        "Menyetujui saran Orbit dengan edit",
        if row.data.student_id.is_empty() {
            &row.data.kelas
        } else {
            &row.data.student_id
        },
        now,
        &ringkasan,
        false,
    )
    .map_err(db_err)?;
    tx.commit().map_err(db_err)?;
    let saran = store::load_saran_by_id(&conn, &id, now)
        .map_err(db_err)?
        .map(|r| r.data)
        .ok_or_else(|| ApiError::not_found("Saran Orbit tidak ditemukan."))?;
    Ok(Json(saran))
}

pub(crate) async fn tolak_saran(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Result<Json<AlasanReq>, JsonRejection>,
) -> ApiResult<Json<SaranOrbit>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let body = store::json_body(body)?;
    let alasan = body.alasan.trim().to_string();
    if alasan.is_empty() {
        return Err(ApiError::bad_request("Alasan penolakan wajib diisi."));
    }
    if alasan.chars().count() > 300 {
        return Err(ApiError::bad_request(
            "Alasan penolakan maksimal 300 karakter.",
        ));
    }
    let now = state.clock.now_unix();
    let mut conn = state.db.lock().unwrap();
    let row = load_visible_saran(&conn, &session, &id, now)?;
    if row.data.status != StatusSaran::Menunggu {
        return Err(ApiError::bad_request(
            "Saran ini sudah diputuskan sebelumnya.",
        ));
    }
    let aktor = session.nama_lengkap();
    let tx = conn.transaction().map_err(db_err)?;
    tx.execute(
        "UPDATE saran_orbit SET status = 'Ditolak', alasan_keputusan = ?1 WHERE id = ?2",
        params![alasan, id],
    )
    .map_err(db_err)?;
    insert_riwayat(
        &tx,
        &id,
        now,
        "Ditolak",
        &aktor,
        &alasan,
        &row.data.ringkasan,
    )
    .map_err(db_err)?;
    store::insert_audit(
        &tx,
        &aktor,
        "Menolak saran Orbit",
        if row.data.student_id.is_empty() {
            &row.data.kelas
        } else {
            &row.data.student_id
        },
        now,
        &alasan,
        false,
    )
    .map_err(db_err)?;
    tx.commit().map_err(db_err)?;
    let saran = store::load_saran_by_id(&conn, &id, now)
        .map_err(db_err)?
        .map(|r| r.data)
        .ok_or_else(|| ApiError::not_found("Saran Orbit tidak ditemukan."))?;
    Ok(Json(saran))
}

fn allowed_mapel_for(
    conn: &Connection,
    session: &Session,
    student: &Student,
) -> ApiResult<Option<Vec<String>>> {
    if session.is_bk() {
        return Ok(None);
    }
    if session.has(Role::WaliKelas) && session.wali_kelas.as_deref() == Some(student.kelas.as_str()) {
        return Ok(None);
    }
    if session.has(Role::GuruMapel) {
        let mapel = store::own_mapel(conn, session).map_err(db_err)?;
        return Ok(Some(mapel));
    }
    Ok(Some(Vec::new()))
}

fn prepare_tanya_prompt(
    state: &AppState,
    session: &Session,
    pertanyaan: &str,
    student_id: Option<&str>,
    now: i64,
) -> ApiResult<(String, Option<String>)> {
    let conn = state.db.lock().unwrap();
    agent::tick_agent(&conn, now).map_err(db_err)?;

    // Semua nama siswa di database dianonimkan, bukan hanya yang terlihat,
    // agar nama tidak pernah bocor ke prompt.
    let names: Vec<String> = {
        let mut stmt = conn.prepare("SELECT name FROM students").map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(db_err)?;
        rows.filter_map(|r| r.ok()).collect()
    };

    let mut restore_to: Option<String> = None;
    let context = if let Some(student_id) = student_id {
        let all = agent::load_students(&conn, now).map_err(db_err)?;
        let Some(student) = all.into_iter().find(|s| s.id == student_id) else {
            return Err(ApiError::not_found("Siswa tidak ditemukan."));
        };
        if !store::student_visible(&conn, session, &student).map_err(db_err)? {
            return Err(ApiError::forbidden(
                "Anda tidak memiliki akses ke data siswa ini.",
            ));
        }
        let allowed = allowed_mapel_for(&conn, session, &student)?;
        let ctx = ai::student_context(&conn, &student.id, now, allowed.as_deref())
            .map_err(ApiError::internal)?;
        restore_to = Some(student.name.clone());
        ctx
    } else {
        let students = store::load_students_visible(&conn, session, now)?;
        let ids: Vec<String> = students.iter().map(|s| s.id.clone()).collect();
        let allowed: Option<Vec<String>> =
            if session.is_bk() || session.has(Role::WaliKelas) {
                None
            } else if session.has(Role::GuruMapel) {
                Some(store::own_mapel(&conn, session).map_err(db_err)?)
            } else {
                Some(Vec::new())
            };
        if ids.is_empty() {
            "Tidak ada data siswa yang bisa diakses oleh akun ini.".to_string()
        } else {
            ai::general_context(&conn, &ids, now, allowed.as_deref())
                .map_err(ApiError::internal)?
        }
    };

    let context_anon = ai::anonymize_names(&context, &names);
    let pertanyaan_anon = ai::anonymize_names(pertanyaan, &names);
    let prompt = ai::user_prompt_tanya(&pertanyaan_anon, &context_anon);
    Ok((prompt, restore_to))
}

pub(crate) async fn tanya_orbit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    crate::limit::ClientIp(ip): crate::limit::ClientIp,
    body: Result<Json<TanyaReq>, JsonRejection>,
) -> ApiResult<Json<TanyaRes>> {
    let (_, session) = store::require_active(&state, &headers)?;
    if let Err(retry) = state.limiter.cek_tanya(&session, ip) {
        return Err(ApiError::too_many_requests(
            "Terlalu banyak permintaan. Coba lagi nanti.",
            retry,
        ));
    }
    let body = store::json_body(body)?;
    let pertanyaan = body.pertanyaan.trim().to_string();
    if pertanyaan.is_empty() {
        return Err(ApiError::bad_request("Pertanyaan wajib diisi."));
    }
    if pertanyaan.chars().count() > 1000 {
        return Err(ApiError::bad_request(
            "Pertanyaan maksimal 1000 karakter.",
        ));
    }

    let api_key = state
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string);
    let model = state.model.trim().to_string();
    let (Some(api_key), false) = (api_key, model.is_empty()) else {
        return Err(ApiError::service_unavailable(
            "Fitur Tanya Orbit belum dikonfigurasi di server. Isi VIKEY_API_KEY dan VIKEY_MODEL lalu jalankan ulang server.",
        ));
    };

    let now = state.clock.now_unix();
    let student_id = body
        .student_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let (user_prompt, restore_to) = prepare_tanya_prompt(
        &state,
        &session,
        &pertanyaan,
        student_id.as_deref(),
        now,
    )?;
    let system_prompt = ai::system_prompt(ai::AiKind::Tanya);

    let answer = ai::call_vikey(
        &state.http,
        &state.ai_base_url,
        &api_key,
        &model,
        system_prompt,
        &user_prompt,
    )
    .await
    .map_err(ApiError::bad_gateway)?;

    let jawaban = match restore_to {
        Some(name) => ai::restore_name(&answer, &name),
        None => answer,
    };
    Ok(Json(TanyaRes {
        jawaban,
        label: AI_LABEL.to_string(),
    }))
}

pub(crate) async fn ruang_bk(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<RuangBkRes>> {
    let (_, session) = store::require_active(&state, &headers)?;
    if !session.is_bk() {
        return Err(ApiError::forbidden(
            "Ruang BK hanya dapat dibuka oleh guru BK.",
        ));
    }
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    agent::tick_agent(&conn, now).map_err(db_err)?;
    Ok(Json(RuangBkRes {
        rujukan: store::load_rujukan_all(&conn).map_err(db_err)?,
        konseling: store::load_konseling_all(&conn).map_err(db_err)?,
        rencana_pendampingan: agent::load_rencana_all(&conn).map_err(db_err)?,
        audit_log: store::load_audit_all(&conn, true).map_err(db_err)?,
    }))
}

pub(crate) async fn selesai_rencana(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<RencanaPendampingan>> {
    let (_, session) = store::require_active(&state, &headers)?;
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let plans = agent::load_rencana_all(&conn).map_err(db_err)?;
    let plan = plans
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| ApiError::not_found("Rencana pendampingan tidak ditemukan."))?;
    if !plan.student_id.is_empty() {
        let student = {
            let all = agent::load_students(&conn, now).map_err(db_err)?;
            all.into_iter().find(|s| s.id == plan.student_id)
        };
        let Some(student) = student else {
            return Err(ApiError::not_found("Siswa rencana tidak ditemukan."));
        };
        if !store::student_visible(&conn, &session, &student).map_err(db_err)? {
            return Err(ApiError::forbidden(
                "Anda tidak memiliki akses ke rencana siswa ini.",
            ));
        }
    }
    if !plan.selesai {
        conn.execute(
            "UPDATE rencana_pendampingan
             SET selesai = 1, status = 'Selesai', selesai_pada_unix = ?1
             WHERE id = ?2",
            params![now, id],
        )
        .map_err(db_err)?;
        store::insert_audit(
            &conn,
            &session.nama_lengkap(),
            "Menandai rencana pendampingan selesai",
            if plan.student_id.is_empty() {
                &id
            } else {
                &plan.student_id
            },
            now,
            &plan.judul,
            false,
        )
        .map_err(db_err)?;
    }
    let updated = agent::load_rencana_all(&conn)
        .map_err(db_err)?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| ApiError::not_found("Rencana pendampingan tidak ditemukan."))?;
    Ok(Json(updated))
}

pub(crate) async fn tambah_konseling(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<KonselingReq>, JsonRejection>,
) -> ApiResult<Json<Konseling>> {
    let (_, session) = store::require_active(&state, &headers)?;
    if !session.is_bk() {
        return Err(ApiError::forbidden(
            "Catatan konseling hanya dapat ditambah oleh guru BK.",
        ));
    }
    let body = store::json_body(body)?;
    let topik = body.topik.trim().to_string();
    let isi = body.isi.trim().to_string();
    if topik.is_empty() {
        return Err(ApiError::bad_request("Topik konseling wajib diisi."));
    }
    if isi.is_empty() {
        return Err(ApiError::bad_request("Isi konseling wajib diisi."));
    }
    if topik.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "Topik konseling maksimal 200 karakter.",
        ));
    }
    if isi.chars().count() > 2000 {
        return Err(ApiError::bad_request(
            "Isi konseling maksimal 2000 karakter.",
        ));
    }
    let now = state.clock.now_unix();
    let conn = state.db.lock().unwrap();
    let (student_id, _nama, _kelas) = require_student_exists(&conn, body.student_id.trim())?;
    let id = store::next_id(&conn, "c", "konseling").map_err(db_err)?;
    let konselor = session.nama_lengkap();
    conn.execute(
        "INSERT INTO konseling (id, student_id, tanggal_unix, topik, isi, konselor)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, student_id, now, topik, isi, konselor],
    )
    .map_err(db_err)?;
    store::insert_audit(
        &conn,
        &konselor,
        "Menambah catatan konseling",
        &student_id,
        now,
        &format!("Catatan konseling baru: {topik}"),
        true,
    )
    .map_err(db_err)?;
    Ok(Json(Konseling {
        id,
        student_id,
        tanggal: crate::clock::wib(now).tanggal_jam,
        isi,
        topik,
        konselor,
    }))
}
