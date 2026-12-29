# STARLORD — Execution Ledger

Plan: `docs/splans/2026-12-29-starlord-frontend.md` (lihat `docs/plans/`)
Spec: `DESIGN.md`

## Task 1 — Scaffold & shell minimal — DONE
- git init (repo lokal di Documents/STARLORD); user.name/email lokal diatur.
- `cargo check` EXIT=0; `cargo build` EXIT=0 (exe `target/debug/starlord.exe`).
- Exe dijalankan 5 detik: window terbuka tanpa panic.
- Assets: `assets/main.css` dimuat via `asset!` + `document::Stylesheet`.

## Rulings
- Ruling: **skip `Dioxus.toml` sekarang** — hanya dipakai tooling `dx` (serve/bundle),
  bukan `cargo run`/`cargo build`. Ditambahkan nanti bila pakai `dx bundle`.
  Cost if wrong: tidak ada (build `cargo` tidak membacanya).
- Ruling: **git diinstal via winget** (disetujui user) — dipanggil lewat full path
  `C:\Program Files\Git\cmd\git.exe` karena PATH terminal sesi ini belum refresh.
  Cost if wrong: nol; PATH akan tersedia setelah terminal dibuka ulang.
- Ruling: **window title/size diatur nanti via `LaunchBuilder`** (kode), bukan `Dioxus.toml`.
  Cost if wrong: judul jendela default untuk sementara.

## PIVOT: target Android (HP), desktop hanya pratinjau dev — PLAN DIREVISI
- DESIGN.md & plan ditulis ulang untuk mobile (bottom nav, bottom sheet, FAB,
  layar detail full-screen, tap target ≥48dp, safe area, font Roboto).
- Ruling: **tetap tanpa router** meskipun back button Android. Alasan: router
  Dioxus 0.7 TIDAK menyelesaikan back button (issue #5155 — `go_back()` malah
  minimize app); solusinya `MainActivity.kt` + JNI bridge yang tetap butuh
  kustomisasi sendiri. Cost if wrong: kalau ternyata router + bridge komunitas
  lebih murah, kita tinggal refactor kecil; saat ini stack enum lebih sederhana.
- Ruling: **fitur Cargo mobile bernama `mobile = ["dioxus/mobile"]`** (bukan
  `android`) — diverifikasi dari source dioxus-cli (`build/request.rs:484`).
  Cost if wrong: `dx serve --android` gagal deteksi fitur; tapi sudah dicek.
- Ruling: **JDK sistem (27) TIDAK dipakai**; `JAVA_HOME` = JBR Android Studio.
  Cost if wrong: build Gradle gagal karena JDK terlalu baru.

## Toolchain Android — hasil cek (menunggu persetujuan instal)
- Ada: Android Studio + JBR, SDK (android-36/37, build-tools 35/36, platform-tools,
  emulator, system-image android-37, AVD "Medium_Phone").
- Kurang: NDK, CMake, cmdline-tools, target rustup Android, env vars
  (JAVA_HOME/ANDROID_HOME/NDK_HOME), PATH adb/emulator.
## Toolchain Android - terpasang & terverifikasi
- NDK 28.2.13676358 + CMake 3.22.1 + cmdline-tools terpasang di
  `%LOCALAPPDATA%\Android\Sdk`; target rustup `aarch64-linux-android`,
  `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android`.
- Emulator AVD `Medium_Phone_API_37.0` (Android 17, 1080x2400) jalan sebagai
  `emulator-5554`; app `dev.starlord.app` (MainActivity `dev.dioxus.main`)
  terpasang dan bisa diluncurkan lewat `am`/`monkey`.
- Env vars tidak persisten antar shell; `dx serve --android` butuh
  `JAVA_HOME` = JBR Android Studio, `ANDROID_HOME`/`ANDROID_SDK_ROOT`,
  `NDK_HOME`/`ANDROID_NDK_HOME`, PATH berisi `%USERPROFILE%\.cargo\bin`.
  Launcher: `%TEMP%\run_dx_android.ps1`. Incremental rebuild dx ~17-30 dtk
  (build pertama 1008 dtk).

