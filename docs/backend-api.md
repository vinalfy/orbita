# Orbita Backend API

Kontrak backend server Orbita (Axum + SQLite). Semua data bersifat fiktif; server
dapat di-hosting online di belakang HTTPS reverse proxy (lihat
[`docs/deployment.md`](deployment.md)) atau dijalankan lokal. Kontrak frontend tetap
di `docs/api-contract.md`; dokumen ini mencatat implementasi backend, parameter baru
(khususnya endpoint BK, admin, dan agen), serta aturan otorisasi dan privasi.

- Default alamat: `http://0.0.0.0:8787` (di hosting, `PORT` menang dan bind `0.0.0.0:$PORT`)
- Format request/response: JSON (`Content-Type: application/json`)
- Semua respons error berbentuk `{ "error": "pesan" }`
- Data awal (seed) dibuat otomatis saat database kosong; database dengan versi skema
  lama direset otomatis lalu di-seed ulang.

## Konfigurasi & env

| Env | Default | Arti |
|-----|---------|------|
| `PORT` | kosong | Port dari hosting. Bila diisi (angka 1-65535), server bind ke `0.0.0.0:$PORT` dan menang atas `ORBITA_ADDR`/`STARLORD_ADDR` |
| `ORBITA_ADDR` / `STARLORD_ADDR` | `0.0.0.0:8787` | Alamat bind server (dipakai bila `PORT` kosong) |
| `ORBITA_DB` / `STARLORD_DB` | `server/starlord.db` (Docker: `/data/orbita.db`) | Path file SQLite; di hosting arahkan ke volume persisten `/data` |
| `ORBITA_DEMO_OFFSET_SECS` | `0` | Offset demo clock dalam detik terhadap waktu nyata |
| `ORBITA_ADMIN_TOKEN` | kosong | Bearer token untuk endpoint admin (`/api/admin/*`). Tidak pernah dicetak/dikembalikan. Bila kosong endpoint admin membalas 503 |
| `VIKEY_API_KEY` | kosong | Kunci API Vikey untuk `POST /api/orbit/tanya` dan `/api/orbit/agent*`. Hanya dari env runtime; tidak pernah dicetak, ditulis, atau dikirim ke klien/log/database |
| `VIKEY_MODEL` | kosong (tanpa default) | ID model Vikey. Bila kosong, Tanya Orbit nonaktif (503) |
| `VIKEY_BASE_URL` | `https://api.vikey.ai/v1` | Base URL Vikey (dipakai juga untuk mock saat test) |

`VIKEY_API_KEY` dan `VIKEY_MODEL` wajib keduanya terisi agar Tanya Orbit dan Orbit
Agent aktif. Saran Orbit, deskripsi/nilai template, dan fitur lain tetap berjalan
deterministik tanpa AI.

Batas lajuan endpoint AI (in-memory per server, jendela 60 detik): Tanya Orbit 20
permintaan/akun dan 60/IP; Orbit Agent 10 permintaan/akun dan 30/IP. Melampaui batas
membalas 429 dengan header `Retry-After`. Perintah agen maksimal 1000 karakter, rencana
maksimal 8 langkah, iterasi tool-calling maksimal 6, timeout Vikey 30 detik, dan
`max_tokens` 800.

## Hosting online

- Jalankan di belakang reverse proxy HTTPS (Caddy/Nginx atau platform PaaS); jangan
  buka HTTP polos langsung ke internet. Panduan lengkap, env, rotasi key, dan contoh
  Docker ada di [`docs/deployment.md`](deployment.md).
- **Satu instance saja**: SQLite butuh disk persisten (volume `/data`) dan sesi
  disimpan in-memory, sehingga restart membuat semua pengguna logout. Jangan pakai
  beberapa replika/autoscaling horizontal.
- Rate limit IP memakai `ConnectInfo` (alamat peer TCP), bukan `X-Forwarded-For`;
  di belakang proxy batas per-IP melihat alamat proxy, sedangkan batas per-akun tetap
  berlaku.
- CORS tidak diperlukan untuk klien desktop/Android (reqwest native); allowlist origin
  baru ditambahkan bila ada versi web.
