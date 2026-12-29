//! Domain model & data dummy untuk STARLORD (frontend-only).
//! Semua data fiktif: nama siswa berakhiran "Contoh", nomor telepon 0000-0000-xxxx,
//! pencatat "Guru Contoh"/"Wali Contoh". Tidak ada data siswa asli.

#[derive(Clone, PartialEq, Debug)]
pub struct Student {
    pub id: String,
    pub name: String,
    pub kelas: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Kejadian {
    pub id: String,
    pub student_id: String,
    pub jenis: String,
    pub catatan: String,
    pub waktu: String,
    pub pencatat: String,
    pub perlu_tindak_lanjut: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct TindakLanjut {
    pub id: String,
    pub student_id: String,
    pub deskripsi: String,
    pub selesai: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Konseling {
    pub id: String,
    pub student_id: String,
    pub tanggal: String,
    pub isi: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Kasus {
    pub id: String,
    pub student_id: String,
    pub judul: String,
    pub status: String,
    pub sesi_konseling: Vec<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Absensi {
    pub student_id: String,
    pub hadir: u32,
    pub tidak_hadir: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct KontakOrangTua {
    pub student_id: String,
    pub nama: String,
    pub telp: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct AppData {
    pub students: Vec<Student>,
    pub kejadian: Vec<Kejadian>,
    pub tindak_lanjut: Vec<TindakLanjut>,
    pub konseling: Vec<Konseling>,
    pub kasus: Vec<Kasus>,
    pub absensi: Vec<Absensi>,
    pub kontak: Vec<KontakOrangTua>,
}

/// Label tanggal dummy untuk "hari ini". Data contoh memakai "Sen, 29 Des" supaya
/// daftar "pelanggaran baru" konsisten dengan kejadian yang baru dicatat.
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
    pub fn punya_konseling(&self, id: &str) -> bool {
        self.konseling.iter().any(|k| k.student_id == id)
    }

    /// Isi catatan konseling. Hanya boleh dipanggil bila `can_read_konseling(role)`.
    pub fn konseling_for(&self, id: &str) -> Vec<&Konseling> {
        self.konseling.iter().filter(|k| k.student_id == id).collect()
    }

    pub fn next_kejadian_id(&self) -> String {
        let last = self
            .kejadian
            .iter()
            .filter_map(|k| k.id.strip_prefix('k'))
            .filter_map(|n| n.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("k{}", last + 1)
    }
}

impl AppData {
    pub fn dummy() -> Self {
        let students = vec![
            Student { id: "s1".into(), name: "Aisyah Contoh".into(), kelas: "7A".into() },
            Student { id: "s2".into(), name: "Bima Contoh".into(), kelas: "7A".into() },
            Student { id: "s3".into(), name: "Citra Contoh".into(), kelas: "7A".into() },
            Student { id: "s4".into(), name: "Dimas Contoh".into(), kelas: "7A".into() },
            Student { id: "s5".into(), name: "Eka Contoh".into(), kelas: "7A".into() },
            Student { id: "s6".into(), name: "Farhan Contoh".into(), kelas: "7A".into() },
            Student { id: "s7".into(), name: "Gita Contoh".into(), kelas: "8B".into() },
            Student { id: "s8".into(), name: "Hendra Contoh".into(), kelas: "8B".into() },
            Student { id: "s9".into(), name: "Intan Contoh".into(), kelas: "8B".into() },
            Student { id: "s10".into(), name: "Joko Contoh".into(), kelas: "8B".into() },
            Student { id: "s11".into(), name: "Kartika Contoh".into(), kelas: "8B".into() },
            Student { id: "s12".into(), name: "Lukman Contoh".into(), kelas: "8B".into() },
            Student { id: "s13".into(), name: "Maya Contoh".into(), kelas: "9C".into() },
            Student { id: "s14".into(), name: "Naufal Contoh".into(), kelas: "9C".into() },
            Student { id: "s15".into(), name: "Olivia Contoh".into(), kelas: "9C".into() },
            Student { id: "s16".into(), name: "Pandu Contoh".into(), kelas: "9C".into() },
            Student { id: "s17".into(), name: "Qori Contoh".into(), kelas: "9C".into() },
            Student { id: "s18".into(), name: "Raka Contoh".into(), kelas: "9C".into() },
        ];

        let kejadian = vec![
            Kejadian {
                id: "k1".into(),
                student_id: "s2".into(),
                jenis: "Pelanggaran".into(),
                catatan: "Terlambat masuk kelas tanpa keterangan".into(),
                waktu: "Sen, 29 Des 08:12".into(),
                pencatat: "Guru Contoh".into(),
                perlu_tindak_lanjut: true,
            },
            Kejadian {
                id: "k2".into(),
                student_id: "s5".into(),
                jenis: "Prestasi".into(),
                catatan: "Aktif menjawab dan membantu teman saat diskusi".into(),
                waktu: "Sen, 29 Des 09:40".into(),
                pencatat: "Guru Contoh".into(),
                perlu_tindak_lanjut: false,
            },
            Kejadian {
                id: "k3".into(),
                student_id: "s10".into(),
                jenis: "Pelanggaran".into(),
                catatan: "Mengganggu teman saat pelajaran berlangsung".into(),
                waktu: "Sen, 29 Des 10:15".into(),
                pencatat: "Wali Contoh".into(),
                perlu_tindak_lanjut: true,
            },
            Kejadian {
                id: "k4".into(),
                student_id: "s8".into(),
                jenis: "Lainnya".into(),
                catatan: "Sakit, izin pulang lebih awal".into(),
                waktu: "Jum, 26 Des 13:00".into(),
                pencatat: "Guru Contoh".into(),
                perlu_tindak_lanjut: false,
            },
        ];

        let tindak_lanjut = vec![
            TindakLanjut {
                id: "t1".into(),
                student_id: "s2".into(),
                deskripsi: "Panggil orang tua terkait keterlambatan berulang".into(),
                selesai: false,
            },
            TindakLanjut {
                id: "t2".into(),
                student_id: "s10".into(),
                deskripsi: "Tindak lanjut perilaku di kelas bersama wali kelas".into(),
                selesai: false,
            },
            TindakLanjut {
                id: "t3".into(),
                student_id: "s7".into(),
                deskripsi: "Konfirmasi kehadiran dengan wali kelas".into(),
                selesai: true,
            },
        ];

        let konseling = vec![
            Konseling {
                id: "c1".into(),
                student_id: "s10".into(),
                tanggal: "Sen, 29 Des 14:00".into(),
                isi: "Siswa merasa kesulitan berkonsentrasi karena masalah di rumah. Diberikan ruang bercerita dan saran mengatur waktu belajar.".into(),
            },
            Konseling {
                id: "c2".into(),
                student_id: "s13".into(),
                tanggal: "Rab, 24 Des 10:30".into(),
                isi: "Konseling lanjutan tentang kecemasan menjelang ujian. Diberikan teknik relaksasi napas.".into(),
            },
        ];

        let kasus = vec![
            Kasus {
                id: "ks1".into(),
                student_id: "s10".into(),
                judul: "Perilaku mengganggu di kelas".into(),
                status: "Aktif".into(),
                sesi_konseling: vec!["Sen, 29 Des 14:00".into()],
            },
            Kasus {
                id: "ks2".into(),
                student_id: "s13".into(),
                judul: "Kecemasan menjelang ujian".into(),
                status: "Aktif".into(),
                sesi_konseling: vec!["Rab, 24 Des 10:30".into()],
            },
        ];

        let absensi = vec![
            Absensi { student_id: "s1".into(), hadir: 18, tidak_hadir: 0 },
            Absensi { student_id: "s2".into(), hadir: 14, tidak_hadir: 4 },
            Absensi { student_id: "s3".into(), hadir: 18, tidak_hadir: 0 },
            Absensi { student_id: "s4".into(), hadir: 17, tidak_hadir: 1 },
            Absensi { student_id: "s5".into(), hadir: 18, tidak_hadir: 0 },
            Absensi { student_id: "s6".into(), hadir: 16, tidak_hadir: 2 },
            Absensi { student_id: "s7".into(), hadir: 12, tidak_hadir: 6 },
            Absensi { student_id: "s8".into(), hadir: 17, tidak_hadir: 1 },
            Absensi { student_id: "s9".into(), hadir: 18, tidak_hadir: 0 },
            Absensi { student_id: "s10".into(), hadir: 13, tidak_hadir: 5 },
            Absensi { student_id: "s11".into(), hadir: 18, tidak_hadir: 0 },
            Absensi { student_id: "s12".into(), hadir: 16, tidak_hadir: 2 },
            Absensi { student_id: "s13".into(), hadir: 18, tidak_hadir: 0 },
            Absensi { student_id: "s14".into(), hadir: 15, tidak_hadir: 3 },
            Absensi { student_id: "s15".into(), hadir: 18, tidak_hadir: 0 },
            Absensi { student_id: "s16".into(), hadir: 18, tidak_hadir: 0 },
            Absensi { student_id: "s17".into(), hadir: 17, tidak_hadir: 1 },
            Absensi { student_id: "s18".into(), hadir: 18, tidak_hadir: 0 },
        ];

        let kontak = vec![
            KontakOrangTua { student_id: "s1".into(), nama: "Orang Tua Contoh 01".into(), telp: "0000-0000-0001".into() },
            KontakOrangTua { student_id: "s2".into(), nama: "Orang Tua Contoh 02".into(), telp: "0000-0000-0002".into() },
            KontakOrangTua { student_id: "s3".into(), nama: "Orang Tua Contoh 03".into(), telp: "0000-0000-0003".into() },
            KontakOrangTua { student_id: "s4".into(), nama: "Orang Tua Contoh 04".into(), telp: "0000-0000-0004".into() },
            KontakOrangTua { student_id: "s5".into(), nama: "Orang Tua Contoh 05".into(), telp: "0000-0000-0005".into() },
            KontakOrangTua { student_id: "s6".into(), nama: "Orang Tua Contoh 06".into(), telp: "0000-0000-0006".into() },
            KontakOrangTua { student_id: "s7".into(), nama: "Orang Tua Contoh 07".into(), telp: "0000-0000-0007".into() },
            KontakOrangTua { student_id: "s8".into(), nama: "Orang Tua Contoh 08".into(), telp: "0000-0000-0008".into() },
            KontakOrangTua { student_id: "s9".into(), nama: "Orang Tua Contoh 09".into(), telp: "0000-0000-0009".into() },
            KontakOrangTua { student_id: "s10".into(), nama: "Orang Tua Contoh 10".into(), telp: "0000-0000-0010".into() },
            KontakOrangTua { student_id: "s11".into(), nama: "Orang Tua Contoh 11".into(), telp: "0000-0000-0011".into() },
            KontakOrangTua { student_id: "s12".into(), nama: "Orang Tua Contoh 12".into(), telp: "0000-0000-0012".into() },
            KontakOrangTua { student_id: "s13".into(), nama: "Orang Tua Contoh 13".into(), telp: "0000-0000-0013".into() },
            KontakOrangTua { student_id: "s14".into(), nama: "Orang Tua Contoh 14".into(), telp: "0000-0000-0014".into() },
            KontakOrangTua { student_id: "s15".into(), nama: "Orang Tua Contoh 15".into(), telp: "0000-0000-0015".into() },
            KontakOrangTua { student_id: "s16".into(), nama: "Orang Tua Contoh 16".into(), telp: "0000-0000-0016".into() },
            KontakOrangTua { student_id: "s17".into(), nama: "Orang Tua Contoh 17".into(), telp: "0000-0000-0017".into() },
            KontakOrangTua { student_id: "s18".into(), nama: "Orang Tua Contoh 18".into(), telp: "0000-0000-0018".into() },
        ];

        Self {
            students,
            kejadian,
            tindak_lanjut,
            konseling,
            kasus,
            absensi,
            kontak,
        }
    }
}
