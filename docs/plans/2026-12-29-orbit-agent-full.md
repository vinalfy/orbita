# Orbita: Hardening Key + Orbit Agent (Approval Gate) + Hosting Online

> **Untuk pekerja:** rencana ini menggantikan rencana sebelumnya untuk pekerjaan
> agentic dan hosting. Lacak dengan checkbox. Spec lengkap ada di
> [`docs/prompts/2026-12-29-orbit-agent-prompt.md`](../prompts/2026-12-29-orbit-agent-prompt.md).
> Ruling dan catatan eksekusi ada di [`ledger.md`](ledger.md).
**Goal:** Menjadikan Orbit agen AI yang bisa memecah perintah guru menjadi
langkah kerja, memanggil tool internal (baca/tulis), berhenti di approval gate
manusia sebelum aksi tulis, mencatat audit, serta siap di-hosting online tanpa
membocorkan `VIKEY_API_KEY`.
**Architecture:** Server Axum + SQLite (`starlord-server`) tetap satu-satunya
pemegang key Vikey. `ai.rs` bicara ke Vikey dengan format OpenAI-compatible
(`tools`/`tool_calls`) dan alias siswa `S1..Sn`. `agent_ai.rs` merencanakan dan
mengeksekusi langkah; `service.rs` menjadi logika bisnis bersama handler dan tool.
Tabel `agent_run`, `agent_langkah`, `agent_persetujuan` menyimpan state agen.
Klien Dioxus menampilkan input perintah dan kartu Rencana Aksi dengan tombol
Setujui/Edit/Tolak. Hosting memakai HTTPS reverse proxy, volume SQLite, dan env
rahasia di dashboard hosting.

## Global Constraints
- `VIKEY_API_KEY` hanya dari `std::env::var` di server; tidak pernah ada di
  `src/`, `assets/`, `Dioxus.toml`, Dockerfile, compose, workflow, database, log,
  panic, atau response error. Tanpa env AI → 503; Vikey gagal → 502 generik.
- Data fiktif; akun seed `siti/111111`, `budi/222222`, `sari/333333`.
- Teks UI Bahasa Indonesia tanpa em dash; desain monokrom wireframe `DESIGN.md`.
- Tidak menambah dependency frontend baru kecuali fitur reqwest `rustls-tls`.
- Commit per tahap A, B, E, D, C; update checkbox dan ledger tiap tahap.
- Setelah tiap tahap: `cargo check --manifest-path server\Cargo.toml`,
  `cargo test --manifest-path server\Cargo.toml`, `cargo check` (root).
- Tidak menyisakan proses latar di akhir.

## Review Focus
1. Kebocoran key di response/log/body request mock dan tidak adanya key di klien.
2. Approval gate: DB tidak berubah sebelum disetujui, tolak tanpa eksekusi, 409
   untuk keputusan ulang, transaksi rollback saat gagal.
3. Otorisasi peran tiap tool dan cakupan siswa; data di luar cakupan → 403/404.
4. Privasi: nama siswa tidak masuk prompt Vikey (hanya alias), konseling tidak
   pernah masuk prompt atau tool baca.
5. Rate limit 429 + Retry-After, batas perintah 1000 karakter, maks 8 langkah.
6. Klien: 503/loading/error/sukses, target sentuh ≥44px, tanpa overflow 360px.

## Tahap A - Keamanan key & repo
**Files:** `.gitignore`, `server/.env.example`, `server/src/limit.rs`,
`server/src/lib.rs`, `server/src/main.rs`, `server/src/handlers_*.rs`,
`server/tests/access.rs`/`ai_agent.rs`, `docs/plans/*`.
- [x] A1: `.gitignore` ditambah `.env`, `.env.*`, pengecualian `.env.example`,
      `*.key`, `*.pem`, `*.p12`, `server/*.db`, `server/*.db-*`.
- [x] A2: `server/.env.example` hanya placeholder.
- [x] A3: Audit file/env di tracked dan riwayat git; tidak ada key di klien.
- [x] A4: `limit.rs` limiter in-memory per akun + IP; `/api/orbit/tanya`
      20/menit/akun, 60/menit/IP; `/api/orbit/agent*` 10/menit/akun, 30/menit/IP;
      429 + Retry-After; `main.rs` pakai `into_make_service_with_connect_info`.
- [x] Test rate limit, batas panjang perintah, audit bersih.
- [x] Commit tahap A (`feat(server): ...` / `chore:`).

