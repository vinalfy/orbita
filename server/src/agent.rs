//! Aturan deterministik Status Orbit dan Orbit Agent.
//!
//! Agen hanya memantau, menganalisis, mengingatkan, menyusun draf, dan menjadwalkan
//! cek ulang. Agen tidak pernah mengubah nilai/absensi, tidak mendiagnosis, tidak
//! memberi sanksi, tidak membuka catatan konseling, dan tidak mengirim rujukan
//! sebelum saran disetujui/disetujui dengan edit oleh guru.

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::clock;
use crate::model::*;

#[derive(Clone, Debug)]
pub struct GradeDrop {
    pub mapel: String,
    pub sebelum: f64,
    pub sekarang: f64,
    pub turun: f64,
}

#[derive(Clone, Debug)]
pub struct StudentSignals {
    pub alpa_14: u32,
    pub alpa_by_mapel: Vec<(String, u32)>,
    pub grade_drops: Vec<GradeDrop>,
    pub status: StatusOrbit,
    pub alasan: String,
}

#[derive(Clone, Debug)]
pub struct SaranDraft {
    pub student_id: String,
    pub kelas: String,
    pub jenis: String,
    pub target_peran: String,
    pub target_username: String,
    pub mapel: String,
    pub ringkasan: String,
    pub alasan: String,
    pub data_pendukung: Vec<String>,
    pub payload: Value,
    pub dedupe_key: String,
}

/// Hitung sinyal siswa dari data absensi per sesi dan riwayat nilai.
/// Aturan PDF:
/// - 2 kali alpa dalam 14 hari ATAU nilai turun >= 10 poin -> PerluPerhatian
/// - 3 kali alpa dalam 14 hari ATAU alpa berulang (>=2) disertai nilai turun
///   -> PerluTindakLanjut
/// - selain itu Stabil.
pub fn compute_student_status(
    conn: &Connection,
    student_id: &str,
    now_unix: i64,
) -> rusqlite::Result<StudentSignals> {
    let today = clock::wib(now_unix).days;

    let mut alpa_by_mapel: Vec<(String, u32)> = Vec::new();
    let mut alpa_14: u32 = 0;
    {
        let mut stmt = conn.prepare(
            "SELECT a.tanggal_iso, j.mapel
             FROM absensi_sesi a JOIN jadwal j ON j.id = a.jadwal_id
             WHERE a.student_id = ?1 AND a.status = 'Alpa'",
        )?;
        let rows = stmt.query_map(params![student_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (tanggal, mapel) = row?;
            let Some(days) = clock::parse_iso_days(&tanggal) else {
                continue;
            };
            let age = today - days;
            if (0..14).contains(&age) {
                alpa_14 += 1;
                if let Some(slot) = alpa_by_mapel.iter_mut().find(|(m, _)| *m == mapel) {
                    slot.1 += 1;
                } else {
                    alpa_by_mapel.push((mapel, 1));
                }
            }
        }
    }

    let mut mapel_list: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT mapel FROM nilai_riwayat WHERE student_id = ?1 ORDER BY mapel",
        )?;
        let rows = stmt.query_map(params![student_id], |r| r.get::<_, String>(0))?;
        rows.filter_map(|r| r.ok()).collect()
    };
    if mapel_list.is_empty() {
        let mut stmt = conn.prepare("SELECT DISTINCT mapel FROM nilai WHERE student_id = ?1")?;
        let rows = stmt.query_map(params![student_id], |r| r.get::<_, String>(0))?;
        mapel_list = rows.filter_map(|r| r.ok()).collect();
    }

    let mut grade_drops = Vec::new();
    for mapel in mapel_list {
        let mut stmt = conn.prepare(
            "SELECT nilai_akhir FROM nilai_riwayat
             WHERE student_id = ?1 AND mapel = ?2 ORDER BY id DESC LIMIT 2",
        )?;
        let vals: Vec<f64> = stmt
            .query_map(params![student_id, mapel], |r| r.get::<_, f64>(0))?
            .filter_map(|r| r.ok())
            .collect();
        if vals.len() == 2 {
            let sekarang = vals[0];
            let sebelum = vals[1];
            let turun = sebelum - sekarang;
            if turun >= 10.0 - 1e-6 {
                grade_drops.push(GradeDrop {
                    mapel,
                    sebelum,
                    sekarang,
                    turun,
                });
            }
        }
    }

    let any_drop = !grade_drops.is_empty();
    let status = if alpa_14 >= 3 || (alpa_14 >= 2 && any_drop) {
        StatusOrbit::PerluTindakLanjut
    } else if alpa_14 >= 2 || any_drop {
        StatusOrbit::PerluPerhatian
    } else {
        StatusOrbit::Stabil
    };

    let mut reasons: Vec<String> = Vec::new();
    if alpa_14 > 0 {
        reasons.push(format!("{alpa_14} kali alpa dalam 14 hari terakhir"));
    }
    for d in &grade_drops {
        reasons.push(format!(
            "nilai {} turun {:.1} poin ({:.1} → {:.1})",
            d.mapel, d.turun, d.sebelum, d.sekarang
        ));
    }
    let alasan = if reasons.is_empty() {
        "Tidak ada pemicu; kehadiran dan nilai dalam batas stabil.".to_string()
    } else {
        format!("{}.", reasons.join("; "))
    };

    Ok(StudentSignals {
        alpa_14,
        alpa_by_mapel,
        grade_drops,
        status,
        alasan,
    })
}

