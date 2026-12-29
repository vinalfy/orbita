//! Struktur data JSON yang dikirim server ke aplikasi.
//! Field snake_case sama dengan model di aplikasi (src/model.rs).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Role {
    GuruMapel,
    WaliKelas,
    Bk,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::GuruMapel => "GuruMapel",
            Role::WaliKelas => "WaliKelas",
            Role::Bk => "Bk",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "GuruMapel" => Some(Role::GuruMapel),
            "WaliKelas" => Some(Role::WaliKelas),
            "Bk" => Some(Role::Bk),
            _ => None,
        }
    }

    pub fn can_read_konseling(self) -> bool {
        matches!(self, Role::Bk)
    }

    pub fn pencatat(self) -> &'static str {
        match self {
            Role::GuruMapel => "Guru Contoh",
            Role::WaliKelas => "Wali Contoh",
            Role::Bk => "BK Contoh",
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Student {
    pub id: String,
    pub name: String,
    pub kelas: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Kejadian {
    pub id: String,
    pub student_id: String,
    pub jenis: String,
    pub catatan: String,
    pub waktu: String,
    pub pencatat: String,
    pub perlu_tindak_lanjut: bool,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct TindakLanjut {
    pub id: String,
    pub student_id: String,
    pub deskripsi: String,
    pub selesai: bool,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Konseling {
    pub id: String,
    pub student_id: String,
    pub tanggal: String,
    pub isi: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Kasus {
    pub id: String,
    pub student_id: String,
    pub judul: String,
    pub status: String,
    pub sesi_konseling: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Absensi {
    pub student_id: String,
    pub hadir: u32,
    pub tidak_hadir: u32,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct KontakOrangTua {
    pub student_id: String,
    pub nama: String,
    pub telp: String,
}

/// Data awal yang dikirim ke aplikasi setelah login.
/// Untuk peran selain BK: `konseling` dan `kasus` selalu kosong, dan
/// `punya_konseling` hanya berisi id siswa (tanpa isi/topik/tanggal).
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Bootstrap {
    pub role: String,
    pub nama: String,
    pub hari_ini: String,
    pub students: Vec<Student>,
    pub kejadian: Vec<Kejadian>,
    pub tindak_lanjut: Vec<TindakLanjut>,
    pub konseling: Vec<Konseling>,
    pub kasus: Vec<Kasus>,
    pub absensi: Vec<Absensi>,
    pub kontak: Vec<KontakOrangTua>,
    pub punya_konseling: Vec<String>,
    /// Kelas yang diampu wali kelas (hanya diisi untuk peran WaliKelas).
    pub kelas_wali: Option<String>,
}

#[derive(Deserialize)]
pub struct LoginReq {
    pub username: String,
    pub pin: String,
}

#[derive(Serialize)]
pub struct LoginRes {
    pub token: String,
    pub username: String,
    pub nama: String,
    pub role: String,
}

#[derive(Deserialize)]
pub struct KejadianReq {
    pub student_id: String,
    pub jenis: String,
    pub catatan: String,
    pub perlu_tindak_lanjut: bool,
}

#[derive(Deserialize)]
pub struct StudentReq {
    pub student_id: String,
}

#[derive(Serialize)]
pub struct AiRes {
    pub draft: String,
    pub label: &'static str,
}
