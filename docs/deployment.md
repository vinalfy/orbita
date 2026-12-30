# Deployment Orbita (Hosting Online)

Panduan menjalankan server Orbita (`starlord-server`, Axum + SQLite) sebagai layanan
online di belakang HTTPS. Semua data aplikasi bersifat fiktif; jangan isi data siswa
atau sekolah asli. Server adalah satu-satunya pihak yang memegang `VIKEY_API_KEY`;
klien desktop/Android tidak pernah memanggil Vikey dan tidak menyimpan key.

## Ringkasan arsitektur

- Satu container/server menjalankan `starlord-server` di port internal `8787`.
- Reverse proxy HTTPS (Caddy, Nginx, atau platform seperti Render/Railway/Fly/VPS)
  meneruskan trafik ke port tersebut. Jangan membuka HTTP polos langsung ke internet.
- Database SQLite disimpan di volume persisten yang di-mount ke `/data`
  (`ORBITA_DB=/data/orbita.db`).
- **Hanya satu instance.** SQLite dan token sesi in-memory tidak dibagi antar instance;
  jangan jalankan lebih dari satu replika atau autoscaling horizontal. Restart server
  membuat semua pengguna logout (token sesi hilang), tetapi data di `/data` tetap ada.
- CORS tidak diperlukan karena klien desktop/Android memakai HTTP native (reqwest).
  Allowlist origin baru ditambahkan bila kelak ada versi web.
- Rate limit memakai `ConnectInfo` (alamat peer TCP) untuk batas per-IP, bukan header
  `X-Forwarded-For`. Di belakang reverse proxy, batas per-IP akan melihat alamat proxy;
  batas per-akun tetap bekerja. Jangan percaya `X-Forwarded-For` dari klien langsung.

## Env yang diisi lewat dashboard secrets hosting

Isi semua env berikut dari menu secrets/environment hosting (Render, Railway, Fly,
Docker secrets, atau file `.env` host yang tidak di-commit). Jangan menaruhnya di
Dockerfile, compose literal, workflow, image, atau repo.

| Env | Wajib | Default | Arti |
|-----|-------|---------|------|
| `VIKEY_API_KEY` | ya untuk fitur AI | kosong | Kunci API Vikey. Hanya dibaca server saat runtime lewat `std::env::var`. Tidak pernah dicetak, ditulis ke database/log, atau dikirim ke klien. Bila kosong, fitur AI membalas 503 |
| `VIKEY_MODEL` | ya untuk fitur AI | kosong | ID model Vikey (tanpa default; ambil dari `GET /v1/models`). Bila kosong, fitur AI membalas 503 |
| `VIKEY_BASE_URL` | opsional | `https://api.vikey.ai/v1` | Base URL API Vikey |
| `ORBITA_ADMIN_TOKEN` | ya untuk endpoint admin | kosong | Bearer token acak untuk `/api/admin/reset-pin` dan `/api/admin/demo-clock`. Tidak pernah dicetak/dikembalikan. Bila kosong, endpoint admin membalas 503 |
| `ORBITA_DB` | disarankan | `server/starlord.db` (di Docker `/data/orbita.db`) | Path file SQLite di volume persisten `/data` |
| `PORT` | di hosting yang menyuntikkan port | kosong | Bila diisi, server bind ke `0.0.0.0:$PORT` dan menang atas `ORBITA_ADDR`/`STARLORD_ADDR`. Tanpa `PORT`, default `0.0.0.0:8787` |
| `ORBITA_DEMO_OFFSET_SECS` | opsional | `0` | Offset demo clock dalam detik |

`ORBITA_ADDR` / `STARLORD_ADDR` tetap didukung untuk lokal, tetapi diabaikan bila
`PORT` diisi. `VIKEY_API_KEY` dan `VIKEY_MODEL` wajib keduanya agar Tanya Orbit dan
Orbit Agent aktif; fitur deterministik lain (absensi, nilai, rapor, Saran Orbit)
tetap berjalan tanpa AI.

Contoh env tanpa nilai rahasia ada di `server/.env.example`.

## Langkah deploy singkat

1. **Build image** dari root repo:
   ```powershell
   docker build -t orbita-server:latest .
   ```
   Image multi-stage: build release `starlord-server` di tahap Rust, lalu runtime
   `debian:bookworm-slim` + `ca-certificates`, user non-root `orbita`, `EXPOSE 8787`,
   `VOLUME /data`, `ORBITA_DB=/data/orbita.db`, healthcheck `GET /api/health`.