/// Tool `ambil_absensi`: rekap kehadiran seluruh sesi yang tercatat.
pub fn ambil_absensi(conn: &Connection, student_id: &str) -> rusqlite::Result<Absensi> {
    let mut out = Absensi {
        student_id: student_id.to_string(),
        ..Default::default()
    };
    let mut stmt = conn.prepare(
        "SELECT status, COUNT(*) FROM absensi_sesi
         WHERE student_id = ?1 AND status IN ('Hadir','Izin','Sakit','Alpa')
         GROUP BY status",
    )?;
    let rows = stmt.query_map(params![student_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?))
    })?;
    for row in rows {
        let (status, count) = row?;
        match status.as_str() {
            "Hadir" => out.hadir = count,
            "Izin" => out.izin = count,
            "Sakit" => out.sakit = count,
            "Alpa" => out.alpa = count,
            _ => {}
        }
    }
    out.tidak_hadir = out.izin + out.sakit + out.alpa;
    Ok(out)
}

pub fn load_absensi_recap_all(conn: &Connection) -> rusqlite::Result<Vec<Absensi>> {
    let mut ids: Vec<String> = {
        let mut stmt = conn.prepare("SELECT id FROM students ORDER BY nomor_absen, id")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        rows.filter_map(|r| r.ok()).collect()
    };
    let mut out = Vec::new();
    for id in ids.drain(..) {
        out.push(ambil_absensi(conn, &id)?);
    }
    Ok(out)
}

pub fn load_students(conn: &Connection, now_unix: i64) -> rusqlite::Result<Vec<Student>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, kelas, nomor_absen, foto_formal
         FROM students ORDER BY nomor_absen, id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, u32>(3)?,
            r.get::<_, String>(4)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, name, kelas, nomor_absen, foto_formal) = row?;
        let sig = compute_student_status(conn, &id, now_unix)?;
        out.push(Student {
            id,
            name,
            kelas,
            nomor_absen,
            foto_formal,
            status_orbit: Some(sig.status),
            alasan_orbit: sig.alasan,
        });
    }
    Ok(out)
}

/// Tool `ambil_jadwal`: jadwal milik guru untuk hari ini beserta status jam.
pub fn ambil_jadwal(conn: &Connection, guru_id: &str, now_unix: i64) -> rusqlite::Result<Vec<Jadwal>> {
    let wib = clock::wib(now_unix);
    let now_min = wib.hour * 60 + wib.minute;
    let mut stmt = conn.prepare(
        "SELECT id, mapel, kelas, ruang, jam_mulai, jam_selesai, mode
         FROM jadwal WHERE guru_id = ?1 ORDER BY jam_mulai, id",
    )?;
    let rows = stmt.query_map(params![guru_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, mapel, kelas, ruang, jam_mulai, jam_selesai, mode) = row?;
        let start = clock::parse_hhmm(&jam_mulai).unwrap_or(0);
        let end = clock::parse_hhmm(&jam_selesai).unwrap_or(start);
        let status = if now_min < start {
            StatusJadwal::AkanDatang
        } else if now_min < end {
            StatusJadwal::Berlangsung
        } else {
            StatusJadwal::Selesai
        };
        out.push(Jadwal {
            id,
            mapel,
            kelas,
            ruang,
            hari: wib.hari.to_string(),
            tanggal: wib.tanggal.clone(),
            jam_mulai,
            jam_selesai,
            status,
            mode: ModeSesi::parse(&mode).unwrap_or(ModeSesi::Mengajar),
        });
    }
    Ok(out)
}

