# Orbita - Spesifikasi Desain (Frontend)

Aplikasi Android-first (pratinjau desktop) untuk staf sekolah dengan tiga peran:
**Guru Mapel**, **Wali Kelas**, dan **BK**. Satu akun dapat memiliki beberapa peran;
daftar peran selalu berasal dari server.

## Prinsip

- **Monokrom wireframe fungsional.** Latar putih, teks hitam, garis abu netral.
  Tidak ada warna aksen, gradien, bayangan dekoratif, ilustrasi, atau font kustom.
- **Satu tema terang.** Tidak ada pengalih tema atau mode gelap.
- **Status tanpa warna.** Status dibedakan lewat label teks, tebal/tipe garis
  (solid, putus-putus, ganda), garis bawah, atau isian hitam/putih.
- **Kontras teks minimal 4,5:1.**
- **Target sentuh minimal 44 px** (tombol utama 48 px), fokus terlihat
  (`outline: 3px solid #111`).
- **Mobile-first**, tanpa overflow horizontal di layar sempit; shell dibatasi
  lebar 560 px pada pratinjau desktop.
- **Bahasa Indonesia konsisten**, tanpa em dash di teks UI.

## Token (`assets/main.css`)

Semua warna, spasi, radius, garis, ukuran kontrol, dan durasi gerak memakai
variabel CSS di `:root`:

| Kelompok | Token utama |
| --- | --- |
| Warna | `--color-bg` `#ffffff`, `--color-text` `#111111`, `--color-text-muted` `#555555`, `--color-border-soft` `#d4d4d4`, `--color-border` `#767676`, `--color-surface-muted` `#f2f2f2`, `--color-inverse-bg` `#111111`, `--color-inverse-text` `#ffffff` |
| Spasi | `--space-1` 4px sampai `--space-8` 32px |
| Radius | `--radius-sm` 4px, `--radius-md` 8px, `--radius-lg` 12px, `--radius-pill` 999px |
| Garis | `--border-width` 1px, `--border-width-strong` 2px, `--border-width-heavy` 3px |
| Kontrol | `--touch-target` 44px, `--control-height` 48px |
| Gerak | `--speed` 150ms, `--ease` `cubic-bezier(0.2, 0, 0, 1)`; dinonaktifkan saat `prefers-reduced-motion` |

## Tipografi

Font sistem: `system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif`.
Ukuran dasar 15px, line-height 1.5; judul layar 22px tebal 800; angka memakai
`font-variant-numeric: tabular-nums`.

## Peran dan Navigasi

- Peran: `GuruMapel`, `WaliKelas`, `Bk`.
- Bottom navigation dibentuk dari `menu_for(roles)` dengan urutan:
  **Beranda**, **Jadwal**, **Kelas Wali** (hanya jika `WaliKelas`),
  **Ruang BK** (hanya jika `Bk`).
- Tidak ada FAB global "Catat kejadian".
- Menu profil menampilkan nama + gelar dan seluruh peran akun.
- Layar: Masuk, Ganti PIN, Beranda, Jadwal, Sesi Kelas, Siswa, Detail Siswa
  (tab Ringkasan, Absensi, Nilai, Rapor, Catatan), Kelas Wali, Ruang BK,
  Saran Orbit.
- Navigasi memakai back-stack + overlay; tombol Back Android menutup overlay
  lebih dulu, lalu kembali, lalu konfirmasi keluar saat di layar akar.

## Batas Akses

- Login dengan `must_change_pin: true` memaksa layar Ganti PIN sebelum layar lain.
- Isi catatan konseling hanya diambil dan dirender di layar Ruang BK saat
  peran BK dan mode BK. Tab Catatan di Detail Siswa hanya menampilkan tindak
  lanjut, tidak pernah isi konseling.
- Tab dan aksi Detail Siswa mengikuti peran akun dan konteks aktif (mode mengajar
  vs mode BK).
- Wali Kelas dapat membaca nilai semua mapel di kelasnya; nilai mapel lain
  hanya baca dan koreksi diminta ke guru mapel ("Minta koreksi").
- Wali Kelas mengesahkan rapor ("Sahkan rapor").

## Komponen Utama

- **Badge status** (`badge--outline|solid|dashed|double|underlined`): pola garis
  dan isian, selalu berlabel teks.
- **Kartu jadwal**: `akan-datang` garis solid 1px; `berlangsung` garis tebal 3px
  dan judul bergaris bawah; `selesai` garis putus-putus dengan latar abu muda dan
  hanya bisa dilihat.
- **Kontrol segmen absensi** 5 pilihan (Belum dicek, Hadir, Izin, Sakit, Alpa);
  pilihan aktif berisian hitam dengan teks putih.
- **Kartu saran Orbit** dengan ringkasan, status, dan aksi Setujui / Edit / Tolak;
  tolak dan koreksi wajib alasan.
- **Grafik nilai** batang monokrom (Tugas, UTS, UAS) dan daftar nilai akhir.
- **Formulir**: input tinggi 48px, font 16px, fokus outline tebal; PIN 6 digit.

## Validasi Klien

- PIN harus 6 digit angka; konfirmasi PIN baru harus cocok.
- Alasan wajib pada koreksi absensi, koreksi nilai, permintaan koreksi, dan
  penolakan saran Orbit.
- Nilai tugas/UTS/UAS harus angka 0-100 bila diisi.
- Pesan error dari server ditampilkan apa adanya; tidak ada data dummy pengganti.

## Status Layar

Setiap alur menyediakan keadaan memuat (spinner/garis memuat), kosong (kotak
putus-putus dengan judul dan penjelasan), galat (kotak garis putus-putus dengan
tombol "Coba lagi" bila relevan), dan berhasil (snackbar hitam-putih).

## Kontrak Server

Endpoint yang dipakai frontend dan endpoint baru yang diasumsikan dicatat di
`docs/api-contract.md`.
