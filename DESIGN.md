# STARLORD — Design Spec (Tahap 1: Frontend/UI, Android)

## Intent & Why

Staf sekolah (guru mapel, wali kelas, BK) menyimpan catatan siswa di banyak
tempat (buku, Excel, chat), sehingga sulit melihat riwayat satu siswa secara
utuh. STARLORD menyatukan catatan itu di satu tempat.

Tahap ini **hanya frontend/UI** — belum ada backend, database, atau API.
Semua data dummy, tidak memakai nama/data siswa asli.

## Target platform

- **Android (HP)** adalah target utama. Desktop (Windows/WebView2) dipakai
  **hanya untuk pratinjau cepat saat development** (`dx serve --desktop`).
- Satu codebase, dua fitur Cargo: `desktop` (pratinjau) dan `mobile` (target).
  `dx serve --android` memakai feature `mobile` (`dioxus/mobile`).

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

| Peran | Bottom nav | Akses khusus |
|-------|-----------|--------------|
| Guru Mapel | Hari Ini · Siswa | Catat kejadian (tombol mengambang) |
| Wali Kelas | Hari Ini · Kelas Saya · Siswa | Ringkasan kelas; Hubungi orang tua |
| BK | Hari Ini · Kasus · Siswa | Kasus, sesi/janji konseling, baca isi konseling |

- **Pembuka:** beralih peran lewat layar pembuka, dan bisa diganti dari menu profil.
- **Ganti peran → kembali ke Hari Ini peran itu**, supaya halaman rahasia tidak tertinggal.

## Navigation (mobile)

- **Bottom navigation** (bukan sidebar): 2–3 item, sesuai peran. Item aktif + label.
- **Top app bar**: judul halaman + pencarian + avatar profil (menu: ganti peran, ganti tema).
- **Layar detail = layar penuh**: dibuka dari kartu/baris, top app bar berisi tombol
  kembali (panah) + judul. Bottom nav tidak tampil di layar detail.
- **Tombol mengambang (FAB)** "Catat kejadian" — tersedia semua peran, di atas bottom nav.

### Back stack & tombol Back Android

- Navigasi memakai `enum Screen` + **back-stack** (`Vec<Screen>`) + flag bottom-sheet.
  **Tanpa router** (lihat `docs/plans/2026-12-29-starlord-frontend.md`, keputusan router).
