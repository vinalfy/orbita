# STARLORD Frontend Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bangun UI desktop STARLORD (Rust + Dioxus 0.7) untuk staf sekolah — tiga peran (guru/wali/BK), dashboard "perlu perhatian hari ini", catatan siswa terpusat, dan catatan konseling yang tersembunyi bagi non-BK — seluruhnya dengan data dummy.

**Architecture:** Satu binary Dioxus desktop. `main.rs` memanggil `dioxus::launch(App)`; `App` menyediakan konteks state (peran, tema, data dummy) via `use_context_provider` dan merender shell (sidebar + topbar + area layar). Navigasi memakai enum `Screen` + `Signal`, bukan router. Styling dari satu `assets/main.css` berisi design tokens (CSS variables) untuk tema terang/gelap.

**Tech Stack:** Rust (edition 2021), Dioxus 0.7 (`dioxus` crate feature `desktop`), CSS biasa + CSS variables, Segoe UI.

**Spec:** [`DESIGN.md`](../DESIGN.md)

## Global Constraints

- Dioxus **0.7**; entry `dioxus::launch(App)`; komponen `#[component] fn F() -> Element`.
- Navigasi **tanpa** `dioxus-router` — gunakan enum `Screen` + `Signal`.
- CSS global via `static MAIN_CSS: Asset = asset!("/assets/main.css")` + `document::Stylesheet { href: MAIN_CSS }`.
- Semua file hanya di dalam `Documents/STARLORD`.
- Data dummy; **tidak ada** nama/data siswa asli.
- Catatan konseling: **hanya BK** yang membaca isi/topik/cuplikan; non-BK hanya lihat "Ada catatan konseling (rahasia)" — di detail siswa, pencarian, dan daftar perlu-perhatian.
- Ganti peran → kembali ke layar Hari Ini peran itu.
- Kontras teks **≥ 4.5:1** di kedua tema; status selalu punya ikon + teks.
- Teks aksen: terang `#4451C9`/teks putih, gelap `#7B8CFF`/teks `#1A1D29`.
- Hormati `prefers-reduced-motion: reduce`.

## Review Focus

1. **Kebocoran catatan konseling ke non-BK** — semua jalur (detail siswa, pencarian, daftar perlu-perhatian, detail kasus) hanya menampilkan placeholder, bukan isi/topik/cuplikan.
2. **Ganti peran meninggalkan tampilan lama** — harus kembali ke Hari Ini peran baru; detail siswa/kasus yang dibuka sebelum ganti peran tidak boleh "menempel".
3. **Kontras kedua tema** — teks-muted dan status di tema gelap dan terang harus ≥ 4.5:1; teks di atas aksen sesuai aturan (putih di terang, gelap di gelap).
4. **Keyboard & focus** — semua kontrol interaktif (sidebar, tombol, modal, pencarian, tombol "Buka WhatsApp") bisa diakses dan focus-nya terlihat.
5. **Resize window kecil** — sidebar/topbar/konten tidak overflow/terpotong.

---

### Task 1: Scaffold & shell minimal

**Files:**
- Create: `Cargo.toml`, `Dioxus.toml`, `.gitignore`, `src/main.rs`, `assets/main.css`
- Create (init): repo git di `Documents/STARLORD`

**Interfaces:**
- Produces: `fn main()` yang memanggil `dioxus::launch(App)`; `App` menampilkan teks placeholder; aset CSS terpasang dan termuat.

- [ ] **Step 1: Init git + tulis file scaffold**

`cargo init` (atau tulis manual) dengan `Cargo.toml`:

```toml
[package]
name = "starlord"
version = "0.1.0"
edition = "2021"

[dependencies]
dioxus = { version = "0.7", features = ["desktop"] }

[features]
default = ["desktop"]
desktop = ["dioxus/desktop"]
```

`.gitignore` berisi `/target`. `Dioxus.toml` minimal (default).

`src/main.rs`:

```rust
use dioxus::prelude::*;

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    rsx! { "STARLORD" }
}
```

- [ ] **Step 2: Pasang CSS yang sudah termuat**

Tambahkan di `main.rs`:

```rust
static MAIN_CSS: Asset = asset!("/assets/main.css");
```

dan render `document::Stylesheet { href: MAIN_CSS }` di root. `assets/main.css` berisi reset minimal (box-sizing, margin 0, `font-family: "Segoe UI", system-ui, sans-serif`) sehingga terlihat termuat.

- [ ] **Step 3: Verifikasi build**

Run: `cargo check`
Expected: exit 0, tidak ada error.

- [ ] **Step 4: Jalankan & cek jendela**

