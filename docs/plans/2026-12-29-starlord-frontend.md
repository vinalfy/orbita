# STARLORD Frontend Implementation Plan (Android) - Tahap 1

> **Catatan:** Task 1-7 di bawah sudah selesai. Task 8-13 lama digantikan oleh
> [`2026-12-29-starlord-backend-ai.md`](2026-12-29-starlord-backend-ai.md) (semua peran, backend, AI).


> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bangun UI Android STARLORD (Rust + Dioxus 0.7) untuk staf sekolah — tiga peran (guru/wali/BK), dashboard "perlu perhatian hari ini", catatan siswa terpusat, dan catatan konseling yang tersembunyi bagi non-BK — seluruhnya dengan data dummy. Desktop hanya pratinjau development.

**Architecture:** Satu codebase, dua fitur Cargo (`desktop` untuk pratinjau, `mobile` untuk target). `main.rs` memanggil `dioxus::launch(App)`; `App` menyediakan konteks state (peran, tema, data dummy, back-stack) via `use_context_provider` dan merender shell mobile (top app bar + bottom nav + FAB + area layar). Navigasi memakai enum `Screen` + back-stack (`Vec<Screen>`) + flag bottom-sheet, **tanpa router**. Back button Android lewat `MainActivity.kt` custom + JNI bridge → `go_back()`. Styling dari satu `assets/main.css` berisi design tokens (CSS variables) untuk tema terang/gelap + safe-area.

**Tech Stack:** Rust (edition 2021), Dioxus 0.7 (`dioxus` feature `mobile` + `desktop`), CSS biasa + CSS variables, font Roboto.

**Spec:** [`DESIGN.md`](../DESIGN.md)

## Prasyarat: Android toolchain (sebelum Task 1)

Dilakukan setelah persetujuan user. Yang **sudah ada**: Android Studio + JBR, SDK (platforms android-36/37, build-tools 35/36, platform-tools, emulator, system-image android-37, AVD "Medium_Phone"). Yang **kurang**:

- [ ] **P1. Env vars** (user-level): `JAVA_HOME` → `C:\Program Files\Android\Android Studio\jbr`; `ANDROID_HOME` → `%LOCALAPPDATA%\Android\Sdk`; `NDK_HOME` → `%LOCALAPPDATA%\Android\Sdk\ndk\<versi>` (setelah NDK); PATH += `platform-tools`, `emulator`.
- [ ] **P2. Rust Android targets**: `rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android`.
- [ ] **P3. NDK + CMake**: instal via Android Studio SDK Manager (GUI, jalur yang direkomendasikan Dioxus) ATAU cmdline-tools + `sdkmanager "ndk;…" "cmake;…"`.
- [ ] **P4. Verifikasi**: `adb devices`, `emulator -list-avds`, `rustup target list --installed`.

> Catatan JDK: JDK sistem adalah 27 (terlalu baru untuk Gradle/AGP) — pakai JBR bawaan Android Studio sebagai `JAVA_HOME`.

## Global Constraints

- Dioxus **0.7**; entry `dioxus::launch(App)`; komponen `#[component] fn F() -> Element`.
- Fitur Cargo: `desktop = ["dioxus/desktop"]`, `mobile = ["dioxus/mobile"]`; `dx serve --android` memakai `mobile`.
- Navigasi **tanpa** `dioxus-router` — enum `Screen` + back-stack (`Vec<Screen>`) + flag sheet.
- CSS global via `static MAIN_CSS: Asset = asset!("/assets/main.css")` + `document::Stylesheet { href: MAIN_CSS }`.
- Semua file hanya di dalam `Documents/STARLORD`.
- Data dummy; **tidak ada** nama/data siswa asli.
- Catatan konseling: **hanya BK** membaca isi/topik/cuplikan; non-BK hanya lihat "Ada catatan konseling (rahasia)".
- Ganti peran → kembali ke Hari Ini peran itu; reset back-stack & selected id.
- Kontras teks **≥ 4.5:1** kedua tema; status selalu ikon + teks.
- Teks aksen: terang `#4451C9`/teks putih, gelap `#7B8CFF`/teks `#1A1D29`.
- Tap target **≥ 48dp**; tidak ada interaksi yang bergantung hover.
- Hormati `prefers-reduced-motion: reduce`; hormati safe-area.

## Review Focus