- Tombol Back Android: **tutup bottom sheet → pop back-stack → "tekan sekali lagi untuk keluar"**.
- Dioxus 0.7 **tidak** menangani back button Android secara native (issue #5155);
  butuh `MainActivity.kt` custom + JNI bridge → Rust `go_back()`. Ditangani di task khusus.

## Screen map

**Pembuka (full screen):** pilih peran (Guru Mapel / Wali Kelas / BK).

| Peran | Layar (list → detail full-screen) |
|-------|-------|
| Guru Mapel | Hari Ini · Siswa · Detail Siswa |
| Wali Kelas | Hari Ini · Kelas Saya · Siswa · Detail Siswa (+ Hubungi ortu) |
| BK | Hari Ini · Kasus · Detail Kasus (sesi + buat janji) · Siswa · Detail Siswa (+ konseling lengkap) |

**"Catat kejadian"** = **bottom sheet** (bukan modal), dibuka dari FAB (atau tombol di
detail siswa). Isi: siswa (cari nama), jenis, catatan singkat, perlu tindak lanjut.
Waktu & pencatat otomatis. **Tombol Simpan tetap terlihat saat keyboard muncul.**
Jika dibuka dari Detail Siswa, siswa sudah terpilih.

**"Hubungi orang tua":** kontak dummy + tombol "Buka WhatsApp" (hanya pratinjau pesan, tidak membuka apa pun).

**Absensi:** data dummy read-only.

## Confidentiality (catatan konseling)

Catatan konseling **hanya boleh dibaca BK**. Untuk peran lain, tampil hanya
keterangan **"Ada catatan konseling (rahasia)"** — tanpa isi, topik, atau cuplikan —
di detail siswa, pencarian, dan daftar "perlu perhatian".

> **Ini penyembunyian di UI saja, bukan keamanan.** Keamanan riil (otorisasi server)
> dicatat sebagai pekerjaan tahap backend.

## Data model (dummy)

- `Role` (GuruMapel | WaliKelas | Bk), `Theme` (Light | Dark), `Screen` (enum navigasi).
- `Student` = `{ id, name, kelas }`.
- `Kejadian` = `{ id, student_id, jenis, catatan, waktu, pencatat, perlu_tindak_lanjut }`.
- `TindakLanjut` = `{ id, student_id, deskripsi, selesai }`.
- `Konseling` = `{ id, student_id, tanggal, isi }` (rahasia).
- `Kasus` = `{ id, student_id, judul, status, sesi_konseling }`.
- `Absensi` = `{ student_id, hadir, tidak_hadir }` (read-only).
- `KontakOrangTua` = `{ student_id, nama, telp }`.

## Visual Design System (mobile)

### Tema

- **Terang = default**, gelap sebagai pilihan via menu profil. Token sama untuk keduanya.
- Token = CSS variables pada `.app` (light) dan `.app[data-theme="dark"]`.

### Warna — aksen

| Tema | Aksen | Teks di atas aksen | Kontras |
|------|-------|--------------------|---------|
| Terang | `#4451C9` | `#FFFFFF` | ≈ 6.4:1 ✓ |
| Gelap | `#7B8CFF` | `#1A1D29` | ≈ 5.7:1 ✓ |

Aksen-hover: terang `#3A46AE`, gelap `#97A5FF`.

### Warna — status (terpisah dari aksen, selalu + ikon/teks)

| Status | Terang (teks) | Gelap (teks) | Ikon |
|--------|----------------|--------------|------|
| Pelanggaran / darurat | `#B3261E` | `#FFB4AB` | ⚠ |
| Perlu tindak lanjut | `#8A5B00` | `#FFC768` | ↺ |
| Selesai / aman | `#1E6E40` | `#66D19E` | ✓ |
| Janji konseling / info | `#4451C9` | `#7B8CFF` | 📅 |
| Netral | `#4A5063` | `#A7ADC2` | — |

Status = tint background lembut + teks/ikon kuat; pasangan ≥ 4.5:1 (terverifikasi).

### Surface & teks

| Token | Terang | Gelap |
|-------|--------|-------|
| `--bg` | `#F6F7FB` | `#101217` |
| `--surface` | `#FFFFFF` | `#1A1E27` |
| `--surface-2` (pressed) | `#EEEFF6` | `#232837` |
| `--border` | `#D9DCE8` | `#2C3242` |
| `--text` | `#1A1D29` | `#E9EBF4` |
| `--text-muted` | `#4A5063` | `#A7ADC2` |

### Typography

- Font: **`Roboto, system-ui, sans-serif`** (font sistem Android).
- Angka pada statistik/ringkasan memakai `font-variant-numeric: tabular-nums`.
- Skala (mobile): 12 (meta), 14 (body), 16 (judul kartu), 20 (judul halaman),
  22 (judul layar detail). Line-height 1.5 body / 1.3 heading.

### Layout, spacing, radius

- Skala spasi basis 4dp: 4, 8, 12, 16, 24.
- Radius: `--radius: 12px` (kartu), `--radius-lg: 16px` (bottom sheet atas).
- Daftar = **kartu/baris**, bukan tabel.
- **Tap target ≥ 48dp** (user) dengan jarak antar target.
- **Safe area**: hormati `env(safe-area-inset-*)` — top app bar menyerap status bar,
  bottom nav menyerap gesture bar; konten tidak tertutup nav.

### Bottom navigation

- Tinggi tetap ramping (≈ 64dp + safe-area bawah); 2–3 item (ikon + label).
- Item aktif: aksen; item non-aktif: `--text-muted`. State via `:active`/`aria-current`,
  **tidak** mengandalkan hover.

### Bottom sheet "Catat kejadian"

- Sheet muncul dari bawah (slide+fade), backdrop redup. Tutup: geser? → minimal tombol
  tutup, backdrop, dan tombol Back Android.
- Kolom isian + footer berisi **tombol Simpan yang tetap terlihat saat keyboard muncul**
  (footer di luar area scroll; sheet memakai flex column, tinggi maks `min(85%, …)`).
- Radio/segmen untuk jenis kejadian; checkbox/switch "Perlu tindak lanjut".

### Motion

- Hanya untuk perubahan state: buka/tutup bottom sheet (slide+fade 150–200ms),
  transisi fokus, item aktif bottom nav, ganti peran (fade ringan).
- Hormati `prefers-reduced-motion: reduce`.

### Accessibility

- Kontras teks **≥ 4.5:1** kedua tema (termasuk muted & status).
- Semua status punya ikon **dan** teks (tidak mengandalkan warna).
- Navigasi keyboard penuh; focus ring terlihat (2px).
- Tap target ≥ 48dp; tidak ada interaksi yang bergantung hover.
- Layar & bottom nav tidak overflow pada ukuran HP kecil maupun rotasi.

### Background shader

Tidak dipakai pada tahap ini (dicadangkan opsional, maksimal satu dan ringan).

## Constraints

- Rust + Dioxus **0.7** (target Android; desktop untuk pratinjau). Dependensi seminimal mungkin.
- Styling CSS biasa + design tokens (CSS variables). Tanpa React/TypeScript/Tailwind.
- Desain orisinal — tidak menyalin komponen situs lain.
- Seluruh file dibuat di dalam `Documents/STARLORD`.
- Navigasi **tanpa router** (enum `Screen` + back-stack); back button Android lewat JNI bridge.