- `GET /api/health` publik untuk healthcheck (`{"ok":true,"app":"orbita-server"}`).
- Secret (`VIKEY_API_KEY`, `VIKEY_MODEL`, `ORBITA_ADMIN_TOKEN`) diisi lewat secrets
  hosting, tidak pernah di Dockerfile, compose, workflow, atau repo.

## Autentikasi & sesi

- Semua endpoint kecuali `GET /api/health` dan `POST /api/login` memerlukan header
  `Authorization: Bearer <token>` (token sesi dari login). Pengecualian: `/api/admin/*`
  memakai Bearer `ORBITA_ADMIN_TOKEN`, bukan token sesi.
- Token sesi disimpan di memori server; hilang saat server restart. `POST /api/logout`
  mencabut token.
- PIN selalu 6 digit angka dan disimpan sebagai hash Argon2 di SQLite.
- Salah PIN 5 kali berturut-turut mengunci akun selama 5 menit; selama terkunci login
  dibalas 423 dengan pesan berisi “kunci” (termasuk bila PIN benar). Setelah 5 menit
  percobaan direset.
- Akun dengan `must_change_pin = true`:
  - boleh `GET /api/bootstrap`, `POST /api/change-pin`, `POST /api/logout`;
  - endpoint terautentikasi lain dibalas 403 dengan pesan wajib ganti PIN.
- `POST /api/change-pin` langsung mengaktifkan token yang sama (`must_change_pin`
  menjadi `false`).
- `POST /api/admin/reset-pin` menyetel `must_change_pin = 1`, mereset lockout, dan
  mencabut semua sesi milik akun tersebut.

### Status HTTP

| Status | Arti |
|--------|------|
| 200 | Sukses |
| 400 | Validasi input / aturan bisnis (mis. sesi belum berlangsung, alasan kosong) |
| 401 | Token sesi tidak valid/kosong, kredensial salah (sebelum lockout), token admin salah |
| 403 | Peran tidak berwenang, data di luar cakupan, atau wajib ganti PIN |
| 404 | Data/endpoint tidak ditemukan |
| 405 | Metode HTTP tidak didukung |
| 409 | Langkah agen sudah diputuskan (approval ulang/edit/tolak) |
| 423 | Akun terkunci sementara |
| 429 | Melewati batas laju AI/agen (`Retry-After`) |
| 500 | Kesalahan internal database |
| 502 | Panggilan ke Vikey gagal (HTTP/network) tanpa membocorkan kunci |
| 503 | Fitur belum dikonfigurasi (AI tanpa env lengkap, atau endpoint admin tanpa token) |

## Peran & cakupan data

Peran akun: `GuruMapel`, `WaliKelas`, `Bk` (satu akun bisa punya beberapa peran).

- **GuruMapel**: hanya melihat siswa di kelas/mapel yang diajarnya; hanya mengisi dan
  mengoreksi nilai mapel yang dia ampu; hanya membuka sesi jadwal miliknya.
- **WaliKelas**: melihat semua siswa di kelas walinya dan semua nilai mapel mereka;
  mengesahkan rapor siswa kelas walinya; meminta koreksi nilai mapel guru lain; tidak
  boleh mengubah nilai mapel yang bukan ampuannya.
- **Bk**: melihat semua siswa, nilai (ringkasan akademik), rencana pendampingan,
  rujukan, dan catatan konseling; mengisi sesi mode `Bk`; tidak mengisi nilai numerik.
- **Konseling**: hanya peran `Bk` yang menerima isi/topik/tanggal konseling melalui
  `/api/bootstrap` atau `/api/ruang-bk`. Non-BK hanya menerima `punya_konseling`
  (daftar id siswa di bootstrap, boolean di profil siswa). Log audit khusus BK
  (`bk_only`) tidak dikirim ke non-BK.
- **Jadwal/sesi**: `/api/jadwal` hanya mengembalikan jadwal milik `guru_id` sesi.
  `/api/sesi/{jadwal_id}`, absensi, dan koreksi hanya untuk guru pemilik jadwal.
- **Saran Orbit**: hanya terlihat dan dapat diputuskan oleh guru yang dituju
  (`target_username`/`target_peran` + `mapel`).

## Demo clock

