# Orbita Server (Axum + SQLite)

Server Orbita (Axum + SQLite). Semua data fiktif. Bisa dijalankan lokal untuk
pengembangan atau di-hosting online di belakang reverse proxy HTTPS; panduan lengkap
ada di [`docs/deployment.md`](../docs/deployment.md).

Kontrak API lengkap: [`docs/backend-api.md`](../docs/backend-api.md).

## Jalankan

```powershell
cd "C:\Users\VINO\Documents\Orbita App"
cargo run --manifest-path server\Cargo.toml
```

Default: `http://0.0.0.0:8787`, database `server/starlord.db` (dibuat & di-seed otomatis;
database lama dengan versi skema berbeda direset otomatis lalu di-seed ulang).

Server hanya membaca key Vikey dari env `VIKEY_API_KEY`; tidak ada fallback ke config
opencode atau file lain. Key tidak pernah dicetak. `VIKEY_MODEL` wajib diisi (tidak ada
model default). Set keduanya di shell yang sama sebelum menjalankan server, tanpa
mencetak key ke layar:

```powershell
$sec = Read-Host "VIKEY_API_KEY" -AsSecureString
$env:VIKEY_API_KEY = [System.Net.NetworkCredential]::new("", $sec).Password
$env:VIKEY_MODEL = "<id-model-dari-/v1/models>"
cargo run --manifest-path server\Cargo.toml
```

Contoh env tanpa nilai rahasia tersedia di `server/.env.example`. Bila
`VIKEY_API_KEY` atau `VIKEY_MODEL` kosong, fitur AI nonaktif saat mulai dan
`POST /api/orbit/tanya` serta semua endpoint `/api/orbit/agent*` membalas 503 dengan
pesan jelas. Saran Orbit, absensi, nilai, rapor, dan deskripsi template tetap berjalan
deterministik tanpa AI.

## Env

| Env | Default | Arti |
|-----|---------|------|
| `PORT` | kosong | Port dari hosting; bila diisi, bind ke `0.0.0.0:$PORT` dan menang atas `ORBITA_ADDR`/`STARLORD_ADDR` |
| `ORBITA_ADDR` / `STARLORD_ADDR` | `0.0.0.0:8787` | Alamat bind server (bila `PORT` kosong) |
| `ORBITA_DB` / `STARLORD_DB` | `server/starlord.db` (Docker: `/data/orbita.db`) | Path file SQLite; di hosting arahkan ke volume `/data` |
| `ORBITA_DEMO_OFFSET_SECS` | `0` | Offset demo clock (detik) terhadap waktu nyata |
| `ORBITA_ADMIN_TOKEN` | kosong | Bearer token untuk `/api/admin/reset-pin` dan `/api/admin/demo-clock`. Tidak pernah dicetak. Bila kosong endpoint admin 503 |
| `VIKEY_API_KEY` | kosong | Kunci API Vikey. Hanya dari env; tidak pernah ditulis, dicetak, di-commit, atau dikirim ke klien/log/database |
| `VIKEY_MODEL` | kosong | ID model Vikey, wajib untuk Tanya Orbit; ambil dari `GET /v1/models` |
| `VIKEY_BASE_URL` | `https://api.vikey.ai/v1` | Opsional; dipakai untuk mock saat test |

Server membaca env saat mulai; jalankan ulang setelah mengubahnya.

## Melihat daftar model Vikey

Dengan `VIKEY_API_KEY` sudah di-set di shell yang sama:

```powershell
curl.exe -s https://api.vikey.ai/v1/models -H "Authorization: Bearer $env:VIKEY_API_KEY"
```

Pilih salah satu `id` (bentuknya `provider/nama`), lalu set:

```powershell
$env:VIKEY_MODEL = "provider/nama"
```

## Keamanan & privasi

- Semua endpoint kecuali `/api/health` dan `/api/login` memerlukan Bearer token sesi
  (kecuali `/api/admin/*` yang memakai Bearer `ORBITA_ADMIN_TOKEN`).
