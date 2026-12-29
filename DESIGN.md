# STARLORD — Design Spec (Tahap 1: Frontend/UI)

## Intent & Why

Staf sekolah (guru mapel, wali kelas, BK) menyimpan catatan siswa di banyak
tempat (buku, Excel, chat), sehingga sulit melihat riwayat satu siswa secara
utuh. STARLORD menyatukan catatan itu di satu tempat.

Tahap ini **hanya frontend/UI** — belum ada backend, database, atau API.
Semua data dummy, tidak memakai nama/data siswa asli.

## Goals

- Satu sumber riwayat per siswa: kejadian, pelanggaran, konseling, tindak lanjut.
- Di awal hari, cepat tahu **siswa mana yang perlu perhatian hari ini**:
  sering tidak hadir, pelanggaran baru, janji konseling, tindak lanjut belum selesai.
- Per peran:
  - **Guru mapel** — mencatat kejadian kelas dalam hitungan detik.
  - **Wali kelas** — melihat ringkasan kelas + menghubungi orang tua.
  - **BK** — menindaklanjuti kasus + mencatat konseling (rahasia).

## Non-goals (bukan tahap ini)

Rapor, nilai, keuangan, jadwal pelajaran, login/autentikasi riil, input absensi.

## Roles & Access

| Peran | Menu sidebar | Akses khusus |
|-------|--------------|--------------|
| Guru Mapel | Hari Ini, Siswa | Catat kejadian (juga dari topbar) |
| Wali Kelas | Hari Ini, Kelas Saya, Siswa | Ringkasan kelas; Hubungi orang tua |
| BK | Hari Ini, Kasus, Siswa | Kasus, sesi/janji konseling, baca isi konseling |

- **Pembuka:** beralih peran lewat layar pembuka, dan bisa diganti dari menu profil.
- **Ganti peran → kembali ke Hari Ini peran itu**, supaya halaman rahasia tidak tertinggal.

## Screen map

**Pembuka**
- Pilih peran (Guru Mapel / Wali Kelas / BK).

**Global:** sidebar kiri + topbar (pencarian + tombol "Catat kejadian" + menu profil).

| Peran | Layar |
|-------|-------|
| Guru Mapel | Hari Ini · Siswa · Detail Siswa · Catat kejadian (modal) |
| Wali Kelas | Hari Ini · Kelas Saya · Siswa · Detail Siswa (+ Hubungi orang tua) |
| BK | Hari Ini · Kasus · Detail Kasus (sesi + buat janji konseling) · Siswa · Detail Siswa (+ konseling lengkap) |

**"Catat kejadian"** tersedia semua peran dari topbar. Isi: siswa (cari nama),
jenis, catatan singkat, perlu tindak lanjut. Waktu & pencatat otomatis.
Jika dibuka dari Detail Siswa, siswa sudah terpilih.

**"Hubungi orang tua":** kontak dummy + tombol "Buka WhatsApp" yang hanya
menampilkan pratinjau pesan, tanpa membuka apa pun.

**Absensi:** data dummy untuk dibaca, tanpa layar input.

## Confidentiality (catatan konseling)

Catatan konseling **hanya boleh dibaca BK**. Untuk peran lain, tampil hanya
keterangan **"Ada catatan konseling (rahasia)"** — tanpa isi, topik, atau
cuplikan — di detail siswa, pencarian, dan daftar "perlu perhatian".

> **Ini penyembunyian di UI saja, bukan keamanan.** Keamanan riil
> (otorisasi di sisi server) dicatat sebagai pekerjaan tahap backend.

## Data model (dummy)

- `Role` (GuruMapel | WaliKelas | Bk), `Theme` (Light | Dark), `Screen` (enum navigasi).
- `Student` = `{ id, name, kelas }`.
- `Kejadian` = `{ id, student_id, jenis, catatan, waktu, pencatat, perlu_tindak_lanjut }`.
- `TindakLanjut` = `{ id, student_id, deskripsi, selesai }`.
- `Konseling` = `{ id, student_id, tanggal, isi }` (rahasia).
- `Kasus` = `{ id, student_id, judul, status, sesi_konseling, tindak_lanjut }`.
- `Absensi` = `{ student_id, hadir, tidak_hadir }` (read-only).
- `KontakOrangTua` = `{ student_id, nama, telp }`.