/// Tool `ambil_nilai`: nilai siswa (opsional difilter satu mapel) tanpa data konseling.
pub fn ambil_nilai(
    conn: &Connection,
    student_id: &str,
    mapel_filter: Option<&str>,
) -> rusqlite::Result<Vec<Nilai>> {
    let sql = "SELECT n.id, n.student_id, n.mapel, n.tugas, n.uts, n.uas, n.nilai_akhir,
                      n.deskripsi, n.deskripsi_disetujui, n.terkunci, u.nama, u.gelar
               FROM nilai n LEFT JOIN users u ON u.guru_id = n.guru_id
               WHERE n.student_id = ?1
               ORDER BY n.mapel, n.id";
    let mut stmt = conn.prepare(sql)?;
    let map_row = |r: &rusqlite::Row| -> rusqlite::Result<Nilai> {
        let disetujui = r.get::<_, i64>(8)? != 0;
        let nama: Option<String> = r.get(10)?;
        let gelar: Option<String> = r.get(11)?;
        let guru_nama = nama
            .map(|n| format_nama_gelar(&n, gelar.as_deref().unwrap_or("")))
            .unwrap_or_default();
        Ok(Nilai {
            id: r.get(0)?,
            student_id: r.get(1)?,
            mapel: r.get(2)?,
            tugas: r.get(3)?,
            uts: r.get(4)?,
            uas: r.get(5)?,
            nilai_akhir: r.get(6)?,
            deskripsi: r.get(7)?,
            deskripsi_disetujui: disetujui,
            guru_nama,
            terkunci: r.get::<_, i64>(9)? != 0,
            label: if disetujui { String::new() } else { AI_LABEL.to_string() },
        })
    };
    let rows = stmt.query_map(params![student_id], map_row)?;
    let mut out = Vec::new();
    for row in rows {
        let n = row?;
        if let Some(filter) = mapel_filter {
            if !n.mapel.eq_ignore_ascii_case(filter) {
                continue;
            }
        }
        out.push(n);
    }
    Ok(out)
}

/// Tool `ambil_catatan`: hanya rencana pendampingan/catatan wali (bukan konseling).
pub fn ambil_catatan(conn: &Connection, student_id: &str) -> rusqlite::Result<Vec<RencanaPendampingan>> {
    load_rencana(conn, Some(student_id))
}

fn next_id(conn: &Connection, prefix: &str, table: &str) -> rusqlite::Result<String> {
    let start = prefix.len() + 1;
    let sql = format!(
        "SELECT COALESCE(MAX(CAST(SUBSTR(id, {start}) AS INTEGER)), 0) FROM {table} WHERE id LIKE ?1"
    );
    let last: i64 = conn.query_row(&sql, params![format!("{prefix}%")], |r| r.get(0))?;
    Ok(format!("{prefix}{}", last + 1))
}

fn insert_saran_if_new(conn: &Connection, draft: &SaranDraft, now_unix: i64) -> rusqlite::Result<Option<String>> {
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM saran_orbit WHERE dedupe_key = ?1",
        params![draft.dedupe_key],
        |r| r.get(0),
    )?;
    if exists > 0 {
        return Ok(None);
    }
    let id = next_id(conn, "so", "saran_orbit")?;
    conn.execute(
        "INSERT INTO saran_orbit (id, student_id, kelas, jenis, target_peran, target_username, mapel,
            ringkasan, alasan, data_pendukung_json, status, alasan_keputusan, dibuat_pada_unix,
            payload_json, dedupe_key, label)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'Menunggu', '', ?11, ?12, ?13, ?14)",
        params![
            id,
            draft.student_id,
            draft.kelas,
            draft.jenis,
            draft.target_peran,
            draft.target_username,
            draft.mapel,
            draft.ringkasan,
            draft.alasan,
            serde_json::to_string(&draft.data_pendukung).unwrap_or_else(|_| "[]".into()),
            now_unix,
            draft.payload.to_string(),
            draft.dedupe_key,
            AI_LABEL
        ],
    )?;
    Ok(Some(id))
}