- PIN 6 digit, hash Argon2; salah 5 kali mengunci akun 5 menit; akun dengan
  `must_change_pin` hanya boleh bootstrap, ganti PIN, dan logout.
- Hak akses diperiksa di server: jadwal/sesi per guru, nilai per mapel/kelas, rapor
  hanya wali kelas, Ruang BK dan catatan konseling hanya peran `Bk`.
- Non-BK tidak pernah menerima isi/topik/tanggal konseling; hanya `punya_konseling`.
  Log audit khusus BK tidak dikirim ke non-BK.
- Data untuk AI: hanya konteks akademik/kehadiran/status Orbit yang sesuai cakupan peran.
  Nama siswa diganti `Siswa` sebelum dikirim ke Vikey; nama asli dikembalikan di jawaban
  akhir. Catatan konseling tidak pernah diambil untuk prompt. AI hanya menghasilkan draf
  berlabel `Draf AI, periksa dulu`; tidak pernah mengubah nilai/absensi, diagnosis,
  sanksi, atau membuka konseling, dan tidak mengirim apa pun otomatis.
- Orbit Agent hanya menyusun saran; rencana pendampingan dan rujukan BK baru dibuat
  setelah guru menerima saran (`setujui`/`edit`). `tolak` wajib alasan.
- Orbit Agent tool-calling (`/api/orbit/agent*`) memakai alias siswa `S1..Sn` untuk
  Vikey, tidak pernah mengirim data konseling, dan menggerbangi semua langkah tulis di
  balik persetujuan pemilik run. Approval/edit/tolak idempoten (409 bila sudah
  diputuskan); eksekusi tulis memakai satu transaksi SQLite dan tercatat di audit log.
  Rate limit: Tanya Orbit 20/akun dan 60/IP per menit; Orbit Agent 10/akun dan 30/IP per
  menit. Perintah maksimal 1000 karakter dan rencana maksimal 8 langkah.
- Env AI tambahan: `VIKEY_API_KEY`, `VIKEY_MODEL`, opsional `VIKEY_BASE_URL`. Kegagalan
  Vikey menjadi 502 generik tanpa kunci.
- `ORBITA_ADMIN_TOKEN` untuk reset PIN (mencabut sesi akun & mewajibkan ganti PIN) dan
  demo clock.

## Akun contoh

| Username | PIN | Peran | Catatan |
|----------|-----|-------|---------|
| `siti` | `111111` | GuruMapel + WaliKelas | Wali XI-2, mengajar TIK |
| `budi` | `222222` | GuruMapel | Mengajar Matematika; wajib ganti PIN saat login pertama |
| `sari` | `333333` | Bk | Mengajar BK 45 menit; satu-satunya yang bisa membuka Ruang BK |

PIN disimpan sebagai hash Argon2 di SQLite (bukan plaintext).

## Demo clock

Satu sumber waktu untuk status jadwal (`AkanDatang`/`Berlangsung`/`Selesai`), aturan
14 hari, dan evaluasi 2 minggu. Atur lewat `ORBITA_DEMO_OFFSET_SECS` atau (bila
`ORBITA_ADMIN_TOKEN` diset) `POST /api/admin/demo-clock` dengan body `{ "jam": "08:40" }`
atau `{ "offset_secs": 3600 }`.

## Hosting online (Docker)

- Image: `docker build -t orbita-server:latest .` dari root repo (`Dockerfile`
  multi-stage: build release `starlord-server`, runtime `debian:bookworm-slim` dengan
  `ca-certificates` dan `curl`, user non-root `orbita`, `EXPOSE 8787`, `VOLUME /data`,
  `ORBITA_DB=/data/orbita.db`, healthcheck `GET /api/health`). Tidak ada secret di
  image.
- Compose contoh: `docker-compose.yml` (port hanya `127.0.0.1:8787`, volume
  `orbita_data` untuk `/data`, `restart: unless-stopped`, nilai rahasia dari
  `${VIKEY_API_KEY}` / `${VIKEY_MODEL}` / `${ORBITA_ADMIN_TOKEN}` di shell host atau
  `.env` root yang tidak di-commit).