## Tahap B - Backend agentic
**Files:** `server/src/db.rs`, `ai.rs`, `service.rs` (baru), `agent_ai.rs` (baru),
`agent.rs` (dibiarkan), `handlers_orbit.rs`, `handlers_agent.rs` (baru),
`lib.rs`, `model.rs`, `store.rs`, `docs/backend-api.md`, `server/README.md`.
- [x] B1: `SCHEMA_VERSION = 2`; tabel `agent_run`, `agent_langkah`,
      `agent_persetujuan` + index; reset otomatis tetap.
- [x] B2: `ai.rs` tool calling OpenAI-compatible, alias `S1..Sn`, fallback JSON
      terstruktur, maks 6 iterasi, max_tokens 800, temperature rendah, timeout 30 dtk.
- [x] B3: `service.rs` logika bersama: Actor, tool baca/tulis, otorisasi cakupan,
      audit; `buat_permintaan_koreksi` nonaktif 400.
- [x] B4: `agent_ai.rs` planner/registry/executor/approval gate + endpoint
      `POST/GET /api/orbit/agent*` dan setujui/edit/tolak; 409 keputusan ulang.
- [x] Endpoint lama tidak berubah; `/api/orbit/tanya` tetap read-only.
- [x] Docs backend & README diperbarui; commit tahap B.

## Tahap E - Test & CI
**Files:** `server/tests/orbit_agent_ai.rs` (baru), `server/tests/common/mod.rs`,
`server/tests/ai_agent.rs`, `.github/workflows/ci.yml` (baru).
- [x] Mock Vikey merekam body dan mengembalikan beberapa respons berurutan.
- [x] 11 skenario test agentic (approval, tolak, 409, otorisasi peran, anonimisasi,
      konseling, error Vikey, sentinel key, fallback JSON, rate limit/batas,
      tanya read-only).
- [x] CI server + client tanpa secret Vikey.
- [x] Commit tahap E (`test(server): ...`, `ci: ...`).

## Tahap D - Frontend + desain
**Files:** `src/model.rs`, `src/api.rs`, `src/state.rs`,
`src/components/rencana_aksi.rs` (baru), `src/screens/beranda.rs`,
`src/screens/saran_orbit.rs`, `assets/main.css`, `DESIGN.md`, `Cargo.toml`,
`android/AndroidManifest.xml`.
- [x] D1: tipe serde AgentRun/AgentLangkah/AgentPersetujuan/AgentResponse.
- [x] D2: `api.rs` agent_mulai/status/setujui/edit/tolak, pesan 503/429.
- [x] D3: state sinyal agen + refresh setelah aksi.
- [x] D4: komponen `rencana_aksi.rs` (langkah, badge Otomatis/Perlu Persetujuan,
      disclosure data pendukung, tombol Setujui/Edit/Tolak, alasan wajib).
- [x] D5: input perintah di Kotak Orbit beranda; saran lama tetap berfungsi.
- [x] D6: URL default HTTPS placeholder, normalisasi HTTPS-only publik;
      `rustls-tls`; manifest tanpa cleartext.
- [x] D7: CSS token + DESIGN.md; cek 360px; tanpa em dash.
- [x] Commit tahap D (`feat(client): ...`).

## Tahap C - Hosting online & perangkat lain
**Files:** `server/src/main.rs`, `Dockerfile`, `docker-compose.yml`,
`docs/deployment.md`, `docs/backend-api.md`, `server/README.md`.
- [ ] C1: env `PORT` menang atas `ORBITA_ADDR`/`STARLORD_ADDR`; bind
      `0.0.0.0:$PORT`; default tetap `0.0.0.0:8787`.
- [ ] C2: `Dockerfile` multi-stage, non-root, EXPOSE 8787, VOLUME /data,
      default `ORBITA_DB=/data/orbita.db`, healthcheck `/api/health`, tanpa secret.
- [ ] C3: `docker-compose.yml` contoh tanpa nilai secret literal.
- [ ] C4: `docs/deployment.md` lengkap; docs backend/README diperbarui.
- [ ] Commit tahap C (`docs: ...` / `feat(server): ...`).

## Verifikasi akhir
- [ ] `cargo check --manifest-path server\Cargo.toml`
- [ ] `cargo test --manifest-path server\Cargo.toml`
- [ ] `cargo check` (root)
- [ ] Audit key ulang; tidak ada proses latar tersisa.
- [ ] Laporan akhir dalam Bahasa Indonesia.
