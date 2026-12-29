//! Integrasi Vikey API untuk fitur "Tanya Orbit".
//! Kunci hanya dibaca dari env VIKEY_API_KEY di server; tidak pernah dikirim ke
//! aplikasi, ditulis ke log, atau disimpan di database. Model tidak punya default.
//! Catatan konseling tidak pernah ikut ke prompt: konteks hanya dibangun dari
//! identitas kelas, status Orbit, absensi, nilai yang boleh diakses, dan rencana
//! pendampingan. Nama siswa diganti "Siswa" sebelum dikirim ke Vikey, lalu
//! dikembalikan pada draf untuk siswa yang ditanyakan.

use rusqlite::{params, Connection};
use serde_json::{json, Value};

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

/// Peta alias siswa per run: `S1`, `S2`, ... (urut id siswa) ke `student_id` asli.
/// Nama siswa tidak pernah dikirim ke model; argumen tool memakai alias dan
/// dipetakan balik ke id asli sebelum validasi/otorisasi di service layer.
#[derive(Clone, Debug)]
pub struct AliasMap {
    /// (alias, student_id, nama), diurutkan nama terpanjang dulu untuk replace.
    by_name_len: Vec<(String, String, String)>,
    by_alias: std::collections::HashMap<String, String>,
    by_id: std::collections::HashMap<String, String>,
    alias_to_name: std::collections::HashMap<String, String>,
}

