//! Model data Orbita. Bentuk field mengikuti kontrak JSON server (lihat docs/api-contract.md).
//! Semua field diberi default supaya data server yang belum lengkap tetap bisa dibaca.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Peran {
    GuruMapel,
    WaliKelas,
    Bk,
}

impl Peran {
    pub fn label(self) -> &'static str {
        match self {
            Peran::GuruMapel => "Guru Mapel",
            Peran::WaliKelas => "Wali Kelas",
            Peran::Bk => "BK",
        }
    }

    pub fn parse(s: &str) -> Option<Peran> {
        match s.trim() {
            "GuruMapel" => Some(Peran::GuruMapel),
            "WaliKelas" => Some(Peran::WaliKelas),
            "Bk" | "BK" => Some(Peran::Bk),
            _ => None,
        }
    }

    /// Peran selalu berasal dari server. `roles` diutamakan, `legacy` hanya untuk respons lama.
    pub fn parse_list(roles: &[String], legacy: Option<&str>) -> Result<Vec<Peran>, String> {
        let mut out = Vec::new();
        for raw in roles {
            let p = Peran::parse(raw)
                .ok_or_else(|| format!("Peran akun dari server tidak dikenal: {raw}"))?;
            if !out.contains(&p) {
                out.push(p);
            }
        }
        if out.is_empty() {
            if let Some(raw) = legacy {
                let p = Peran::parse(raw)
                    .ok_or_else(|| format!("Peran akun dari server tidak dikenal: {raw}"))?;
                out.push(p);
            }
        }
        if out.is_empty() {
            return Err("Akun tidak memiliki peran yang dikenali server.".into());
        }
        Ok(out)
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
    pub roles: Vec<Peran>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum StatusJadwal {
    #[default]
    AkanDatang,
    Berlangsung,
    Selesai,
}

impl StatusJadwal {
    pub fn label(self) -> &'static str {
        match self {
            StatusJadwal::AkanDatang => "Akan datang",
            StatusJadwal::Berlangsung => "Berlangsung",
            StatusJadwal::Selesai => "Selesai",
        }
    }

    pub fn badge_variant(self) -> &'static str {
        match self {
            StatusJadwal::AkanDatang => "outline",
            StatusJadwal::Berlangsung => "solid",
            StatusJadwal::Selesai => "dashed",
        }
    }

    pub fn css_class(self) -> &'static str {
        match self {
            StatusJadwal::AkanDatang => "akan-datang",
            StatusJadwal::Berlangsung => "berlangsung",
            StatusJadwal::Selesai => "selesai",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum ModeSesi {
    #[default]
    Mengajar,
    Bk,
}

impl ModeSesi {
    pub fn label(self) -> &'static str {
        match self {
            ModeSesi::Mengajar => "Mode mengajar",
            ModeSesi::Bk => "Mode BK",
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

impl Jadwal {
    pub fn jam(&self) -> String {
        match (self.jam_mulai.trim(), self.jam_selesai.trim()) {
            ("", "") => "Jam belum tersedia".into(),
            (a, "") => a.to_string(),
            ("", b) => format!("s.d. {b}"),
            (a, b) => format!("{a} - {b}"),
        }
    }

    pub fn hari_ini(&self, hari_ini: &str) -> bool {
        if self.tanggal.trim().is_empty() && self.hari.trim().is_empty() {
            return true;
        }
        let h = hari_ini.trim();
        if h.is_empty() {
            return true;
        }
        self.tanggal.trim() == h || self.hari.trim() == h
    }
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
    pub fn label(self) -> &'static str {
        match self {
            StatusAbsensi::BelumDicek => "Belum dicek",
            StatusAbsensi::Hadir => "Hadir",
            StatusAbsensi::Izin => "Izin",
            StatusAbsensi::Sakit => "Sakit",
            StatusAbsensi::Alpa => "Alpa",
        }
    }

    pub fn badge_variant(self) -> &'static str {
        match self {
            StatusAbsensi::BelumDicek => "dashed",
            StatusAbsensi::Hadir => "solid",
            StatusAbsensi::Izin => "double",
            StatusAbsensi::Sakit => "underlined",
            StatusAbsensi::Alpa => "outline",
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
    pub siswa: Vec<AbsensiSiswa>,
    #[serde(default)]
    pub materi_layanan: String,
    #[serde(default)]
    pub catatan_umum: String,
    #[serde(default)]
    pub catatan: String,
    #[serde(default)]
    pub mode: ModeSesi,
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
    pub tugas: Option<f32>,
    #[serde(default)]
    pub uts: Option<f32>,
    #[serde(default)]
    pub uas: Option<f32>,
    #[serde(default, alias = "akhir")]
    pub nilai_akhir: Option<f32>,
    #[serde(default)]
    pub deskripsi: String,
    #[serde(default)]
    pub deskripsi_disetujui: bool,
    #[serde(default)]
    pub guru_nama: String,
    #[serde(default)]
    pub terkunci: bool,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum StatusOrbit {
    Stabil,
    PerluPerhatian,
    PerluTindakLanjut,
}

impl StatusOrbit {
    pub fn label(self) -> &'static str {
        match self {
            StatusOrbit::Stabil => "Stabil",
            StatusOrbit::PerluPerhatian => "Perlu perhatian",
            StatusOrbit::PerluTindakLanjut => "Perlu tindak lanjut",
        }
    }

    pub fn badge_variant(self) -> &'static str {
        match self {
            StatusOrbit::Stabil => "outline",
            StatusOrbit::PerluPerhatian => "double",
            StatusOrbit::PerluTindakLanjut => "solid",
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
    pub fn label(self) -> &'static str {
        match self {
            StatusSaran::Menunggu => "Menunggu keputusan",
            StatusSaran::Disetujui => "Disetujui",
            StatusSaran::Diedit => "Diedit",
            StatusSaran::Ditolak => "Ditolak",
        }
    }

    pub fn badge_variant(self) -> &'static str {
        match self {
            StatusSaran::Menunggu => "outline",
            StatusSaran::Disetujui => "solid",
            StatusSaran::Diedit => "double",
            StatusSaran::Ditolak => "dashed",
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

impl RencanaPendampingan {
    pub fn judul_tampil(&self) -> &str {
        if !self.judul.trim().is_empty() {
            self.judul.trim()
        } else {
            self.deskripsi.trim()
        }
    }

    pub fn selesai_tampil(&self) -> bool {
        self.selesai || self.status.eq_ignore_ascii_case("selesai")
    }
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
    #[serde(default, alias = "dari")]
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

impl Absensi {
    pub fn total(&self) -> u32 {
        self.hadir + self.tidak_hadir + self.izin + self.sakit + self.alpa
    }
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

pub fn label_status_agen(status: &str) -> String {
    match status {
        "Berjalan" => "Berjalan".to_string(),
        "MenungguPersetujuan" => "Menunggu persetujuan".to_string(),
        "Menunggu" => "Menunggu".to_string(),
        "Disetujui" => "Disetujui".to_string(),
        "Selesai" => "Selesai".to_string(),
        "Ditolak" => "Ditolak".to_string(),
        "Gagal" => "Gagal".to_string(),
        other if other.trim().is_empty() => "Berjalan".to_string(),
        other => other.to_string(),
    }
}

pub fn variant_status_agen(status: &str) -> &'static str {
    match status {
        "MenungguPersetujuan" | "Disetujui" => "solid",
        "Selesai" => "double",
        "Ditolak" | "Menunggu" => "dashed",
        "Gagal" => "underlined",
        _ => "outline",
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct AgentRun {
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub ringkasan: String,
}

impl AgentRun {
    pub fn status_label(&self) -> String {
        label_status_agen(&self.status)
    }

    pub fn badge_variant(&self) -> &'static str {
        variant_status_agen(&self.status)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct AgentLangkah {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub urutan: i64,
    #[serde(default)]
    pub nama_tool: String,
    #[serde(default)]
    pub argumen: serde_json::Value,
    #[serde(default)]
    pub jenis: String,
    #[serde(default)]
    pub butuh_persetujuan: bool,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub hasil: serde_json::Value,
}

impl AgentLangkah {
    pub fn status_label(&self) -> String {
        if self.status == "MenungguPersetujuan" {
            return "Perlu Persetujuan".to_string();
        }
        label_status_agen(&self.status)
    }

    pub fn badge_variant(&self) -> &'static str {
        variant_status_agen(&self.status)
    }

    pub fn bisa_diputuskan(&self) -> bool {
        self.status == "MenungguPersetujuan"
    }

    pub fn otomatis(&self) -> bool {
        self.jenis.eq_ignore_ascii_case("Baca")
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct AgentPersetujuan {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub langkah_id: String,
    #[serde(default)]
    pub keputusan: String,
    #[serde(default)]
    pub alasan: String,
    #[serde(default)]
    pub argumen: serde_json::Value,
    #[serde(default)]
    pub oleh_user_id: String,
    #[serde(default)]
    pub waktu: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct AgentResponse {
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub ringkasan: String,
    #[serde(default)]
    pub langkah: Vec<AgentLangkah>,
    #[serde(default)]
    pub persetujuan: Vec<AgentPersetujuan>,
}

impl AgentResponse {
    pub fn run(&self) -> AgentRun {
        AgentRun {
            run_id: self.run_id.clone(),
            status: self.status.clone(),
            ringkasan: self.ringkasan.clone(),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppData {
    pub guru: Option<Guru>,
    pub hari_ini: String,
    pub students: Vec<Student>,
    pub absensi: Vec<Absensi>,
    pub kontak: Vec<KontakOrangTua>,
    pub jadwal: Vec<Jadwal>,
    pub nilai: Vec<Nilai>,
    pub rapor: Vec<Rapor>,
    pub saran_orbit: Vec<SaranOrbit>,
    #[serde(alias = "tindak_lanjut")]
    pub rencana_pendampingan: Vec<RencanaPendampingan>,
    pub rujukan: Vec<Rujukan>,
    pub konseling: Vec<Konseling>,
    pub audit_log: Vec<AuditLog>,
    pub punya_konseling: Vec<String>,
    pub kelas_wali: Option<String>,
}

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

    pub fn rapor_for(&self, id: &str) -> Option<&Rapor> {
        self.rapor.iter().find(|r| r.student_id == id)
    }

    pub fn saran_for(&self, id: &str) -> Option<&SaranOrbit> {
        self.saran_orbit.iter().find(|s| s.id == id)
    }

    pub fn punya_catatan_konseling(&self, id: &str) -> bool {
        self.punya_konseling.iter().any(|x| x == id)
            || self.konseling.iter().any(|k| k.student_id == id)
    }

    pub fn kelas_siswa(&self, kelas: &str) -> Vec<&Student> {
        self.students.iter().filter(|s| s.kelas == kelas).collect()
    }

    pub fn mapel_dari_jadwal(&self) -> Vec<String> {
        let mut out = Vec::new();
        for j in &self.jadwal {
            let m = j.mapel.trim();
            if !m.is_empty() && !out.iter().any(|x: &String| x == m) {
                out.push(m.to_string());
            }
        }
        out
    }
}
