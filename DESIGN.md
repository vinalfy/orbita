# STARLORD — Design Spec (Frontend semua peran + Backend + AI)

## Intent & Why

Staf sekolah (guru mapel, wali kelas, BK) menyimpan catatan siswa di banyak
tempat (buku, Excel, chat), sehingga sulit melihat riwayat satu siswa secara
utuh. STARLORD menyatukan catatan itu di satu tempat.

Cakupan sekarang: **frontend untuk ketiga peran**, **backend lokal** (`server/`,
Rust Axum + SQLite di laptop sekolah), dan **fitur AI** (Vikey API lewat server).
Semua data **fiktif**; tidak ada nama/data siswa asli. Server hanya untuk jaringan
lokal (emulator / Wi-Fi sekolah) dan **tidak boleh diekspos ke internet**.

### Prinsip inspirasi (bukan salinan)

Inspirasi visual diambil dari komponen di situs yang sedang dibuka di Chrome
(DeskDive, hanya melihat dan menggulir): permukaan gelap yang tenang dengan aksen
krem/hangat, kartu yang terasa taktil, label kategori yang jelas + deskripsi
singkat, dan mikro-interaksi kecil 150–250 ms (tekan, geser, muncul halus).
Yang diambil **hanya prinsipnya** (warna hangat di atas permukaan tenang, gerak
taktil kecil, hierarki jelas); tidak ada kode, komponen, atau aset yang disalin.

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

## Non-goals

Rapor, nilai, keuangan, jadwal pelajaran, input absensi, kirim pesan WhatsApp
otomatis, membuat janji konseling baru, dan eksposur server ke internet.

## Roles & Access

| Peran | Bottom nav | Akses khusus |
|-------|-----------|--------------|
| Guru Mapel | Hari Ini · Siswa | Catat kejadian (tombol mengambang) |
| Wali Kelas | Hari Ini · Kelas Saya · Siswa | Ringkasan kelas; Pratinjau pesan orang tua (draf AI) |
| BK | Hari Ini · Kasus · Siswa | Kasus + Detail Kasus, baca isi konseling, tandai kasus selesai |

- **Pembuka:** layar **Masuk** (username + PIN). Akun contoh: `guru/1111`,
  `wali/2222`, `bk/3333`. **Peran ditentukan server** dari akun; aplikasi tidak
  pernah memilih peran sendiri.
- **Alamat server** bisa diedit di layar Masuk (default `http://10.0.2.2:8787`
  untuk emulator; HP memakai `http://<IP-Wi-Fi-laptop>:8787`).
- **Keluar** (menu profil) mematikan sesi di server lalu kembali ke layar Masuk.
- Data yang diterima aplikasi sudah difilter server sesuai peran akun.

## Backend (`server/`, Axum + SQLite)

- Rust Axum 0.8 + SQLite (`rusqlite`, bundled). Berjalan di laptop:
  `cargo run --manifest-path server/Cargo.toml` (default `0.0.0.0:8787`).
- Tabel: `users` (PIN di-hash **Argon2**), `students`, `kejadian`, `tindak_lanjut`,
  `konseling`, `kasus`, `absensi`, `kontak`. Seed data fiktif otomatis saat DB kosong.
- Sesi: token acak 32 byte di memori, dikirim lewat `Authorization: Bearer`.
- **Otorisasi ditegakkan di server** (bukan hanya UI):
  - `/api/bootstrap` mengosongkan `konseling` dan `kasus` untuk peran selain BK;
    hanya `punya_konseling` (daftar id siswa) yang dikirim.
  - `/api/kasus`, `/api/kasus/{id}`, `/api/kasus/{id}/selesai` → **BK saja** (403).
  - `/api/ai/pesan-orang-tua` → Wali Kelas & BK saja.
  - `/api/kejadian`, `/api/tindak-lanjut/{id}/selesai` → semua peran ber-token.
  - Tanpa token / token palsu → 401; body JSON tidak valid dicek setelah auth (401).
- **Tidak pernah ada endpoint yang mengirim isi/topik/tanggal konseling ke non-BK.**

## AI (Vikey API lewat server)