## Ruling versi dioxus/dx
- Ruling: **pin dioxus 0.7.10 + dx 0.7.10** (crates.io belum punya 0.7.12;
  dx 0.7.12 meminta dioxus 0.7.12). dx 0.7.10 diunduh dari GitHub release resmi
  (sha256 cocok `45eb4f87...dd1531`), backup dx 0.7.12 di
  `%TEMP%\dx0710\dx-0.7.12-backup.exe`. Jangan jalankan `dx self-update`
  (akan menawarkan 0.7.12 lagi); abaikan WARN "new dx version available".
  Cost if wrong: nol; dx 0.7.10 cocok dengan Cargo.lock yang ter-commit.

## JNI back button & keluar aplikasi
- `MainActivity.kt`: `OnBackPressedCallback(true)` memanggil `private external fun onBack()`
  -> `Java_dev_dioxus_main_MainActivity_onBack` (env + GlobalRef activity disimpan
  sekali, sinyal dikirim lewat channel tokio). Rust memanggil `exitApp()` di
  MainActivity lewat JNI saat Back ditekan dua kali di layar paling awal.
- `OnBackPressedCallback` menelan semua Back saat app di depan, jadi `finish()`
  dipanggil eksplisit dari Rust (`finishAndRemoveTask()` via `runOnUiThread`).
- Terverifikasi di emulator: sheet profil/FAB tertutup oleh Back, Back mem-pop
  back-stack (Kasus -> Hari Ini), di root muncul "Tekan sekali lagi untuk keluar",
  Back kedua menutup app (proses mati, topResumedActivity bukan starlord).
- Catatan: log libc `FORTIFY: pthread_mutex_lock called on a destroyed mutex`
  sering muncul saat proses dimatikan; tidak menyebabkan crash UI.

## Task 2-6: token, state, shell mobile, komponen dasar, role picker - DONE
- `assets/main.css`: token terang/gelap (`.app[data-theme="dark"]`), Roboto,
  radius 12/16, `--sat`/`--sab` dari `env(safe-area-inset-*)`, skala tipe
  12/14/16/20/22, `.num` tabular, `:focus-visible`, reduced-motion, gaya
  komponen (btn, badge, avatar, app-bar, bottom-nav, FAB, sheet, student-row,
  snackbar), reflow layar lebar.
