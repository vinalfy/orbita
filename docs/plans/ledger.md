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