2. **Siapkan secrets** di dashboard hosting (atau file `.env` host saat memakai
   compose): `VIKEY_API_KEY`, `VIKEY_MODEL`, `ORBITA_ADMIN_TOKEN`; opsional
   `VIKEY_BASE_URL`, `ORBITA_DEMO_OFFSET_SECS`. Untuk compose:
   ```powershell
   docker compose up -d --build
   ```
   Compose membaca nilai dari shell host/`.env` root dan hanya mem-bind port ke
   `127.0.0.1:8787` (lihat `docker-compose.yml`).
3. **Mount volume persisten** ke `/data` (compose sudah membuat volume `orbita_data`).
   Tanpa volume, database hilang setiap deploy ulang.
4. **Pasang reverse proxy HTTPS** di depan port `8787`:
   - Caddy cukup `reverse_proxy 127.0.0.1:8787` untuk domain Anda (TLS otomatis).
   - Nginx: `proxy_pass http://127.0.0.1:8787;` dengan sertifikat TLS (mis. certbot).
   - Platform PaaS: arahkan port layanan ke `$PORT` atau `8787`, lalu aktifkan HTTPS.
5. **Healthcheck** publik `GET /api/health` harus membalas
   `{"ok":true,"app":"orbita-server"}`. Docker healthcheck memakai endpoint yang sama.
6. **Arahkan klien** ke domain HTTPS hosting. Alamat default dikompilasi di
   `src/api.rs` (`DEFAULT_SERVER_URL = "https://orbita.example.com"`, masih placeholder
   `orbita.example.com`); ganti dengan domain hosting Anda sebelum build rilis klien.
   Pengguna juga bisa mengubah alamat server di layar login. Alamat publik wajib
   HTTPS; `http://` hanya diizinkan untuk `127.0.0.1`, `localhost`, dan `10.0.2.2`
   (pengembangan lokal).

## Deploy per platform (langkah persis)

Konfigurasi siap pakai di root repo:

| Platform | File konfigurasi | Catatan |
|----------|------------------|---------|
| Render | `render.yaml` (Blueprint) | Disk 1 GB di `/data`, plan minimal Starter |
| Railway | `railway.json` | Builder Dockerfile, 1 replica; volume ditambah di dashboard |
| Fly.io | `fly.toml` | 1 machine, volume `orbita_data` di `/data`, region `sin` |
| VPS | `Dockerfile` + `docker-compose.yml` | Reverse proxy Caddy/Nginx |

Rahasia tidak pernah ditulis di file-file tersebut: diisi dari dashboard secrets,
`fly secrets`, atau `.env` host yang tidak di-commit.

### 0. Push ke GitHub (sekali saja)

Repo lokal belum punya remote. Buat repo **kosong** (private, tanpa README) di GitHub,
lalu dari root repo:

```powershell
git remote add origin https://github.com/<akun>/<nama-repo>.git
# Opsi A: deploy langsung dari branch fitur
git push -u origin feat/orbit-agent-hosting
# Opsi B (disarankan): masukkan semua commit ke master lalu push master
git checkout master
git merge --ff-only feat/orbit-agent-hosting
git push -u origin master
git checkout feat/orbit-agent-hosting
```

Pada dashboard platform, pilih branch yang berisi `render.yaml`/`railway.json`/
`fly.toml` (semua ada di `feat/orbit-agent-hosting` dan ikut ke `master` pada Opsi B).
Bila platform memakai default branch repo, jalankan Opsi B atau ubah default branch
di GitHub (Settings -> General -> Default branch).

### 1. Render (Blueprint)

1. Login ke dashboard Render -> **New** -> **Blueprint**.
2. Pilih repo GitHub tadi; Render membaca `render.yaml` di root.
3. Isi secret yang diminta (`sync: false`): `VIKEY_API_KEY`, `VIKEY_MODEL`,
   `ORBITA_ADMIN_TOKEN`. Jangan mencetak/menempel nilainya ke chat atau commit.
4. Pastikan disk `orbita-data` terpasang di `/data` dan plan minimal **Starter**
   (disk persisten tidak tersedia di free plan).
5. Klik **Apply**. Render menyuntikkan env `PORT`; server otomatis bind ke
   `0.0.0.0:$PORT`.