1. **Kebocoran catatan konseling ke non-BK** — detail siswa, pencarian, daftar perlu-perhatian, detail kasus: hanya placeholder, bukan isi/topik/cuplikan.
2. **Ganti peran meninggalkan tampilan lama** — kembali ke Hari Ini peran baru; reset `selected_student`/`selected_kasus`/back-stack.
3. **Back button & back-stack** — sheet tertutup dulu, lalu pop layar, lalu "tekan lagi untuk keluar"; tidak minimize/tutup app saat ada layar yang bisa kembali.
4. **Kontras kedua tema** — teks-muted & status ≥ 4.5:1; teks di atas aksen sesuai aturan.
5. **Tap target & safe area** — kontrol ≥ 48dp; bottom nav tidak menutup konten; status/gesture bar dihormati; tombol Simpan sheet terlihat saat keyboard muncul.

---

### Task 1: Scaffold desktop + mobile, buktikan keduanya jalan

**Files:**
- Modify: `Cargo.toml` (fitur `desktop` + `mobile`), `src/main.rs`
- Create: `Dioxus.toml` (minimal: `[application] name`, `[bundle] identifier`), `.gitignore` (sudah ada)

**Interfaces:**
- Produces: `fn main()` → `dioxus::launch(App)`; `App` menampilkan teks placeholder; CSS termuat; `dx serve --desktop` DAN `dx serve --android` keduanya menampilkan app.

- [ ] **Step 1: `Cargo.toml` dua fitur**

```toml
[features]
default = ["desktop"]
desktop = ["dioxus/desktop"]
mobile = ["dioxus/mobile"]
```

- [ ] **Step 2: `Dioxus.toml` minimal** (name, `[bundle] identifier = "dev.starlord.app"`, `asset_dir = "assets"`).

- [ ] **Step 3: `src/main.rs`** (dari scaffold Task sebelumnya; tetap `dioxus::launch(App)`).

- [ ] **Step 4: Verifikasi desktop**

Run: `cargo build`
Expected: exit 0.

- [ ] **Step 5: Verifikasi Android** (setelah prasyarat P1–P4)

Run: `dx serve --android`
Expected: app kosong tampil di emulator `Medium_Phone` (AVD aktif). Bila gagal → systematic-debugging.

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "chore: scaffold desktop + android targets"
```

---

### Task 2: Design tokens (CSS, mobile)

**Files:**
- Create: `assets/main.css` (token + reset + typography + safe-area + tap target + reduced-motion)

**Interfaces:**
- Produces: CSS variables `.app` (light) & `.app[data-theme="dark"]` (sesuai DESIGN.md); `.num`; `:focus-visible`; `@media (prefers-reduced-motion: reduce)`; util safe-area `--sat`/`--sab`; baseline tap target.

- [ ] **Step 1: Token & reset** (semua token DESIGN.md; `.app` light + `.app[data-theme="dark"]`; reset box-sizing/margin; `height: 100%`).

- [ ] **Step 2: Typography & safe-area** (Roboto; skala mobile; `.num`; `--sat: env(safe-area-inset-top)`, `--sab: env(safe-area-inset-bottom)`; `:focus-visible`).

- [ ] **Step 3: Reduced-motion baseline**.

- [ ] **Step 4: Kontras token (skrip)** — hitung WCAG semua pasangan (kedua tema), pastikan ≥ 4.5:1; catat hasil.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "feat: design tokens and mobile base styles"
```

---

### Task 3: Domain model & dummy data

**Files:**
- Create: `src/model.rs` (identik dengan versi desktop; sudah ada — pastikan tetap)

**Interfaces:**
- Produces: `Student`, `Kejadian`, `TindakLanjut`, `Konseling`, `Kasus`, `Absensi`, `KontakOrangTua`, `AppData`, `AppData::dummy()`.

- [ ] **Step 1–3:** (sama dengan rencana desktop) tulis model, `dummy()`, `cargo check`.

- [ ] **Step 4: Commit**

```bash
git add -A && git commit -m "feat: domain model and dummy data"
```

---

### Task 4: App state, context, back-stack & mobile shell

