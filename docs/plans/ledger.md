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