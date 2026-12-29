//! Model data STARLORD. Bentuk field sama dengan JSON dari server (server/src/model.rs).
//! Semua data fiktif: nama siswa berakhiran "Contoh", nomor telepon 0000-0000-xxxx.

use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Student {
    pub id: String,
    pub name: String,
    pub kelas: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Kejadian {
    pub id: String,
    pub student_id: String,
    pub jenis: String,
    pub catatan: String,
    pub waktu: String,
    pub pencatat: String,
    pub perlu_tindak_lanjut: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct TindakLanjut {
    pub id: String,
    pub student_id: String,
    pub deskripsi: String,
    pub selesai: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Konseling {
    pub id: String,
    pub student_id: String,
    pub tanggal: String,
    pub isi: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Kasus {
    pub id: String,
    pub student_id: String,
    pub judul: String,
    pub status: String,
    pub sesi_konseling: Vec<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Absensi {
    pub student_id: String,
    pub hadir: u32,
    pub tidak_hadir: u32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct KontakOrangTua {
    pub student_id: String,
    pub nama: String,
    pub telp: String,
}

/// Data yang dikirim server setelah login, sudah difilter sesuai peran akun.
/// Peran selain BK selalu menerima `konseling` dan `kasus` kosong; keberadaan
/// catatan konseling hanya lewat daftar id `punya_konseling`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppData {
    pub students: Vec<Student>,
    pub kejadian: Vec<Kejadian>,
    pub tindak_lanjut: Vec<TindakLanjut>,
    pub konseling: Vec<Konseling>,
    pub kasus: Vec<Kasus>,
    pub absensi: Vec<Absensi>,
    pub kontak: Vec<KontakOrangTua>,
    pub punya_konseling: Vec<String>,
    /// Kelas yang diampu wali kelas; hanya terisi untuk peran Wali Kelas.
    pub kelas_wali: Option<String>,
}

/// Label tanggal "hari ini" pada data contoh. Kejadian baru dari server memakai
/// tanggal yang sama supaya daftar "pelanggaran baru" tetap konsisten.
pub const HARI_INI_DUMMY: &str = "Sen, 29 Des";

impl AppData {
    pub fn student(&self, id: &str) -> Option<&Student> {
        self.students.iter().find(|s| s.id == id)
    }

    pub fn absensi_for(&self, id: &str) -> Option<&Absensi> {
        self.absensi.iter().find(|a| a.student_id == id)
    }

    pub fn kontak_for(&self, id: &str) -> Option<&KontakOrangTua> {
        self.kontak.iter().find(|k| k.student_id == id)
    }

    pub fn kejadian_for(&self, id: &str) -> Vec<&Kejadian> {
        self.kejadian.iter().filter(|k| k.student_id == id).collect()
    }

    pub fn tindak_lanjut_for(&self, id: &str) -> Vec<&TindakLanjut> {
        self.tindak_lanjut.iter().filter(|t| t.student_id == id).collect()
    }

    /// Keberadaan catatan konseling saja; aman diketahui peran selain BK.
    pub fn punya_catatan_konseling(&self, id: &str) -> bool {
        self.punya_konseling.iter().any(|x| x == id)
            || self.konseling.iter().any(|k| k.student_id == id)
    }

    /// Isi catatan konseling. Hanya boleh dipanggil bila `can_read_konseling(role)`.
    pub fn konseling_for(&self, id: &str) -> Vec<&Konseling> {
        self.konseling.iter().filter(|k| k.student_id == id).collect()
    }

    pub fn kasus_for(&self, id: &str) -> Option<&Kasus> {
        self.kasus.iter().find(|k| k.id == id)
    }
}
