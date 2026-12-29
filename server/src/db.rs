//! Data fiktif untuk server STARLORD. Semua nama berakhiran "Contoh",
//! nomor telepon 0000-0000-xxxx, pencatat "Guru Contoh"/"Wali Contoh"/"BK Contoh".
//! Akun contoh: guru/1111, wali/2222, bk/3333 (PIN di-hash Argon2 saat seeding).

use argon2::password_hash::{rand_core::OsRng, SaltString};
use argon2::{Argon2, PasswordHasher};
use rusqlite::{params, Connection};

pub const HARI_INI: &str = "Sen, 29 Des";

pub fn hash_pin(pin: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pin.as_bytes(), &salt)
        .expect("argon2 hash")
        .to_string()
}

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS users (
            username TEXT PRIMARY KEY,
            pin_hash TEXT NOT NULL,
            role TEXT NOT NULL,
            nama TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS students (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, kelas TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS kejadian (
            id TEXT PRIMARY KEY, student_id TEXT NOT NULL, jenis TEXT NOT NULL,
            catatan TEXT NOT NULL, waktu TEXT NOT NULL, pencatat TEXT NOT NULL,
            perlu_tindak_lanjut INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS tindak_lanjut (
            id TEXT PRIMARY KEY, student_id TEXT NOT NULL, deskripsi TEXT NOT NULL,
            selesai INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS konseling (
            id TEXT PRIMARY KEY, student_id TEXT NOT NULL, tanggal TEXT NOT NULL,
            isi TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS kasus (
            id TEXT PRIMARY KEY, student_id TEXT NOT NULL, judul TEXT NOT NULL,
            status TEXT NOT NULL, sesi_json TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS absensi (
            student_id TEXT PRIMARY KEY, hadir INTEGER NOT NULL, tidak_hadir INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS kontak (
            student_id TEXT PRIMARY KEY, nama TEXT NOT NULL, telp TEXT NOT NULL
        );",
    )
}

/// Isi data fiktif bila tabel masih kosong. Mengembalikan true bila seeding dilakukan.
pub fn seed_if_empty(conn: &mut Connection) -> rusqlite::Result<bool> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(false);
    }
    let tx = conn.transaction()?;
    let accounts = [
        ("guru", "1111", "GuruMapel", "Guru Contoh"),
        ("wali", "2222", "WaliKelas", "Wali Contoh"),
        ("bk", "3333", "Bk", "BK Contoh"),
    ];
    for (username, pin, role, nama) in accounts {
        tx.execute(
            "INSERT INTO users (username, pin_hash, role, nama) VALUES (?1, ?2, ?3, ?4)",
            params![username, hash_pin(pin), role, nama],
        )?;
    }

    let students = [
        ("s1", "Aisyah Contoh", "7A"),
        ("s2", "Bima Contoh", "7A"),
        ("s3", "Citra Contoh", "7A"),
        ("s4", "Dimas Contoh", "7A"),
        ("s5", "Eka Contoh", "7A"),
        ("s6", "Farhan Contoh", "7A"),
        ("s7", "Gita Contoh", "8B"),
        ("s8", "Hendra Contoh", "8B"),
        ("s9", "Intan Contoh", "8B"),
        ("s10", "Joko Contoh", "8B"),
        ("s11", "Kartika Contoh", "8B"),
        ("s12", "Lukman Contoh", "8B"),
        ("s13", "Maya Contoh", "9C"),
        ("s14", "Naufal Contoh", "9C"),
        ("s15", "Olivia Contoh", "9C"),
        ("s16", "Pandu Contoh", "9C"),
        ("s17", "Qori Contoh", "9C"),
        ("s18", "Raka Contoh", "9C"),
    ];
    for (id, name, kelas) in students {
        tx.execute(
            "INSERT INTO students (id, name, kelas) VALUES (?1, ?2, ?3)",
            params![id, name, kelas],
        )?;
        tx.execute(
            "INSERT INTO absensi (student_id, hadir, tidak_hadir) VALUES (?1, ?2, ?3)",
            params![id, 18, 0],
        )?;
    }

    let absensi = [
        ("s2", 14, 4),
        ("s4", 17, 1),
        ("s6", 16, 2),
        ("s7", 12, 6),
        ("s8", 17, 1),
        ("s10", 13, 5),
        ("s12", 16, 2),
        ("s14", 15, 3),
        ("s17", 17, 1),
    ];
    for (id, hadir, tidak) in absensi {
        tx.execute(
            "UPDATE absensi SET hadir = ?2, tidak_hadir = ?3 WHERE student_id = ?1",
            params![id, hadir, tidak],
        )?;
    }

    for i in 1..=18u32 {
        tx.execute(
            "INSERT INTO kontak (student_id, nama, telp) VALUES (?1, ?2, ?3)",
            params![
                format!("s{i}"),
                format!("Orang Tua Contoh {i:02}"),
                format!("0000-0000-{i:04}")
            ],
        )?;
    }

    let kejadian = [
        ("k1", "s2", "Pelanggaran", "Terlambat masuk kelas tanpa keterangan", "Sen, 29 Des 08:12", "Guru Contoh", true),
        ("k2", "s5", "Prestasi", "Aktif menjawab dan membantu teman saat diskusi", "Sen, 29 Des 09:40", "Guru Contoh", false),
        ("k3", "s10", "Pelanggaran", "Mengganggu teman saat pelajaran berlangsung", "Sen, 29 Des 10:15", "Wali Contoh", true),
        ("k4", "s8", "Lainnya", "Sakit, izin pulang lebih awal", "Jum, 26 Des 13:00", "Guru Contoh", false),
    ];
    // Disimpan terbalik supaya urutan rowid DESC = k1, k2, k3, k4 dan kejadian baru tampil paling atas.
    for (id, sid, jenis, catatan, waktu, pencatat, tl) in kejadian.iter().rev() {
        tx.execute(
            "INSERT INTO kejadian (id, student_id, jenis, catatan, waktu, pencatat, perlu_tindak_lanjut)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, sid, jenis, catatan, waktu, pencatat, *tl as i32],
        )?;
    }

    let tindak = [
        ("t1", "s2", "Panggil orang tua terkait keterlambatan berulang", false),
        ("t2", "s10", "Tindak lanjut perilaku di kelas bersama wali kelas", false),
        ("t3", "s7", "Konfirmasi kehadiran dengan wali kelas", true),
    ];
    for (id, sid, deskripsi, selesai) in tindak {
        tx.execute(
            "INSERT INTO tindak_lanjut (id, student_id, deskripsi, selesai) VALUES (?1, ?2, ?3, ?4)",
            params![id, sid, deskripsi, selesai as i32],
        )?;
    }

    let konseling = [
        ("c1", "s10", "Sen, 29 Des 14:00", "Siswa merasa kesulitan berkonsentrasi karena masalah di rumah. Diberikan ruang bercerita dan saran mengatur waktu belajar."),
        ("c2", "s13", "Rab, 24 Des 10:30", "Konseling lanjutan tentang kecemasan menjelang ujian. Diberikan teknik relaksasi napas."),
    ];
    for (id, sid, tanggal, isi) in konseling {
        tx.execute(
            "INSERT INTO konseling (id, student_id, tanggal, isi) VALUES (?1, ?2, ?3, ?4)",
            params![id, sid, tanggal, isi],
        )?;
    }

    let kasus = [
        ("ks1", "s10", "Perilaku mengganggu di kelas", "Aktif", r#"["Sen, 29 Des 14:00"]"#),
        ("ks2", "s13", "Kecemasan menjelang ujian", "Aktif", r#"["Rab, 24 Des 10:30"]"#),
    ];
    for (id, sid, judul, status, sesi) in kasus {
        tx.execute(
            "INSERT INTO kasus (id, student_id, judul, status, sesi_json) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, sid, judul, status, sesi],
        )?;
    }

    tx.commit()?;
    Ok(true)
}
