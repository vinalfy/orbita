# STARLORD Tahap 2 — Semua peran, Backend, AI

> **Untuk pekerja:** rencana ini melanjutkan `2026-12-29-starlord-frontend.md`
> (Task 1–7 selesai) dan menggantikan Task 8–13 lama. Lacak dengan checkbox.
> Spec: [`DESIGN.md`](../../DESIGN.md).

**Goal:** Selesaikan frontend ketiga peran (Guru Mapel, Wali Kelas, BK) dengan state
kosong/memuat/error dan motion 150–250 ms, lalu backend lokal Axum + SQLite dengan
login Argon2, otorisasi per peran, dan fitur AI Vikey API yang tidak pernah
menyentuh catatan konseling. Data tetap fiktif. Commit per tahap.

**Architecture:** Aplikasi Dioxus memanggil server lokal lewat `src/api.rs`
(`reqwest` tanpa TLS, JSON). Layar Masuk menggantikan pemilih peran: peran
ditentukan server dari akun (`guru/1111`, `wali/2222`, `bk/3333`). Semua mutasi
(catat kejadian, tandai tindak lanjut selesai, tandai kasus selesai, AI) lewat
server. `server/` adalah crate terpisah (`starlord-server`) dengan `lib.rs`
(router + handler) supaya bisa diuji dengan `tower::ServiceExt::oneshot`.

## Global Constraints (tambahan dari Tahap 1)

- Catatan konseling tidak pernah dikirim ke non-BK dan tidak pernah masuk prompt AI.
- `VIKEY_API_KEY` hanya dari env server; tidak di APK/git/log. (Catatan: penyedia AI diganti dari Claude API langsung ke Vikey API format [OI].)
- Output AI selalu berlabel "Draf AI, periksa dulu", bisa diedit, tidak auto-kirim.
- Alamat server bisa diedit di layar Masuk; default `http://10.0.2.2:8787`.
- Hanya izin INTERNET + cleartext khusus debug (`android/AndroidManifest.xml`).
- Tanpa em dash di teks UI.

## Review Focus

1. Kebocoran konseling: `/api/bootstrap`, `/api/kasus*`, `/api/ai/*`, dan semua
   layar non-BK.
2. PIN tidak pernah dikembalikan/log; token acak; logout mematikan token.
3. Input JSON rusak tidak boleh menjawab 422 sebelum cek token (harus 401).
4. Tombol Simpan sheet tetap terlihat di atas keyboard; isian kotor tidak hilang.
5. AI tanpa kunci memberi pesan jelas; konteks AI tidak memuat tabel konseling.

---

### Task 8: Backend `server/` (Axum + SQLite + Argon2)

**Files:** `server/Cargo.toml`, `server/src/{main,lib,db,model,auth,ai}.rs`,
`server/tests/access.rs`, `server/README.md`, `.gitignore` (`server/target`, `*.db`).

**Interfaces:**
- `open_database(path) -> Connection` (skema + seed fiktif), `router(Arc<AppState>) -> Router`,
  `AppState::new(conn, api_key, model)`, `test_state()`.
- Endpoint: `GET /api/health`, `POST /api/login`, `POST /api/logout`,
  `GET /api/bootstrap`, `POST /api/kejadian`, `POST /api/tindak-lanjut/{id}/selesai`,
  `GET /api/kasus`, `GET /api/kasus/{id}`, `POST /api/kasus/{id}/selesai`,
  `POST /api/ai/ringkasan`, `POST /api/ai/pesan-orang-tua`.

- [x] Skema + seed data fiktif + hash Argon2 saat seed.
- [x] Handler dengan `require(state, headers)` dan `JsonRejection` dicek setelah auth.
- [x] `ai::context_for` tidak menyentuh `konseling`/`kasus`; `DEFAULT_MODEL` kosong (lihat DESIGN.md).
- [x] 9 test akses (`cargo test --manifest-path server/Cargo.toml`).

### Task 9: Klien API + layar Masuk

**Files:** `src/api.rs`, `src/screens/login.rs`, `src/model.rs` (serde), `src/state.rs`
(token, nama, base_url, `login_success`, `logout`, `pesan_open`), `src/app.rs` (Login vs Shell).

- [x] `api::{login, bootstrap, create_kejadian, selesai_tindak_lanjut, selesai_kasus, ai_*}`.
- [x] Layar Masuk: alamat server, username, PIN, error jelas, loading "Memeriksa...".
- [x] Profil: nama akun, info server, tema, Keluar.

### Task 10: Wali Kelas — Kelas Saya + pratinjau pesan orang tua

**Files:** `src/screens/kelas_saya.rs`, `src/components/pesan_sheet.rs`,
`src/screens/siswa_detail.rs` (tombol pratinjau pesan + ringkasan AI).

- [x] Kelas Saya: 4 kartu statistik (tabular-nums) + daftar siswa dengan badge.
- [x] Pratinjau pesan: kontak dummy, template awal, "Buat draf AI", label
  "Draf AI, periksa dulu", textarea editable, catatan "tidak dikirim".

### Task 11: BK — Kasus, Detail Kasus, konseling lengkap

**Files:** `src/screens/kasus.rs`, `src/screens/kasus_detail.rs`.

- [x] Daftar kasus (aktif dulu), detail kasus + "Tandai kasus selesai" + sesi konseling.
- [x] Detail Siswa BK menampilkan isi konseling lengkap; non-BK hanya placeholder.

### Task 12: Tindak lanjut selesai + state kosong/memuat/error + motion

- [x] Tombol "Tandai selesai" di Detail Siswa memanggil server.
- [x] State kosong bernama, spinner memuat, kotak error `role="alert"`.
- [x] Motion 150–250 ms + `prefers-reduced-motion`.

### Task 13: Verifikasi akhir

- [x] `cargo check` desktop + `--target aarch64-linux-android --no-features mobile`.
- [x] `cargo test --manifest-path server/Cargo.toml` (9 passed).
- [x] Uji alur tiap peran di emulator (login, layar, aksi, error).
- [x] Build APK arm64 (`dx build --android --release --target aarch64-linux-android` lalu
  `--target x86_64-linux-android`; hasil `dist/starlord-0.1.0-debug.apk`, berisi
  `lib/arm64-v8a/libmain.so` + `lib/x86_64/libmain.so`).
- [x] Laporan akhir: cara menjalankan server, lokasi APK, screenshot, BELUM DIUJI.

### Catatan temuan saat uji emulator

- Timer `tokio::time::sleep` tidak berjalan di runtime Android sehingga toast
  "Kejadian tersimpan" tidak hilang dan petunjuk double-back tidak reset; diganti
  `sleep_ms` berbasis `setTimeout` webview (`src/state.rs`).
- Error login tidak hilang saat isian diubah; ditambah `use_effect` yang
  mengosongkan error saat alamat/username/PIN berubah.
- Posisi gulir layar lama terbawa ke layar baru; `Shell` kini menggulir
  `.screen-scroll` ke atas tiap pindah layar.
- `dx build --release` tanpa `--target` hanya membangun ABI perangkat/emulator yang
  terhubung (x86_64); arm64 dibangun terpisah lalu APK digabung oleh Gradle.
- Manifest kustom (`android/AndroidManifest.xml`) memakai `usesCleartextTraffic`
  untuk server lokal; build rilis produksi wajib HTTPS.