Run: `cargo run`
Expected: jendela desktop terbuka menampilkan "STARLORD".

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "chore: scaffold Dioxus desktop app"
```

---

### Task 2: Design tokens (CSS)

**Files:**
- Create: `assets/main.css` (token + reset + typography + focus + reduced-motion baseline)

**Interfaces:**
- Produces: CSS variables `.app` (light) dan `.app[data-theme="dark"]` sesuai DESIGN.md; utilitas `.num` (tabular-nums); gaya focus-visible global; blok `@media (prefers-reduced-motion: reduce)`.

- [ ] **Step 1: Tulis token & reset di `assets/main.css`**

Definisikan semua token dari DESIGN.md (bg, surface, surface-2, border, text, text-muted, accent, accent-hover, accent-contrast, danger/warning/success/info/neutral, focus-ring, radius, radius-lg) untuk `.app` dan `.app[data-theme="dark"]`. Reset box-sizing, margin, tinggi penuh.

- [ ] **Step 2: Typography & focus baseline**

Font Segoe UI, skala ukuran, line-height, `.num { font-variant-numeric: tabular-nums }`, dan `:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px }`.

- [ ] **Step 3: Reduced-motion baseline**

`@media (prefers-reduced-motion: reduce) { * { animation: none !important; transition: none !important; } }`.

- [ ] **Step 4: Verifikasi kontras token (skrip)**

Hitung rasio kontras WCAG untuk pasangan berikut dan pastikan ≥ 4.5:1: `--text`/`--bg`, `--text-muted`/`--surface`, `--text-muted`/`--bg`, `--accent-contrast`/`--accent` (kedua tema), dan setiap status text/tint (kedua tema). Catat hasilnya.

- [ ] **Step 5: `cargo run` + cek termuat**

Run: `cargo run`
Expected: aplikasi tampil memakai token (background/border sesuai tema terang).

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "feat: design tokens and base styles"
```

---

### Task 3: Domain model & dummy data

**Files:**
- Create: `src/model.rs`

**Interfaces:**
- Produces: struct `Student`, `Kejadian`, `TindakLanjut`, `Konseling`, `Kasus`, `Absensi`, `KontakOrangTua`, dan `AppData` (semua `#[derive(Clone, PartialEq)]`, id `String`); `impl AppData::dummy() -> AppData` berisi 2–3 kelas, ~20+ siswa dummy (nama fiktif), kejadian, tindak lanjut, konseling, kasus, absensi, kontak yang saling konsisten dengan `student_id`/`siswa`.

- [ ] **Step 1: Tulis `src/model.rs`**

Buat struct domain persis mengikuti DESIGN.md "Data model (dummy)". Semua id `String`, waktu/tanggal string biasa.

- [ ] **Step 2: Tulis `AppData::dummy()`**

Data konsisten: setiap `student_id` yang dirujuk ada di `students`; beberapa siswa punya kejadian/perlu-tindak-lanjut/konseling/kasus/absensi buruk sehingga dashboard "perlu perhatian" punya isi.

- [ ] **Step 3: `cargo check`**

Run: `cargo check`
Expected: exit 0.

- [ ] **Step 4: Commit**

```bash
git add -A && git commit -m "feat: domain model and dummy data"
```

---

### Task 4: App state, context & shell layout

**Files:**
- Create: `src/state.rs`, `src/app.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `model::AppData`.
- Produces:
  - `pub enum Role { GuruMapel, WaliKelas, Bk }` (Copy, PartialEq, Eq), `pub enum Theme { Light, Dark }`, `pub enum Screen { RolePicker, HariIni, Siswa, SiswaDetail, KelasSaya, Kasus, KasusDetail }`.
  - `pub struct AppState { role: Signal<Option<Role>>, theme: Signal<Theme>, screen: Signal<Screen>, selected_student: Signal<Option<String>>, selected_kasus: Signal<Option<String>>, data: Signal<AppData> }`.
  - `pub fn use_app_state() -> AppState` (akses `use_context`), `pub fn can_read_konseling(role: Option<Role>) -> bool` (true hanya `Bk`), dan provider `AppShell` yang memanggil `use_context_provider`.
  - `App` merender `.app` root `div` dengan `data-theme` sesuai state, `AppShell` provider, lalu `RolePicker` atau shell (sidebar + topbar + layar sesuai `screen()`).

- [ ] **Step 1: Tulis `src/state.rs`**

Implementasikan enum, `AppState`, `use_app_state`, `can_read_konseling`. `AppShell` membuat signal (role `None` awal, theme `Light`, screen `RolePicker`, data `AppData::dummy()`), lalu `use_context_provider(AppState { .. })` membungkus `children`.

- [ ] **Step 2: Tulis `src/app.rs` (layout shell)**

Root `div` kelas `app` + atribut `data-theme` (`"dark"`/`"light"`). Jika `role()` `None` → render `RolePicker`; selain itu render `Sidebar` + konten: `Topbar` + area layar di dalam `.app-body`. Root `App` di `main.rs` menjadi thin: `document::Stylesheet` + `AppShell { App }` (atau `App` langsung).

- [ ] **Step 3: Stub layar agar bisa compile**

`Sidebar`/`Topbar`/`RolePicker`/layar cukup `rsx! { "..." }` placeholder dulu. `Area` memilih layar via `match state.screen()`.

- [ ] **Step 4: `cargo check`**

Run: `cargo check`
Expected: exit 0.

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "feat: app state, context and shell layout"
```

