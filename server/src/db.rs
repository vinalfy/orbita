//! Skema SQLite, reset otomatis saat versi skema berubah, dan seed data fiktif Orbita.
//! Semua nama, nomor telepon, foto, dan catatan di sini adalah data dummy.

use argon2::password_hash::{rand_core::OsRng, SaltString};
use argon2::{Argon2, PasswordHasher};
use rusqlite::{params, Connection};

use crate::clock;
use crate::model::AI_LABEL;

/// Naikkan angka ini bila skema berubah. Database lama dengan versi berbeda akan
/// dihapus tabelnya lalu dibuat ulang dan di-seed ulang (tidak error karena tabel lama).
pub const SCHEMA_VERSION: i64 = 2;

pub fn hash_pin(pin: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pin.as_bytes(), &salt)
        .expect("argon2 hash")
        .to_string()
}

/// Bobot PDF: tugas 40%, UTS 25%, UAS 35%.
pub fn hitung_nilai_akhir(tugas: Option<f64>, uts: Option<f64>, uas: Option<f64>) -> Option<f64> {
    match (tugas, uts, uas) {
        (Some(t), Some(u), Some(a)) => {
            let v = 0.40 * t + 0.25 * u + 0.35 * a;
            Some((v * 100.0).round() / 100.0)
        }
        _ => None,
    }
}

const FOTO_DUMMY: &str = "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='120'%20height='160'%3E%3Crect%20width='120'%20height='160'%20fill='%23dbe7f3'/%3E%3Ccircle%20cx='60'%20cy='56'%20r='24'%20fill='%23789ab8'/%3E%3Crect%20x='26'%20y='92'%20width='68'%20height='50'%20rx='20'%20fill='%23789ab8'/%3E%3C/svg%3E";