- Ringkasan riwayat siswa dan draf pesan orang tua dibuat **server** memanggil
  Vikey API format [OI] (`POST https://api.vikey.ai/v1/chat/completions`, header
  `Authorization: Bearer`, body `model`, `messages` system + user). Base URL bisa
  diubah lewat env `VIKEY_BASE_URL` (default `https://api.vikey.ai/v1`).
- **Model:** default `anthropic/claude-sonnet-5.5` ("the model 5.5" di config opencode; sudah diuji
  diterima Vikey lewat `POST /v1/chat/completions`). ID `anthropic/claude-sonnet-5.5` ditolak 404,
  jadi jangan dipakai. Daftar resmi tetap dari `GET https://api.vikey.ai/v1/models`
  (perintahnya ada di `server/README.md`); jalur lain bisa diganti lewat env
  `VIKEY_MODEL`. Bila kosong, server mengembalikan pesan error yang jelas (bukan 500).
- **Kunci** yang sama dengan opencode: env `VIKEY_API_KEY` bila ada, jika tidak
  `~/.config/opencode/opencode.json` (`provider.vikey.options.apiKey`). Tidak pernah
  ditulis, dicetak, di-commit, atau ada di APK, git, log, atau database.
- **Catatan konseling tidak pernah dikirim ke AI**: konteks hanya siswa, absensi,
  kejadian, tindak lanjut (fungsi `ai::context_for` tidak menyentuh tabel
  `konseling`/`kasus`; diuji).
- **Nama siswa disamarkan**: sebelum prompt dikirim, nama siswa diganti dengan
  `Siswa` (`ai::anonymize`); nama asli dikembalikan di hasil draf
  (`ai::restore_name`). Diuji dengan server Vikey tiruan yang memeriksa isi request.
- **Keluaran** selalu berlabel **"Draf AI, periksa dulu"**, tampil di textarea yang
  bisa diedit, **tidak pernah dikirim otomatis**.
- Tanpa kunci: server membalas 503 dengan pesan "AI belum dikonfigurasi: set
  VIKEY_API_KEY di server lalu jalankan ulang server." Jalur AI diuji dengan mock
  Vikey di test; panggilan sungguhan di lingkungan ini memakai key dari config
  opencode dan model `anthropic/claude-sonnet-5.5`.

## Navigation (mobile)

- **Bottom navigation** (bukan sidebar): 2–3 item, sesuai peran. Item aktif + label.
- **Top app bar**: judul halaman + avatar profil (menu: tema, info server, keluar).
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

**Pembuka (full screen):** Masuk (alamat server, username, PIN). Setelah login,
aplikasi membuka shell peran dari server.

| Peran | Layar (list → detail full-screen) |
|-------|-------|
| Guru Mapel | Hari Ini · Siswa · Detail Siswa (ringkasan AI + riwayat) |
| Wali Kelas | Hari Ini · Kelas Saya · Siswa · Detail Siswa (+ Pratinjau pesan orang tua) |
| BK | Hari Ini · Kasus · Detail Kasus · Siswa · Detail Siswa (+ konseling lengkap, ringkasan AI, pratinjau pesan) |

**"Catat kejadian"** = **bottom sheet** (bukan modal), dibuka dari FAB (atau tombol di
detail siswa). Isi: siswa (cari nama), jenis, catatan singkat, perlu tindak lanjut.
Pencatat mengikuti akun yang login; waktu diisi otomatis oleh server. **Tombol
Simpan tetap terlihat saat keyboard muncul.** Jika dibuka dari Detail Siswa, siswa
sudah terpilih. Isian kotor tidak hilang tanpa dialog "Buang catatan?".

**"Pratinjau pesan orang tua"** = bottom sheet (Wali Kelas & BK) berisi kontak
dummy, tombol "Buat draf AI", label "Draf AI, periksa dulu", dan textarea yang
bisa diedit. **Hanya pratinjau**: tidak membuka aplikasi lain dan tidak mengirim
pesan.

**Tindak lanjut:** tombol "Tandai selesai" di Detail Siswa (semua peran) memanggil
server; status berubah menjadi badge "Selesai" dan hilang dari daftar "perlu
perhatian".

**Absensi:** data contoh read-only.

**State:** semua layar punya state kosong bernama (mis. "Belum ada kasus.",
"Tidak ada siswa yang cocok."), state memuat (spinner + teks "Menyimpan...",
"Menyesuaikan..."), dan state error (kotak `role="alert"` dengan ikon + pesan
yang bisa ditindaklanjuti). Login menampilkan "Memeriksa...".