- Isi secret lewat dashboard secrets hosting: `VIKEY_API_KEY`, `VIKEY_MODEL`,
  `ORBITA_ADMIN_TOKEN`, opsional `VIKEY_BASE_URL`, `ORBITA_DB`, `PORT`. Lihat
  [`docs/deployment.md`](../docs/deployment.md) untuk langkah deploy, reverse proxy
  HTTPS, rotasi key, dan peringatan operasional.
- **Satu instance saja** (SQLite + sesi in-memory; restart = semua user logout).
  Reverse proxy HTTPS (Caddy/Nginx) wajib di depan server; jangan buka HTTP polos ke
  internet. CORS tidak diperlukan karena klien desktop/Android memakai reqwest native.

## Alamat dari perangkat

- Hosting: `https://<domain-hosting-anda>` (wajib HTTPS untuk publik).
- Pengembangan lokal di emulator Android: `http://10.0.2.2:8787`; desktop:
  `http://127.0.0.1:8787`. Alamat bisa diubah di layar login aplikasi.
- Alamat default klien masih placeholder `https://orbita.example.com` di `src/api.rs`;
  ganti dengan domain hosting sebelum build rilis.

## Endpoint ringkas

| Method | Path | Akses |
|--------|------|-------|
| GET | `/api/health` | publik |
| POST | `/api/login` | publik (`username`, `pin`) |
| POST | `/api/logout` | token |
| POST | `/api/change-pin` | token (`pin_baru`) |
| GET | `/api/bootstrap` | token (boleh sebelum ganti PIN; difilter per peran) |
| GET | `/api/beranda` | token aktif |
| GET | `/api/jadwal` | token aktif |
| GET/POST | `/api/sesi/{jadwal_id}`, `/api/sesi/{jadwal_id}/absensi`, `/api/sesi/{jadwal_id}/koreksi` | guru pemilik jadwal |
| GET | `/api/siswa/{student_id}` | sesuai cakupan siswa |
| GET/POST | `/api/siswa/{student_id}/rapor`, `/api/siswa/{student_id}/rapor/sahkan` | lihat / wali kelas siswa |
| POST | `/api/nilai`, `/api/nilai/{nilai_id}/setujui-deskripsi`, `/api/nilai/{nilai_id}/koreksi` | guru mapel pengampu |
| POST | `/api/nilai/{nilai_id}/minta-koreksi` | wali kelas siswa |
| GET | `/api/saran-orbit` | token aktif (difilter penerima) |
| POST | `/api/saran-orbit/{id}/setujui`, `/edit`, `/tolak` | penerima saran |
| POST | `/api/orbit/tanya` | token aktif (503 tanpa env AI) |
| POST/GET | `/api/orbit/agent`, `/api/orbit/agent/{run_id}` | token aktif; status hanya pemilik run (503 tanpa env AI) |
| POST | `/api/orbit/agent/{run_id}/langkah/{step_id}/setujui`, `/edit`, `/tolak` | pemilik run (503 tanpa env AI) |
| GET | `/api/ruang-bk` | hanya `Bk` |
| POST | `/api/rencana-pendampingan/{id}/selesai` | sesuai cakupan siswa |
| POST | `/api/bk/konseling` | hanya `Bk` |
| POST | `/api/admin/reset-pin`, `/api/admin/demo-clock` | Bearer `ORBITA_ADMIN_TOKEN` |

Endpoint lama (`/api/kejadian`, `/api/kasus*`, `/api/tindak-lanjut/*`, `/api/ai/ringkasan`,
`/api/ai/pesan-orang-tua`) sudah dihapus dan dibalas JSON 404.

## Test

```powershell
cargo test --manifest-path server\Cargo.toml
cargo check --manifest-path server\Cargo.toml
```

Contoh env tanpa nilai rahasia: `server/.env.example` (jangan pernah commit `.env`
berisi nilai asli).
