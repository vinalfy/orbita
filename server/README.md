# STARLORD Server (Axum + SQLite)

Server lokal untuk aplikasi STARLORD. Semua data fiktif. Jangan diekspos ke internet.

## Jalankan

```powershell
cd C:\Users\VINO\Documents\STARLORD
cargo run --manifest-path server\Cargo.toml
```

Default: `http://0.0.0.0:8787`, database `server/starlord.db` (dibuat & di-seed otomatis).

Env opsional:

| Env | Arti |
|-----|------|
| `STARLORD_ADDR` | Alamat bind (default `0.0.0.0:8787`) |
| `STARLORD_DB` | Path file SQLite (default `server/starlord.db`) |
| `ANTHROPIC_API_KEY` | Kunci Claude API untuk fitur AI. Tidak pernah dikirim ke APK, git, atau log. |
| `ANTHROPIC_MODEL` | ID model Claude resmi, misalnya dari halaman Models overview di dokumentasi Claude Platform. Default kosong (ID belum terverifikasi), jadi fitur AI baru aktif setelah env ini diisi. |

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