6. Tunggu healthcheck `GET /api/health` membalas
   `{"ok":true,"app":"orbita-server"}`. URL publik: `https://<nama-service>.onrender.com`.

Alternatif tanpa Blueprint: **New** -> **Web Service** -> pilih repo -> Runtime
**Docker**, Dockerfile `./Dockerfile`, Health Check Path `/api/health`, Disk mount
`/data` ukuran 1 GB, lalu tambahkan env di atas (secret di dashboard).

Penting: hanya satu instance; jangan menambah instance/replica. Restart membuat semua
sesi logout (data di disk tetap).

### 2. Railway

1. Dashboard Railway -> **New Project** -> **Deploy from GitHub repo** -> pilih repo
   dan branch.
2. Railway membaca `railway.json` (builder DOCKERFILE, healthcheck `/api/health`,
   1 replica).
3. Tambah Volume: service -> **Settings** -> **Volumes** -> **Add Volume**, mount
   path `/data`.
4. Buka service -> **Variables**, isi:
   - `ORBITA_DB=/data/orbita.db`
   - `PORT=8787`
   - `VIKEY_API_KEY`, `VIKEY_MODEL`, `ORBITA_ADMIN_TOKEN` (secret, isi di dashboard)
   - opsional `VIKEY_BASE_URL=https://api.vikey.ai/v1`,
     `ORBITA_DEMO_OFFSET_SECS=0`
5. **Settings** -> **Networking** -> **Generate Domain**; pastikan target port `8787`.
6. Deploy, lalu cek `https://<domain>.up.railway.app/api/health`.
7. Jangan menaikkan replica di atas 1; volume Railway hanya terpasang di satu service
   dan satu region.

CLI opsional: `npm i -g @railway/cli`, `railway login`, `railway link`, lalu
`railway variables --set "ORBITA_DB=/data/orbita.db" --set "PORT=8787"`. Untuk secret,
lebih aman lewat dashboard atau prompt aman agar tidak tersimpan di riwayat shell.

### 3. Fly.io

1. Install flyctl dan login:
   ```powershell
   iwr https://fly.io/install.ps1 -useb | iex
   fly auth login
   ```
2. Edit `fly.toml`: ganti `app = "orbita-server"` dengan nama unik dan pilih
   `primary_region` (mis. `sin`).
3. Buat volume di region yang sama:
   ```powershell
   fly volumes create orbita_data --region sin --size 1
   ```
4. Set secret tanpa menaruh nilai di argumen perintah:
   ```powershell
   $sec = Read-Host "VIKEY_API_KEY" -AsSecureString
   $env:VIKEY_API_KEY = [System.Net.NetworkCredential]::new("", $sec).Password
   $mod = Read-Host "VIKEY_MODEL"
   $admSec = Read-Host "ORBITA_ADMIN_TOKEN" -AsSecureString
   $env:ORBITA_ADMIN_TOKEN = [System.Net.NetworkCredential]::new("", $admSec).Password
   @"
   VIKEY_API_KEY=$env:VIKEY_API_KEY
   VIKEY_MODEL=$mod
   ORBITA_ADMIN_TOKEN=$env:ORBITA_ADMIN_TOKEN
   "@ | fly secrets import
   Remove-Item Env:VIKEY_API_KEY, Env:ORBITA_ADMIN_TOKEN
   ```
5. Deploy dan cek:
   ```powershell
   fly deploy
   fly status
   Invoke-RestMethod "https://<app>.fly.dev/api/health"
   ```
6. Konfigurasi ini sengaja satu machine (`min_machines_running = 1`,
   `max_machines_running = 1`, `auto_stop_machines = "off"`); jangan jalankan
   `fly scale count 2` karena volume SQLite hanya ada di satu region.

### 4. VPS (Docker Compose + Caddy/Nginx)

1. Install Docker + compose plugin + git di VPS (contoh Ubuntu):
   ```bash
   sudo apt-get update
   sudo apt-get install -y docker.io docker-compose-v2 git
   sudo systemctl enable --now docker
   ```
2. Clone repo dan buat `.env` root berisi secret (mode 600, tidak di-commit):
   ```bash
   git clone -b feat/orbit-agent-hosting https://github.com/<akun>/<nama-repo>.git orbita
   cd orbita
   cat > .env <<'EOF'
   VIKEY_API_KEY=isi-di-sini
   VIKEY_MODEL=isi-di-sini
   ORBITA_ADMIN_TOKEN=isi-di-sini
   EOF
   chmod 600 .env
   docker compose up -d --build
   ```