## Visual Design System

### Tema

- **Terang = default**, gelap sebagai pilihan via menu profil. Token sama untuk keduanya.
- Token didefinisikan sebagai CSS variables pada `.app` (light) dan
  `.app[data-theme="dark"]` (overrides).

### Warna — aksen

| Tema | Aksen | Teks di atas aksen | Kontras |
|------|-------|--------------------|---------|
| Terang | `#4451C9` | `#FFFFFF` | ≈ 6.4:1 ✓ |
| Gelap | `#7B8CFF` | `#1A1D29` (gelap, bukan putih) | ≈ 5.7:1 ✓ |

Aksen-hover: terang `#3A46AE`, gelap `#97A5FF`.

### Warna — status (terpisah dari aksen, selalu + ikon/teks)

| Status | Terang (teks) | Gelap (teks) | Catatan |
|--------|----------------|--------------|---------|
| Pelanggaran / darurat | `#B3261E` | `#FFB4AB` | ikon ⚠ |
| Perlu tindak lanjut | `#8A5B00` | `#FFC768` | ikon ↺ |
| Selesai / aman | `#1E6E40` | `#66D19E` | ikon ✓ |
| Janji konseling / info | `#4451C9` | `#7B8CFF` | ikon 📅 |
| Netral | `#4A5063` | `#A7ADC2` | — |

Status memakai tint background lembut + teks/ikon kuat; pasangan teks-vs-tint
harus ≥ 4.5:1 (diverifikasi saat eksekusi).

### Surface & teks

| Token | Terang | Gelap |
|-------|--------|-------|
| `--bg` | `#F6F7FB` | `#101217` |
| `--surface` | `#FFFFFF` | `#1A1E27` |
| `--surface-2` (hover) | `#EEEFF6` | `#232837` |
| `--border` | `#D9DCE8` | `#2C3242` |
| `--text` | `#1A1D29` | `#E9EBF4` |
| `--text-muted` | `#4A5063` | `#A7ADC2` |

### Typography

- Font: `"Segoe UI", system-ui, sans-serif`.
- Angka pada statistik/tabel memakai `font-variant-numeric: tabular-nums`.
- Skala: 12 (meta), 13 (body kecil), 14 (body), 16 (subjudul), 20 (judul kartu), 28 (judul halaman).
- Line-height: 1.5 body, 1.3 heading.

### Spacing, radius, border

- Skala spasi basis 4px: 4, 8, 12, 16, 24, 32.
- Radius: `--radius: 10px` (kartu/button), `--radius-lg: 12px` (panel/modal).
- Border: 1px `--border`, ringan; tidak memakai bayangan tebal.

### Motion

- Hanya untuk menjelaskan perubahan state: buka/tutup modal (fade + slide 120–200ms),
  transisi focus ring, status aktif sidebar, ganti peran (fade ringan).
- Hormati `prefers-reduced-motion: reduce`.
- Durasi pendek, easing `cubic-bezier(0.2, 0, 0, 1)`.

### Accessibility

- Kontras teks **≥ 4.5:1** untuk semua pasangan (termasuk teks-muted & status).
- Navigasi keyboard penuh; focus ring terlihat (2px `--focus-ring`).
- Semua status punya ikon **dan** teks (tidak mengandalkan warna).
- Layout responsif saat window di-resize kecil; target klik ≥ 36px.

### Background shader

Tidak dipakai pada tahap ini (tema terang default; shader opsional dicadangkan,
maksimal satu dan ringan jika kelak ditambahkan).

## Constraints

- Rust + Dioxus **0.7** (target desktop, WebView2). Dependensi seminimal mungkin.
- Styling CSS biasa + design tokens (CSS variables). Tanpa React/TypeScript, tanpa Tailwind.
- Desain orisinal — tidak menyalin komponen situs lain.
- Seluruh file dibuat di dalam `Documents/STARLORD`.
- Navigasi tanpa `dioxus-router` (enum `Screen` + signal); tidak ada deep-link/permalinkan.