fn schema_sql() -> &'static str {
    r#"
    CREATE TABLE IF NOT EXISTS users (
        username TEXT PRIMARY KEY,
        guru_id TEXT NOT NULL UNIQUE,
        nama TEXT NOT NULL,
        gelar TEXT NOT NULL DEFAULT '',
        roles TEXT NOT NULL,
        wali_kelas TEXT NOT NULL DEFAULT '',
        pin_hash TEXT NOT NULL,
        must_change_pin INTEGER NOT NULL DEFAULT 0,
        failed_attempts INTEGER NOT NULL DEFAULT 0,
        locked_until INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE IF NOT EXISTS students (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        kelas TEXT NOT NULL,
        nomor_absen INTEGER NOT NULL DEFAULT 0,
        foto_formal TEXT NOT NULL DEFAULT ''
    );
    CREATE TABLE IF NOT EXISTS kontak (
        student_id TEXT PRIMARY KEY,
        nama TEXT NOT NULL,
        telp TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS jadwal (
        id TEXT PRIMARY KEY,
        guru_id TEXT NOT NULL,
        mapel TEXT NOT NULL,
        kelas TEXT NOT NULL,
        ruang TEXT NOT NULL DEFAULT '',
        jam_mulai TEXT NOT NULL,
        jam_selesai TEXT NOT NULL,
        mode TEXT NOT NULL DEFAULT 'Mengajar'
    );
    CREATE TABLE IF NOT EXISTS sesi_kelas (
        jadwal_id TEXT NOT NULL,
        tanggal_iso TEXT NOT NULL,
        mode TEXT NOT NULL DEFAULT 'Mengajar',
        materi_layanan TEXT NOT NULL DEFAULT '',
        catatan_umum TEXT NOT NULL DEFAULT '',
        catatan TEXT NOT NULL DEFAULT '',
        diisi_oleh TEXT NOT NULL DEFAULT '',
        diisi_pada_unix INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (jadwal_id, tanggal_iso)
    );
    CREATE TABLE IF NOT EXISTS absensi_sesi (
        jadwal_id TEXT NOT NULL,
        tanggal_iso TEXT NOT NULL,
        student_id TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'BelumDicek',
        catatan TEXT NOT NULL DEFAULT '',
        diisi_oleh TEXT NOT NULL DEFAULT '',
        diisi_pada_unix INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (jadwal_id, tanggal_iso, student_id)
    );
    CREATE TABLE IF NOT EXISTS nilai (
        id TEXT PRIMARY KEY,
        student_id TEXT NOT NULL,
        mapel TEXT NOT NULL,
        guru_id TEXT NOT NULL,
        tugas REAL,
        uts REAL,
        uas REAL,
        nilai_akhir REAL,
        deskripsi TEXT NOT NULL DEFAULT '',
        deskripsi_disetujui INTEGER NOT NULL DEFAULT 0,
        terkunci INTEGER NOT NULL DEFAULT 0,
        diperbarui_unix INTEGER NOT NULL DEFAULT 0,
        UNIQUE (student_id, mapel)
    );
    CREATE TABLE IF NOT EXISTS nilai_riwayat (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        student_id TEXT NOT NULL,
        mapel TEXT NOT NULL,
        nilai_akhir REAL NOT NULL,
        dicatat_pada_unix INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS rapor (
        id TEXT PRIMARY KEY,
        student_id TEXT NOT NULL UNIQUE,
        kelas TEXT NOT NULL,
        semester TEXT NOT NULL,
        deskripsi TEXT NOT NULL DEFAULT '',
        disahkan INTEGER NOT NULL DEFAULT 0,
        disahkan_oleh TEXT NOT NULL DEFAULT '',
        disahkan_pada TEXT NOT NULL DEFAULT '',
        catatan_wali TEXT NOT NULL DEFAULT ''
    );
    CREATE TABLE IF NOT EXISTS konseling (
        id TEXT PRIMARY KEY,
        student_id TEXT NOT NULL,
        tanggal_unix INTEGER NOT NULL,
        topik TEXT NOT NULL,
        isi TEXT NOT NULL,
        konselor TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS saran_orbit (
        id TEXT PRIMARY KEY,
        student_id TEXT NOT NULL DEFAULT '',
        kelas TEXT NOT NULL DEFAULT '',
        jenis TEXT NOT NULL,
        target_peran TEXT NOT NULL DEFAULT '',
        target_username TEXT NOT NULL DEFAULT '',
        mapel TEXT NOT NULL DEFAULT '',
        ringkasan TEXT NOT NULL,
        alasan TEXT NOT NULL,
        data_pendukung_json TEXT NOT NULL DEFAULT '[]',
        status TEXT NOT NULL DEFAULT 'Menunggu',
        alasan_keputusan TEXT NOT NULL DEFAULT '',
        dibuat_pada_unix INTEGER NOT NULL,
        payload_json TEXT NOT NULL DEFAULT '{}',
        dedupe_key TEXT UNIQUE,
        label TEXT NOT NULL DEFAULT ''
    );
    CREATE TABLE IF NOT EXISTS saran_riwayat (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        saran_id TEXT NOT NULL,
        tanggal_unix INTEGER NOT NULL,
        aksi TEXT NOT NULL,
        oleh TEXT NOT NULL,
        alasan TEXT NOT NULL DEFAULT '',
        teks TEXT NOT NULL DEFAULT ''
    );
    CREATE TABLE IF NOT EXISTS rencana_pendampingan (
        id TEXT PRIMARY KEY,
        student_id TEXT NOT NULL,
        judul TEXT NOT NULL,
        deskripsi TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL DEFAULT 'Berjalan',
        tenggat TEXT NOT NULL DEFAULT '',
        selesai INTEGER NOT NULL DEFAULT 0,
        dibuat_oleh TEXT NOT NULL DEFAULT '',
        dibuat_pada_unix INTEGER NOT NULL DEFAULT 0,
        selesai_pada_unix INTEGER NOT NULL DEFAULT 0,
        cek_ulang_pada_unix INTEGER NOT NULL DEFAULT 0,
        evaluasi_dibuat INTEGER NOT NULL DEFAULT 0,
        snapshot_json TEXT NOT NULL DEFAULT '{}',
        sumber_saran_id TEXT NOT NULL DEFAULT ''
    );
    CREATE TABLE IF NOT EXISTS rujukan (
        id TEXT PRIMARY KEY,
        student_id TEXT NOT NULL,
        kelas TEXT NOT NULL DEFAULT '',
        pengirim TEXT NOT NULL,
        alasan TEXT NOT NULL,
        catatan TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL DEFAULT 'Baru',
        tanggal_unix INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS permintaan_koreksi (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        nilai_id TEXT NOT NULL,
        student_id TEXT NOT NULL,
        mapel TEXT NOT NULL,
        dari_username TEXT NOT NULL,
        alasan TEXT NOT NULL,
        dibuat_pada_unix INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS audit_log (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        aktor TEXT NOT NULL,
        aksi TEXT NOT NULL,
        target TEXT NOT NULL DEFAULT '',
        waktu_unix INTEGER NOT NULL,
        detail TEXT NOT NULL DEFAULT '',
        bk_only INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE IF NOT EXISTS agent_run (
        id TEXT PRIMARY KEY,
        perintah TEXT NOT NULL,
        user_id TEXT NOT NULL,
        status TEXT NOT NULL,
        ringkasan TEXT NOT NULL DEFAULT '',
        dibuat_pada_unix INTEGER NOT NULL,
        selesai_pada_unix INTEGER
    );
    CREATE TABLE IF NOT EXISTS agent_langkah (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES agent_run(id),
        urutan INTEGER NOT NULL,
        nama_tool TEXT NOT NULL,
        argumen_json TEXT NOT NULL,
        jenis TEXT NOT NULL,
        status TEXT NOT NULL,
        hasil_json TEXT,
        butuh_persetujuan INTEGER NOT NULL DEFAULT 0,
        dibuat_pada_unix INTEGER NOT NULL,
        diperbarui_pada_unix INTEGER NOT NULL,
        UNIQUE (run_id, urutan)
    );
    CREATE TABLE IF NOT EXISTS agent_persetujuan (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL,
        langkah_id TEXT NOT NULL REFERENCES agent_langkah(id),
        keputusan TEXT NOT NULL,
        alasan TEXT,
        argumen_json TEXT,
        oleh_user_id TEXT NOT NULL,
        waktu_unix INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_agent_langkah_run ON agent_langkah(run_id, urutan);
    CREATE INDEX IF NOT EXISTS idx_agent_run_user ON agent_run(user_id, dibuat_pada_unix);
    CREATE INDEX IF NOT EXISTS idx_absensi_siswa ON absensi_sesi(student_id, tanggal_iso);
    CREATE INDEX IF NOT EXISTS idx_nilai_riwayat ON nilai_riwayat(student_id, mapel, id);
    CREATE INDEX IF NOT EXISTS idx_saran_status ON saran_orbit(status, dibuat_pada_unix);
    CREATE INDEX IF NOT EXISTS idx_audit_waktu ON audit_log(waktu_unix);
    "#
}

/// Buat skema baru; bila versi database lama berbeda, hapus semua tabel lama dulu.
pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version != SCHEMA_VERSION {
        let tables: Vec<String> = {
            let mut stmt = conn.prepare(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            )?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            rows.filter_map(|r| r.ok()).collect()
        };
        for table in tables {
            let safe = table.replace('"', "");
            conn.execute_batch(&format!("DROP TABLE IF EXISTS \"{safe}\";"))?;
        }
        conn.execute_batch(schema_sql())?;
        conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
    } else {
        conn.execute_batch(schema_sql())?;
    }
    Ok(())
}

/// Isi data fiktif bila tabel users masih kosong. `now_unix` adalah waktu acuan
/// (demo clock saat database pertama dibuat) untuk tanggal riwayat 14 hari.
pub fn seed_if_empty(conn: &mut Connection, now_unix: i64) -> rusqlite::Result<bool> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(false);
    }
    let tx = conn.transaction()?;

    // --- Akun guru fiktif (PIN 6 digit, disimpan sebagai hash Argon2) ---
    let accounts = [
        (
            "siti",
            "g1",
            "Bu Siti",
            "S.Kom.",
            r#"["GuruMapel","WaliKelas"]"#,
            "XI-2",
            "111111",
            0,
        ),
        ("budi", "g2", "Pak Budi", "S.Pd.", r#"["GuruMapel"]"#, "", "222222", 1),
        ("sari", "g3", "Bu Sari", "S.Psi.", r#"["Bk"]"#, "", "333333", 0),
    ];
    for (username, guru_id, nama, gelar, roles, wali_kelas, pin, must_change) in accounts {
        tx.execute(
            "INSERT INTO users (username, guru_id, nama, gelar, roles, wali_kelas, pin_hash, must_change_pin)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                username,
                guru_id,
                nama,
                gelar,
                roles,
                wali_kelas,
                hash_pin(pin),
                must_change
            ],
        )?;
    }

    // --- Siswa XI-2 (nama mengikuti PDF demo + tambahan fiktif) ---
    let students = [
        ("s1", "Cynthia", "XI-2", 1),
        ("s2", "Villa", "XI-2", 2),
        ("s3", "Vino", "XI-2", 3),
        ("s4", "Kemal", "XI-2", 4),
        ("s5", "Aisyah", "XI-2", 5),
        ("s6", "Bima", "XI-2", 6),
        ("s7", "Citra", "XI-2", 7),
        ("s8", "Dimas", "XI-2", 8),
    ];
    for (i, (id, name, kelas, nomor)) in students.iter().enumerate() {
        tx.execute(
            "INSERT INTO students (id, name, kelas, nomor_absen, foto_formal) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, name, kelas, nomor, FOTO_DUMMY],
        )?;
        tx.execute(
            "INSERT INTO kontak (student_id, nama, telp) VALUES (?1, ?2, ?3)",
            params![
                id,
                format!("Orang Tua {name}"),
                format!("0000-0000-{:04}", i + 1)
            ],
        )?;
    }

    // --- Jadwal: setiap guru punya sesi sendiri, jam mulai & selesai eksplisit ---
    let jadwal = [
        ("j1", "g1", "TIK", "XI-2", "R-201", "07:30", "08:30", "Mengajar"),
        ("j2", "g3", "Bimbingan Konseling", "XI-2", "R-BK", "08:30", "09:15", "Bk"),
        ("j3", "g2", "Matematika", "XI-2", "R-201", "09:15", "10:15", "Mengajar"),
    ];
    for (id, guru, mapel, kelas, ruang, mulai, selesai, mode) in jadwal {
        tx.execute(
            "INSERT INTO jadwal (id, guru_id, mapel, kelas, ruang, jam_mulai, jam_selesai, mode)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, guru, mapel, kelas, ruang, mulai, selesai, mode],
        )?;
    }

    // --- Riwayat absensi 12 hari terakhir untuk dua sesi mapel (j1 TIK, j3 Matematika) ---
    let offsets = [12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];
    for offset in offsets {
        let tanggal = clock::iso_today_plus(now_unix, -offset);
        let waktu = now_unix - offset * 86_400;
        for (jadwal_id, diisi_oleh) in [("j1", "Bu Siti"), ("j3", "Pak Budi")] {
            for (id, _, _, _) in students {
                let status = match (id, jadwal_id, offset) {
                    // Vino: 3 kali alpa dalam 14 hari (2 di TIK, 1 di Matematika) + 1 izin.
                    ("s3", "j1", 12) | ("s3", "j1", 3) | ("s3", "j3", 8) => "Alpa",
                    ("s3", "j3", 5) => "Izin",
                    // Variasi fiktif lain tanpa memicu status.
                    ("s2", "j3", 9) => "Izin",
                    ("s4", "j1", 10) => "Sakit",
                    _ => "Hadir",
                };
                tx.execute(
                    "INSERT INTO absensi_sesi (jadwal_id, tanggal_iso, student_id, status, catatan, diisi_oleh, diisi_pada_unix)
                     VALUES (?1, ?2, ?3, ?4, '', ?5, ?6)",
                    params![jadwal_id, tanggal, id, status, diisi_oleh, waktu],
                )?;
            }
        }
    }

    // --- Nilai: bobot 40% tugas, 25% UTS, 35% UAS dihitung server ---
    // (student_id, mapel, guru_id, tugas, uts, uas, nilai_sebelumnya)
    let grades: [(&str, &str, &str, f64, f64, f64, f64); 16] = [
        ("s1", "TIK", "g1", 88.0, 84.0, 90.0, 85.0),
        ("s2", "TIK", "g1", 82.0, 80.0, 85.0, 82.0),
        ("s3", "TIK", "g1", 62.0, 60.0, 66.0, 78.0),
        ("s4", "TIK", "g1", 78.0, 80.0, 82.0, 80.0),
        ("s5", "TIK", "g1", 86.0, 84.0, 88.0, 85.0),
        ("s6", "TIK", "g1", 80.0, 78.0, 82.0, 80.0),
        ("s7", "TIK", "g1", 84.0, 86.0, 88.0, 84.0),
        ("s8", "TIK", "g1", 76.0, 78.0, 80.0, 77.0),
        ("s1", "Matematika", "g2", 85.0, 80.0, 88.0, 86.0),
        ("s2", "Matematika", "g2", 80.0, 78.0, 82.0, 80.0),
        ("s3", "Matematika", "g2", 72.0, 70.0, 76.0, 78.0),
        ("s4", "Matematika", "g2", 70.0, 70.0, 70.0, 80.0),
        ("s5", "Matematika", "g2", 84.0, 82.0, 86.0, 84.0),
        ("s6", "Matematika", "g2", 78.0, 76.0, 80.0, 78.0),
        ("s7", "Matematika", "g2", 82.0, 84.0, 86.0, 83.0),
        ("s8", "Matematika", "g2", 75.0, 74.0, 78.0, 76.0),
    ];
    let mut grade_no = 0u32;
    for (sid, mapel, guru, tugas, uts, uas, sebelum) in grades {
        grade_no += 1;
        let akhir = hitung_nilai_akhir(Some(tugas), Some(uts), Some(uas)).unwrap_or(0.0);
        let deskripsi = template_deskripsi(mapel, akhir);
        tx.execute(
            "INSERT INTO nilai (id, student_id, mapel, guru_id, tugas, uts, uas, nilai_akhir, deskripsi, deskripsi_disetujui, terkunci, diperbarui_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, 0, ?10)",
            params![
                format!("n{grade_no}"),
                sid,
                mapel,
                guru,
                tugas,
                uts,
                uas,
                akhir,
                deskripsi,
                now_unix - 2 * 86_400
            ],
        )?;
        tx.execute(
            "INSERT INTO nilai_riwayat (student_id, mapel, nilai_akhir, dicatat_pada_unix) VALUES (?1, ?2, ?3, ?4)",
            params![sid, mapel, sebelum, now_unix - 21 * 86_400],
        )?;
        tx.execute(
            "INSERT INTO nilai_riwayat (student_id, mapel, nilai_akhir, dicatat_pada_unix) VALUES (?1, ?2, ?3, ?4)",
            params![sid, mapel, akhir, now_unix - 2 * 86_400],
        )?;
    }

    // --- Rapor semester Ganjil (belum disahkan) ---
    for (i, (sid, _, kelas, _)) in students.iter().enumerate() {
        tx.execute(
            "INSERT INTO rapor (id, student_id, kelas, semester, deskripsi, disahkan, disahkan_oleh, disahkan_pada, catatan_wali)
             VALUES (?1, ?2, ?3, 'Ganjil', '', 0, '', '', '')",
            params![format!("r{}", i + 1), sid, kelas],
        )?;
    }

    // --- Catatan konseling rahasia (hanya untuk BK; tidak pernah dikirim ke AI) ---
    let konseling = [
        (
            "c1",
            "s1",
            now_unix - 9 * 86_400,
            "Penyesuaian belajar",
            "Siswa bercerita tentang kesulitan berkonsentrasi saat belajar di rumah dan merasa cemas menjelang ujian. Disepakati teknik relaksasi napas dan jadwal belajar teratur.",
        ),
        (
            "c2",
            "s6",
            now_unix - 4 * 86_400,
            "Kecemasan menjelang ujian",
            "Siswa menyampaikan kecemasan menjelang ujian. Diberikan ruang bercerita dan teknik relaksasi.",
        ),
    ];
    for (id, sid, tanggal, topik, isi) in konseling {
        tx.execute(
            "INSERT INTO konseling (id, student_id, tanggal_unix, topik, isi, konselor)
             VALUES (?1, ?2, ?3, ?4, ?5, 'Bu Sari, S.Psi.')",
            params![id, sid, tanggal, topik, isi],
        )?;
    }

    // --- Saran Orbit awal yang menunggu keputusan ---
    let data_vino = serde_json::json!([
        "3 kali alpa dalam 14 hari terakhir (2 di TIK, 1 di Matematika)",
        "Nilai TIK turun 15.1 poin (78.0 → 62.9)",
        "Rencana 2 minggu: obrolan wali kelas (H+1), pemantauan kehadiran dan nilai (H+7), rujukan BK bila belum membaik, cek ulang H+14"
    ]);
    let payload_vino = serde_json::json!({
        "jenis_aksi": "rencana",
        "kirim_rujukan": true,
        "judul": "Pendampingan Vino 2 minggu",
        "deskripsi": "1) Obrolan singkat wali kelas dengan Vino (H+1, Bu Siti). 2) Pemantauan kehadiran dan nilai TIK serta Matematika (H+7, wali kelas dan guru mapel). 3) Rujukan ke BK bila belum membaik (H+10, wali kelas). 4) Cek ulang otomatis H+14 (Orbit Agent).",
        "tenggat_hari": 14,
        "rujukan_alasan": "Alpa berulang dan nilai turun",
        "rujukan_catatan": "Rencana pendampingan 2 minggu disetujui wali kelas."
    });
    tx.execute(
        "INSERT INTO saran_orbit (id, student_id, kelas, jenis, target_peran, target_username, mapel, ringkasan, alasan, data_pendukung_json, status, alasan_keputusan, dibuat_pada_unix, payload_json, dedupe_key, label)
         VALUES ('so1', 's3', 'XI-2', 'RencanaPendampingan', 'WaliKelas', 'siti', '', ?1, ?2, ?3, 'Menunggu', '', ?4, ?5, 'status:s3:PerluTindakLanjut', ?6)",
        params![
            "Rencana pendampingan 2 minggu untuk Vino: obrolan singkat dengan wali kelas, pemantauan kehadiran dan nilai, lalu rujukan ke BK bila diperlukan.",
            "Aturan Status Orbit terpenuhi: 3 kali alpa dalam 14 hari dan nilai turun. Wali kelas perlu menyetujui rencana sebelum rujukan dikirim.",
            data_vino.to_string(),
            now_unix,
            payload_vino.to_string(),
            AI_LABEL
        ],
    )?;

    let data_kemal = serde_json::json!([
        "Nilai Matematika turun 10.0 poin (80.0 → 70.0)",
        "Kehadiran 14 hari terakhir: 0 alpa",
        "Langkah: ajak bicara tentang kesulitan belajar, beri latihan tambahan, cek ulang H+14"
    ]);
    let payload_kemal = serde_json::json!({
        "jenis_aksi": "rencana",
        "kirim_rujukan": false,
        "judul": "Pendampingan Matematika Kemal 2 minggu",
        "deskripsi": "1) Ajak Kemal bicara tentang kesulitan belajar Matematika (H+1, Pak Budi). 2) Berikan latihan tambahan dan pantau hasil tugas (H+7, Pak Budi). 3) Cek ulang nilai dan kehadiran H+14 (Orbit Agent).",
        "tenggat_hari": 14
    });
    tx.execute(
        "INSERT INTO saran_orbit (id, student_id, kelas, jenis, target_peran, target_username, mapel, ringkasan, alasan, data_pendukung_json, status, alasan_keputusan, dibuat_pada_unix, payload_json, dedupe_key, label)
         VALUES ('so2', 's4', 'XI-2', 'PendampinganMapel', 'GuruMapel', '', 'Matematika', ?1, ?2, ?3, 'Menunggu', '', ?4, ?5, 'status:s4:PerluPerhatian', ?6)",
        params![
            "Ajak Kemal bicara tentang penurunan nilai Matematika 10 poin dan tawarkan latihan tambahan.",
            "Nilai Matematika turun 10 poin dibanding penilaian sebelumnya. Masalah pada satu mapel diteruskan ke guru mapel.",
            data_kemal.to_string(),
            now_unix,
            payload_kemal.to_string(),
            AI_LABEL
        ],
    )?;

    tx.execute(
        "INSERT INTO audit_log (aktor, aksi, target, waktu_unix, detail, bk_only)
         VALUES ('Orbit Agent', 'Menyusun saran awal', 'XI-2', ?1, 'Saran disusun dari data kehadiran dan nilai; menunggu keputusan guru.', 0)",
        params![now_unix],
    )?;

    tx.commit()?;
    Ok(true)
}

pub fn template_deskripsi(mapel: &str, akhir: f64) -> String {
    let kualitas = if akhir >= 90.0 {
        "sangat baik"
    } else if akhir >= 80.0 {
        "baik"
    } else if akhir >= 70.0 {
        "cukup baik"
    } else {
        "mulai berkembang"
    };
    format!(
        "Menunjukkan capaian {kualitas} pada mata pelajaran {mapel} dengan nilai akhir {akhir:.1}. Tingkatkan ketelitian dan kemandirian belajar."
    )
}