Satu sumber waktu (`clock`) dipakai untuk status jadwal (`AkanDatang`/`Berlangsung`/
`Selesai`), aturan 14 hari Orbit, dan evaluasi rencana 2 minggu. Waktu ditampilkan
dalam WIB (UTC+7).

- Default: waktu nyata + `ORBITA_DEMO_OFFSET_SECS`.
- Admin dapat mengubah offset atau jam lewat `POST /api/admin/demo-clock`.
- Mengisi `jam` (`HH:MM` WIB) memindahkan clock ke jam tersebut pada tanggal demo saat
  ini; offset berikutnya tetap berjalan normal.

## Endpoint

### Publik

| Method | Path | Body | Respons |
|--------|------|------|---------|
| GET | `/api/health` | - | `{ "ok": true, "app": "orbita-server" }` |
| POST | `/api/login` | `{ "username", "pin" }` | `{ "token", "username", "nama", "gelar", "roles": [Role], "must_change_pin" }` |

Login: username lowercase; PIN harus 6 digit (400 jika bukan). Kredensial salah → 401
`Username atau PIN salah.`; percobaan ke-5 → 423 terkunci 5 menit.

### Sesi & data awal

| Method | Path | Akses | Body | Respons |
|--------|------|-------|------|---------|
| POST | `/api/logout` | token | - | `{ "ok": true }` |
| POST | `/api/change-pin` | token (boleh sebelum ganti PIN) | `{ "pin_baru" }` | `{ "ok": true }` |
| GET | `/api/bootstrap` | token (boleh sebelum ganti PIN) | - | `Bootstrap` |
| GET | `/api/beranda` | token aktif | - | `{ jadwal_hari_ini, saran_orbit, ringkasan_pagi }` |
| GET | `/api/jadwal` | token aktif | - | `[Jadwal]` (milik guru sesi) |

`Bootstrap` berisi: `roles`, `nama`, `gelar`, `must_change_pin`, `guru`, `hari_ini`,
`students`, `absensi`, `kontak`, `jadwal`, `nilai`, `rapor`, `saran_orbit`,
`rencana_pendampingan`, `rujukan`, `konseling`, `audit_log`, `punya_konseling`,
`kelas_wali`. `rujukan`/`konseling` hanya berisi data untuk peran `Bk`; untuk peran lain
keduanya array kosong dan `audit_log` tanpa entri `bk_only`.

`beranda.ringkasan_pagi` (tambahan backend): `sapaan`, `jumlah_jadwal`,
`sesi_berlangsung`, `absensi_belum_lengkap`, `siswa_perlu_dicek`, `label`
(`Ringkasan Orbit Agent`). Setiap `/api/beranda`, `/api/jadwal`, `/api/bootstrap`, dan
pembacaan terkait menjalankan tick Orbit Agent secara idempoten.

### Sesi kelas, absensi, dan koreksi

| Method | Path | Akses | Body | Respons |
|--------|------|-------|------|---------|
| GET | `/api/sesi/{jadwal_id}` | guru pemilik jadwal | - | `SesiKelas` |
| POST | `/api/sesi/{jadwal_id}/absensi` | guru pemilik jadwal | `SimpanAbsensiReq` | `SesiKelas` |
| POST | `/api/sesi/{jadwal_id}/koreksi` | guru pemilik jadwal | `KoreksiAbsensiReq` | `SesiKelas` |

`SesiKelas`: `jadwal_id`, `mode`, `siswa` (`student_id`, `nama`, `kelas`, `nomor_absen`,
`foto_formal`, `status`, `catatan`), `materi_layanan`, `catatan_umum`, `catatan`, serta
tambahan backend `diisi_oleh`, `diisi_pada`.

`SimpanAbsensiReq`: `{ mode: "Mengajar"|"Bk", absensi: [{ student_id, status, catatan }], catatan, materi_layanan, catatan_umum }`.

Aturan:
- `mode` harus sama dengan mode jadwal; mode `Bk` hanya untuk peran `Bk`, mode
  `Mengajar` hanya untuk `GuruMapel`.
- Absensi hanya boleh disimpan saat status jadwal `Berlangsung` (400 untuk
  `AkanDatang`/`Selesai`). Saat `Selesai`, gunakan koreksi.