fn wali_username(conn: &Connection, kelas: &str) -> Option<String> {
    conn.query_row(
        "SELECT username FROM users WHERE wali_kelas = ?1 AND roles LIKE '%WaliKelas%' LIMIT 1",
        params![kelas],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
}

fn guru_mapel_untuk(conn: &Connection, kelas: &str, mapel: &str) -> Option<String> {
    conn.query_row(
        "SELECT u.username FROM jadwal j JOIN users u ON u.guru_id = j.guru_id
         WHERE j.kelas = ?1 AND lower(j.mapel) = lower(?2) AND j.mode = 'Mengajar' LIMIT 1",
        params![kelas, mapel],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
}

/// Tool `buat_draf_rencana`: susun draf rencana 2 minggu dari sinyal siswa.
pub fn buat_draf_rencana(
    conn: &Connection,
    student_id: &str,
    now_unix: i64,
) -> rusqlite::Result<Option<SaranDraft>> {
    let sig = compute_student_status(conn, student_id, now_unix)?;
    if sig.status == StatusOrbit::Stabil {
        return Ok(None);
    }
    let Some((name, kelas)): Option<(String, String)> = conn
        .query_row(
            "SELECT name, kelas FROM students WHERE id = ?1",
            params![student_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };

    let has_attendance = sig.alpa_14 > 0;
    let only_single_subject = sig.status == StatusOrbit::PerluPerhatian
        && !has_attendance
        && sig.grade_drops.len() == 1;
    let (target_peran, target_username, mapel) = if only_single_subject {
        let m = sig.grade_drops[0].mapel.clone();
        let user = guru_mapel_untuk(conn, &kelas, &m).unwrap_or_default();
        ("GuruMapel".to_string(), user, m)
    } else {
        let user = wali_username(conn, &kelas).unwrap_or_default();
        ("WaliKelas".to_string(), user, String::new())
    };
    let kirim_rujukan = sig.status == StatusOrbit::PerluTindakLanjut;

    let mut data: Vec<String> = Vec::new();
    if sig.alpa_14 > 0 {
        let detail = sig
            .alpa_by_mapel
            .iter()
            .map(|(m, c)| format!("{c} di {m}"))
            .collect::<Vec<_>>()
            .join(", ");
        data.push(format!(
            "{} kali alpa dalam 14 hari terakhir ({detail})",
            sig.alpa_14
        ));
    }
    for d in &sig.grade_drops {
        data.push(format!(
            "Nilai {} turun {:.1} poin ({:.1} → {:.1})",
            d.mapel, d.turun, d.sebelum, d.sekarang
        ));
    }
    // Pencari pola: alpa berulang pada sesi/mapel tertentu.
    for (m, c) in &sig.alpa_by_mapel {
        if *c >= 2 {
            data.push(format!(
                "Pola: {c} kali alpa pada sesi {m} dalam 14 hari terakhir"
            ));
        }
    }

    let (ringkasan, judul, deskripsi) = if target_peran == "GuruMapel" {
        let d = &sig.grade_drops[0];
        (
            format!(
                "Ajak {name} bicara tentang penurunan nilai {} {:.1} poin dan tawarkan latihan tambahan.",
                d.mapel, d.turun
            ),
            format!("Pendampingan {} {} 2 minggu", d.mapel, name),
            format!(
                "1) Ajak {name} bicara tentang kesulitan belajar {} (H+1, guru mapel). 2) Berikan latihan tambahan dan pantau hasil tugas (H+7, guru mapel). 3) Cek ulang nilai dan kehadiran H+14 (Orbit Agent).",
                d.mapel
            ),
        )
    } else if kirim_rujukan {
        (
            format!(
                "Rencana pendampingan 2 minggu untuk {name}: obrolan singkat dengan wali kelas, pemantauan kehadiran dan nilai, lalu rujukan ke BK bila diperlukan."
            ),
            format!("Pendampingan {} 2 minggu", name),
            format!(
                "1) Obrolan singkat wali kelas dengan {name} (H+1). 2) Pemantauan kehadiran dan nilai (H+7, wali kelas dan guru mapel). 3) Rujukan ke BK bila belum membaik (H+10, wali kelas). 4) Cek ulang otomatis H+14 (Orbit Agent)."
            ),
        )
    } else {
        (
            format!(
                "Rencana pendampingan 2 minggu untuk {name}: wali kelas mengobrol dengan siswa dan memantau kehadiran."
            ),
            format!("Pendampingan {} 2 minggu", name),
            format!(
                "1) Obrolan singkat wali kelas dengan {name} (H+1). 2) Pantau kehadiran dan catatan kelas (H+7). 3) Cek ulang H+14 (Orbit Agent)."
            ),
        )
    };
    data.push(format!(
        "Rencana 2 minggu: langkah H+1, H+7, cek ulang H+14; penanggung jawab {}",
        if target_peran == "GuruMapel" { "guru mapel" } else { "wali kelas" }
    ));

    let alasan = format!(
        "Aturan Status Orbit terpenuhi: {}. {} perlu meninjau draf ini sebelum tindakan dijalankan.",
        sig.alasan,
        if target_peran == "GuruMapel" { "Guru mapel" } else { "Wali kelas" }
    );
    let payload = json!({
        "jenis_aksi": "rencana",
        "kirim_rujukan": kirim_rujukan,
        "judul": judul,
        "deskripsi": deskripsi,
        "tenggat_hari": 14,
        "rujukan_alasan": if kirim_rujukan { Value::String(sig.alasan.clone()) } else { Value::Null },
        "rujukan_catatan": "Rencana pendampingan 2 minggu disetujui guru."
    });

    Ok(Some(SaranDraft {
        student_id: student_id.to_string(),
        kelas,
        jenis: if target_peran == "GuruMapel" {
            "PendampinganMapel".to_string()
        } else {
            "RencanaPendampingan".to_string()
        },
        target_peran,
        target_username,
        mapel,
        ringkasan,
        alasan,
        data_pendukung: data,
        payload,
        dedupe_key: format!("status:{student_id}:{}", sig.status.as_str()),
    }))
}

/// Pastikan ada draf saran untuk siswa yang statusnya memicu aturan.
/// Dedupe mencegah saran dobel, termasuk saat guru mapel == wali kelas.
pub fn ensure_status_suggestion(
    conn: &Connection,
    student_id: &str,
    now_unix: i64,
) -> rusqlite::Result<Option<String>> {
    let pending_or_active: i64 = conn.query_row(
        "SELECT
            (SELECT COUNT(*) FROM saran_orbit WHERE student_id = ?1 AND status = 'Menunggu')
          + (SELECT COUNT(*) FROM rencana_pendampingan WHERE student_id = ?1 AND selesai = 0)",
        params![student_id],
        |r| r.get(0),
    )?;
    if pending_or_active > 0 {
        return Ok(None);
    }
    match buat_draf_rencana(conn, student_id, now_unix)? {
        Some(draft) => insert_saran_if_new(conn, &draft, now_unix),
        None => Ok(None),
    }
}

/// Tool `jadwalkan_cek_ulang`: 14 hari sejak keputusan.
pub fn jadwalkan_cek_ulang(now_unix: i64) -> i64 {
    now_unix + 14 * 86_400
}

pub fn snapshot_json(sig: &StudentSignals) -> String {
    json!({
        "status": sig.status.as_str(),
        "alpa_14": sig.alpa_14,
        "jumlah_turun": sig.grade_drops.len()
    })
    .to_string()
}

/// Tool `buat_draf_rencana` (dieksekusi setelah persetujuan): buat rencana pendampingan.
pub fn simpan_rencana(
    conn: &Connection,
    student_id: &str,
    judul: &str,
    deskripsi: &str,
    dibuat_oleh: &str,
    now_unix: i64,
    sumber_saran_id: &str,
) -> rusqlite::Result<String> {
    let id = next_id(conn, "rp", "rencana_pendampingan")?;
    let sig = compute_student_status(conn, student_id, now_unix)?;
    let tenggat = clock::iso_today_plus(jadwalkan_cek_ulang(now_unix), 0);
    conn.execute(
        "INSERT INTO rencana_pendampingan (id, student_id, judul, deskripsi, status, tenggat,
            selesai, dibuat_oleh, dibuat_pada_unix, selesai_pada_unix, cek_ulang_pada_unix,
            evaluasi_dibuat, snapshot_json, sumber_saran_id)
         VALUES (?1, ?2, ?3, ?4, 'Berjalan', ?5, 0, ?6, ?7, 0, ?8, 0, ?9, ?10)",
        params![
            id,
            student_id,
            judul,
            deskripsi,
            tenggat,
            dibuat_oleh,
            now_unix,
            jadwalkan_cek_ulang(now_unix),
            snapshot_json(&sig),
            sumber_saran_id
        ],
    )?;
    Ok(id)
}

/// Tool `kirim_rujukan`: hanya dipanggil setelah saran disetujui/disetujui dengan edit.
pub fn kirim_rujukan(
    conn: &Connection,
    student_id: &str,
    kelas: &str,
    pengirim: &str,
    alasan: &str,
    catatan: &str,
    now_unix: i64,
) -> rusqlite::Result<String> {
    let id = next_id(conn, "rj", "rujukan")?;
    conn.execute(
        "INSERT INTO rujukan (id, student_id, kelas, pengirim, alasan, catatan, status, tanggal_unix)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'Baru', ?7)",
        params![id, student_id, kelas, pengirim, alasan, catatan, now_unix],
    )?;
    Ok(id)
}

#[derive(Clone, Debug)]
pub struct Evaluation {
    pub plan_id: String,
    pub recommendation: String,
    pub old_status: StatusOrbit,
    pub new_status: StatusOrbit,
    pub old_alpa: u32,
    pub new_alpa: u32,
}

/// Tool `evaluasi_perkembangan`: bandingkan snapshot sebelum pendampingan dengan data kini.
pub fn evaluasi_perkembangan(
    conn: &Connection,
    plan_id: &str,
    now_unix: i64,
) -> rusqlite::Result<Option<Evaluation>> {
    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT student_id, snapshot_json, judul FROM rencana_pendampingan WHERE id = ?1 AND selesai = 0",
            params![plan_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((student_id, snapshot, _judul)) = row else {
        return Ok(None);
    };
    let snap: Value = serde_json::from_str(&snapshot).unwrap_or_else(|_| json!({}));
    let old_status = StatusOrbit::parse(snap["status"].as_str().unwrap_or("Stabil"))
        .unwrap_or(StatusOrbit::Stabil);
    let old_alpa = snap["alpa_14"].as_u64().unwrap_or(0) as u32;
    let sig = compute_student_status(conn, &student_id, now_unix)?;
    let recommendation = if sig.status.rank() < old_status.rank()
        || (sig.status == old_status && sig.alpa_14 == 0 && old_alpa > 0 && sig.grade_drops.is_empty())
    {
        "selesai"
    } else if sig.status.rank() > old_status.rank() {
        "baru"
    } else {
        "lanjut"
    };
    Ok(Some(Evaluation {
        plan_id: plan_id.to_string(),
        recommendation: recommendation.to_string(),
        old_status,
        new_status: sig.status,
        old_alpa,
        new_alpa: sig.alpa_14,
    }))
}

pub fn load_rencana(conn: &Connection, student_id: Option<&str>) -> rusqlite::Result<Vec<RencanaPendampingan>> {
    let mut out = Vec::new();
    let map_row = |r: &rusqlite::Row| -> rusqlite::Result<RencanaPendampingan> {
        Ok(RencanaPendampingan {
            id: r.get(0)?,
            student_id: r.get(1)?,
            student_nama: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
            judul: r.get(3)?,
            deskripsi: r.get(4)?,
            status: r.get(5)?,
            tenggat: r.get(6)?,
            selesai: r.get::<_, i64>(7)? != 0,
            dibuat_oleh: r.get(8)?,
        })
    };
    if let Some(sid) = student_id {
        let mut stmt = conn.prepare(
            "SELECT r.id, r.student_id, s.name, r.judul, r.deskripsi, r.status, r.tenggat,
                    r.selesai, r.dibuat_oleh
             FROM rencana_pendampingan r LEFT JOIN students s ON s.id = r.student_id
             WHERE r.student_id = ?1 ORDER BY r.dibuat_pada_unix DESC, r.id DESC",
        )?;
        for row in stmt.query_map(params![sid], map_row)? {
            out.push(row?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT r.id, r.student_id, s.name, r.judul, r.deskripsi, r.status, r.tenggat,
                    r.selesai, r.dibuat_oleh
             FROM rencana_pendampingan r LEFT JOIN students s ON s.id = r.student_id
             ORDER BY r.dibuat_pada_unix DESC, r.id DESC",
        )?;
        for row in stmt.query_map([], map_row)? {
            out.push(row?);
        }
    }
    Ok(out)
}

pub fn load_rencana_all(conn: &Connection) -> rusqlite::Result<Vec<RencanaPendampingan>> {
    load_rencana(conn, None)
}

fn insert_audit(
    conn: &Connection,
    aktor: &str,
    aksi: &str,
    target: &str,
    now_unix: i64,
    detail: &str,
    bk_only: bool,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO audit_log (aktor, aksi, target, waktu_unix, detail, bk_only)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![aktor, aksi, target, now_unix, detail, bk_only as i32],
    )?;
    Ok(())
}

/// Tool `kirim_pengingat`: hanya mencatat pengingat/audit, tidak mengirim pesan otomatis.
fn kirim_pengingat(
    conn: &Connection,
    username: &str,
    isi: &str,
    now_unix: i64,
) -> rusqlite::Result<()> {
    insert_audit(
        conn,
        "Orbit Agent",
        "kirim_pengingat",
        username,
        now_unix,
        isi,
        false,
    )
}

/// Satu langkah agen deterministik yang idempoten:
/// - penjaga kelengkapan (sesi selesai tanpa absensi),
/// - pencari pola/status (draf rencana untuk siswa yang memicu aturan),
/// - evaluator (rencana yang jatuh tempo cek ulang 2 minggu).
pub fn tick_agent(conn: &Connection, now_unix: i64) -> rusqlite::Result<()> {
    let wib = clock::wib(now_unix);
    let now_min = wib.hour * 60 + wib.minute;
    let tanggal_iso = wib.iso_date.clone();

    // Penjaga kelengkapan.
    let jadwal_rows: Vec<(String, String, String, String, String, String, String, String)> = {
        let mut stmt = conn.prepare(
            "SELECT j.id, j.guru_id, j.mapel, j.kelas, j.jam_mulai, j.jam_selesai,
                    u.username, u.nama
             FROM jadwal j JOIN users u ON u.guru_id = j.guru_id
             ORDER BY j.jam_mulai, j.id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })?;
        rows.filter_map(|r| r.ok()).collect()
    };
    for (jid, guru_id, mapel, kelas, mulai, selesai, username, nama_guru) in jadwal_rows {
        let end = clock::parse_hhmm(&selesai).unwrap_or(0);
        if now_min < end {
            continue;
        }
        let total: i64 = conn.query_row(
            "SELECT COUNT(*) FROM students WHERE kelas = ?1",
            params![kelas],
            |r| r.get(0),
        )?;
        let filled: i64 = conn.query_row(
            "SELECT COUNT(*) FROM absensi_sesi
             WHERE jadwal_id = ?1 AND tanggal_iso = ?2 AND status != 'BelumDicek'",
            params![jid, tanggal_iso],
            |r| r.get(0),
        )?;
        if total > 0 && filled >= total {
            continue;
        }
        let dedupe = format!("kelengkapan:{jid}:{tanggal_iso}");
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM saran_orbit WHERE dedupe_key = ?1",
            params![dedupe],
            |r| r.get(0),
        )?;
        if exists > 0 {
            continue;
        }
        let draft = SaranDraft {
            student_id: String::new(),
            kelas: kelas.clone(),
            jenis: "Kelengkapan".to_string(),
            target_peran: "GuruPengampu".to_string(),
            target_username: username.clone(),
            mapel: mapel.clone(),
            ringkasan: format!(
                "Absensi {mapel} {kelas} ({mulai}–{selesai}) belum diisi lengkap."
            ),
            alasan: "Sesi sudah melewati jam selesai. Penjaga kelengkapan mengingatkan guru pengampu untuk melengkapi absensi atau melakukan koreksi dengan alasan.".to_string(),
            data_pendukung: vec![
                format!("Jadwal {} {} pukul {}-{}", mapel, kelas, mulai, selesai),
                "Status sesi: Selesai".to_string(),
                format!("Guru pengampu: {nama_guru}"),
            ],
            payload: json!({"jenis_aksi":"pengingat","jadwal_id":jid}),
            dedupe_key: dedupe,
        };
        insert_saran_if_new(conn, &draft, now_unix)?;
        kirim_pengingat(
            conn,
            &username,
            &format!("Pengingat kelengkapan absensi {mapel} {kelas} ({guru_id})"),
            now_unix,
        )?;
    }

    // Pencari pola/status untuk semua siswa (dedupe mencegah dobel).
    let student_ids: Vec<String> = {
        let mut stmt = conn.prepare("SELECT id FROM students ORDER BY id")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        rows.filter_map(|r| r.ok()).collect()
    };
    for sid in student_ids {
        ensure_status_suggestion(conn, &sid, now_unix)?;
    }

    // Evaluator rencana yang jatuh tempo.
    let plans: Vec<(String, String, String, String, i64)> = {
        let mut stmt = conn.prepare(
            "SELECT rp.id, rp.student_id, rp.judul, s.kelas, rp.cek_ulang_pada_unix
             FROM rencana_pendampingan rp LEFT JOIN students s ON s.id = rp.student_id
             WHERE rp.selesai = 0 AND rp.evaluasi_dibuat = 0
               AND rp.cek_ulang_pada_unix > 0 AND rp.cek_ulang_pada_unix <= ?1",
        )?;
        let rows = stmt.query_map(params![now_unix], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, Option<String>>(3)?.unwrap_or_default(), r.get(4)?))
        })?;
        rows.filter_map(|r| r.ok()).collect()
    };
    for (plan_id, student_id, judul, kelas, _due) in plans {
        let Some(eval) = evaluasi_perkembangan(conn, &plan_id, now_unix)? else {
            continue;
        };
        let Some((name, kelas_s)): Option<(String, String)> = conn
            .query_row(
                "SELECT name, kelas FROM students WHERE id = ?1",
                params![student_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
        else {
            continue;
        };
        let kelas = if kelas_s.is_empty() { kelas } else { kelas_s };
        let ringkasan = match eval.recommendation.as_str() {
            "selesai" => format!(
                "Evaluasi 2 minggu: kondisi {name} membaik ({} → {}). Usulkan rencana selesai.",
                eval.old_status.as_str(),
                eval.new_status.as_str()
            ),
            "baru" => format!(
                "Evaluasi 2 minggu: kondisi {name} perlu perhatian baru ({} → {}). Usulkan rencana pendampingan baru.",
                eval.old_status.as_str(),
                eval.new_status.as_str()
            ),
            _ => format!(
                "Evaluasi 2 minggu: kondisi {name} belum membaik ({} → {}). Usulkan rencana dilanjutkan dan cek ulang 2 minggu lagi.",
                eval.old_status.as_str(),
                eval.new_status.as_str()
            ),
        };
        let data = vec![
            format!("Status Orbit sebelum: {}; sekarang: {}", eval.old_status.as_str(), eval.new_status.as_str()),
            format!("Alpa 14 hari: sebelum {}; sekarang {}", eval.old_alpa, eval.new_alpa),
            format!("Rencana yang dievaluasi: {judul} ({plan_id})"),
        ];
        let wali = wali_username(conn, &kelas).unwrap_or_default();
        let draft = SaranDraft {
            student_id: student_id.clone(),
            kelas,
            jenis: "Evaluasi".to_string(),
            target_peran: "WaliKelas".to_string(),
            target_username: wali,
            mapel: String::new(),
            ringkasan,
            alasan: "Evaluator membandingkan data kehadiran dan nilai sebelum dan sesudah pendampingan. Keputusan lanjut, ubah, atau selesai tetap di tangan guru.".to_string(),
            data_pendukung: data,
            payload: json!({
                "jenis_aksi": "evaluasi",
                "plan_id": plan_id,
                "rekomendasi": eval.recommendation,
            }),
            dedupe_key: format!("evaluasi:{plan_id}"),
        };
        let created = insert_saran_if_new(conn, &draft, now_unix)?;
        if created.is_some() {
            conn.execute(
                "UPDATE rencana_pendampingan SET evaluasi_dibuat = 1 WHERE id = ?1",
                params![plan_id],
            )?;
        }
    }
    Ok(())
}