## Confidentiality (catatan konseling)

Catatan konseling **hanya boleh dibaca BK**. Untuk peran lain, tampil hanya
keterangan **"Ada catatan konseling (rahasia)"** — tanpa isi, topik, atau cuplikan —
di detail siswa, pencarian, dan daftar "perlu perhatian".

> **Keamanan riil ada di server** (lihat bagian Backend): data konseling tidak
> pernah dikirim ke non-BK, dan endpoint khusus BK menolak peran lain. UI hanya
> merender apa yang dikirim server.

## Data model (field sama dengan JSON server)

- `Role` (GuruMapel | WaliKelas | Bk), `Theme` (Light | Dark), `Screen` (enum navigasi).
- `Student` = `{ id, name, kelas }`.
- `Kejadian` = `{ id, student_id, jenis, catatan, waktu, pencatat, perlu_tindak_lanjut }`.
- `TindakLanjut` = `{ id, student_id, deskripsi, selesai }`.
- `Konseling` = `{ id, student_id, tanggal, isi }` (rahasia, BK saja).
- `Kasus` = `{ id, student_id, judul, status, sesi_konseling }` (BK saja).
- `Absensi` = `{ student_id, hadir, tidak_hadir }` (read-only).
- `KontakOrangTua` = `{ student_id, nama, telp }`.
- `Bootstrap` = data di atas + `role`, `nama`, `hari_ini`, `punya_konseling`
  (id siswa saja), `kelas_wali` (hanya Wali Kelas).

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

- Hanya untuk perubahan state: buka bottom sheet (slide+fade 200ms), backdrop
  (fade 180ms), dialog konfirmasi (fade + pop 180ms), snackbar (180ms), masuk
  layar (fade + geser 6px, 200ms), transisi warna/fokus 150ms, item aktif bottom nav.
- Semua durasi di rentang 150–250 ms dengan `--ease: cubic-bezier(0.2, 0, 0, 1)`.
- Hormati `prefers-reduced-motion: reduce` (animasi/transisi dimatikan).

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
- Desain orisinal — tidak menyalin komponen situs lain (hanya prinsip warna, tata
  letak, dan gerak seperti dijelaskan di bagian Prinsip inspirasi).
- Seluruh file dibuat di dalam `Documents/STARLORD`.
- Navigasi **tanpa router** (enum `Screen` + back-stack); back button Android lewat JNI bridge.
- Jaringan Android: manifest kustom (`android/AndroidManifest.xml`) hanya meminta izin
  **INTERNET**. HTTP polos (cleartext) aktif agar APK debug/pratinjau bisa menghubungi
  server lokal di laptop (`10.0.2.2` di emulator atau IP Wi-Fi). Build rilis produksi
  wajib memakai HTTPS dan menghapus `usesCleartextTraffic`; APK di `dist/` adalah build debug.
- Tidak ada em dash (`—`) di teks UI.

## Dependencies (dengan alasan)

| Crate | Untuk | Alasan |
|-------|-------|--------|
| `dioxus` 0.7.10 | UI | Framework yang dipilih; `dx` 0.7.12 tidak mengubah crate. |
| `tokio` (sync, time) | timer snackbar / debounce | Sudah dipakai Dioxus. |
| `serde`, `serde_json` | JSON API | Serialisasi data server. |
| `reqwest` 0.12 (tanpa TLS) | HTTP ke server lokal | Klien HTTP standar; HTTP polos ke 10.0.2.2 / IP Wi-Fi, TLS dipegang server. |
| `jni` 0.21 (Android) | Back button | Jembatan `MainActivity.kt` → Rust. |
| `axum` 0.8 + `tokio` | server | Web framework standar; routing + JSON. |
| `rusqlite` 0.32 (bundled) | server | SQLite tertanam tanpa instalasi terpisah. |
| `argon2` 0.5 | server | Hash PIN (Argon2id) sesuai standar password hashing. |
| `rand` 0.8 | server | Token sesi acak. |
| `reqwest` 0.12 (json, native-tls) | server | Memanggil Vikey API lewat HTTPS. |
| `tower`, `http-body-util` (dev) | test server | Menguji router Axum tanpa membuka port. |