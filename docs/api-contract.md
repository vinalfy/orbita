# Kontrak API Orbita (klien frontend)

Dokumen ini mencatat endpoint yang dipakai frontend di `src/api.rs`. Server saat ini
(`server/src/lib.rs`) baru menyediakan endpoint lama (`/api/login`, `/api/logout`,
`/api/bootstrap`, `/api/kejadian`, `/api/tindak-lanjut/{id}/selesai`, `/api/kasus*`,
`/api/ai/*`). Endpoint bertanda **BARU** di bawah ini diasumsikan dan perlu
disamakan tim backend. Klien tidak mengarang data dummy: bila server membalas error,
pesan error server ditampilkan apa adanya.

Semua endpoint terautentikasi memakai header `Authorization: Bearer <token>`.
Format error yang diharapkan: HTTP non-2xx dengan body JSON `{ "error": "pesan" }`.
Khusus akun terkunci server dapat memakai HTTP 423 atau pesan yang memuat "kunci".

## Auth dan data awal

### `POST /api/login` (diperluas)
Request: `{ "username": "...", "pin": "6 digit" }`

Response:
```json
{
  "token": "...",
  "username": "siti",
  "nama": "Bu Siti",
  "gelar": "S.Pd.",
  "roles": ["GuruMapel", "WaliKelas"],
  "must_change_pin": false
}
```
- `roles` selalu berasal dari server. Klien masih membaca `role` tunggal (server lama)
  sebagai kompatibilitas, tetapi `roles` diutamakan.
- `must_change_pin: true` memaksa layar Ganti PIN sebelum layar lain.

### `POST /api/change-pin` (BARU)
Request: `{ "pin_baru": "6 digit" }` (token sesi login dipakai untuk otorisasi).
Response: HTTP 2xx, body bebas (klien hanya memeriksa status).

### `POST /api/logout`
Response: HTTP 2xx.

### `GET /api/bootstrap` (diperluas)
Response:
```json
{
  "roles": ["GuruMapel"],
  "nama": "Pak Budi",
  "gelar": "S.Pd.",
  "must_change_pin": false,
  "guru": { "id": "g1", "nama": "Pak Budi", "gelar": "S.Pd.", "username": "budi", "roles": ["GuruMapel"] },
  "hari_ini": "Sen, 29 Des",
  "students": [],
  "absensi": [],
  "kontak": [],
  "jadwal": [],
  "nilai": [],
  "rapor": [],
  "saran_orbit": [],
  "rencana_pendampingan": [],
  "rujukan": [],
  "konseling": [],
  "audit_log": [],
  "punya_konseling": [],
  "kelas_wali": null
}
```
- `konseling` dan `rujukan` hanya berisi data untuk BK; non-BK menerima array kosong.
- `tindak_lanjut` (server lama) masih dipetakan sebagai alias `rencana_pendampingan`.

### `GET /api/beranda` (BARU)
Response:
```json
{
  "jadwal_hari_ini": [Jadwal],
  "saran_orbit": [SaranOrbit]
}
```

## Jadwal, sesi kelas, absensi

### `GET /api/jadwal` (BARU)
Response: array `Jadwal`:
```json
{
  "id": "j1", "mapel": "Matematika", "kelas": "XI-2", "ruang": "R-201",
  "hari": "Senin", "tanggal": "Sen, 29 Des",
  "jam_mulai": "07:30", "jam_selesai": "09:00",
  "status": "Berlangsung", "mode": "Mengajar"
}
```
`status`: `AkanDatang | Berlangsung | Selesai`. `mode`: `Mengajar | Bk`.

### `GET /api/sesi/{jadwal_id}` (BARU)
Response `SesiKelas`:
```json
{
  "jadwal_id": "j1",
  "mode": "Mengajar",
  "siswa": [AbsensiSiswa],
  "materi_layanan": "",
  "catatan_umum": "",
  "catatan": ""
}
```
`AbsensiSiswa`:
```json
{
  "student_id": "s1", "nama": "Aisyah", "kelas": "XI-2",
  "nomor_absen": 1, "foto_formal": "http://.../foto.jpg",
  "status": "BelumDicek", "catatan": ""
}
```
`status`: `BelumDicek | Hadir | Izin | Sakit | Alpa` (default `BelumDicek`).

### `POST /api/sesi/{jadwal_id}/absensi` (BARU)
Request:
```json
{
  "mode": "Mengajar",
  "absensi": [{ "student_id": "s1", "status": "Hadir", "catatan": "" }],
  "catatan": "",
  "materi_layanan": "",
  "catatan_umum": ""
}
```
Response: `SesiKelas` terbaru.

