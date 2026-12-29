# STARLORD Server (Axum + SQLite)

Server lokal untuk aplikasi STARLORD. Semua data fiktif. Jangan diekspos ke internet.

## Jalankan

```powershell
cd C:\Users\VINO\Documents\STARLORD
cargo run --manifest-path server\Cargo.toml
```

Server memakai key Vikey yang sama dengan opencode: urutannya env `VIKEY_API_KEY`, lalu
`~/.config/opencode/opencode.json` (`provider.vikey.options.apiKey`) bila env kosong.
Key dibaca di memori dan tidak pernah dicetak. Model default `anthropic/claude-sonnet-5.5` ("the model 5.5"
di opencode); bisa diganti lewat `VIKEY_MODEL`. Bila perlu set key lewat env tanpa
mencetaknya ke layar:

```powershell
$sec = Read-Host "VIKEY_API_KEY" -AsSecureString
$env:VIKEY_API_KEY = [System.Net.NetworkCredential]::new("", $sec).Password
```

Default: `http://0.0.0.0:8787`, database `server/starlord.db` (dibuat & di-seed otomatis).
API aplikasi tidak berubah, jadi APK yang sudah ada tetap kompatibel.

Env (opsional untuk server; wajib untuk fitur AI):

| Env | Arti |
|-----|------|
| `STARLORD_ADDR` | Alamat bind (default `0.0.0.0:8787`) |
| `STARLORD_DB` | Path file SQLite (default `server/starlord.db`) |
| `VIKEY_API_KEY` | Kunci API Vikey. Bila kosong, server membaca `provider.vikey.options.apiKey` dari `~/.config/opencode/opencode.json` (key yang sama dengan opencode). Tidak pernah ditulis, dicetak, di-commit, atau dikirim ke APK/log/database. |
| `VIKEY_MODEL` | ID model Vikey. Default `anthropic/claude-sonnet-5.5` ("the model 5.5"), sudah terbukti HTTP 200 di Vikey. Bisa diganti dari daftar `GET /v1/models`. |
| `VIKEY_BASE_URL` | Opsional, default `https://api.vikey.ai/v1` (format [OI]). |

## Melihat daftar model Vikey

Daftar model yang bisa dipakai bergantung pada API key kamu. Dengan `VIKEY_API_KEY` sudah di-set di shell yang sama:

```powershell
curl.exe -s https://api.vikey.ai/v1/models -H "Authorization: Bearer $env:VIKEY_API_KEY"
```

Pilih salah satu `id` dari respons (bentuknya `provider/nama`), lalu set:

```powershell
$env:VIKEY_MODEL = "provider/nama"
```

Server membaca `VIKEY_MODEL` saat mulai, jadi jalankan ulang server setelah mengubahnya. Jika `VIKEY_API_KEY` kosong (dan config opencode tidak ada) atau `VIKEY_MODEL` kosong, endpoint AI membalas 503 dengan pesan jelas.

## Data yang dikirim ke AI

- Hanya data siswa, absensi, kejadian, dan tindak lanjut. Catatan konseling dan kasus tidak pernah diambil dari database untuk prompt.
- Nama siswa diganti dengan `Siswa` sebelum dikirim ke Vikey; nama asli dikembalikan di hasil draf oleh server.
- Kunci hanya dikirim ke Vikey lewat header `Authorization: Bearer`; tidak pernah dicetak ke log.

## Akun contoh

| Username | PIN | Peran |
|----------|-----|-------|
| `guru` | `1111` | Guru Mapel |
| `wali` | `2222` | Wali Kelas |
| `bk` | `3333` | BK |

PIN disimpan sebagai hash Argon2 di SQLite.

## Alamat dari perangkat

- Emulator Android: `http://10.0.2.2:8787`
- HP di Wi-Fi yang sama: `http://<IP-Wi-Fi-laptop>:8787` (cek `ipconfig`). Alamat bisa diubah di layar login aplikasi.

## Endpoint

| Method | Path | Akses |
|--------|------|-------|
| GET | `/api/health` | publik |
| POST | `/api/login` | publik (`username`, `pin`) |
| POST | `/api/logout` | token |
| GET | `/api/bootstrap` | token; data difilter per peran |
| POST | `/api/kejadian` | token (semua peran) |
| POST | `/api/tindak-lanjut/{id}/selesai` | token (semua peran) |
| GET | `/api/kasus`, `/api/kasus/{id}` | BK saja |
| POST | `/api/ai/ringkasan` | token (semua peran) |
| POST | `/api/ai/pesan-orang-tua` | Wali Kelas dan BK |

Non-BK tidak pernah menerima isi, topik, atau tanggal catatan konseling: `/api/bootstrap` mengosongkan `konseling` dan `kasus` untuk mereka (hanya `punya_konseling` berisi id siswa). AI hanya menerima data siswa, absensi, kejadian, dan tindak lanjut.

## Test

```powershell
cargo test --manifest-path server\Cargo.toml
```