3. Pasang reverse proxy HTTPS di depan `127.0.0.1:8787`:
   - Caddy (`/etc/caddy/Caddyfile`):
     ```
     orbita.sekolah.example {
         reverse_proxy 127.0.0.1:8787
     }
     ```
     lalu `sudo systemctl reload caddy`.
   - Nginx:
     ```
     server {
         listen 443 ssl http2;
         server_name orbita.sekolah.example;
         ssl_certificate /etc/letsencrypt/live/orbita.sekolah.example/fullchain.pem;
         ssl_certificate_key /etc/letsencrypt/live/orbita.sekolah.example/privkey.pem;
         location / {
             proxy_pass http://127.0.0.1:8787;
         }
     }
     ```
     lalu `sudo nginx -t && sudo systemctl reload nginx`.
4. Firewall hanya buka 22/80/443; jangan buka port 8787 ke publik.
5. Cek `curl https://orbita.sekolah.example/api/health`.

## Setelah deploy di platform mana pun

- Ganti alamat server di klien: ubah `DEFAULT_SERVER_URL` di `src/api.rs` ke domain
  hosting (atau arahkan pengguna mengubahnya di layar login), lalu build ulang klien.
- Login uji dengan akun demo (`siti/111111`), buka Beranda, pastikan Kotak Orbit
  menampilkan komposer perintah dan Rencana Aksi berjalan (bila secret AI terisi).
- Cek endpoint tanpa sesi: `GET /api/health` -> `{"ok":true,"app":"orbita-server"}`.
- Untuk fitur AI: pastikan `VIKEY_API_KEY` dan `VIKEY_MODEL` terisi; bila kosong
  endpoint AI membalas 503, fitur deterministik tetap jalan.
- Rotasi key kapan pun lewat secrets platform lalu redeploy/restart.

## Reverse proxy & HTTPS

- Terminasi TLS di reverse proxy; container mendengar HTTP polos hanya di jaringan
  internal/localhost.
- Aplikasi tidak membaca `X-Forwarded-For`/`X-Forwarded-Proto`; rate limit IP
  memakai alamat peer (`ConnectInfo`). Bila butuh batas per-IP klien asli di belakang
  proxy, tambahkan allowlist proxy tepercaya di kode server terlebih dahulu.
- Batas laju saat ini (jendela 60 detik, in-memory per instance): Tanya Orbit
  20 permintaan/akun dan 60/IP; Orbit Agent 10 permintaan/akun dan 30/IP. Melampaui
  batas membalas 429 dengan `Retry-After`.

## Rotasi key

1. Cabut/rotasi key lama di dashboard Vikey, buat key baru.
2. Perbarui `VIKEY_API_KEY` di secrets hosting (jangan lewat chat, commit, atau
   argumen build).
3. Redeploy/restart server. Server membaca env saat mulai.
4. Verifikasi `GET /api/health` sehat dan fitur AI berjalan (permintaan tanpa env
   lengkap akan 503; kegagalan Vikey menjadi 502 generik tanpa potongan key).
5. Bila `ORBITA_ADMIN_TOKEN` pernah bocor, ganti dengan nilai acak baru dan restart.

Jangan pernah mencetak isi `.env` atau key ke log/issue. File `.env`, `*.key`,
`*.pem`, `*.p12`, dan database sudah di-ignore di `.gitignore`.

## Keamanan operasional

- Akun demo memiliki PIN publik: `siti/111111`, `budi/222222`, `sari/333333`. Untuk
  pemakaian bersama, reset PIN lewat `POST /api/admin/reset-pin` (Bearer
  `ORBITA_ADMIN_TOKEN`) agar pengguna wajib mengganti PIN saat login pertama.
- Semua data seed fiktif; jangan memasukkan data siswa/sekolah asli.
- Database dengan versi skema lama direset otomatis lalu di-seed ulang; backup file
  `/data/orbita.db` bila perlu sebelum upgrade.
- Orbit Agent hanya mengusulkan langkah; aksi tulis menunggu persetujuan guru dan
  tercatat di audit log. Catatan konseling tidak pernah dikirim ke Vikey.
- Jangan menaruh `VIKEY_API_KEY` di `src/`, `assets/`, `Dioxus.toml`, variabel build
  klien, Dockerfile, `docker-compose.yml`, atau workflow CI.