### `POST /api/sesi/{jadwal_id}/koreksi` (BARU)
Untuk sesi berstatus `Selesai`. Alasan wajib diisi (divalidasi klien dan server).
Request: `{ "student_id": "s1", "status": "Hadir", "alasan": "Salah tap" }`
Response: `SesiKelas` terbaru.

## Profil siswa, nilai, rapor

### `GET /api/siswa/{student_id}` (BARU)
Response:
```json
{
  "student": Student,
  "absensi": Absensi,
  "nilai": [Nilai],
  "rapor": Rapor,
  "rencana_pendampingan": [RencanaPendampingan],
  "kontak": KontakOrangTua,
  "punya_konseling": false
}
```
Tidak pernah memuat isi catatan konseling.

### `POST /api/nilai` (BARU)
Request:
```json
{ "student_id": "s1", "mapel": "Matematika", "tugas": 85, "uts": 80, "uas": 88, "deskripsi": "..." }
```
Response: `Nilai`.

### `POST /api/nilai/{nilai_id}/setujui-deskripsi` (BARU)
Request: `{}`. Response: `Nilai`.

### `POST /api/nilai/{nilai_id}/koreksi` (BARU)
Request: `{ "tugas": 85, "uts": 80, "uas": 88, "alasan": "wajib diisi" }`.
Response: `Nilai`.

### `POST /api/nilai/{nilai_id}/minta-koreksi` (BARU)
Dipakai wali kelas untuk nilai mapel lain (read-only).
Request: `{ "alasan": "..." }`. Response: HTTP 2xx.

### `GET /api/siswa/{student_id}/rapor` (BARU)
Response: `Rapor` (`id`, `student_id`, `kelas`, `semester`, `nilai`, `deskripsi`,
`disahkan`, `disahkan_oleh`, `disahkan_pada`, `catatan_wali`).

### `POST /api/siswa/{student_id}/rapor/sahkan` (BARU)
Request: `{}`. Response: `Rapor`.

## Saran Orbit dan Tanya Orbit

### `GET /api/saran-orbit` (BARU)
Response: array `SaranOrbit`:
```json
{
  "id": "so1", "student_id": "s2", "student_nama": "Bima", "kelas": "XI-2",
  "ringkasan": "...", "alasan": "...", "data_pendukung": ["..."],
  "status": "Menunggu", "alasan_keputusan": "", "dibuat_pada": "Sen, 29 Des",
  "riwayat": [{ "tanggal": "...", "aksi": "Disetujui", "oleh": "...", "alasan": "", "teks": "" }]
}
```
`status`: `Menunggu | Disetujui | Diedit | Ditolak`.

### `POST /api/saran-orbit/{id}/setujui` (BARU)
Request: `{}`. Response: `SaranOrbit`.

### `POST /api/saran-orbit/{id}/edit` (BARU)
Request: `{ "ringkasan": "teks hasil edit", "alasan": "opsional" }`. Response: `SaranOrbit`.

### `POST /api/saran-orbit/{id}/tolak` (BARU)
Alasan wajib (divalidasi klien dan server).
Request: `{ "alasan": "..." }`. Response: `SaranOrbit`.

### `POST /api/orbit/tanya` (BARU, panggilan AI)
Request: `{ "pertanyaan": "...", "student_id": "s2 atau null" }`.
Response: `{ "jawaban": "...", "label": "Draf AI, periksa dulu" }`.
Timeout klien 90 detik (minimal 70 detik).

## Ruang BK

### `GET /api/ruang-bk` (BARU, khusus peran BK)
Response:
```json
{
  "rujukan": [Rujukan],
  "konseling": [Konseling],
  "rencana_pendampingan": [RencanaPendampingan],
  "audit_log": [AuditLog]
}
```
Server wajib menolak peran non-BK (403) dan tidak pernah mengirim isi konseling ke
endpoint lain.

`Rujukan`: `id`, `student_id`, `student_nama`, `kelas`, `pengirim`, `alasan`,
`catatan`, `status`, `tanggal`.
`Konseling`: `id`, `student_id`, `tanggal`, `isi`, `topik`, `konselor`.
`RencanaPendampingan`: `id`, `student_id`, `student_nama`, `judul`, `deskripsi`,
`status`, `tenggat`, `selesai`, `dibuat_oleh`.
`AuditLog`: `id`, `aktor`, `aksi`, `target`, `waktu`, `detail`.

### `POST /api/rencana-pendampingan/{id}/selesai` (BARU)
Request: `{}`. Response: `RencanaPendampingan`.

## Catatan kompatibilitas
- Endpoint lama `/api/kejadian`, `/api/kasus*`, `/api/tindak-lanjut/{id}/selesai`,
  `/api/ai/*` tidak lagi dipakai frontend baru.
- Semua tipe di atas didefinisikan di `src/model.rs` dengan `#[serde(default)]` agar
  field yang belum dikirim server tidak membuat respons gagal dibaca.