---

### Task 5: Base components

**Files:**
- Create: `src/components/mod.rs`, `src/components/icons.rs`, `src/components/button.rs`, `src/components/badge.rs`, `src/components/avatar.rs`, `src/components/modal.rs`, `src/components/student_row.rs`

**Interfaces:**
- Consumes: `model` (Student), `state` (theme/token hanya via CSS kelas).
- Produces:
  - `icons.rs`: `pub fn Icon(name: &'static str) -> Element` (inline SVG kecil; nama: `warning`, `refresh`, `check`, `calendar`, `chat`, `shield`, `search`, `close`, `arrow`, `phone`; ukuran lewat prop `size`).
  - `button.rs`: `pub fn Button(variant: &'static str, disabled: bool, on_click: EventHandler<MouseEvent>, children: Element) -> Element` (variant: `primary`, `ghost`, `danger`).
  - `badge.rs`: `pub fn Badge(status: &'static str, children: Element) -> Element` (status → warna status + ikon default dari jenisnya).
  - `avatar.rs`: `pub fn Avatar(name: String) -> Element` (inisial, warna deterministik dari hash nama).
  - `modal.rs`: `pub fn Modal(open: bool, title: String, on_close: EventHandler<MouseEvent>, children: Element) -> Element` + backdrop.
  - `student_row.rs`: `pub fn StudentRow(student: Student, on_select: EventHandler<String>) -> Element` (klik → `on_select(student.id)`).

- [ ] **Step 1: `icons.rs`** (inline SVG `viewBox 0 0 24 24`, `fill=currentColor`).

- [ ] **Step 2: `button.rs`, `badge.rs`, `avatar.rs`** sesuai wrapper di atas.

- [ ] **Step 3: `modal.rs`** dengan backdrop (klik backdrop = close, Esc = close, fokus ke konten, `role="dialog"`).

- [ ] **Step 4: `student_row.rs` + gaya dasar di `main.css`**.

