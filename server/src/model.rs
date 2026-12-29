//! Model JSON Orbita. Nama field mengikuti `docs/api-contract.md` dan `src/model.rs`
//! di aplikasi. Semua data bersifat fiktif.

use serde::{Deserialize, Serialize};

pub const AI_LABEL: &str = "Draf AI, periksa dulu";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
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
        match s.trim() {
            "GuruMapel" => Some(Role::GuruMapel),
            "WaliKelas" => Some(Role::WaliKelas),
            "Bk" | "BK" => Some(Role::Bk),
            _ => None,
        }
    }

    /// Urutan peran yang konsisten di respons server.
    pub fn canonical_list(roles: &[Role]) -> Vec<Role> {
        let mut out = Vec::new();
        for r in [Role::GuruMapel, Role::WaliKelas, Role::Bk] {
            if roles.contains(&r) {
                out.push(r);
            }
        }
        out
    }
}

pub fn format_nama_gelar(nama: &str, gelar: &str) -> String {
    let nama = nama.trim();
    let gelar = gelar.trim();
    if nama.is_empty() {
        return String::new();
    }
    if gelar.is_empty() {
        nama.to_string()
    } else if gelar.starts_with(',') {
        format!("{nama} {gelar}")
    } else {
        format!("{nama}, {gelar}")
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Guru {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub gelar: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub roles: Vec<Role>,
}

impl Guru {
    pub fn nama_lengkap(&self) -> String {
        format_nama_gelar(&self.nama, &self.gelar)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum StatusJadwal {
    #[default]
    AkanDatang,
    Berlangsung,
    Selesai,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum ModeSesi {
    #[default]
    Mengajar,
    Bk,
}

impl ModeSesi {
    pub fn as_str(self) -> &'static str {
        match self {
            ModeSesi::Mengajar => "Mengajar",
            ModeSesi::Bk => "Bk",
        }
    }

    pub fn parse(s: &str) -> Option<ModeSesi> {
        match s.trim() {
            "Mengajar" => Some(ModeSesi::Mengajar),
            "Bk" | "BK" => Some(ModeSesi::Bk),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Jadwal {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub mapel: String,
    #[serde(default)]
    pub kelas: String,
    #[serde(default)]
    pub ruang: String,
    #[serde(default)]
    pub hari: String,
    #[serde(default)]
    pub tanggal: String,
    #[serde(default)]
    pub jam_mulai: String,
    #[serde(default)]
    pub jam_selesai: String,
    #[serde(default)]
    pub status: StatusJadwal,
    #[serde(default)]
    pub mode: ModeSesi,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum StatusAbsensi {
    #[default]
    BelumDicek,
    Hadir,
    Izin,
    Sakit,
    Alpa,
}

impl StatusAbsensi {
    pub fn as_str(self) -> &'static str {
        match self {
            StatusAbsensi::BelumDicek => "BelumDicek",
            StatusAbsensi::Hadir => "Hadir",
            StatusAbsensi::Izin => "Izin",
            StatusAbsensi::Sakit => "Sakit",
            StatusAbsensi::Alpa => "Alpa",
        }
    }

    pub fn parse(s: &str) -> Option<StatusAbsensi> {
        match s.trim() {
            "BelumDicek" => Some(StatusAbsensi::BelumDicek),
            "Hadir" => Some(StatusAbsensi::Hadir),
            "Izin" => Some(StatusAbsensi::Izin),
            "Sakit" => Some(StatusAbsensi::Sakit),
            "Alpa" => Some(StatusAbsensi::Alpa),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct AbsensiSiswa {
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub kelas: String,
    #[serde(default)]
    pub nomor_absen: u32,
    #[serde(default)]
    pub foto_formal: String,
    #[serde(default)]
    pub status: StatusAbsensi,
    #[serde(default)]
    pub catatan: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct SesiKelas {
    #[serde(default)]
    pub jadwal_id: String,
    #[serde(default)]
    pub mode: ModeSesi,
    #[serde(default)]
    pub siswa: Vec<AbsensiSiswa>,
    #[serde(default)]
    pub materi_layanan: String,
    #[serde(default)]
    pub catatan_umum: String,
    #[serde(default)]
    pub catatan: String,
    /// Tambahan backend: siapa yang terakhir mengisi dan kapan.
    #[serde(default)]
    pub diisi_oleh: String,
    #[serde(default)]
    pub diisi_pada: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Nilai {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub mapel: String,
    #[serde(default)]
    pub tugas: Option<f64>,
    #[serde(default)]
    pub uts: Option<f64>,
    #[serde(default)]
    pub uas: Option<f64>,
    #[serde(default, alias = "akhir")]
    pub nilai_akhir: Option<f64>,
    #[serde(default)]
    pub deskripsi: String,
    #[serde(default)]
    pub deskripsi_disetujui: bool,
    #[serde(default)]
    pub guru_nama: String,
    #[serde(default)]
    pub terkunci: bool,
    /// Label untuk draf deskripsi yang belum disetujui.
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Rapor {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub kelas: String,
    #[serde(default)]
    pub semester: String,
    #[serde(default)]
    pub nilai: Vec<Nilai>,
    #[serde(default)]
    pub deskripsi: String,
    #[serde(default)]
    pub disahkan: bool,
    #[serde(default)]
    pub disahkan_oleh: String,
    #[serde(default)]
    pub disahkan_pada: String,
    #[serde(default)]
    pub catatan_wali: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum StatusOrbit {
    #[default]
    Stabil,
    PerluPerhatian,
    PerluTindakLanjut,
}

impl StatusOrbit {
    pub fn as_str(self) -> &'static str {
        match self {
            StatusOrbit::Stabil => "Stabil",
            StatusOrbit::PerluPerhatian => "PerluPerhatian",
            StatusOrbit::PerluTindakLanjut => "PerluTindakLanjut",
        }
    }

    pub fn parse(s: &str) -> Option<StatusOrbit> {
        match s.trim() {
            "Stabil" => Some(StatusOrbit::Stabil),
            "PerluPerhatian" => Some(StatusOrbit::PerluPerhatian),
            "PerluTindakLanjut" => Some(StatusOrbit::PerluTindakLanjut),
            _ => None,
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            StatusOrbit::Stabil => 0,
            StatusOrbit::PerluPerhatian => 1,
            StatusOrbit::PerluTindakLanjut => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum StatusSaran {
    #[default]
    Menunggu,
    Disetujui,
    Diedit,
    Ditolak,
}

impl StatusSaran {
    pub fn as_str(self) -> &'static str {
        match self {
            StatusSaran::Menunggu => "Menunggu",
            StatusSaran::Disetujui => "Disetujui",
            StatusSaran::Diedit => "Diedit",
            StatusSaran::Ditolak => "Ditolak",
        }
    }

    pub fn parse(s: &str) -> Option<StatusSaran> {
        match s.trim() {
            "Menunggu" => Some(StatusSaran::Menunggu),
            "Disetujui" => Some(StatusSaran::Disetujui),
            "Diedit" => Some(StatusSaran::Diedit),
            "Ditolak" => Some(StatusSaran::Ditolak),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct KeputusanSaran {
    #[serde(default)]
    pub tanggal: String,
    #[serde(default)]
    pub aksi: String,
    #[serde(default)]
    pub oleh: String,
    #[serde(default)]
    pub alasan: String,
    #[serde(default)]
    pub teks: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct SaranOrbit {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub student_nama: String,
    #[serde(default)]
    pub kelas: String,
    #[serde(default)]
    pub ringkasan: String,
    #[serde(default)]
    pub alasan: String,
    #[serde(default)]
    pub data_pendukung: Vec<String>,
    #[serde(default)]
    pub status: StatusSaran,
    #[serde(default)]
    pub alasan_keputusan: String,
    #[serde(default)]
    pub dibuat_pada: String,
    #[serde(default)]
    pub riwayat: Vec<KeputusanSaran>,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct RencanaPendampingan {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub student_nama: String,
    #[serde(default)]
    pub judul: String,
    #[serde(default)]
    pub deskripsi: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub tenggat: String,
    #[serde(default)]
    pub selesai: bool,
    #[serde(default)]
    pub dibuat_oleh: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Rujukan {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub student_nama: String,
    #[serde(default)]
    pub kelas: String,
    #[serde(default)]
    pub pengirim: String,
    #[serde(default)]
    pub alasan: String,
    #[serde(default)]
    pub catatan: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub tanggal: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Konseling {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub tanggal: String,
    #[serde(default)]
    pub isi: String,
    #[serde(default)]
    pub topik: String,
    #[serde(default)]
    pub konselor: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct AuditLog {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub aktor: String,
    #[serde(default)]
    pub aksi: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub waktu: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Student {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kelas: String,
    #[serde(default)]
    pub nomor_absen: u32,
    #[serde(default)]
    pub foto_formal: String,
    #[serde(default)]
    pub status_orbit: Option<StatusOrbit>,
    #[serde(default)]
    pub alasan_orbit: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Absensi {
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub hadir: u32,
    #[serde(default)]
    pub tidak_hadir: u32,
    #[serde(default)]
    pub izin: u32,
    #[serde(default)]
    pub sakit: u32,
    #[serde(default)]
    pub alpa: u32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct KontakOrangTua {
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub telp: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct LoginReq {
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub pin: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct LoginRes {
    pub token: String,
    pub username: String,
    pub nama: String,
    pub gelar: String,
    pub roles: Vec<Role>,
    pub must_change_pin: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct ChangePinReq {
    #[serde(default)]
    pub pin_baru: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Bootstrap {
    pub roles: Vec<Role>,
    pub nama: String,
    pub gelar: String,
    pub must_change_pin: bool,
    pub guru: Guru,
    pub hari_ini: String,
    pub students: Vec<Student>,
    pub absensi: Vec<Absensi>,
    pub kontak: Vec<KontakOrangTua>,
    pub jadwal: Vec<Jadwal>,
    pub nilai: Vec<Nilai>,
    pub rapor: Vec<Rapor>,
    pub saran_orbit: Vec<SaranOrbit>,
    pub rencana_pendampingan: Vec<RencanaPendampingan>,
    pub rujukan: Vec<Rujukan>,
    pub konseling: Vec<Konseling>,
    pub audit_log: Vec<AuditLog>,
    pub punya_konseling: Vec<String>,
    pub kelas_wali: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct RingkasanPagi {
    #[serde(default)]
    pub sapaan: String,
    #[serde(default)]
    pub jumlah_jadwal: usize,
    #[serde(default)]
    pub sesi_berlangsung: usize,
    #[serde(default)]
    pub absensi_belum_lengkap: Vec<String>,
    #[serde(default)]
    pub siswa_perlu_dicek: Vec<String>,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct BerandaRes {
    #[serde(default)]
    pub jadwal_hari_ini: Vec<Jadwal>,
    #[serde(default)]
    pub saran_orbit: Vec<SaranOrbit>,
    /// Tambahan backend untuk tugas agen "Ringkasan pagi".
    #[serde(default)]
    pub ringkasan_pagi: RingkasanPagi,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct ProfilSiswaRes {
    #[serde(default)]
    pub student: Option<Student>,
    #[serde(default)]
    pub absensi: Option<Absensi>,
    #[serde(default)]
    pub nilai: Vec<Nilai>,
    #[serde(default)]
    pub rapor: Option<Rapor>,
    #[serde(default)]
    pub rencana_pendampingan: Vec<RencanaPendampingan>,
    #[serde(default)]
    pub kontak: Option<KontakOrangTua>,
    #[serde(default)]
    pub punya_konseling: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct RuangBkRes {
    #[serde(default)]
    pub rujukan: Vec<Rujukan>,
    #[serde(default)]
    pub konseling: Vec<Konseling>,
    #[serde(default)]
    pub rencana_pendampingan: Vec<RencanaPendampingan>,
    #[serde(default)]
    pub audit_log: Vec<AuditLog>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct TanyaReq {
    #[serde(default)]
    pub pertanyaan: String,
    #[serde(default)]
    pub student_id: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct TanyaRes {
    pub jawaban: String,
    pub label: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct AbsensiInput {
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub status: StatusAbsensi,
    #[serde(default)]
    pub catatan: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct SimpanAbsensiReq {
    #[serde(default)]
    pub mode: ModeSesi,
    #[serde(default)]
    pub absensi: Vec<AbsensiInput>,
    #[serde(default)]
    pub catatan: String,
    #[serde(default)]
    pub materi_layanan: String,
    #[serde(default)]
    pub catatan_umum: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct KoreksiAbsensiReq {
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub status: StatusAbsensi,
    #[serde(default)]
    pub alasan: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct NilaiReq {
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub mapel: String,
    #[serde(default)]
    pub tugas: Option<f64>,
    #[serde(default)]
    pub uts: Option<f64>,
    #[serde(default)]
    pub uas: Option<f64>,
    #[serde(default)]
    pub deskripsi: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct KoreksiNilaiReq {
    #[serde(default)]
    pub tugas: Option<f64>,
    #[serde(default)]
    pub uts: Option<f64>,
    #[serde(default)]
    pub uas: Option<f64>,
    #[serde(default)]
    pub alasan: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct AlasanReq {
    #[serde(default)]
    pub alasan: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct EditSaranReq {
    #[serde(default)]
    pub ringkasan: String,
    #[serde(default)]
    pub alasan: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct AdminResetPinReq {
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub pin_baru: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct DemoClockReq {
    #[serde(default)]
    pub offset_secs: Option<i64>,
    #[serde(default)]
    pub jam: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct KonselingReq {
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub topik: String,
    #[serde(default)]
    pub isi: String,
}