- `absensi` tidak boleh kosong; siswa harus terdaftar di kelas sesi; catatan sesi
  maksimal 1000 karakter, catatan siswa maksimal 300 karakter.
- `SesiKelas` mode `Bk` memakai `materi_layanan` dan `catatan_umum`; mode `Mengajar`
  memakai `catatan`.

`KoreksiAbsensiReq`: `{ student_id, status, alasan }`.
- Hanya untuk sesi berstatus `Selesai`; status koreksi `Hadir`/`Izin`/`Sakit`/`Alpa`.
- `alasan` wajib (maksimal 300 karakter) dan dicatat di audit log.

### Siswa, nilai, dan rapor

| Method | Path | Akses | Body | Respons |
|--------|------|-------|------|---------|
| GET | `/api/siswa/{student_id}` | cakupan siswa | - | `ProfilSiswaRes` |
| GET | `/api/siswa/{student_id}/rapor` | cakupan siswa | - | `Rapor` |
| POST | `/api/siswa/{student_id}/rapor/sahkan` | wali kelas siswa | `{}` (diabaikan) | `Rapor` |
| POST | `/api/nilai` | guru pengampu mapel | `NilaiReq` | `Nilai` |
| POST | `/api/nilai/{nilai_id}/setujui-deskripsi` | guru pengampu mapel | - | `Nilai` |
| POST | `/api/nilai/{nilai_id}/koreksi` | guru pengampu mapel | `KoreksiNilaiReq` | `Nilai` |
| POST | `/api/nilai/{nilai_id}/minta-koreksi` | wali kelas siswa (bukan pengampu mapel) | `{ "alasan" }` | `{ "ok": true }` |

`ProfilSiswaRes`: `student`, `absensi`, `nilai`, `rapor`, `rencana_pendampingan`,
`kontak`, `punya_konseling`.

`NilaiReq`: `{ student_id, mapel, tugas, uts, uas, deskripsi }`.
- Hanya `GuruMapel` yang mengajar mapel tersebut di kelas siswa.
- `tugas`, `uts`, `uas` wajib dan harus 0–100. `nilai_akhir = 0.40*tugas + 0.25*uts + 0.35*uas` dihitung server.
- `deskripsi` kosong diisi template deterministik; maksimal 600 karakter.
- Nilai baru/ubah berstatus draf: `deskripsi_disetujui = false`, `label = "Draf AI, periksa dulu"`.
- Nilai berstatus `terkunci` (rapor sudah disahkan) menolak perubahan biasa (400);
  gunakan koreksi beralasan.
- Perubahan nilai mencatat riwayat dan audit log.

`KoreksiNilaiReq`: `{ tugas?, uts?, uas?, alasan }`. Field kosong memakai nilai lama.
`alasan` wajib (maksimal 300 karakter). Tetap boleh setelah rapor disahkan; koreksi
mengembalikan `deskripsi_disetujui = false`.

`minta-koreksi`: hanya wali kelas siswa tersebut dan bukan pengampu mapel itu; alasan
wajib (maksimal 300 karakter).

Rapor: hanya wali kelas siswa yang boleh mengesahkan. Mengesahkan mengisi `disahkan =
true`, `disahkan_oleh`, `disahkan_pada`, lalu mengunci semua nilai siswa.

### Saran Orbit & Orbit Agent

| Method | Path | Akses | Body | Respons |
|--------|------|-------|------|---------|
| GET | `/api/saran-orbit` | token aktif (difilter per penerima) | - | `[SaranOrbit]` |
| POST | `/api/saran-orbit/{id}/setujui` | penerima saran | - | `SaranOrbit` |
| POST | `/api/saran-orbit/{id}/edit` | penerima saran | `{ "ringkasan", "alasan" }` | `SaranOrbit` |
| POST | `/api/saran-orbit/{id}/tolak` | penerima saran | `{ "alasan" }` | `SaranOrbit` |

