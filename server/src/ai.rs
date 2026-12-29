//! Integrasi Vikey API untuk fitur "Tanya Orbit".
//! Kunci hanya dibaca dari env VIKEY_API_KEY di server; tidak pernah dikirim ke
//! aplikasi, ditulis ke log, atau disimpan di database. Model tidak punya default.
//! Catatan konseling tidak pernah ikut ke prompt: konteks hanya dibangun dari
//! identitas kelas, status Orbit, absensi, nilai yang boleh diakses, dan rencana
//! pendampingan. Nama siswa diganti "Siswa" sebelum dikirim ke Vikey, lalu
//! dikembalikan pada draf untuk siswa yang ditanyakan.

use rusqlite::{params, Connection};
use serde_json::json;

use crate::agent;
use crate::clock;
use crate::model::Nilai;

pub const AI_LABEL: &str = "Draf AI, periksa dulu";
/// Base URL format [OI] Vikey. Endpoint chat: `{base}/chat/completions`.
pub const DEFAULT_BASE_URL: &str = "https://api.vikey.ai/v1";
/// ID model sengaja kosong: tidak ada default. Wajib diisi lewat env VIKEY_MODEL
/// dengan ID dari daftar resmi `GET https://api.vikey.ai/v1/models`.
pub const DEFAULT_MODEL: &str = "";

/// Nama siswa dari database. Dipakai untuk anonimisasi sebelum dikirim ke AI.
pub fn student_name(conn: &Connection, student_id: &str) -> Result<String, String> {
    conn.query_row(
        "SELECT name FROM students WHERE id = ?1",
        params![student_id],
        |r| r.get(0),
    )
    .map_err(|_| "Siswa tidak ditemukan.".to_string())
}

/// Ganti satu nama siswa dengan "Siswa" sebelum prompt dikirim ke Vikey.
pub fn anonymize(text: &str, name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return text.to_string();
    }
    text.replace(name, "Siswa")
}

/// Ganti semua nama siswa yang diketahui dengan "Siswa" (nama terpanjang dulu).
pub fn anonymize_names(text: &str, names: &[String]) -> String {
    let mut sorted: Vec<&str> = names
        .iter()
        .map(|n| n.trim())
        .filter(|n| !n.is_empty() && *n != "Siswa")
        .collect();
    sorted.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    sorted.dedup();
    let mut out = text.to_string();
    for name in sorted {
        out = out.replace(name, "Siswa");
    }
    out
}

/// Kembalikan nama siswa asli di hasil AI (placeholder "Siswa" diganti nama).
pub fn restore_name(text: &str, name: &str) -> String {
    let name = name.trim();
    if name.is_empty() || name == "Siswa" {
        return text.to_string();
    }
    text.replace("Siswa", name)
}

/// Konteks satu siswa untuk AI. Sengaja TIDAK menyentuh tabel `konseling`.
/// `allowed_mapel = None` berarti semua nilai yang terlihat untuk peran guru.
pub fn student_context(
    conn: &Connection,
    student_id: &str,
    now_unix: i64,
    allowed_mapel: Option<&[String]>,
) -> Result<String, String> {
    let (name, kelas): (String, String) = conn
        .query_row(
            "SELECT name, kelas FROM students WHERE id = ?1",
            params![student_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "Siswa tidak ditemukan.".to_string())?;

    let sig = agent::compute_student_status(conn, student_id, now_unix)
        .map_err(|e| format!("Gagal membaca status Orbit: {e}"))?;
    let absensi = agent::ambil_absensi(conn, student_id)
        .map_err(|e| format!("Gagal membaca absensi: {e}"))?;
    let nilai = agent::ambil_nilai(conn, student_id, None)
        .map_err(|e| format!("Gagal membaca nilai: {e}"))?;
    let rencana = agent::load_rencana(conn, Some(student_id))
        .map_err(|e| format!("Gagal membaca rencana pendampingan: {e}"))?;

    let mut out = String::new();
    out.push_str(&format!("Nama siswa: {name}\nKelas: {kelas}\n"));
    out.push_str(&format!(
        "Status Orbit (aturan deterministik): {} — {}\n",
        sig.status.as_str(),
        sig.alasan
    ));
    out.push_str(&format!(
        "Absensi (rekap sesi tercatat): hadir {}, izin {}, sakit {}, alpa {}.\n",
        absensi.hadir, absensi.izin, absensi.sakit, absensi.alpa
    ));

    let nilai_tampil: Vec<&Nilai> = nilai
        .iter()
        .filter(|n| match allowed_mapel {
            Some(list) => list.iter().any(|m| m.eq_ignore_ascii_case(&n.mapel)),
            None => true,
        })
        .collect();
    if nilai_tampil.is_empty() {
        out.push_str("Nilai: belum ada data nilai yang bisa diakses.\n");
    } else {
        out.push_str("Nilai:\n");
        for n in nilai_tampil {
            out.push_str(&format!(
                "- {}: tugas {}, UTS {}, UAS {}, nilai akhir {} (deskripsi {}).\n",
                n.mapel,
                fmt_opsi(n.tugas),
                fmt_opsi(n.uts),
                fmt_opsi(n.uas),
                fmt_opsi(n.nilai_akhir),
                if n.deskripsi_disetujui {
                    "sudah disetujui"
                } else {
                    "draf"
                }
            ));
        }
    }

    if rencana.is_empty() {
        out.push_str("Rencana pendampingan: belum ada.\n");
    } else {
        out.push_str("Rencana pendampingan (bukan catatan konseling):\n");
        for r in &rencana {
            out.push_str(&format!(
                "- {} ({}, tenggat {}): {}\n",
                r.judul,
                if r.selesai { "selesai" } else { "berjalan" },
                r.tenggat,
                r.deskripsi
            ));
        }
    }
    Ok(out)
}

fn fmt_opsi(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{x:.1}"),
        None => "-".to_string(),
    }
}