- Kontras: semua pasangan teks >= 4.5:1 dan border kontrol >= 3.0:1 di kedua
  tema (dihitung dengan skrip; `--border-strong` gelap dinaikkan ke #6c7589,
  `--accent` gelap #7b8cff, `--accent-contrast` gelap #1a1d29).
- `src/state.rs`: `Role`, `Theme`, `Screen` (tanpa RolePicker; layar pembuka =
  `role: Option<Role>`), `AppState` (role, theme, screen, back, sheet_open,
  profile_open, selected_student, selected_kasus, data, exit_hint), `navigate`,
  `jump_tab`, `go_back` (overlay -> pop -> double-back), `press_back`,
  `switch_role`, `toggle_theme`/`set_theme`, `open_sheet`/`open_profile`,
  `can_read_konseling`, `menu_for`.
- `src/app.rs`: root `.app[data-theme]`, RolePicker bila role None, shell
  (AppBar + layar + BottomNav + FAB + sheet profil + sheet catat kejadian
  placeholder), ExitHint snackbar (auto-hide 2 dtk), Escape di desktop dan
  Back Android lewat `GlobalBackHandler`.
- `src/components/`: `icons.rs` (SVG 24x24 `currentColor`: warning, refresh,
  check, calendar, chat, shield, search, close, back, chevron_right, plus,
  phone, user, users, sun, moon), `button.rs`, `badge.rs` (ikon+teks),
  `avatar.rs`, `bottom_sheet.rs` (footer di luar area scroll), `student_row.rs`,
  `app_bar.rs`, `bottom_nav.rs`.
- `src/screens/`: `role_picker.rs` (3 kartu peran + tombol tema Gelap/Terang),
  `mod.rs` (PlaceholderScreen jujur "Segera hadir" untuk layar Task 7+).
- `src/main.rs`: `pub(crate) MAIN_CSS` + modul app/components/screens/state.
- `Cargo.toml`: `tokio` (sync, time) dipindah ke dependencies umum (dipakai
  timer snackbar di desktop juga); `Cargo.lock` tidak berubah.
- Panah kembali di app bar hanya untuk layar detail (sesuai DESIGN.md); tab
  tetap mengikuti bottom nav, Back Android tetap mem-pop back-stack.
- `<html lang="id">` di-set lewat `document::eval` karena template dx tidak
  menulis atribut lang.
- Diverifikasi di emulator: role picker terang/gelap, pilih Guru/Wali/BK,
  bottom nav per peran, profil sheet (ganti tema + ganti peran reset stack),
  FAB sheet + tutup via Back, Back pop tab, double-back keluar app.
  Screenshot di `target/shots/` (terang: 01, 05, 17, 23; gelap: 02, 03, 04,
  24, 25; back/exit: 16, 18, 26).

## Tahap 2 — Semua peran + Backend + AI — DONE
Plan: `docs/plans/2026-12-29-starlord-backend-ai.md`

- Server `server/` (Axum 0.8 + SQLite + Argon2): login per peran, sesi token di
  memori, `/api/bootstrap` memfilter `konseling`/`kasus` untuk non-BK,
  endpoint `/api/kasus*` BK saja, `/api/kasus/{id}/selesai`, `/api/ai/*`
  memakai Claude API dari env `ANTHROPIC_API_KEY` + `ANTHROPIC_MODEL`.
  `DEFAULT_MODEL` kosong karena ID model resmi tidak terbaca dari dokumen.
- 9 test akses lulus (`cargo test --manifest-path server/Cargo.toml`), termasuk
  konteks AI tanpa konseling dan pesan error tanpa kunci (503).
- Aplikasi: `src/api.rs` (reqwest), layar Masuk (alamat server + username + PIN),
  Kelas Saya (Wali), Kasus + Detail Kasus (BK), pratinjau pesan ortu + draf AI,
  ringkasan AI di Detail Siswa, tandai selesai tindak lanjut/kasus, semua lewat server.
- Temuan emulator & perbaikan: timer toast/double-back pindah ke `setTimeout`
  webview; error login hilang saat isian berubah; gulir direset tiap pindah layar.
- APK: `dx build --android --release --target aarch64-linux-android` lalu
  `--target x86_64-linux-android`; disalin ke `dist/starlord-0.1.0-debug.apk`
  (arm64-v8a + x86_64, INTERNET, cleartext hanya build lokal).
- Diuji di emulator: login guru/wali/bk, salah PIN, server salah alamat (error
  jelas), catat kejadian + konfirmasi buang, tandai tindak lanjut selesai, tandai
  kasus selesai, konseling BK vs placeholder non-BK, pratinjau pesan ortu, AI tanpa
  kunci (pesan jelas), tema gelap, keluar.
- BELUM DIUJI: panggilan AI sungguhan (ANTHROPIC_API_KEY tidak ada di lingkungan
  ini), HP fisik via Wi-Fi, build rilis bertanda tangan.

## Tahap 2b - Penyedia AI pindah ke Vikey - DONE
- `server/src/ai.rs`: Chat Completions Vikey format [OI] (`POST {VIKEY_BASE_URL}/chat/completions`, `Authorization: Bearer`); key dari `VIKEY_API_KEY`, model dari `VIKEY_MODEL` (default kosong, tidak ditebak).
- Nama siswa diganti "Siswa" sebelum dikirim, lalu dikembalikan di draf; konseling/kasus tetap tidak pernah masuk konteks.
- Test: 13 lulus, termasuk mock server Vikey yang memeriksa header/model/messages, tidak ada nama asli/konseling di prompt, nama kembali di hasil, error 503/502 jelas tanpa membocorkan key.
- `server/README.md`, `DESIGN.md` diperbarui. API aplikasi tidak berubah; APK tidak perlu diubah.
- BELUM DIUJI: panggilan Vikey sungguhan (VIKEY_API_KEY dan VIKEY_MODEL belum diisi di lingkungan ini); daftar model menunggu pilihan pengguna dari `GET /v1/models`.

## Tahap 2c - Model Vikey dari config opencode + uji AI sungguhan - DONE
- Key Vikey dibaca dari env `VIKEY_API_KEY`; bila kosong fallback ke `~/.config/opencode/opencode.json` (`provider.vikey.options.apiKey`), dibaca di memori dan tidak pernah dicetak.
- `DEFAULT_MODEL` = model "the model 5.5" di opencode (`anthropic/` + `claude-sonnet-5.5`, 27 karakter); ID tanpa awalan `claude-` ditolak Vikey 404.
- Uji sungguhan lewat server: `POST /api/ai/ringkasan` (guru, s10) dan `POST /api/ai/pesan-orang-tua` (wali, s2) HTTP 200; nama siswa kembali di draf, tidak ada isi konseling di keluaran.
- Test: 14 lulus (termasuk test pembacaan key dari config opencode dan `DEFAULT_MODEL`).

## Tahap 2d - Hapus fallback opencode dan model default - DONE
- Server hanya membaca `VIKEY_API_KEY` dari env; pembacaan key dari `opencode.json` dihapus. Bila kosong, AI nonaktif dan endpoint AI membalas 503 dengan pesan jelas.
- `DEFAULT_MODEL` dikosongkan; `VIKEY_MODEL` wajib diisi, tidak ada model default.
- Test: 14 lulus (test `model_default_kosong_dan_wajib_diisi`). README dan DESIGN diperbarui. Tidak ada request ke Vikey; server dihentikan.

## Plan 2026-12-29-orbit-agent-full - IN PROGRESS
Plan: `docs/plans/2026-12-29-orbit-agent-full.md`
Spec: `docs/prompts/2026-12-29-orbit-agent-prompt.md`
Branch: `feat/orbit-agent-hosting` (dibuat dari `master`; WIP `b8235a3`).

### Tahap A - Keamanan key & repo - DONE
- `.gitignore` ditambah `.env`, `.env.*`, pengecualian `.env.example` dan `server/.env.example`, `*.key`, `*.pem`, `*.p12`, `server/*.db-*`; `docs/prompts/` diabaikan.
- `server/.env.example` dibuat hanya placeholder (tanpa nilai key).
- Ruling: `docs/prompts/2026-12-29-orbit-agent-prompt.md` dikeluarkan dari commit WIP (tetap ada di disk, di-ignore) dan WIP di-amend — karena file spec memuat literal `VIKEY_API_KEY=` sehingga audit riwayat `git log -S 'VIKEY_API_KEY='` tidak bersih; tidak ada nilai key yang terlibat. Biaya bila salah: prompt lokal tidak ikut repo.
- Ruling: `git log -S 'VIKEY_API_KEY='` setelah `.env.example` di-commit akan mencocokkan placeholder kosong di file contoh; audit sebelum commit bersih, dan pemeriksaan akhir memastikan tidak ada nilai key nyata. Biaya bila salah: false positive di audit otomatis.
- `server/src/limit.rs`: limiter sliding/fixed window 60 dtk per bucket akun+IP, pembersihan berkala, `ClientIp` dari `ConnectInfo<SocketAddr>` (fallback akun di test `oneshot`), konstanta batas di satu tempat (tanya 20/60, agen 10/30, perintah 1000, langkah 8, iterasi tool 6, max_tokens 800, timeout 30 dtk).
- `ApiError` dapat `retry_after`; 429 + header `Retry-After`; `handler tanya_orbit` mengecek limiter; `main.rs` memakai `into_make_service_with_connect_info::<SocketAddr>()`.
- Test: 22 lulus (4 unit termasuk limiter/validasi perintah, 11 access termasuk rate limit tanya 429+Retry-After, 7 ai_agent). `cargo check server` dan `cargo check` root hijau.
- Audit: `git check-ignore` semua file sensitif ter-ignore, `.env.example` tidak; tidak ada file secret lokal; riwayat git tidak memuat path sensitif; tidak ada `VIKEY|api.vikey.ai|env!|option_env!` di klien atau `env!`/`option_env!` di server.