**Files:**
- Create: `src/state.rs`, `src/app.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `model::AppData`.
- Produces:
  - `pub enum Role { GuruMapel, WaliKelas, Bk }` (Copy/PartialEq/Eq), `pub enum Theme { Light, Dark }`, `pub enum Screen { RolePicker, HariIni, Siswa, SiswaDetail, KelasSaya, Kasus, KasusDetail }`.
  - `pub struct AppState { role, theme, screen, back: Signal<Vec<Screen>>, sheet_open: Signal<bool>, selected_student: Signal<Option<String>>, selected_kasus: Signal<Option<String>>, data: Signal<AppData> }`.
  - `pub fn use_app_state() -> AppState`, `pub fn can_read_konseling(role) -> bool` (true hanya `Bk`).
  - `pub fn navigate(s: Screen)` (push ke `back`), `pub fn go_back()` (tutup sheet → pop back → selain itu no-op; exit ditangani bridge), `pub fn switch_role(r: Role)` (role + `screen=HariIni` + reset `back`/selected).
  - `AppShell` provider; `App` root `.app[data-theme]` → `RolePicker` atau shell (`TopBar` + area layar + `BottomNav` + `Fab`).

- [ ] **Step 1: `state.rs`** (enum, `AppState`, `use_app_state`, `can_read_konseling`, `navigate`, `go_back`, `switch_role`).

- [ ] **Step 2: `app.rs`** (root `.app` + `data-theme`; render `RolePicker` bila `role` None; selain itu shell mobile; area layar `match screen()`; detail = tanpa bottom nav, dengan back arrow).

- [ ] **Step 3: Stub `TopBar`/`BottomNav`/`Fab`/layar** agar compile.

- [ ] **Step 4: `cargo check`; commit.**

```bash
git add -A && git commit -m "feat: app state, back-stack and mobile shell"
```

---

### Task 5: Base components (mobile)

**Files:**
- Create: `src/components/mod.rs`, `icons.rs`, `button.rs`, `badge.rs`, `avatar.rs`, `bottom_sheet.rs`, `student_row.rs`, `app_bar.rs`

**Interfaces:**
- Consumes: `model`, `state` (via CSS kelas).
- Produces:
  - `icons.rs`: `pub fn Icon(name: &'static str, size: u32) -> Element` (inline SVG 24×24, `currentColor`; nama: warning, refresh, check, calendar, chat, shield, search, close, back, plus, phone, user, sun, moon).
  - `button.rs`: `pub fn Button(variant: &'static str, disabled: bool, full_width: bool, on_click: EventHandler<MouseEvent>, children: Element) -> Element` (variant: primary/ghost/danger; tinggi min 48dp).
  - `badge.rs`: `pub fn Badge(status: &'static str, children: Element) -> Element`.
  - `avatar.rs`: `pub fn Avatar(name: String, size: u32) -> Element`.
  - `bottom_sheet.rs`: `pub fn BottomSheet(open: bool, title: String, on_close: EventHandler<MouseEvent>, children: Element, footer: Element) -> Element` (slide+fade, backdrop, footer di luar scroll agar Simpan terlihat saat keyboard).
  - `student_row.rs`: `pub fn StudentRow(student: Student, on_select: EventHandler<String>) -> Element` (tinggi ≥ 48dp).
  - `app_bar.rs`: `pub fn AppBar(title: String, on_back: Option<EventHandler<MouseEvent>>, children: Element) -> Element`.

- [ ] **Step 1–4:** implementasikan tiap komponen + gaya dasarnya di `main.css`.

- [ ] **Step 5: `cargo check` + render uji di satu layar; commit.**

```bash
git add -A && git commit -m "feat: mobile base components"
```

---

### Task 6: Role picker & perpindahan peran

**Files:**
- Create: `src/screens/mod.rs`, `src/screens/role_picker.rs`
- Modify: `src/components/app_bar.rs` (menu profil), `src/components/bottom_nav.rs`

**Interfaces:**
- Consumes: `state::{AppState, use_app_state, Role, Screen, switch_role}`.
- Produces:
  - `role_picker.rs`: `pub fn RolePicker() -> Element` (3 kartu besar; tap → `switch_role(r)`).
  - `bottom_nav.rs`: `pub fn BottomNav() -> Element` (item sesuai peran; aktif mengikuti `screen()`).
  - Profil di app bar: ganti tema (Terang/Gelap) + **Ganti peran → `switch_role(r)`**.

- [ ] **Step 1: `RolePicker` + `menu_for(role) -> Vec<(Screen, &'static str)>`**.

- [ ] **Step 2: `BottomNav`** (tap → `navigate(screen)`; `aria-current` pada item aktif).

- [ ] **Step 3: menu profil (ganti tema + ganti peran)** — Review Focus #2 (reset back-stack & selected).

- [ ] **Step 4: `cargo run` (desktop) + `dx serve --android`; cek ganti peran & tema; commit.**

```bash
git add -A && git commit -m "feat: role picker and role switching"
```

---

### Task 7: Guru — Hari Ini, Siswa, Detail Siswa, Catat kejadian (bottom sheet)

**Files:**
- Create: `src/screens/hari_ini.rs`, `src/screens/siswa.rs`, `src/screens/siswa_detail.rs`, `src/components/attention.rs`, `src/components/kejadian_sheet.rs`

**Interfaces:**
- Consumes: `model`, `state` (peran, data, `selected_student`, `sheet_open`).
- Produces:
  - `attention.rs`: `pub fn AttentionList() -> Element` — item dikelompokkan per alasan (sering tidak hadir / pelanggaran baru / janji konseling / tindak lanjut belum selesai), tiap item `Badge` + ikon + nama; jika alasan "konseling" dan bukan BK → "Ada catatan konseling (rahasia)".
  - `kejadian_sheet.rs`: `pub fn KejadianSheet() -> Element` — `BottomSheet` berisi siswa (cari nama), jenis, catatan, perlu tindak lanjut; footer tombol Simpan (tetap terlihat saat keyboard); submit → tutup sheet (+ tambah ke `data` untuk demo).
  - `siswa.rs`: `pub fn SiswaList() -> Element` (kartu/baris; tap → `navigate(SiswaDetail)` + set `selected_student`).
  - `siswa_detail.rs`: `pub fn SiswaDetail() -> Element` — layar penuh: riwayat utuh (kejadian, absensi, tindak lanjut, kontak) + tombol "Catat kejadian" (buka sheet dgn siswa terpilih); konseling tergantung `can_read_konseling`.

- [ ] **Step 1: `AttentionList`** (Review Focus #1 dimulai).

- [ ] **Step 2: `HariIni`** (render `AttentionList`).

- [ ] **Step 3: `SiswaList` → detail**.

- [ ] **Step 4: `SiswaDetail`** (riwayat utuh + gating konseling).

- [ ] **Step 5: `KejadianSheet` + FAB + tombol dari detail.**

- [ ] **Step 6: `cargo check` + run; commit.**

```bash
git add -A && git commit -m "feat: guru screens and incident bottom sheet"
```

---

### Task 8: Wali — Kelas Saya & Hubungi orang tua

**Files:**
- Create: `src/screens/kelas_saya.rs`, `src/components/wa_sheet.rs`
- Modify: `src/screens/siswa_detail.rs`

**Interfaces:**
- Consumes: `model::KontakOrangTua`, `state`.
- Produces:
  - `kelas_saya.rs`: `pub fn KelasSaya() -> Element` — ringkasan kelas (statistik absensi/pelanggaran `tabular-nums`, kartu ringkas, daftar siswa) untuk kelas wali.
  - `wa_sheet.rs`: `pub fn WaSheet(open: bool, siswa: Student, kontak: KontakOrangTua, on_close: EventHandler<MouseEvent>) -> Element` — kontak dummy + tombol "Buka WhatsApp" (hanya pratinjau pesan inline).
  - `siswa_detail.rs`: tombol "Hubungi orang tua" (khusus Wali) → buka `WaSheet`.

- [ ] **Step 1: `KelasSaya`**. **Step 2: `WaSheet`**. **Step 3: tautkan tombol** (Wali).

- [ ] **Step 4: `cargo check` + run; commit.**

```bash
git add -A && git commit -m "feat: homeroom class summary and parent contact"
```

---

### Task 9: BK — Kasus, Detail Kasus (sesi + janji), konseling lengkap

**Files:**
- Create: `src/screens/kasus.rs`, `src/screens/kasus_detail.rs`
- Modify: `src/screens/siswa_detail.rs`

**Interfaces:**
- Consumes: `model::{Kasus, Konseling, TindakLanjut}`, `state::{use_app_state, can_read_konseling}`.
- Produces:
  - `kasus.rs`: `pub fn KasusList() -> Element` (menggunakan `selected_kasus`).
  - `kasus_detail.rs`: `pub fn KasusDetail() -> Element` — detail kasus + daftar sesi + "Buat janji konseling" (bottom sheet kecil) + tindak lanjut dapat ditandai selesai (checkbox → `data.tindak_lanjut[..].selesai = true`).
  - `siswa_detail.rs`: isi konseling lengkap **hanya** jika `can_read_konseling`.

- [ ] **Step 1: `KasusList`**. **Step 2: `KasusDetail`**. **Step 3: konseling lengkap BK** (Review Focus #1).

- [ ] **Step 4: `cargo check` + run; commit.**

```bash
git add -A && git commit -m "feat: counseling cases and confidential notes"
```

---

### Task 10: Pencarian dengan gating konseling

**Files:**
- Create: `src/components/search.rs`

**Interfaces:**
- Consumes: `state::{use_app_state, can_read_konseling}`, `model`.
- Produces:
  - `pub fn SearchBox() -> Element` — input nama; hasil di panel; item hasil = ringkasan siswa; entri konseling → placeholder "Ada catatan konseling (rahasia)" untuk non-BK (Review Focus #1); tap hasil → `selected_student` + `navigate(SiswaDetail)`.

- [ ] **Step 1: `SearchBox`** (filter case-insensitive + gating). **Step 2: tautkan di app bar** (navigasi keyboard; tap hasil).

- [ ] **Step 3: `cargo check` + run; commit.**

```bash
git add -A && git commit -m "feat: search with confidentiality gating"
```

---

### Task 11: Back button Android (JNI bridge) & double-back-to-exit

**Files:**
- Create: `android/MainActivity.kt`, `src/android/mod.rs`, `src/android/bridge.rs`, `src/android/back_handler.rs`
- Modify: `src/main.rs` (`#[cfg(target_os = "android")] mod android;`), `Dioxus.toml` (`android_main_activity`), `Cargo.toml` (dep `jni` target android)

**Interfaces:**
- Consumes: `state::go_back`, `AppState`.
- Produces:
  - `MainActivity.kt`: `OnBackPressedCallback` → panggil `onBack()` (JNI).
  - `bridge.rs`: `Java_dev_dioxus_main_MainActivity_onBack` (JNI) → `mpsc` channel.
  - `back_handler.rs`: komponen `GlobalBackHandler` yang menerima sinyal → panggil logika: **sheet terbuka → tutup sheet; selain itu `go_back()` (pop back-stack); jika stack kosong → "tekan sekali lagi untuk keluar"** (double-back).
  - Tampilkan `GlobalBackHandler` di root `App` (tidak render UI).

- [ ] **Step 1: `MainActivity.kt` + `Dioxus.toml` `android_main_activity`.**

- [ ] **Step 2: `bridge.rs` + `back_handler.rs`** (channel + komponen; adaptasi dari pendekatan komunitas, tanpa router — panggil `go_back()` kita).

- [ ] **Step 3: `#[cfg(target_os="android")] mod android;` + dep `jni`.**

- [ ] **Step 4: uji di emulator** (back button: sheet tertutup → pop → double-back exit); commit.

```bash
git add -A && git commit -m "feat: android back button handling"
```

---

### Task 12: Motion & reduced-motion

**Files:**
- Modify: `assets/main.css` (transisi), beberapa komponen.

**Interfaces:**
- Consumes: token CSS; tidak ada API baru.

- [ ] **Step 1: Transisi state** — bottom sheet slide+fade 150–200ms, item aktif bottom nav 120ms, ganti peran fade, focus ring 120ms (`--ease`).

- [ ] **Step 2: reduced-motion** (uji semua animasi mati).

- [ ] **Step 3: `cargo check` + run; commit.**

```bash
git add -A && git commit -m "feat: state transitions and reduced-motion support"
```

---

### Task 13: Verifikasi akhir & laporan

**Files:** perbaikan dari temuan saja.

- [ ] **Step 1: Kontras** (skrip; kedua tema; ≥ 4.5:1).
- [ ] **Step 2: Keyboard & focus** (seluruh alur pakai keyboard; tidak ada tab-trap di sheet).
- [ ] **Step 3: Tap target & safe area** (semua kontrol ≥ 48dp; bottom nav tidak menutup konten; status/gesture bar).
- [ ] **Step 4: Resize/rotasi & overflow** (ukuran HP kecil & landscape).
- [ ] **Step 5: reduced-motion** (OS on → transisi mati).
- [ ] **Step 6: Gating konseling** (Wali/Guru placeholder vs BK isi) di detail, pencarian, perlu-perhatian, detail kasus.
- [ ] **Step 7: Back button** (sheet → pop → double-back exit).
- [ ] **Step 8: `cargo check` + `dx serve --android` final; tulis laporan; commit.**

```bash
git add -A && git commit -m "test: final verification and fixes"
```

---

## Self-Review Notes

- **Spec coverage:** Goals→7/8/9; peran→6; layar→7/8/9; konseling rahasia→7/9/10; hubungi ortu→8; absensi read-only→7; tema/token→2/4; motion→12; back button→11; aksesibilitas mobile→13.
- **Type consistency:** `AppState`, `Role`, `Theme`, `Screen`, `can_read_konseling`, `navigate`, `go_back`, `switch_role` didefinisikan sekali di `state.rs`.
- **Review Focus:** #1→7/9/10; #2→6; #3→11; #4→2/13; #5→5/13.
- **Proportion:** plan ini argumen dari DESIGN.md; berisi keputusan yang tak bisa ditebak implementor (nama file, enum, signature), bukan transkrip kode.