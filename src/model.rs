//! Domain model & data dummy untuk STARLORD (frontend-only).
//! Semua nama siswa fiktif.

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

impl AppData {
    pub fn dummy() -> Self {
        let students = vec![
            Student { id: "s1".into(), name: "Aisyah Rahma".into(), kelas: "7A".into() },
            Student { id: "s2".into(), name: "Bima Saputra".into(), kelas: "7A".into() },
            Student { id: "s3".into(), name: "Citra Lestari".into(), kelas: "7A".into() },
            Student { id: "s4".into(), name: "Dimas Prasetyo".into(), kelas: "7A".into() },
            Student { id: "s5".into(), name: "Eka Purnama".into(), kelas: "7A".into() },
            Student { id: "s6".into(), name: "Farhan Maulana".into(), kelas: "7A".into() },
            Student { id: "s7".into(), name: "Gita Permata".into(), kelas: "8B".into() },
            Student { id: "s8".into(), name: "Hendra Wijaya".into(), kelas: "8B".into() },
            Student { id: "s9".into(), name: "Intan Nuraini".into(), kelas: "8B".into() },
            Student { id: "s10".into(), name: "Joko Santoso".into(), kelas: "8B".into() },
            Student { id: "s11".into(), name: "Kartika Dewi".into(), kelas: "8B".into() },
            Student { id: "s12".into(), name: "Lukman Hakim".into(), kelas: "8B".into() },
            Student { id: "s13".into(), name: "Maya Anggraini".into(), kelas: "9C".into() },
            Student { id: "s14".into(), name: "Naufal Akbar".into(), kelas: "9C".into() },
            Student { id: "s15".into(), name: "Olivia Sari".into(), kelas: "9C".into() },
            Student { id: "s16".into(), name: "Pandu Wicaksono".into(), kelas: "9C".into() },
            Student { id: "s17".into(), name: "Qori Adinda".into(), kelas: "9C".into() },
            Student { id: "s18".into(), name: "Raka Firmansyah".into(), kelas: "9C".into() },
        ];

        let kejadian = vec![
            Kejadian {
                id: "k1".into(),
                student_id: "s2".into(),
                jenis: "Pelanggaran".into(),
                catatan: "Terlambat masuk kelas tanpa keterangan".into(),
                waktu: "Sen, 29 Des 08:12".into(),
                pencatat: "Budi Guru".into(),
                perlu_tindak_lanjut: true,
            },
            Kejadian {
                id: "k2".into(),
                student_id: "s5".into(),
                jenis: "Prestasi".into(),
                catatan: "Aktif menjawab dan membantu teman saat diskusi".into(),
                waktu: "Sen, 29 Des 09:40".into(),
                pencatat: "Budi Guru".into(),
                perlu_tindak_lanjut: false,
            },
            Kejadian {
                id: "k3".into(),
                student_id: "s10".into(),
                jenis: "Pelanggaran".into(),
                catatan: "Mengganggu teman saat pelajaran berlangsung".into(),
                waktu: "Sen, 29 Des 10:15".into(),
                pencatat: "Sari Wali".into(),
                perlu_tindak_lanjut: true,
            },
            Kejadian {
                id: "k4".into(),
                student_id: "s8".into(),
                jenis: "Lainnya".into(),
                catatan: "Sakit, izin pulang lebih awal".into(),
                waktu: "Jum, 26 Des 13:00".into(),
                pencatat: "Budi Guru".into(),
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
                deskripsi: "Konseling singkat tentang perilaku di kelas".into(),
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
            KontakOrangTua { student_id: "s1".into(), nama: "Ibu Sari".into(), telp: "0812-3456-7801".into() },
            KontakOrangTua { student_id: "s2".into(), nama: "Bapak Andi".into(), telp: "0812-3456-7802".into() },
            KontakOrangTua { student_id: "s3".into(), nama: "Ibu Ratna".into(), telp: "0812-3456-7803".into() },
            KontakOrangTua { student_id: "s4".into(), nama: "Bapak Budi".into(), telp: "0812-3456-7804".into() },
            KontakOrangTua { student_id: "s5".into(), nama: "Ibu Dewi".into(), telp: "0812-3456-7805".into() },
            KontakOrangTua { student_id: "s6".into(), nama: "Bapak Eko".into(), telp: "0812-3456-7806".into() },
            KontakOrangTua { student_id: "s7".into(), nama: "Ibu Fitri".into(), telp: "0812-3456-7807".into() },
            KontakOrangTua { student_id: "s8".into(), nama: "Bapak Gunawan".into(), telp: "0812-3456-7808".into() },
            KontakOrangTua { student_id: "s9".into(), nama: "Ibu Hesti".into(), telp: "0812-3456-7809".into() },
            KontakOrangTua { student_id: "s10".into(), nama: "Bapak Indra".into(), telp: "0812-3456-7810".into() },
            KontakOrangTua { student_id: "s11".into(), nama: "Ibu Juwita".into(), telp: "0812-3456-7811".into() },
            KontakOrangTua { student_id: "s12".into(), nama: "Bapak Kusno".into(), telp: "0812-3456-7812".into() },
            KontakOrangTua { student_id: "s13".into(), nama: "Ibu Lestari".into(), telp: "0812-3456-7813".into() },
            KontakOrangTua { student_id: "s14".into(), nama: "Bapak Maman".into(), telp: "0812-3456-7814".into() },
            KontakOrangTua { student_id: "s15".into(), nama: "Ibu Ningsih".into(), telp: "0812-3456-7815".into() },
            KontakOrangTua { student_id: "s16".into(), nama: "Bapak Oki".into(), telp: "0812-3456-7816".into() },
            KontakOrangTua { student_id: "s17".into(), nama: "Ibu Putri".into(), telp: "0812-3456-7817".into() },
            KontakOrangTua { student_id: "s18".into(), nama: "Bapak Rahmat".into(), telp: "0812-3456-7818".into() },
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