`SaranOrbit`: `id`, `student_id`, `student_nama`, `kelas`, `ringkasan`, `alasan`,
`data_pendukung`, `status` (`Menunggu`/`Disetujui`/`Diedit`/`Ditolak`),
`alasan_keputusan`, `dibuat_pada`, `riwayat` (`tanggal`, `aksi`, `oleh`, `alasan`,
`teks`), `label`.

Perilaku:
- Saran tidak pernah dieksekusi otomatis oleh agen. Eksekusi hanya terjadi setelah
  guru menerima (`setujui` atau `edit`):
  - saran rencana/evaluasi membuat `rencana_pendampingan` 2 minggu;
  - bila payload meminta `kirim_rujukan`, rujukan ke BK dibuat saat itu juga;
  - saran evaluasi dengan rekomendasi `selesai` menutup rencana lama;
  - `tolak` hanya mengubah status + riwayat, tanpa eksekusi.
- `setujui` dan `edit` menyimpan riwayat (`Disetujui`/`Diedit`) dan audit log.
- `edit` wajib `ringkasan` (maksimal 1000 karakter); `alasan` opsional (maksimal 300).
- `tolak` wajib `alasan` (maksimal 300).
- Saran yang sudah diputuskan tidak dapat diputuskan ulang (400).
- Target saran:
  - masalah satu mapel → `GuruMapel` pengampu mapel tersebut;
  - masalah lintas mapel/kehadiran → `WaliKelas` siswa;
  - rujukan ke BK hanya dibuat setelah persetujuan wali.
- Dedupe mencegah saran ganda (termasuk bila guru adalah wali sekaligus guru mapel).
  Tick agen idempoten; evaluasi 2 minggu dibuat sekali setelah tenggat.
- Penjaga kelengkapan membuat pengingat untuk sesi `Selesai` yang absensinya belum
  lengkap.

### Tanya Orbit (AI)

| Method | Path | Akses | Body | Respons |
|--------|------|-------|------|---------|
| POST | `/api/orbit/tanya` | token aktif | `{ "pertanyaan", "student_id"? }` | `{ "jawaban", "label": "Draf AI, periksa dulu" }` |

- `pertanyaan` wajib, maksimal 1000 karakter.
- Tanpa `VIKEY_API_KEY` atau `VIKEY_MODEL`: 503 dengan pesan yang menyebut
  `VIKEY_API_KEY` dan `VIKEY_MODEL`.
- `student_id` opsional: divalidasi ada (404) dan dalam cakupan siswa pengguna (403).
  Bila diisi, jawaban akhir mengembalikan nama siswa asli yang sebelumnya dianonimkan.
- Privasi:
  - semua nama siswa di database diganti `Siswa` sebelum dikirim ke Vikey, lalu nama
    siswa yang dimaksud dikembalikan di jawaban;
  - data konseling tidak pernah diambil untuk prompt; ringkasan akademik/kehadiran/
    status Orbit yang dipakai;
  - server tidak pernah mengubah nilai, absensi, diagnosis, sanksi, atau membuka
    konseling; AI hanya draf, tidak ada pengiriman otomatis;
  - kegagalan HTTP/jaringan Vikey → 502 tanpa membocorkan kunci.
- `student_id` tidak mengirim nama siswa ke prompt; hanya konteks akademik/kehadiran
  yang sesuai cakupan peran.

### Orbit Agent (agen tool-calling + persetujuan)

| Method | Path | Akses | Body | Respons |
|--------|------|-------|------|---------|
| POST | `/api/orbit/agent` | token aktif | `{ "perintah": "..." }` | `AgentResponse` |
| GET | `/api/orbit/agent/{run_id}` | pemilik run | - | `AgentResponse` |
| POST | `/api/orbit/agent/{run_id}/langkah/{step_id}/setujui` | pemilik run | - | `AgentResponse` |
| POST | `/api/orbit/agent/{run_id}/langkah/{step_id}/edit` | pemilik run | `{ "argumen": {...}, "alasan"?: "..." }` | `AgentResponse` |
| POST | `/api/orbit/agent/{run_id}/langkah/{step_id}/tolak` | pemilik run | `{ "alasan": "..." }` (wajib) | `AgentResponse` |

Semua endpoint agen wajib Bearer token sesi aktif, terkena rate limit agen, dan
membalas 503 bila `VIKEY_API_KEY`/`VIKEY_MODEL` kosong. Run milik akun lain ditolak
403; run/langkah yang tidak ada 404.