/// Konteks tanpa parameter peran (semua nilai), untuk pemanggilan internal/test.
pub fn context_for(conn: &Connection, student_id: &str) -> Result<String, String> {
    let now = clock::real_now_unix();
    student_context(conn, student_id, now, None)
}

/// Deskripsi ringkas untuk konteks umum semua siswa yang boleh diakses.
pub fn general_context(
    conn: &Connection,
    student_ids: &[String],
    now_unix: i64,
    allowed_mapel: Option<&[String]>,
) -> Result<String, String> {
    let mut parts = Vec::new();
    for sid in student_ids {
        parts.push(student_context(conn, sid, now_unix, allowed_mapel)?);
    }
    Ok(parts.join("\n---\n"))
}

#[derive(Clone, Copy, Debug)]
pub enum AiKind {
    Ringkasan,
    PesanOrangTua,
    Tanya,
}

pub fn system_prompt(kind: AiKind) -> &'static str {
    match kind {
        AiKind::Ringkasan => {
            "Kamu membantu guru di sekolah Indonesia. Tulis ringkasan singkat data siswa \
             dalam bahasa Indonesia yang jelas dan netral, 3 sampai 5 poin, maksimal 120 kata. \
             Jangan menambah fakta yang tidak ada di data. Jangan menyebut konseling."
        }
        AiKind::PesanOrangTua => {
            "Kamu membantu wali kelas menulis draf pesan untuk orang tua siswa dalam bahasa \
             Indonesia yang sopan, hangat, dan singkat (maksimal 120 kata). Draf hanya untuk \
             ditinjau guru dan tidak dikirim otomatis. Jangan menambah fakta yang tidak ada di data. \
             Jangan menyebut konseling."
        }
        AiKind::Tanya => {
            "Kamu adalah Orbit, asisten guru di sekolah Indonesia. Jawab pertanyaan guru \
             dalam bahasa Indonesia yang jelas, ringkas, dan berbasis data yang diberikan. \
             Data siswa memakai sebutan 'Siswa' tanpa nama asli. Jangan menambah fakta yang \
             tidak ada. Jangan pernah membahas, menebak, atau mengarang catatan konseling. \
             Jangan memberi diagnosis kondisi mental, sanksi, atau label negatif pada siswa. \
             Jangan mengubah nilai atau absensi. Jawaban ini adalah draf yang harus diperiksa guru."
        }
    }
}

pub fn user_prompt(kind: AiKind, context: &str) -> String {
    match kind {
        AiKind::Ringkasan => format!("Buat ringkasan data siswa berikut:\n\n{context}"),
        AiKind::PesanOrangTua => {
            format!("Buat draf pesan untuk orang tua berdasarkan data siswa berikut:\n\n{context}")
        }
        AiKind::Tanya => format!("Data siswa yang boleh diakses:\n\n{context}"),
    }
}

pub fn user_prompt_tanya(pertanyaan: &str, context: &str) -> String {
    format!(
        "Pertanyaan guru: {pertanyaan}\n\nData siswa yang boleh diakses:\n\n{context}\n\n\
         Ingat: jangan pernah menyebut atau mengarang catatan konseling."
    )
}

/// Panggil Vikey API format [OI] (`POST {base}/chat/completions`).
/// Mengembalikan teks jawaban atau pesan error yang aman ditampilkan (tanpa kunci).
pub async fn call_vikey(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
) -> Result<String, String> {
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let body = json!({
        "model": model.trim(),
        "max_tokens": 800,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ]
    });
    let resp = client
        .post(&url)
        .header("Authorization", format!("Bearer {api_key}"))
        .header("content-type", "application/json")
        .json(&body)
        .timeout(std::time::Duration::from_secs(80))
        .send()
        .await
        .map_err(|_| "Tidak bisa menghubungi Vikey API. Periksa koneksi internet server.".to_string())?;

    let status = resp.status();
    if !status.is_success() {
        return Err(format!(
            "Vikey API menolak permintaan (HTTP {}). Periksa VIKEY_API_KEY dan VIKEY_MODEL di server.",
            status.as_u16()
        ));
    }
    let value: serde_json::Value = resp
        .json()
        .await
        .map_err(|_| "Jawaban Vikey API tidak bisa dibaca.".to_string())?;
    let text = value["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Vikey API tidak mengembalikan teks.".to_string())?;
    Ok(text)
}