impl AliasMap {
    pub fn from_db(conn: &Connection) -> Result<Self, String> {
        let mut stmt = conn
            .prepare("SELECT id, name FROM students ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut by_name_len = Vec::new();
        let mut by_alias = std::collections::HashMap::new();
        let mut by_id = std::collections::HashMap::new();
        let mut alias_to_name = std::collections::HashMap::new();
        for (i, row) in rows.enumerate() {
            let (id, name) = row.map_err(|e| e.to_string())?;
            let alias = format!("S{}", i + 1);
            by_alias.insert(alias.clone(), id.clone());
            by_id.insert(id.clone(), alias.clone());
            alias_to_name.insert(alias.clone(), name.clone());
            by_name_len.push((alias, id, name));
        }
        by_name_len.sort_by_key(|(_, _, name)| std::cmp::Reverse(name.chars().count()));
        Ok(Self {
            by_name_len,
            by_alias,
            by_id,
            alias_to_name,
        })
    }

    pub fn build(students: &[(String, String)]) -> Self {
        let mut sorted = students.to_vec();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        let mut by_name_len = Vec::new();
        let mut by_alias = std::collections::HashMap::new();
        let mut by_id = std::collections::HashMap::new();
        let mut alias_to_name = std::collections::HashMap::new();
        for (i, (id, name)) in sorted.into_iter().enumerate() {
            let alias = format!("S{}", i + 1);
            by_alias.insert(alias.clone(), id.clone());
            by_id.insert(id.clone(), alias.clone());
            alias_to_name.insert(alias.clone(), name.clone());
            by_name_len.push((alias, id, name));
        }
        by_name_len.sort_by_key(|(_, _, name)| std::cmp::Reverse(name.chars().count()));
        Self {
            by_name_len,
            by_alias,
            by_id,
            alias_to_name,
        }
    }

    pub fn alias_for_id(&self, student_id: &str) -> Option<&str> {
        self.by_id.get(student_id).map(|s| s.as_str())
    }

    pub fn resolve_alias(&self, token: &str) -> Option<&str> {
        self.by_alias.get(token.trim()).map(|s| s.as_str())
    }

    /// Ganti semua nama siswa asli di teks dengan alias (nama terpanjang dulu).
    pub fn anonymize_text(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (alias, _, name) in &self.by_name_len {
            let name = name.trim();
            if !name.is_empty() && out.contains(name) {
                out = out.replace(name, alias);
            }
        }
        out
    }

    /// Ganti alias `S1..Sn` di teks balasan model dengan nama asli (token-aware).
    pub fn restore_text(&self, text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == 'S' {
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j > i + 1 {
                    let prev_ok = i == 0 || !chars[i - 1].is_alphanumeric();
                    let next_ok = j == chars.len() || !chars[j].is_alphanumeric();
                    if prev_ok && next_ok {
                        let token: String = chars[i..j].iter().collect();
                        if let Some(name) = self.alias_to_name.get(&token) {
                            out.push_str(name);
                            i = j;
                            continue;
                        }
                    }
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }

    /// Petakan argumen tool dari model (string alias `S1..`) ke `student_id` asli.
    pub fn resolve_args(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => {
                if let Some(id) = self.by_alias.get(s.trim()) {
                    Value::String(id.clone())
                } else {
                    Value::String(s.clone())
                }
            }
            Value::Array(arr) => Value::Array(arr.iter().map(|v| self.resolve_args(v)).collect()),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), self.resolve_args(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// Ubah data hasil tool menjadi versi ber-alias saja (aman dikirim ke model).
    pub fn to_alias_value(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => {
                if let Some(alias) = self.by_id.get(s.trim()) {
                    Value::String(alias.clone())
                } else {
                    Value::String(self.anonymize_text(s))
                }
            }
            Value::Array(arr) => Value::Array(arr.iter().map(|v| self.to_alias_value(v)).collect()),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), self.to_alias_value(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// Satu panggilan tool dari model (format OpenAI-compatible).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Clone, Debug, Default)]
pub struct AssistantTurn {
    pub content: Option<String>,
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum VikeyCallError {
    /// Vikey menolak parameter `tools` (HTTP 400/422 yang menyebut tools/function).
    ToolsUnsupported,
    Http(u16),
    Network,
    BadResponse,
}

impl VikeyCallError {
    /// Pesan generik untuk 502; tidak pernah memuat kunci, header, atau detail internal.
    pub fn pesan_generik(&self) -> String {
        "Layanan AI sedang bermasalah. Coba lagi nanti.".to_string()
    }
}

/// Panggil Vikey API format [OI] (`POST {base}/chat/completions`) dengan dukungan
/// tool calling OpenAI-compatible. `tools = None` untuk panggilan tanpa tools.
/// Timeout eksplisit 30 detik, semua error dipetakan ke `VikeyCallError` tanpa kunci.
pub async fn chat_completion(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    model: &str,
    messages: &[Value],
    tools: Option<&Value>,
) -> Result<AssistantTurn, VikeyCallError> {
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let mut body = json!({
        "model": model.trim(),
        "max_tokens": crate::limit::VIKEY_MAX_TOKENS,
        "temperature": 0.2,
        "messages": messages,
    });
    if let Some(t) = tools {
        body["tools"] = t.clone();
        body["tool_choice"] = json!("auto");
    }
    let resp = client
        .post(&url)
        .header("Authorization", format!("Bearer {api_key}"))
        .header("content-type", "application/json")
        .json(&body)
        .timeout(std::time::Duration::from_secs(
            crate::limit::VIKEY_TIMEOUT_SECS,
        ))
        .send()
        .await
        .map_err(|_| VikeyCallError::Network)?;

    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        let lower = text.to_lowercase();
        let code = status.as_u16();
        if (code == 400 || code == 422) && (lower.contains("tool") || lower.contains("function"))
        {
            return Err(VikeyCallError::ToolsUnsupported);
        }
        return Err(VikeyCallError::Http(code));
    }
    let value: Value = resp.json().await.map_err(|_| VikeyCallError::BadResponse)?;
    let msg = &value["choices"][0]["message"];
    let content = msg["content"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let mut tool_calls = Vec::new();
    if let Some(arr) = msg["tool_calls"].as_array() {
        for tc in arr {
            let name = tc["function"]["name"].as_str().unwrap_or("").trim().to_string();
            if name.is_empty() {
                continue;
            }
            let id = tc["id"].as_str().unwrap_or("").to_string();
            let arguments = match &tc["function"]["arguments"] {
                Value::String(s) => s.clone(),
                Value::Null => "{}".to_string(),
                other => other.to_string(),
            };
            tool_calls.push(ToolCall {
                id,
                name,
                arguments,
            });
        }
    }
    if content.is_none() && tool_calls.is_empty() {
        return Err(VikeyCallError::BadResponse);
    }
    Ok(AssistantTurn {
        content,
        tool_calls,
    })
}

/// Parse jawaban JSON terstruktur `{ "langkah": [ { "tool": "...", "argumen": {...} } ] }`
/// (fallback saat Vikey tidak mendukung `tools`). Mengembalikan daftar (tool, argumen).
pub fn parse_structured_plan(text: &str) -> Result<Vec<(String, Value)>, String> {
    let cleaned = text
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let value: Value = serde_json::from_str(cleaned)
        .map_err(|_| "Jawaban model bukan JSON yang valid.".to_string())?;
    let arr = value
        .get("langkah")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Jawaban model tidak memuat daftar langkah.".to_string())?;
    let mut out = Vec::new();
    for item in arr {
        let tool = item
            .get("tool")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Langkah model tidak memuat nama tool.".to_string())?;
        let argumen = item.get("argumen").cloned().unwrap_or_else(|| json!({}));
        if !argumen.is_object() {
            return Err("Argumen langkah model harus berupa objek.".to_string());
        }
        out.push((tool.to_string(), argumen));
    }
    Ok(out)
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