`AgentResponse`:

```json
{
  "run_id": "run1",
  "status": "MenungguPersetujuan",
  "ringkasan": "...",
  "langkah": [
    {
      "id": "stp1",
      "urutan": 1,
      "nama_tool": "buat_rencana_pendampingan",
      "argumen": { "student_id": "s1", "judul": "...", "deskripsi": "..." },
      "jenis": "Tulis",
      "butuh_persetujuan": true,
      "status": "MenungguPersetujuan",
      "hasil": null
    }
  ],
  "persetujuan": [
    {
      "id": "prs1",
      "langkah_id": "stp1",
      "keputusan": "Setujui",
      "alasan": "",
      "argumen": null,
      "oleh_user_id": "siti",
      "waktu": "29/12/2026 08:00"
    }
  ]
}
```

Status run: `Berjalan`, `MenungguPersetujuan`, `Selesai`, `Ditolak`, `Gagal`. Status
langkah: `Menunggu`, `MenungguPersetujuan`, `Disetujui`, `Ditolak`, `Selesai`, `Gagal`.
`butuh_persetujuan` bernilai `true` untuk semua langkah tulis. `hasil` berisi data JSON
langkah yang sudah dieksekusi atau `null`.

Alur & aturan:
- Planner memanggil Vikey format OpenAI-compatible dengan `tools` (maksimal 6 iterasi);
  bila Vikey menolak `tools` (400/422 yang menyebut tools/function) atau model tidak
  mengembalikan `tool_calls`, server mengulang sekali dengan JSON terstruktur
  `{ "langkah": [{ "tool", "argumen" }] }`.
- Tool tak dikenal atau argumen salah tipe skema membuat run `Gagal` tanpa eksekusi.
  Rencana lebih dari 8 langkah ditolak 400 `"Perintah terlalu kompleks."`.
- Langkah `Baca` dijalankan otomatis dan hasilnya disimpan di `hasil_json`. Begitu
  menemui langkah `Tulis`, executor berhenti: langkah itu `MenungguPersetujuan`, run
  `MenungguPersetujuan`, langkah berikutnya `Menunggu`, dan tabel aplikasi belum berubah.
- `setujui` mengeksekusi langkah tulis dalam satu transaksi SQLite bersama status,
  audit, dan `agent_persetujuan`, lalu melanjutkan langkah berikutnya sampai gate tulis
  berikutnya atau run `Selesai`. Keputusan berulang atau pada langkah yang sudah
  diputuskan membalas 409 `"Langkah sudah diputuskan."` tanpa eksekusi ulang.
- `edit` memvalidasi ulang argumen hasil edit terhadap skema tool dan peran, menyimpan
  keputusan `Edit` beserta `alasan` opsional dan argumen baru, lalu mengeksekusi dengan
  transaksi dan idempotensi yang sama.
- `tolak` wajib `alasan` (kosong 400); langkah menjadi `Ditolak`, run `Ditolak`, langkah
  tersisa tidak dijalankan, dan tidak ada data aplikasi yang berubah.
- Kegagalan aturan bisnis/DB saat eksekusi di-rollback, langkah dan run menjadi `Gagal`,
  dan pesan error internal diganti pesan generik yang aman.
- Privasi: nama siswa diganti alias `S1..Sn` di seluruh prompt dan hasil tool yang
  dikirim ke Vikey; argumen model dipetakan balik ke `student_id` asli sebelum otorisasi.
  Data konseling tidak pernah masuk prompt atau tool baca. Jawaban akhir guru boleh
  memuat nama asli.
- Setiap eksekusi (baca, tulis, dan penolakan) dicatat di `audit_log` dengan aktor asli
  dan `run_id`/`langkah_id` di detail.

Tool registry:

| Tool | Jenis | Peran | Keterangan |
|------|-------|-------|------------|
| `cari_siswa` | Baca | semua | Cari siswa dalam cakupan (`kata_kunci`) |
| `ringkasan_siswa` | Baca | semua | Profil, kehadiran, nilai, status Orbit, rencana |
| `rekap_absensi` | Baca | semua | Rekap kehadiran siswa |
| `nilai_siswa` | Baca | semua | Nilai yang boleh diakses (`student_id`, `mapel?`) |
| `status_orbit` | Baca | semua | Status Orbit, Alpa 14 hari, penurunan nilai |
| `daftar_rencana` | Baca | semua | Rencana dalam cakupan (`student_id?`) |
| `daftar_rujukan` | Baca | semua | Rujukan BK dalam cakupan (`student_id?`) |
| `buat_rencana_pendampingan` | Tulis | semua | Cakupan siswa sesuai peran (`student_id`, `judul`, `deskripsi`) |
| `kirim_rujukan_bk` | Tulis | GuruMapel, WaliKelas | Pengampu/wali siswa (`student_id`, `alasan`, `catatan?`) |
| `usul_koreksi_nilai` | Tulis | GuruMapel | Hanya pengampu mapel (`student_id`, `mapel`, `tugas/uts/uas`, `alasan`) |
| `usul_koreksi_absensi` | Tulis | GuruMapel, Bk | Hanya guru pemilik jadwal; sesi sudah berlangsung (`jadwal_id`, `student_id`, `status`, `alasan`) |
| `usul_catatan_konseling` | Tulis | Bk | Menambah catatan konseling; isi tidak dikirim balik ke model (`student_id`, `topik`, `isi`) |
| `buat_permintaan_koreksi` | Tulis (nonaktif) | semua | Membalas 400 `"Tool belum tersedia."` |

### Ruang BK & konseling

| Method | Path | Akses | Body | Respons |
|--------|------|-------|------|---------|
| GET | `/api/ruang-bk` | hanya `Bk` (403 untuk peran lain) | - | `RuangBkRes` |
| POST | `/api/rencana-pendampingan/{id}/selesai` | guru yang berhak atas siswa rencana | - | `RencanaPendampingan` |
| POST | `/api/bk/konseling` | hanya `Bk` (403 untuk peran lain) | `{ "student_id", "topik", "isi" }` | `Konseling` |

`RuangBkRes`: `rujukan`, `konseling`, `rencana_pendampingan`, `audit_log` (termasuk
entri khusus BK).

`POST /api/bk/konseling` (tambahan backend): menambah catatan konseling. `topik` wajib
(maksimal 200 karakter), `isi` wajib (maksimal 2000 karakter), `student_id` harus ada
(404). `konselor` diisi nama lengkap guru BK yang login. Audit log konseling bertanda
`bk_only` sehingga tidak terlihat non-BK. Isi konseling tidak pernah masuk ke prompt AI.

`POST /api/rencana-pendampingan/{id}/selesai`: mengubah `selesai = true`, `status =
"Selesai"`, dan mencatat `selesai_pada_unix`; idempoten untuk rencana yang sudah
selesai. Akses mengikuti cakupan siswa.

### Admin (token admin, bukan token sesi)

Endpoint ini memerlukan header `Authorization: Bearer <ORBITA_ADMIN_TOKEN>`. Bila
`ORBITA_ADMIN_TOKEN` tidak diset → 503; token salah/kosong → 401. Token admin tidak
pernah dicetak atau dikembalikan.

| Method | Path | Body | Respons |
|--------|------|------|---------|
| POST | `/api/admin/reset-pin` | `{ "username", "pin_baru" }` | `{ "ok": true, "username" }` |
| POST | `/api/admin/demo-clock` | `{ "offset_secs"? }` atau `{ "jam"? }` | `{ "ok": true, "offset_secs", "now_unix", "tanggal", "hari", "jam" }` |

`reset-pin`:
- `username` wajib; `pin_baru` harus 6 digit angka (400).
- Akun tidak ada → 404.
- Menyetel `must_change_pin = 1`, mereset percobaan/lockout, mencabut semua sesi akun
  tersebut, dan mencatat audit log.

`demo-clock`:
- Isi tepat salah satu: `offset_secs` (integer detik) atau `jam` (`HH:MM` WIB, 24 jam).
  Keduanya diisi atau keduanya kosong → 400.
- Mengembalikan offset dan waktu WIB terkini.

## Label & draft