- [ ] **Step 5: `cargo check` + render uji di satu layar** (tempel beberapa komponen di `HariIni` sementara).

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "feat: base UI components"
```

---

### Task 6: Role picker & perpindahan peran

**Files:**
- Create: `src/screens/mod.rs`, `src/screens/role_picker.rs`
- Modify: `src/components/sidebar.rs`, `src/components/topbar.rs`

**Interfaces:**
- Consumes: `state::{AppState, use_app_state, Role, Screen}`.
- Produces:
  - `role_picker.rs`: `pub fn RolePicker() -> Element` (3 kartu peran; klik → `role.set(Some(r)); screen.set(Screen::HariIni)`).
  - `sidebar.rs`: `pub fn Sidebar() -> Element` — item menu sesuai peran (Guru: Hari Ini, Siswa; Wali: + Kelas Saya; BK: Hari Ini, Kasus, Siswa); item aktif mengikuti `screen()`.
  - `topbar.rs`: `pub fn Topbar() -> Element` — tombol "Catat kejadian" (placeholder), tombol pencarian, menu profil berisi ganti tema (Terang/Gelap) dan **Ganti peran → `role.set(Some(r)); screen.set(Screen::HariIni)`**.

- [ ] **Step 1: `RolePicker` + peta menu per peran** (fungsi `menu_for(role) -> Vec<(Screen, &'static str)>`).

- [ ] **Step 2: Interaksi Sidebar** (klik → `screen.set(s)`; state aktif divalidasi).

- [ ] **Step 3: Topbar + menu profil** (toggle tema = `theme.toggle()` di `AppState`; ganti peran mengembalikan ke Hari Ini).

**Review Focus #2:** pada Step ini pastikan ganti peran selalu `screen.set(HariIni)` dan `selected_student`/`selected_kasus` di-reset ke `None`.

- [ ] **Step 4: `cargo run`, cek perpindahan peran & tema.**

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "feat: role picker and role switching"
```

---

### Task 7: Guru — Hari Ini, Siswa, Detail Siswa, Catat kejadian

**Files:**
- Create: `src/screens/hari_ini.rs`, `src/screens/siswa.rs`, `src/screens/siswa_detail.rs`, `src/components/attention.rs`, `src/components/kejadian_form.rs`

**Interfaces:**
- Consumes: `model`, `state` (peran, data, `selected_student`).
- Produces:
  - `attention.rs`: `pub fn AttentionList() -> Element` — item dikelompokkan per alasan (sering tidak hadir / pelanggaran baru / janji konseling / tindak lanjut belum selesai), tiap item `Badge` + ikon + nama siswa; jika alasan "konseling" dan bukan BK → label "Ada catatan konseling (rahasia)".
  - `kejadian_form.rs`: `pub fn KejadianForm(open: bool, prefill_student: Option<String>, on_close: EventHandler<MouseEvent>) -> Element` — kolom siswa (cari nama), jenis, catatan singkat, checkbox perlu tindak lanjut; waktu & pencatat otomatis (isi tetap); submit menutup modal (dummy — belum menulis ke data sesungguhnya, boleh menambahkan ke `data` di memori untuk demo).
  - `siswa.rs`: `pub fn SiswaList(on_select_student: EventHandler<String>) -> Element` (menampilkan `StudentRow` untuk siswa sesuai peran).
  - `siswa_detail.rs`: `pub fn SiswaDetail() -> Element` — riwayat utuh (kejadian, absensi, tindak lanjut, kontak) + tombol "Catat kejadian" (buka modal dengan siswa terpilih); bagian konseling tergantung `can_read_konseling`.

- [ ] **Step 1: `AttentionList`** (Review Focus #1 — gating konseling dimulai di sini).

- [ ] **Step 2: `HariIni`** (render `AttentionList`; header "Perlu perhatian hari ini").

- [ ] **Step 3: `SiswaList` + `Sidebar` navigasi ke `Siswa`/`SiswaDetail`.**

- [ ] **Step 4: `SiswaDetail`** (riwayat utuh + gating konseling).

- [ ] **Step 5: `KejadianForm` + tombol topbar & tombol dari detail.**

- [ ] **Step 6: `cargo run` + `cargo check`; commit.**

```bash
git add -A && git commit -m "feat: guru screens and incident form"
```

---

### Task 8: Wali — Kelas Saya & Hubungi orang tua

**Files:**
- Create: `src/screens/kelas_saya.rs`, `src/components/wa_preview.rs`
- Modify: `src/screens/siswa_detail.rs`

**Interfaces:**
- Consumes: `model::KontakOrangTua`, `state`.
- Produces:
  - `kelas_saya.rs`: `pub fn KelasSaya() -> Element` — ringkasan kelas (statistik absensi/pelanggaran `tabular-nums`, daftar siswa) untuk kelas wali.
  - `wa_preview.rs`: `pub fn WaPreview(open: bool, siswa: Student, kontak: KontakOrangTua, on_close: EventHandler<MouseEvent>) -> Element` — kontak dummy + tombol "Buka WhatsApp" yang hanya menampilkan pratinjau pesan (inline), tidak membuka apa pun.
  - `siswa_detail.rs`: tombol "Hubungi orang tua" (khusus Wali) → buka `WaPreview`.

- [ ] **Step 1: `KelasSaya`** (ringkasan + daftar siswa; angka `tabular-nums`).

- [ ] **Step 2: `WaPreview`** (pratinjau pesan, tanpa aksi riil; tutup tombol/Esc/backdrop).

- [ ] **Step 3: tautkan tombol "Hubungi orang tua" di `SiswaDetail`** (hanya peran Wali).

- [ ] **Step 4: `cargo run` + `cargo check`; commit.**

```bash
git add -A && git commit -m "feat: homeroom class summary and parent contact"
```

---

### Task 9: BK — Kasus, Detail Kasus (sesi + janji), konseling lengkap

**Files:**
- Create: `src/screens/kasus.rs`, `src/screens/kasus_detail.rs`

**Interfaces:**
- Consumes: `model::{Kasus, Konseling, TindakLanjut}`, `state::{use_app_state, can_read_konseling}`.
- Produces:
  - `kasus.rs`: `pub fn KasusList(on_select: EventHandler<String>) -> Element`.
  - `kasus_detail.rs`: `pub fn KasusDetail() -> Element` — detail kasus + daftar sesi konseling + tombol "Buat janji konseling" (modal kecil) + tindak lanjut yang bisa ditandai selesai (checkbox → `data.tindak_lanjut[..].selesai = true`).
  - `siswa_detail.rs`: tampilkan isi konseling lengkap **hanya** jika `can_read_konseling`; jika tidak, placeholder.

- [ ] **Step 1: `KasusList`** (menggunakan `selected_kasus`).

- [ ] **Step 2: `KasusDetail`** (sesi + janji + tindak lanjut selesai).

- [ ] **Step 3: `SiswaDetail` konseling lengkap untuk BK** (Review Focus #1).

- [ ] **Step 4: `cargo run` + `cargo check`; commit.**

```bash
git add -A && git commit -m "feat: counseling cases and confidential notes"
```

---

### Task 10: Pencarian dengan gating konseling

**Files:**
- Create: `src/components/search.rs` (atau perluas `topbar.rs`)

**Interfaces:**
- Consumes: `state::{use_app_state, can_read_konseling}`, `model`.
- Produces:
  - `pub fn SearchBox() -> Element` — input pencarian (nama siswa); hasil di panel dropdown; item hasil menampilkan ringkasan siswa; entri yang menyinggung konseling menampilkan placeholder "Ada catatan konseling (rahasia)" untuk non-BK (Review Focus #1). Klik hasil → `selected_student` + `screen.set(SiswaDetail)`.

- [ ] **Step 1: `SearchBox`** dengan filter nama (case-insensitive) dan gating konseling.

- [ ] **Step 2: Tautkan di topbar; navigasi keyboard (Arrow/Enter, Esc menutup).**

- [ ] **Step 3: `cargo run` + `cargo check`; commit.**

```bash
git add -A && git commit -m "feat: global search with confidentiality gating"
```

---

### Task 11: Motion & reduced-motion

**Files:**
- Modify: `assets/main.css` (transisi), beberapa komponen (kelas transisi).

**Interfaces:**
- Consumes: token CSS; tidak ada API baru.

- [ ] **Step 1: Transisi state** — modal fade+slide 140ms, sidebar item aktif latar/hover 120ms, ganti peran fade ringan, focus ring 120ms. Semua pakai var `--ease`, durasi pendek.

- [ ] **Step 2: reduced-motion** — pastikan semua animasi mati saat `prefers-reduced-motion: reduce` (sudah ada baseline global; uji).

- [ ] **Step 3: `cargo run` + uji animasi & reduced-motion; commit.**

```bash
git add -A && git commit -m "feat: state transitions and reduced-motion support"
```

---

### Task 12: Verifikasi akhir & laporan

**Files:**
- Tidak ada kode baru kecuali perbaikan dari temuan.

- [ ] **Step 1: Kontras** — jalankan skrip kontras; daftarkan semua pasangan dan rasionya (kedua tema); pastikan ≥ 4.5:1; perbaiki token yang gagal.

- [ ] **Step 2: Navigasi keyboard & focus** — telusuri seluruh alur pakai keyboard saja; pastikan focus visible dan tidak ada tab-trap di modal.

- [ ] **Step 3: Resize** — kecilkan window; pastikan tidak overflow/terpotong.

- [ ] **Step 4: reduced-motion** — aktifkan OS reduced-motion; pastikan transisi mati.

- [ ] **Step 5: Gating konseling** — buka sebagai Wali/Guru (placeholder) vs BK (isi) di detail siswa, pencarian, perlu-perhatian, dan detail kasus.

- [ ] **Step 6: `cargo check` + `cargo run` final; tulis laporan hasil cek; commit.**

```bash
git add -A && git commit -m "test: final verification and fixes"
```

---

## Self-Review Notes

- **Spec coverage:** tiap section DESIGN.md dipetakan ke task: Goals→7/8/9; peran→6; layar→7/8/9; konseling rahasia→7/9/10; hubungi ortu→8; absensi read-only→7; tema/token→2/4; motion→11; aksesibilitas→12.
- **Type consistency:** `AppState`, `Role`, `Theme`, `Screen`, `can_read_konseling` didefinisikan sekali di `state.rs` dan dikonsumsi di semua task (pakai `use_app_state`).
- **Review Focus:** kelima item dipatok ke task 6 (#2), 7/9/10 (#1), 2/12 (#3), 5/12 (#4), 12 (#5).
- **Proportion:** plan ini argumen dari DESIGN.md; task berisi keputusan yang tidak bisa ditebak implementor (nama file, enum, signature), bukan transkrip kode.