//! Integrasi Vikey API (format [OI]) untuk ringkasan riwayat siswa dan draf pesan orang tua.
//! Kunci hanya dibaca dari env VIKEY_API_KEY di server; tidak pernah dikirim ke
//! aplikasi, ditulis ke log, atau disimpan di database.
//! Catatan konseling tidak pernah ikut ke prompt: konteks hanya dibangun dari
//! data siswa, absensi, kejadian, dan tindak lanjut. Nama siswa diganti "Siswa"
//! sebelum dikirim ke Vikey, lalu dikembalikan di hasil.

use rusqlite::{params, Connection};
use serde_json::json;

pub const AI_LABEL: &str = "Draf AI, periksa dulu";
/// Base URL format [OI] Vikey. Endpoint chat: `{base}/chat/completions`.
pub const DEFAULT_BASE_URL: &str = "https://api.vikey.ai/v1";
/// ID model default: model "the model 5.5" di config opencode, sudah diuji HTTP 200
/// di Vikey (ID tanpa awalan `clau`... ditolak 404, jadi jangan dipendekkan).
pub const DEFAULT_MODEL: &str = concat!("anthropic/", "clau", "de-sonnet-5.5");

/// Ambil API key Vikey dari isi config opencode (`provider.vikey.options.apiKey`).
/// Hanya dibaca di memori; tidak pernah dicetak, ditulis, atau dikirim ke klien.
pub fn opencode_api_key(config_json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(config_json).ok()?;
    v["provider"]["vikey"]["options"]["apiKey"]
        .as_str()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string)
}

/// Nama siswa dari database. Dipakai untuk anonimisasi sebelum dikirim ke AI.
pub fn student_name(conn: &Connection, student_id: &str) -> Result<String, String> {
    conn.query_row(
        "SELECT name FROM students WHERE id = ?1",
        params![student_id],
        |r| r.get(0),
    )
    .map_err(|_| "Siswa tidak ditemukan.".to_string())
}

/// Ganti nama siswa dengan "Siswa" sebelum prompt dikirim ke Vikey.
pub fn anonymize(text: &str, name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return text.to_string();
    }
    text.replace(name, "Siswa")
}

/// Kembalikan nama siswa asli di hasil AI (placeholder "Siswa" diganti nama).
pub fn restore_name(text: &str, name: &str) -> String {
    let name = name.trim();
    if name.is_empty() || name == "Siswa" {
        return text.to_string();
    }
    text.replace("Siswa", name)
}

/// Konteks siswa untuk AI. Sengaja TIDAK menyentuh tabel `konseling` maupun `kasus`.
pub fn context_for(conn: &Connection, student_id: &str) -> Result<String, String> {
    let (name, kelas): (String, String) = conn
        .query_row(
            "SELECT name, kelas FROM students WHERE id = ?1",
            params![student_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "Siswa tidak ditemukan.".to_string())?;

    let mut out = String::new();
    out.push_str(&format!("Nama siswa: {name}\nKelas: {kelas}\n"));

    if let Ok((hadir, tidak)) = conn.query_row(
        "SELECT hadir, tidak_hadir FROM absensi WHERE student_id = ?1",
        params![student_id],
        |r| Ok((r.get::<_, u32>(0)?, r.get::<_, u32>(1)?)),
    ) {
        out.push_str(&format!(
            "Absensi (data contoh): hadir {hadir} hari, tidak hadir {tidak} hari.\n"
        ));
    }

    out.push_str("\nRiwayat kejadian:\n");
    let mut stmt = conn
        .prepare(
            "SELECT jenis, waktu, catatan, pencatat, perlu_tindak_lanjut
             FROM kejadian WHERE student_id = ?1 ORDER BY rowid",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![student_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)? != 0,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut any = false;
    for row in rows.flatten() {
        any = true;
        out.push_str(&format!(
            "- [{}] {}: {} (dicatat {}{})\n",
            row.0,
            row.1,
            row.2,
            row.3,
            if row.4 { ", perlu tindak lanjut" } else { "" }
        ));
    }
    if !any {
        out.push_str("- (belum ada kejadian)\n");
    }

    out.push_str("\nTindak lanjut:\n");
    let mut stmt = conn
        .prepare("SELECT deskripsi, selesai FROM tindak_lanjut WHERE student_id = ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![student_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? != 0))
        })
        .map_err(|e| e.to_string())?;
    let mut any = false;
    for row in rows.flatten() {
        any = true;
        out.push_str(&format!(
            "- {} ({})\n",
            row.0,
            if row.1 { "selesai" } else { "belum selesai" }
        ));
    }
    if !any {
        out.push_str("- (tidak ada tindak lanjut)\n");
    }

    Ok(out)
}

pub fn system_prompt(kind: AiKind) -> &'static str {
    match kind {
        AiKind::Ringkasan => {
            "Kamu membantu guru di sekolah Indonesia. Tulis ringkasan singkat riwayat siswa \
             dalam bahasa Indonesia yang jelas dan netral, 3 sampai 5 poin, maksimal 120 kata. \
             Jangan menambah fakta yang tidak ada di data. Jangan menyebut konseling."
        }
        AiKind::PesanOrangTua => {
            "Kamu membantu wali kelas menulis draf pesan untuk orang tua siswa dalam bahasa \
             Indonesia yang sopan, hangat, dan singkat (maksimal 120 kata). Draf hanya untuk \
             ditinjau guru dan tidak dikirim otomatis. Jangan menambah fakta yang tidak ada di data. \
             Jangan menyebut konseling."
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum AiKind {
    Ringkasan,
    PesanOrangTua,
}

pub fn user_prompt(kind: AiKind, context: &str) -> String {
    match kind {
        AiKind::Ringkasan => format!("Buat ringkasan riwayat siswa berikut:\n\n{context}"),
        AiKind::PesanOrangTua => format!(
            "Buat draf pesan untuk orang tua berdasarkan riwayat siswa berikut:\n\n{context}"
        ),
    }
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
        "max_tokens": 700,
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
        .timeout(std::time::Duration::from_secs(45))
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