- Semua teks draf AI/template memakai label `Draf AI, periksa dulu`
  (`Nilai.label`, `SaranOrbit.label`, respons Tanya Orbit).
- Ringkasan beranda memakai label `Ringkasan Orbit Agent`.
- Tidak ada auto-send; guru harus memeriksa/menyetujui draf.

## Data seed

Akun contoh:

| Username | PIN | Peran | Wajib ganti PIN |
|----------|-----|-------|-----------------|
| `siti` | `111111` | `GuruMapel`, `WaliKelas` (wali XI-2, mengajar TIK) | tidak |
| `budi` | `222222` | `GuruMapel` (Matematika) | ya |
| `sari` | `333333` | `Bk` (mengajar BK 45 menit) | tidak |

- Siswa XI-2: `s1` Cynthia, `s2` Villa, `s3` Vino, `s4` Kemal, `s5` Aisyah,
  `s6` Bima, `s7` Citra, `s8` Dimas (8 siswa fiktif).
- Jadwal: `j1` TIK XI-2 07:30–08:30 (`g1`, mode `Mengajar`), `j2` Bimbingan Konseling
  XI-2 08:30–09:15 (`g3`, mode `Bk`), `j3` Matematika XI-2 09:15–10:15 (`g2`, mode
  `Mengajar`).
- Riwayat absensi 12 hari: Vino 3 alpa dalam 14 hari terakhir (2 TIK, 1 Matematika).
- Nilai: TIK & Matematika untuk 8 siswa; bobot 40% tugas, 25% UTS, 35% UAS. Nilai TIK
  Vino 78 → 62.9 (turun); Matematika Kemal 80 → 70 (turun 10).
- Status Orbit seed: Vino `PerluTindakLanjut`, Kemal `PerluPerhatian`, Cynthia/Villa
  dan siswa lain `Stabil`. Saran seed: `so1` (Vino, untuk `siti` sebagai wali, rencana +
  rujukan BK), `so2` (Kemal, untuk `budi` sebagai guru Matematika).
- Konseling seed: `c1` (s1), `c2` (s6), hanya terlihat peran BK. Rapor semester Ganjil
  belum disahkan.

## Reset skema database

`SCHEMA_VERSION = 2`. Tabel agen: `agent_run`, `agent_langkah` (indeks
`idx_agent_langkah_run (run_id, urutan)`), `agent_persetujuan`, dan indeks
`idx_agent_run_user (user_id, dibuat_pada_unix)`. Saat membuka database, server memeriksa `PRAGMA user_version`.
Bila berbeda (mis. `server/starlord.db` lama dari STARLORD), semua tabel lama dihapus,
skema Orbita dibuat ulang, lalu data seed diisi ulang. File database tidak perlu dihapus
manual.

## Endpoint lama yang dihapus

Semua endpoint berikut sudah dihapus dan kini dibalas JSON 404 melalui fallback:
`/api/kejadian`, `/api/kasus*`, `/api/tindak-lanjut/*`, `/api/ai/ringkasan`,
`/api/ai/pesan-orang-tua`.

## Test

```powershell
cargo test --manifest-path server/Cargo.toml
cargo check --manifest-path server/Cargo.toml
```

Test mencakup: login/PIN/lockout ganti PIN, endpoint admin & demo clock, reset skema
database lama, seed & status Orbit, cakupan peran jadwal/nilai/rapor, sesi/absensi/
koreksi, isolasi konseling & Ruang BK, Tanya Orbit dengan mock Vikey (anonimisasi nama,
tanpa konseling, restore nama, 503 tanpa env, 502 tanpa bocor kunci), siklus Orbit Agent
(setujui/edit/tolak, rencana/rujukan, dedupe, evaluasi 2 minggu, penjaga kelengkapan),
serta endpoint lama/error JSON. Tahap E menambah suite `orbit_agent_ai.rs` untuk agent
tool-calling, approval gate, otorisasi peran, alias siswa, isolasi konseling, error
Vikey, fallback JSON, dan rate limit. Test unit di `server/src/main.rs` memeriksa
prioritas env `PORT` atas `ORBITA_ADDR`/`STARLORD_ADDR` dan default `0.0.0.0:8787`.
