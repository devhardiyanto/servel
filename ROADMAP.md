# Kova Roadmap

Kova (dulu **Servel**, berganti nama di v3.0.0). Status per versi. Item yang sudah rilis tetap dicatat supaya keputusan desainnya bisa ditelusuri; item yang sudah selesai atau usang di bagian lama diringkas dan diberi rujukan versi. Pekerjaan yang masih terbuka ada di [Status per 22 November 2026](#status-per-22-november-2026) di akhir file.

## v1.6.0 — WSL containers (Windows)

Tujuan: di Windows, Servel menjalankan service tanpa Docker Desktop dan tanpa distro Linux tambahan, memakai engine container bawaan WSL (`wslc.exe`, WSL ≥ 3.0.1).

### Selesai

- **Abstraksi runtime** (`src-tauri/src/runtime/`): satu pintu untuk status, stats, start, stop. Command Tauri, tray, dan loop polling tidak lagi memanggil `docker` langsung.
- **Backend WSLC** (`runtime/wslc.rs`):
  - Orkestrasi imperatif per service: `volume create` → `run -d` / `start` / `stop`, karena WSLC belum punya `compose` maupun endpoint Docker API.
  - Semua pemanggilan `wslc` diserialkan dan error transien (`ERROR_SHARING_VIOLATION`, `ERROR_ALREADY_EXISTS`) di-retry.
  - Spec hash per container disimpan di `wslc-state.json`; container di-recreate hanya bila definisinya berubah. Data tetap aman di named volume.
  - Container `servel_*` yang dibuat di luar Servel diadopsi apa adanya, tidak di-recreate.
  - Stop tidak menghapus container (beda dengan `compose down`).
  - Port di-bind ke `127.0.0.1`.
- **Pemilihan engine**: config `containerRuntime` = `auto` | `wslc` | `docker` (config v5). `auto` memilih WSLC hanya bila Docker tidak terpasang, supaya instalasi lama tidak pindah storage diam-diam.
- **CLI `servel`** (`assets/cli/`): versi umum dari skrip manual `servel.ps1`. Berisi `preflight`, `list`, `up`, `down`, `status`, `logs`, `shell`, dan `restore`.
  - Dipasang ke PATH user oleh installer NSIS lewat `install-path.ps1`, yang menulis registry dengan nilai yang tidak di-expand. Saat uninstall, entri PATH dihapus lagi.
  - Spec hash identik dengan aplikasi (dikunci oleh golden test), dan state `wslc-state.json` dipakai bersama, jadi CLI dan aplikasi bisa dipakai bergantian.
  - Kompatibel dengan Windows PowerShell 5.1 (escape kutip ganda untuk mode legacy) dan pwsh 7.
- **phpvm/fnm opsional**: Onboarding hanya mewajibkan engine container; mise dideteksi dan ditampilkan (integrasi penuh di v1.7).
- **Prasyarat**: deteksi versi WSL, versi wslc, dan peringatan bila Servel berjalan elevated (sesi WSLC terpisah per elevation).
- **UI**:
  - Onboarding, banner Dashboard, dan Settings → Container engine menjadi engine-neutral, termasuk tombol pindah ke WSL containers satu klik.
  - Tema "soft": netral kebiruan, border translucent, aksen pastel, skala radius, Inter untuk UI dan mono hanya untuk data.

### Verifikasi di Windows

- Terverifikasi di WSL 3.0.5: bentuk NDJSON `wslc container list --all --format json` dan `wslc stats --format json` (fixture di `src-tauri/src/runtime/fixtures/`); `wslc stop -t 30` (21 November 2026, v3.8.0).
- CLI di PowerShell: dicatat lulus pada uji v2.5–v2.7 dan uji rc.1/rc.2 (alias `servel`, `kova.exe`).
- Masih terbuka (prioritas rendah, lihat status terbaru): `wslc remove -f` saat definisi service berubah, dan apakah `.wslconfig` memengaruhi VM WSLC.

### Batasan yang diketahui (masih berlaku per v3.15.4)

- WSLC: tidak ada network antar-container (Docker memakai `servel_default`). Service diakses dari host lewat `127.0.0.1`. Sejak v3.15.3 Docker juga mem-publish port di `127.0.0.1` saja.
- WSLC: tidak ada restart policy, jadi service hidup kembali saat Kova auto-start, bukan saat Windows boot (Docker memakai `restart: unless-stopped`).
- Data Docker Desktop tidak dimigrasikan otomatis (Import from Docker dihapus di v3.0.0-rc.1).

## v1.7.0 — mise sebagai version manager

Disetujui: cakupan terpisah dari v1.6; Servel boleh mengganti versi per project lewat UI.

### Temuan dari mesin pengguna (Windows, mise 2026.11.2)

- mise mengelola **PHP dan Node** di Windows (php 8.3.33 / 8.3.35 / 8.5.11, node 20 / 22 / 24).
- Sumber versi bisa **berbeda per tool dalam satu project**. Contoh di `acme-api`: node dari `C:\dev\acme\mise.toml`, php dari global `~\.config\mise\config.toml`.
- Config berlaku **ke subfolder**: root project ≠ lokasi config.

### Selesai

- **`src-tauri/src/mise.rs`**:
  - mise dijalankan dengan cwd = project aktif (atau home untuk konteks Global); hanya output `--json` yang di-parse.
  - Fixture output asli: `ls --current`, `ls --installed php`, `--version` dengan banner.
- **Dispatch**: `php_*` / `node_*` (list, active, switch, install, hook) memakai mise bila provider = mise. Kartu Dashboard dan menu tray otomatis ikut.
- **Mengganti versi** (`plan_use`, diuji unit):
  - Global → `mise use -g`.
  - Project → `mise use --path <file yang sedang berlaku>`.
  - Tool yang masih dari global memicu dialog "Pin in this project / Change global". Pin ditulis ke config project yang **sudah** dipakai tool lain (mis. `C:\dev\acme\mise.toml`), bukan file baru di subfolder; `mise.toml` di root project hanya dibuat bila belum ada config project sama sekali.
- **Ketahanan**:
  - Error "not trusted" memunculkan banner dengan tombol Trust (`mise trust <file>`).
  - Settings menyediakan Reshim / Clear cache / Doctor.
  - Error mise tampil apa adanya; baris WARN (mis. notifikasi update) diabaikan.
  - Validasi versi menolak apa pun selain angka bertitik.
- **Config v6**: `projects`, `activeProjectId`, `versionProvider` (`auto` | `mise` | `legacy`). `watchedPath` lama dimigrasikan menjadi project pertama.
- **UI**:
  - Dashboard: bar "Versions for" (Global / project) dan label sumber versi di kartu PHP/Node.
  - Settings → PHP & Node: pemilih provider, info mise, aksi pemulihan, daftar project (tambah lewat dialog folder).
  - Onboarding: satu kartu mise menggantikan phpvm + fnm.

- **SQL Server dihapus** dari daftar service (image ~1.5 GB, jarang dipakai); id `sqlserver` dibuang dari profil tersimpan saat migrasi config.
- **Log tidak lagi menandai progress sebagai error**: `wslc`, `mise`, dan `docker compose` menulis progress (pull, install) ke stderr. Baris itu kini tampil sebagai output biasa; hanya pesan kegagalan final yang ditandai error.
- Tab Logs: PHP / Node / mise (menggantikan phpvm / fnm).

### Terverifikasi di Windows (2026-11-10)

- Onboarding: WSL containers + mise terdeteksi (2/2 ready).
- Container buatan `servel.ps1` diadopsi apa adanya dan di-start lewat `wslc start`; service baru dibuat dengan `volume create` + `run` (pull image berjalan).

### Verifikasi di Windows

- `mise install` dan `mise use --path` dari aplikasi dicakup test case TC-E1, TC-E2, TC-E5 (`docs/testing/test-cases.md`); belum dijalankan di putaran 1.
- Pesan "not trusted" kini ditangani banner **Trust** di Runtimes (`src/components/RuntimeTools.vue`), tetapi belum punya test case sendiri.

## v1.8.0 — data & kesehatan service

### Selesai

- **Readiness check** (`runtime/readiness.rs`):
  - Probe di dalam container: `mysqladmin ping`, `pg_isready`, `redis-cli ping`, `mongosh` ping, `rabbitmq-diagnostics ping`, health MinIO.
  - Status "up" baru dikirim setelah probe lolos; hasilnya di-cache sampai container berhenti.
  - Exit 126/127 (tool tidak ada di image) dan batas 120 dtk dianggap siap.
- **Restore database** (`runtime/restore.rs`, Settings → Services):
  - Start service, tunggu readiness, salin dump, lalu jalankan `mysql` / `psql -v ON_ERROR_STOP=1`.
  - WSLC: `container cp` ke `/tmp/` dengan cwd folder file, fallback stdin. Docker: `docker cp`.
- **Import from Docker** (`runtime/migrate.rs`):
  - MySQL: dump semua database kecuali database sistem.
  - PostgreSQL: `pg_dump -C` per database (bukan `pg_dumpall`, yang memuat `CREATE ROLE postgres`).
  - Hasil dump di-restore ke WSLC; file dump sementara dihapus.

### Verifikasi

- Restore `.sql` nyata: dicakup TC-W4 / TC-L7, belum dijalankan.
- Import from Docker: usang, fitur dihapus di v3.0.0-rc.1 (E1).

## v1.9.0 — project sebagai pusat

### Selesai

- `Project.profileId`: memilih project di Dashboard juga menerapkan profil service-nya. Hanya selection yang berubah; container yang jalan tidak di-stop.
- CLI `servel use <tool> <versi> [--global]` (target sama dengan `plan_use`), `servel projects` (read-only).

- Menautkan Sites ke project: selesai di v2.2.0 (keduanya dilebur menjadi Projects).

## v2.0.0 — default baru

### Selesai

- **WSL containers default di Windows** (`runtime::resolve`): Auto memilih WSLC kecuali Docker masih menyimpan container `servel_*`. Daemon Docker yang mati / sisa `docker.exe` tidak lagi menahan pengguna di Docker; data yang mungkin masih ada di sana bisa diambil lewat Import from Docker (fitur itu dihapus di v3.0.0-rc.1). Resolusi ulang hanya saat preferensi berubah, supaya simpan config tidak menunggu `docker ps`.
- **mise di macOS/Linux**: modul `mise` sudah lintas platform (HOME, PATH login shell); ditambah test path Unix.
- Clippy bersih tanpa warning.

### Tidak bisa dikerjakan dari sisi kode (masih berlaku per v3.15.4)

- **Code signing Windows / notarization macOS**: butuh sertifikat Authenticode dan akun Apple Developer milik maintainer. Setelah tersedia, rahasianya cukup ditambahkan ke workflow `release`.
- **`wslc compose` / endpoint Docker API**: menunggu Microsoft ([microsoft/WSL#40948](https://github.com/microsoft/WSL/issues/40948), [#40976](https://github.com/microsoft/WSL/issues/40976)). Servel tidak bergantung pada keduanya.

## Rilis

v1.6–v1.9 tidak dirilis terpisah. Tag `v2.0.0` menghasilkan satu rilis yang mencakup semuanya; changelog otomatis disusun dari `v1.5.0..v2.0.0`. Catatan rilis: `docs/releases/v2.0.0.md`.

## v2.1.0 — update dari dalam aplikasi

**Selesai**

- `tauri-plugin-updater`: command `update_check` / `update_install`, progress lewat event `update-progress`, restart setelah pasang.
- Settings → About: tombol **Update sekarang** dengan progress. Pengecekan GitHub API lama dipertahankan sebagai cadangan (banner "Buka halaman rilis") bila updater gagal.
- `release.yml`: tanda tangan file update + `latest.json` diunggah ke release; gagal lebih awal bila pubkey masih penanda atau secret belum ada.
- `build.yml`: build PR tidak menandatangani (`createUpdaterArtifacts: false`).
- Target bundle `app` ditambahkan supaya macOS menghasilkan `.app.tar.gz` untuk updater.

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- Alur ujung ke ujung: v2.1.0 terpasang → rilis berikutnya dipublish → Update sekarang → restart ke versi baru (Windows, macOS, AppImage).
- `latest.json` memuat keempat target (Windows, macOS arm64/x64, Linux) setelah matrix release selesai.
- Hook NSIS (PATH `servel`) tetap berjalan saat installer dipanggil oleh updater.

**Batasan**

- v2.0.0 → v2.1.0 tetap install manual; updater berlaku mulai v2.1.
- Private key updater hilang = pengguna terpasang tidak bisa auto-update lagi.
- Bukan code signing: SmartScreen/Gatekeeper tetap muncul.

## v2.2.0 — project dijalankan di localhost

**Selesai**

- Satu daftar **Projects** (Settings → Projects): folder, profil service, perintah dev server, port tetap, auto-start. Daftar "Projects" di PHP & Node dilebur ke sini.
- Deteksi jenis project → usulan perintah dan port: Laravel, Lumen, WordPress, Drupal, PHP polos, Vite (Vue/React/Svelte), Next, Nuxt, Angular, Node lain, Go (`air` bila ada). Package manager dari lockfile.
- Start/Stop/Open/Log per project. Perintah dijalankan lewat shell di folder project dengan environment `mise env --json`, jadi versi mengikuti `mise.toml`. Env `PORT` selalu di-set.
- Status: starting → running (port menjawab) / port tidak menjawab setelah 90 dtk / exited (exit code + baris output terakhir).
- Stop mematikan seluruh pohon proses (`taskkill /T /F` di Windows, process group di Unix). Semua dev server dihentikan saat Servel keluar.
- **Fitur domain `.test` dihapus** (hosts, reverse proxy Caddy, sertifikat lokal). Site lama dipindah ke Projects (domain menjadi nama, port dipertahankan, folder dipilih ulang). Banner di Projects menawarkan pembersihan blok hosts dan sertifikat lama.
- Config v7; dependensi unduh/ekstrak Caddy dicabut.
- CLI: `servel projects` menampilkan URL localhost tiap project.

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- Start/Stop sungguhan: `cmd /S /C` dengan perintah berisi tanda kutip, dan `taskkill /T /F` membebaskan port (`npm` → `node` → `vite`). Di Linux sudah diuji ujung ke ujung lewat unit test.
- `mise env --json` di mise 2026.11.2: bentuk output dan PATH yang dihasilkan.
- Pembersihan sisa lama: hapus blok hosts (UAC) dan hapus sertifikat Caddy dari `CurrentUser\Root` (dialog konfirmasi Windows).
- Updater v2.1.0 → v2.2.0 (uji pertama alur update).

**Batasan**

- Node backend dan Go hanya mengikuti port bila aplikasinya membaca `PORT`; kalau tidak, isi port aplikasinya di Edit.
- `php -S` / `artisan serve` melayani satu request pada satu waktu di Windows.
- Dependensi project (`vendor`, `node_modules`) tidak dipasang otomatis.
- ~~Bila Servel mati paksa (crash/kill), dev server yang sedang jalan tidak ikut dihentikan.~~ Diatasi di v2.3.0 (job object Windows + `running-projects.json`).
- `%AppData%\Caddy` (data Caddy, termasuk kunci CA lama) tidak dihapus karena bisa dipakai instalasi Caddy lain.

## v2.2.1 — patch dari pemakaian

**Selesai**

- Tombol Restart per project (menunggu port bebas, maks 15 dtk).
- Environment per project (`KEY=VALUE`), dipasang di atas environment mise; `PORT` dicadangkan.
- Updater menghentikan dev server setelah unduh dan sebelum install (installer Windows menutup Servel tanpa menjalankan hook keluar).
- Remove certificate: pisahkan store pengguna (`certutil -user -delstore`, dialog konfirmasi) dan store komputer (certutil lewat UAC); pesan error menyebut store dan alasannya.
- Onboarding: label "checking…" dengan 2 kartu skeleton; konten di tengah vertikal.

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- Remove certificate (dialog konfirmasi / UAC) sampai banner hilang.
- Update sekarang v2.2.0 → v2.2.1 dengan project berjalan: setelah Servel terbuka lagi, Start tidak gagal "port sedang dipakai".
- `SSL_CERT_FILE` lewat Environment menyelesaikan error 60 di PHP.

## v2.3.0 — PHP extensions, sertifikat HTTPS, dev server yatim

**Selesai**

- `php_ext`: daftar extension per versi PHP (file di folder extension + `php -m`), toggle lewat `php.ini` (uncomment baris yang ada atau tambah `extension=`/`zend_extension=`). Backup 5 terakhir; setelah menulis, PHP dijalankan untuk verifikasi dan `php.ini` dikembalikan bila ada peringatan startup atau status tidak berubah. `extension_dir` absolut di Windows bila bawaannya relatif.
- Fix HTTPS certificates (Windows): `curl.cainfo` + `openssl.cafile` ke bundle Git for Windows, atau ekspor root Windows ke folder data Servel bila Git tidak ada.
- Dev server yatim: Windows memakai job object `KILL_ON_JOB_CLOSE`; semua platform mencatat PID + waktu mulai proses ke `running-projects.json` dan mematikan sisa sesi saat Servel dibuka (hanya bila waktu mulai cocok).
- Uji ujung ke ujung dengan PHP sungguhan (aktifkan, nonaktifkan, rollback extension rusak) dan dengan proses sisa (dimatikan vs PID dipakai ulang).

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- Toggle extension pada PHP dari mise (mis. intl, pdo_pgsql), termasuk saat `php.ini` belum ada.
- Fix HTTPS certificates lalu panggilan HTTPS dari PHP berhasil tanpa `SSL_CERT_FILE`.
- Job object: matikan Servel dari Task Manager saat project berjalan → port project bebas.

**Batasan**

- Ekspor root Windows bisa kurang lengkap (Windows mengunduh sebagian root hanya saat dibutuhkan); bundle Git lebih lengkap.
- Proses anak yang dibuat dalam milidetik pertama sebelum masuk job object bisa lolos; catatan di disk menjadi cadangannya.

## v2.3.1 — patch dari uji Windows

**Selesai**

- Path `php.ini` dari `php --ini` PHP 8.5 dikutip; kutip dibuang (di v2.3.0 simpan gagal dengan os error 123 dan php.ini dianggap belum ada).
- Output progress mise di Logs dibersihkan dari bar, spinner, dan kode ANSI/OSC.

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- Toggle extension dan Fix HTTPS certificates pada PHP 8.5.

## v2.4.0 — log per project, start project + service

**Selesai**

- Logs: chip filter per project di tab Projects (dengan jumlah error), tombol "Errors & warnings" di semua tab.
- `line_level`: baris output dev server ditandai error/warn dari isinya (heuristik kata kunci; "0 errors" tidak dihitung).
- Buffer log per sumber (500 baris per sumber, pengaman total 4000) menggantikan 400 baris bersama.
- `Project.start_services`: Start/Restart/auto-start ikut menyalakan service di profil project, di latar belakang; service lain tidak disentuh dan Stop project tidak mematikan service. Default mati.

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- Start project dengan opsi service aktif saat container belum jalan (WSL containers).
- Filter per project dan "Errors & warnings" dengan dua dev server berjalan.

## v2.5.0 — start/stop/restart project dari CLI

**Selesai**

- `control`: kanal kontrol lokal. Aplikasi mendengarkan di `127.0.0.1:<port acak>`, menulis `control.json` (port, token acak per sesi, pid) ke folder data. Satu baris permintaan `<token> <aksi> [project]`, satu baris JSON balasan. Aksi: start, stop, restart, status.
- CLI: `servel start|stop|restart <project>` dan `servel ps`. Project dicari dari nama (tanpa beda huruf besar/kecil) atau id; nama ganda ditolak.
- Start/restart dari CLI memakai jalur yang sama dengan UI, termasuk opsi service profil.

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- Keempat perintah dari PowerShell 5.1, pwsh 7, cmd, dan Git Bash (skrip CLI tidak bisa dijalankan di lingkungan pengembangan; hanya protokolnya yang diuji).
- `control.json` sisa sesi yang mati paksa → pesan "aplikasi Servel tidak berjalan".

## v2.6.0 — unduh extension PECL (Windows)

**Selesai**

- `pecl`: cari rilis stabil terbaru di downloads.php.net yang punya build untuk PHP ini (mayor.minor, TS/NTS, x64/x86; compiler diambil dari nama file, tidak ditebak), unduh, ekstrak `php_<ext>.dll` ke folder extension dan DLL pendukung ke folder `php.exe`.
- `php_ext_install`: pasang lalu aktifkan lewat `set_ext`; bila PHP menolak, DLL dihapus dan `php.ini` dikembalikan.
- UI: "Install another extension" di panel PHP extensions (hanya Windows).
- Diuji dengan unduhan sungguhan: redis 6.3.0 (PHP 8.5 NTS), xdebug 3.5.3 (PHP 8.3 TS), imagick 3.8.1 (PHP 8.3 NTS, 167 DLL pendukung).

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- Download & enable redis dan xdebug pada PHP dari mise; `php -m` memuatnya.
- imagick: DLL pendukung di folder `php.exe` cukup untuk memuat extension.

**Batasan**

- Tanpa checksum dari sumber; integritas hanya lewat HTTPS ke php.net.

## v2.7.0 — satu bahasa (English)

**Selesai**

- Semua teks yang dibaca pengguna menjadi English: label UI yang masih Indonesia (About/updater, profil, banner konflik port), seluruh pesan log dan error backend (±240 pesan), serta pesan dan bantuan CLI.
- Komentar kode dan pesan assert di test tetap Indonesia (bukan teks pengguna).
- Tidak ada perubahan perilaku, format file, atau nama perintah.

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- CLI: `servel help` dan pesan error tampil benar di PowerShell 5.1 (skrip tidak bisa dijalankan di lingkungan pengembangan).

## v2.7.1 — jendela putih saat start

**Selesai**

- Jendela mulai tersembunyi (`visible: false`) dengan latar gelap, dan ditampilkan lewat command `app_ready` setelah UI ter-mount. Pengaman: tampil sendiri setelah 8 detik bila UI gagal dimuat. `index.html` diberi latar gelap inline.

**Verifikasi di Windows** — dicatat selesai; akan dipantau lagi ketika aku sedang menjalankannya

- Start biasa dan start setelah update: tidak ada jendela putih; jendela muncul segera setelah UI siap.
- Tutup ke tray lalu Show dari tray tetap bekerja.

## Status per 14 November 2026

Semua item fitur v2.1–v2.7.1 dicatat selesai. Item verifikasi Windows di tiap versi tidak lagi menjadi pekerjaan terbuka: akan dipantau lagi ketika aku sedang menjalankannya, dan temuan masuk sebagai patch.

## Milestone menuju v3.0.0 (Kova)

Keputusan 14 November 2026: nama **Kova**, logo tanda K tiga garis, UI di canvas "Servel v3 UI" disetujui, token baru (`faint`, `surface3`, `--src-*`) disetujui, dialog yang belum digambar mengikuti pola modal yang ada, Ctrl K dan CLI lintas platform di v3.1, alias `servel` hidup selama v3.x, "Start Kova when Windows starts" masuk v3.0 (default off), uji v3.0.0-rc oleh pemilik repo. Rencana rinci: PRD dan dokumen Rencana & Milestone (privat).

Urutan: A → B → C → D → E → F → G. Tiap milestone satu PR; tag dan publish oleh pemilik repo. Tampilan tetap Servel sampai E.

### A — v2.8.0: fondasi dan pembersihan aman (PR ini)

- [x] Token baru di `tokens.css`: `--surface3`, `--faint`, skala tipe `--text-xs…xl`, `--dur-fast/base` (+ reduced motion), `--src-*`.
- [x] Satu peta warna log: `src/utils/logColors.ts` dipakai Logs dan LogTail.
- [x] Hapus wrapper `src/views/Logs.vue`.
- [x] Hapus file watcher `.phpvmrc`/`.nvmrc` (`watch_project` tidak pernah dipanggil; banner "Project suggests …" tidak pernah muncul), dependency `notify`.
- [x] CI: job `test` (vue-tsc + vite build + `cargo test`) sebelum build tiga OS.

### B — v2.9.0: komponen bersama

- [x] `src/components/ui/UiButton.vue`: varian default/accent/primary/success/danger/quiet, ukuran sm/md/lg, loading. Menggantikan 8 keluarga class tombol (`pp-btn`, `px-btn`, `action-btn`, `update-check-btn`, `sw-btn`, `ctx-btn`, `ob-btn`, `prereq-card__action-btn`) di 6 file.
- [x] `src/components/ui/UiToggle.vue` (role="switch", label aksesibel) menggantikan switch di Settings dan PHP extensions.
- [x] 131 `font-size` px dipetakan ke skala `--text-*` (9–12.5 px → 12, 13 → 13, 14 → 14, 16/18 → 17, 22 → 22).
- [x] Teks redup memakai `--faint` (kontras 5.1–5.6:1) menggantikan `--dim` (3.5–3.8:1).
- Dipindah ke E (belum ada pemakainya sekarang, dibuat bersama layar baru): Input/Select, SegmentedControl, Tabs, StatusDot, Chip/Badge, Banner, Toast, Menu ⋯, Modal, Drawer, EmptyState. Tombol log (`lv-btn`) dan pemilih service (`svc-toggle`) ikut diganti di E karena layarnya dirancang ulang.

### C — v2.10.0: fitur project dan service

- [x] Panel Connect per service (`ServiceConnect.vue`, `utils/connect.ts`): host, port, database, user, password, URL; Copy .env (key Laravel), Copy URL, Open web UI (RabbitMQ, MinIO, Mailpit).
- [x] RAM per service: sudah tampil di daftar service sejak v1.x (angka live saat running, estimasi saat off). Ringkasan di status bar ikut layar baru di E.
- [x] Project: Open folder, Terminal here (Windows Terminal, cadangan PowerShell), Open in VS Code (`open_in.rs`; path selalu jadi current_dir/argumen utuh, tidak pernah masuk string shell).
- [x] Panel Details project (`ProjectDetail.vue`): versi runtime dari mise untuk folder itu (`mise_project_tools`), profil service, 20 baris output terakhir.

### D — v2.11.0: runtimes, on launch, CLI

- [x] Go dan Python lewat mise di Settings → Runtimes (versi berlaku, versi terpasang, Install, Use globally / Use in project). Command `runtime_versions/install/use` dengan allowlist tool. Deteksi project Python belum masuk (asumsi; bisa ditambah bila diminta).
- [x] Install mise satu klik di onboarding (Windows, `winget install --id jdx.mise --exact`); folder shim winget ditambahkan ke PATH proses supaya mise langsung terdeteksi. macOS/Linux: perintah resmi (`brew install mise` / `curl https://mise.run | sh`).
- [x] Settings → General disusun ulang: bagian **On launch** (Start Servel when you sign in, Start services, Remember last session, tautan ke opsi per project) dan **Window** (Minimize to tray). Start when you sign in: registry Run (Windows), LaunchAgent (macOS), autostart .desktop (Linux), default off; dibuka dengan `--hidden` sehingga tetap di tray bila tray tersedia. Ditulis tanpa tauri-plugin-autostart karena plugin itu menuntut upgrade tauri/wry.
- [x] CLI: `servel use php@8.4` (bentuk lama tetap jalan), alias `servel service up|down|status|list|logs|shell`.
- [x] `release.yml`: draft dibuat satu kali di job awal (`gh release create --draft`), job build mengunggah ke `releaseId` itu. Re-run memakai draft yang sudah ada.
- Nav "PHP & Node" berganti nama menjadi "Runtimes".

### D.1 — v2.11.1: perbaikan workflow rilis

- [x] v2.11.0 terbit tanpa aset: `release_id` kosong karena draft baru belum muncul di daftar rilis. ID kini diambil dari respons `POST /releases`; job gagal bila ID bukan angka.
- [x] v2.10.0: build sukses, tetapi pembuatan rilis ditolak GitHub (403, workflow lama per-job). Tidak diterbitkan ulang; isinya tercakup di v2.11.x.

### E — v3.0.0-rc.1: Kova (pra-terbit)

- [x] E3 — nama Kova di productName, judul jendela, tray, installer hook, README, sumber log `KOVA`, judul rilis; bundle id, `servel_*`, kunci updater tetap. Versi 3.0.0-rc.1.
- [x] Logo K: ikon aplikasi semua ukuran (`tauri icon` dari SVG proposal); tray memakai ikon jendela.
- [x] E4a — kerangka baru: navigasi kiri (logo K; Projects, Services, Runtimes, Logs, Settings dengan badge jumlah), status bar (engine, service jalan, RAM, versi), Projects sebagai layar pertama setelah onboarding, Runtimes jadi halaman sendiri, Settings tinggal General/Services/About.
- [x] E4b — kartu versi PHP/Node + Versions for pindah ke Runtimes (`VersionsPanel`), Projects jadi daftar + panel detail kanan (`ProjectsView`), Connect service di panel kanan Services, onboarding dengan logo K. Kartu Session Stats dihapus (angkanya ada di navigasi dan status bar).
- [x] CLI `kova` (shim baru) + alias `servel` (shim memasang `KOVA_CLI_ALIAS`, skrip menulis pemberitahuan ke stderr).
- [x] E1 — hapus sisa `.test` (`hosts.rs`, `legacy_status/cleanup_hosts/remove_cert`, banner di Projects), Import from Docker (`runtime/migrate.rs`, `services_migrate_from_docker`), cadangan cek update via GitHub API (`useUpdateCheck`: hanya updater bawaan). Migrasi config v7 (site lama → project) tetap ada.
- [x] E2 — hapus provider phpvm/fnm: `php.rs`/`node.rs` hanya lewat mise (tanpa mise: daftar kosong, switch/install memberi pesan jelas), deteksi phpvm/fnm di prasyarat, kartu onboarding, banner `phpvm hook`, pilihan "Manage PHP & Node with". Field `versionProvider` di config dibiarkan agar file lama tetap terbaca.
- [x] Uji Windows oleh pemilik (rc.1): 18 lulus, 1 dilewati, 0 gagal. Temuan (dua aplikasi terpasang, alias tanpa pemberitahuan, `servel.exe`) diperbaiki di F0.

### F0 — v3.0.0-rc.2: perbaikan dari uji rc.1

- [x] Uji Windows rc.1: 18 lulus, 1 dilewati, 0 gagal (checklist interaktif).
- [x] Installer mencopot Servel 2.x diam-diam (`NSIS_HOOK_PREINSTALL`); data dan `servel_*` tetap.
- [x] `mainBinaryName: "kova"`; entri start saat login ditulis ulang saat start bila aktif.
- [x] Preview `.env` di Connect; tab Logs membungkus; kolom port disembunyikan saat tabel Services sempit (container query).
- [x] Pesan container adopsi sekali per sesi.

### F — v3.0.0: rilis

- [x] Uji Windows rc.2: installer mencopot Servel, alias, `kova.exe`, entri start saat login, tampilan lulus; folder instalasi lama tertinggal karena `hosts-backups`.
- [x] Installer menghapus `hosts-backups\hosts.servel.*.bak` lalu folder Servel lama (tanpa hapus rekursif).
- [x] Pesan container adopsi sekali per container (`wslc-adopted.json`).
- [x] Catatan rilis `v3.0.0.md`, screenshot baru di `docs/screenshots/`.
- [x] v3.0.0 terbit 15 November 2026 sebagai Latest.
- [x] Uji Windows setelah terbit: Servel 2.11.1 → Check for updates → Kova 3.0.0 lewat updater bawaan; hanya Kova di Apps & features; `%LOCALAPPDATA%\Servel` hilang; `servel status` menampilkan pemberitahuan alias; data terbawa.
- [ ] Ganti nama repo (oleh pemilik; GitHub mengalihkan URL lama; jangan membuat repo baru bernama `servel`). Setelah itu: URL repo di endpoint updater, README, dan tautan catatan rilis diperbarui lewat satu PR. *Per v3.15.4 masih terbuka: endpoint updater di `src-tauri/tauri.conf.json` masih menunjuk repo `…/servel`.*

## Status per 15 November 2026

Rebrand dan tampilan baru selesai dengan v3.0.0. Milestone A–F tertutup kecuali ganti nama repo. Yang belum teruji: build macOS dan Linux v3 (tidak ada mesin uji), dan jalur start saat login dari Servel 2.11 yang sudah aktif (di mesin uji fitur itu tidak pernah dinyalakan). *Pembaruan 22 November: Linux (AppImage + Docker Engine) mulai dipakai di v3.15.2–v3.15.3; macOS masih belum pernah diuji.*

## Setelah v3.0.0

Penomoran: v3.x menambah fitur tanpa memutus apa pun dari Servel. **v4.0 adalah rilis yang membuang lapisan kompatibilitas Servel** (lihat bagian v4.0 di bawah). Kova Editor dirilis bertahap di v3.x. Nama repo tetap `devhardiyanto/servel`.

### G — v3.1: lanjutan

- [x] G1 — Palet perintah Ctrl K / ⌘K (`CommandPalette.vue`, `utils/palette.ts`): pindah layar; start/stop service (sama dengan switch: start ikut memilih, stop melepas pilihan), Start selected, Stop all; project Start / Open / Restart / Stop sesuai keadaan. Tombol "Commands" di navigasi kiri. Pilihan service kini dipulihkan saat aplikasi dibuka, bukan saat layar Services dibuka.
- [x] G2 — CLI `kova` untuk macOS dan Linux (`assets/cli/kova.sh`, POSIX sh). Dipasang dari Settings → General → Terminal ke `~/.local/bin/kova` (`cli_install.rs`; skrip ditanam di biner, file asing bernama `kova` tidak ditimpa). `up`/`down` dan perintah project dijalankan aplikasi lewat kanal kontrol (aksi baru `up`, `down`, `services`, dan balasan teks `plain`); `status`/`logs`/`shell` langsung ke Docker. Tidak ada `restore` dan `list` di CLI ini (ditambah di v3.3.0). Belum diuji di macOS/Linux sungguhan.
- G3 — Code signing: **ditunda**. SignPath Foundation menolak pengajuan (Juni 2026: proyek belum punya cukup adopsi publik). Diajukan ulang setelah ada adopsi, atau dibuka lagi bila ada pengguna yang terhalang peringatan SmartScreen. Pilihan berbayar (Certum Open Source, Azure Trusted Signing, SignPath berlangganan) belum diperiksa syarat dan harganya.

### H — v3.2.0: kelengkapan UI dari canvas

Dua PR menuju satu rilis. Versi dinaikkan di PR 2.

PR 1:

- [x] Pintasan browser bawaan webview dimatikan di build rilis (`utils/webviewGuards.ts`): cetak, muat ulang, cari di halaman, lihat sumber, simpan, zoom (tombol dan Ctrl + roda), devtools, riwayat (Alt ←/→, tombol mouse), F3/F5/F7/F12, menu konteks di luar kolom teks, seret-lepas file, klik tengah. Hanya perilaku bawaan yang dimatikan; Ctrl K, salin/tempel, dan Ctrl A di area log tetap bekerja. Belum diverifikasi di WebView2 sungguhan.
- [x] "View log" di kartu project yang gagal atau tidak menjawab: membuka Logs → Projects dengan filter project itu.
- [x] Filter teks di Logs (tiap kata harus ada di baris atau sumbernya), Ctrl F memfokuskannya, Esc mengosongkan; footer menampilkan "N of M lines".

PR 2:

- [x] Komponen bersama di `src/components/ui/`, mengikuti spesifikasi canvas (Controls, Patterns): `UiInput` (input/textarea/select + label, bantuan, error), `UiSegmented`, `UiTabs`, `StatusDot`, `UiChip` (chip dan badge), `UiBanner`, `ToastHost` + `useToast`, `UiMenu`, `UiModal`, `UiDrawer`, `EmptyState`. Modal dan drawer mengunci fokus, Esc menutup, fokus kembali ke pemicu (`utils/focusTrap.ts`).
- [x] Projects: menu ⋯ per kartu (Open folder, Terminal here, Open in VS Code, Copy URL, Project settings…, Remove project…); form edit pindah ke drawer "Project settings"; hapus lewat dialog konfirmasi dengan fokus awal di Cancel (menggantikan dialog sistem); banner untuk project yang keluar atau tidak menjawab; state kosong, memuat (skeleton), dan error baca config.
- [x] Services: status memakai `StatusDot` (bentuk berbeda per status); engine tidak merespons, konflik port, dan gagal start memakai `UiBanner`; Copy .env / Copy URL memberi toast.
- [x] Logs: tab memakai `UiTabs` (panah kiri/kanan); state kosong dan "tidak ada yang cocok" memakai `EmptyState`.
- [x] Runtimes: dialog scope versi memakai `UiModal`. Settings: pilihan engine dan target restore memakai `UiSegmented`.
- Sisa yang belum memakai komponen bersama (kolom isian Runtimes/PHP extensions, kartu prasyarat, `lv-btn`, `svc-toggle`) dipindah di v3.3.0 (I).

### H.1 — v3.2.1: satu instance

- [x] Kova yang dibuka kedua kali meminta instance pertama menampilkan jendelanya (aksi `show` di kanal kontrol), lalu keluar. Dicek paling awal di `run()`, sebelum Tauri dibangun. Start saat login (`--hidden`) hanya memeriksa, tanpa memunculkan jendela. `control.json` dihapus sebelum restart setelah update supaya proses baru tidak menyerahkan diri ke proses lama.
- [x] v3.2.0: `latest.json` terbit dengan 4 dari 8 platform karena job build menulisnya bergantian; diganti manual di rilis. Workflow diperbaiki di v3.3.0 (`latest.json` disusun sekali).

### I — v3.3.0: Python, CLI Unix, komponen bersama, aksesibilitas

- [x] Deteksi project Python: Django, FastAPI, Flask, skrip biasa; interpreter mengikuti uv, poetry, pipenv, atau `.venv`.
- [x] `kova list` dan `kova restore` di macOS/Linux (aksi `list` baru di kanal kontrol).
- [x] Sisa kolom isian (Runtimes, PHP extensions, profil, filter log), tombol log, kartu prasyarat, dan saklar service dipindah ke komponen bersama.
- [x] Audit aksesibilitas WCAG 2.1 A/AA dengan axe-core di 12 layar: tanpa temuan setelah perbaikan kontras `--faint`, saklar service, pemilihan project lewat keyboard, dan nama aksesibel.
- [x] Workflow rilis: tag dicek terhadap versi, "Run workflow" membuat tag, `latest.json` disusun sekali.
- Uji di perangkat nyata v3.2.x–v3.3.0: digabung ke putaran uji v3.15.x (lihat status 22 November).

### J — v3.4.0: Projects, Add project, onboarding, update (kesesuaian canvas)

Audit per artboard (17 Nov) menemukan 12 dari 45 langkah flow sesuai canvas, 22 sebagian, 11 berbeda. Fungsinya ada, tetapi tata letak tiap layar belum mengikuti desain. J dan K menutup selisih itu.

- [x] Projects: kartu ringkas, aksi di panel detail, tab Overview / Environment / Logs, editor variabel dengan Save & restart, banner error dengan View log / Environment / Restart, pencarian, strip service.
- [x] Modal Add project: Detecting, hasil deteksi dengan berkas penanda dan versi mise, cek port dengan "Use <port>", Save & start.
- [x] Onboarding tiga langkah, "I'll install it myself", langkah First project.
- [x] Banner update global: unduh di latar, Later / Restart now, Try again.

### K — v3.5.0: Runtimes, Services, Logs, Settings (kesesuaian canvas)

- [x] Runtimes bertab per tool dengan tabel versi (Used by, scope), menu ⋯ per versi, dialog Use in project, progres install dengan Cancel.
- [x] Panel service bertab (Connect, Data, Logs) dengan format .env; state kosong dan error Services.
- [x] Logs: Open project, Copy, state "Lost the log stream".
- [x] Settings: Diagnostics / Copy info.
- Uji di perangkat nyata v3.4.0–v3.5.0: unduh lalu restart dan Logs diuji 21 November (v3.7.x); Cancel install dan mise use/uninstall masuk TC-E2/TC-E5 putaran v3.15.x.

"Lost the log stream" untuk service tidak dibuat: Kova tidak men-stream log container. Padanannya banner project berhenti di Logs.

Sengaja tidak diikuti dari canvas: Settings satu halaman (sub-navigasi dipertahankan), daftar sumber Logs di kiri (tab dipertahankan), tab profil di Services (dropdown dipertahankan), gambar dialog folder (dialog OS dipakai).

### K.1 — v3.5.1: Quit dan onboarding

- [x] Quit Kova menghentikan dev server lalu service (batas 60 detik), dengan layar "Stopping services…"; bisa dimatikan di Settings.
- [x] Onboarding hanya sampai diselesaikan sekali; pengguna lama dianggap sudah. "Run setup again" di Settings.

### L — v3.6.0: tray, ikon, aksesibilitas (penutup revamp canvas)

Canvas disinkronkan ke keputusan 17 Nov dulu (dropdown profil, tab Logs, sub-navigasi Settings); yang tersisa di canvas adalah lingkup ini.

- [x] Menu tray baru: versi, project dengan status (klik = buka atau Start), ringkasan service dengan Start/Stop, PHP/Node global, Open Kova, Quit Kova. Dibangun ulang saat status atau config berubah.
- [x] Ikon di nav rail.
- [x] Perubahan status project diumumkan (`role="status"`, error lewat `role="alert"`); badge nav punya teks untuk pembaca layar.
- [x] Baris `mise ERROR`/`✗` ditandai error dan `mise WARN` peringatan; pesan error tidak lagi "Run with --verbose…"; uninstall versi yang sedang dipakai menjelaskan penyebabnya.
- Uji pembaca layar NVDA: masih terbuka, TC-U5 (lihat status 22 November).

### L.1 — v3.6.1: patch dari pemakaian

- [x] Toggle service cepat (on lalu off, atau sebaliknya) tidak lagi macet di "starting"/"stopping".
- [x] Menu tray tanpa baris abu-abu yang hanya label; versi dan jumlah service di tooltip.
- [x] Settings › About tidak menduplikasi banner update; sub-navigasi Settings tanpa latar sendiri.
- [x] Projects tanpa project: panel detail dan tombol Add project ganda tidak ditampilkan.
- [x] Pemisah panel yang bisa diseret (`col-resize`) di Projects dan Services; seret habis ke kanan menutup panel.

### M — v3.7.0: popup tray

- [x] Klik kiri ikon tray membuka popup seperti canvas (status berwarna, port rata kanan, Start/Stop); klik kanan tetap menu native.
- [x] Posisi dihitung dari kotak ikon dan work area monitornya: taskbar bawah, atas, kiri, kanan, monitor kedua (diuji unit).
- [x] Hilang fokus = tertutup; klik ikon yang menutupnya tidak langsung membukanya lagi (jeda 300 ms).
- [x] Menutup jendela utama dengan "Minimize to tray" mati tetap keluar lewat jalur Quit (popup tersembunyi tidak menahan aplikasi).
- [x] Badge "active" di Settings › Services memakai chip standar.
- Uji di Windows: posisi, DPI 125%, klik ulang ikon lolos 21 November (v3.7.3–v3.7.4). Multi-monitor masih terbuka.

### M.1 — v3.7.1: toggle service saat hidup

- [x] Start/stop service berjalan dalam satu antrean berurutan; stop yang datang selagi start berjalan tidak lagi jadi no-op.
- [x] Jaring pengaman UI: status transisi yang bertentangan dengan kenyataan lama setelah perintahnya selesai (stop 15 s, start 120 s) diganti status sebenarnya.

### M.2 — v3.7.2: deteksi engine tanpa restart, klik kanan tray, Logs

- [x] Windows: folder baru di PATH sistem/user (mis. `C:\Program Files\WSL` setelah `wsl --update`) ditambahkan ke PATH proses saat memeriksa engine, jadi `wslc` atau `docker` yang baru dipasang terdeteksi tanpa menutup paksa Kova.
- [x] Preferensi engine Auto diperiksa ulang bila engine yang terpilih tidak terpasang.
- [x] Klik kanan ikon tray juga membuka popup (Windows, macOS). Menu native hanya di Linux.
- [x] Popup tray: bagian Global versions (PHP, Node) dengan `mise use -g`; Runtimes memuat ulang lewat event `runtime-global-changed`.
- [x] Submenu PHP/Node di menu tray native kini berefek (dulu event-nya tidak ditangani; `usePhp`/`useNode` yang tidak terpakai dihapus).
- [x] PATH dibaca ulang sebelum setiap perintah di Windows (registry, maks. sekali per 5 s) dan saat memeriksa engine di Linux/macOS; jendela utama memeriksa ulang engine dan mise saat kembali difokuskan.
- [x] Logs: banner update tidak lagi memotong baris terbaru; latar banner menyatu dengan header Logs.

### M.3 — v3.7.3: onboarding saat WSL containers sudah ada

- [x] Docker tidak terpasang + WSL containers tersedia: tanpa `wsl --update`, tawarkan Use WSL containers atau Docker Desktop.
- [x] Layar onboarding menutupi seluruh jendela (`position: fixed`).

### M.4 — v3.7.4: tautan keluar

- [x] `utils/openExternal` (plugin opener, `window.open` hanya cadangan) untuk onboarding, kartu prasyarat, panduan mise, dan Release notes.

## Status per 20 November 2026

Revamp canvas selesai dengan v3.6.0 (L): tray, ikon, dan aksesibilitas menutup selisih terakhir antara canvas dan aplikasi. v3.6.1–v3.7.4 (L.1, M–M.4) adalah lanjutan dari pemakaian: toggle service cepat yang tidak lagi macet, panel detail yang bisa diseret dan ditutup, popup tray (klik kiri dan kanan di Windows/macOS, menu native hanya di Linux) dengan versi global PHP/Node, engine dan mise yang baru dipasang terdeteksi tanpa restart, onboarding yang tidak meminta `wsl --update` bila WSL containers sudah ada, dan tautan keluar yang membuka browser sistem.

Diuji di Windows (21 November 2026, v3.7.3–v3.7.4): restart setelah update, popup tray pada skala 125%, klik ulang / klik di luar / Esc menutup popup, klik kanan membuka popup, mengganti versi global PHP/Node dari popup (Runtimes ikut berubah), toggle service cepat saat hidup, wslc terdeteksi tanpa menutup Kova, tombol Docker Desktop ↗ membuka browser, dan baris terakhir Logs saat banner update. Semua lolos.

Belum diuji: popup tray di multi-monitor, pembaca layar NVDA.

### M.5 — v3.7.5: auto-start yang jujur

Ditemukan saat uji: setelah restart, toggle Redis menyala dan log menulis `auto-started: redis`, tetapi Redis tidak berjalan.

- [x] Auto-start memulihkan pilihan service sendiri sebelum start (dulu bergantung pada pemulihan di App.vue yang berjalan bersamaan; bila kalah cepat, `start()` tidak melakukan apa-apa).
- [x] `start()` mengembalikan hasil (started / already running / port conflict / failed); log auto-start mencatat hasil sebenarnya.
- [x] Engine yang baru menyala ditunggu sampai 60 detik, bukan langsung dilewati.
- [x] Banner hasil auto-start (menunggu engine, sedang start, dilewati, gagal) dengan Retry, Open Services, atau Engine settings; berhasil = toast.
- [x] Status engine `not installed` (bukan "checking" atau "not responding") di status bar dan Services; status bar bisa diklik ke Settings saat engine bermasalah.

### N — v3.8.0: keadaan UI yang jelas

- [x] C4 `UiStatusNotice`: satu pola untuk proses yang sedang berjalan, berhasil, dilewati, atau gagal (Retry, tutup, aksi tambahan). `UiBanner` mendapat tone `pending` (ikon berputar).
- [x] C1 (kandidat a + b) Settings → Container engine: **Check again** dengan waktu pemeriksaan terakhir; saran "WSL containers are available on this PC" saat Docker dipakai, beserta penjelasan data volume dan tombol **Use WSL containers**.
- [x] S1 Baris service yang dipilih tetapi tidak berjalan: label "not running" dan tombol **Start**.
- [x] S5 Start/stop yang gagal: pesan disimpan per service, baris menampilkan "failed" dan **Retry** (pesan di tooltip); banner error Services mendapat Retry dan tutup.
- [x] C2 Popup tray: baris per service (yang dipilih atau berjalan) dengan status berwarna; klik = start/stop service itu saja, dengan "starting…"/"stopping…" sampai statusnya berubah. Start mengirim service yang sedang berjalan + service itu, supaya backend Docker tidak menghentikan yang lain dan pilihan lain tidak ikut menyala.
- [x] C3 Logs: kata filter disorot; hanya 1.000 baris terbaru yang dirender, dengan "Show N older lines" (posisi baca dipertahankan). Buffer tetap 500 baris per sumber, maks. 4.000.
- [x] S4 Popup tray: "none selected" dan petunjuk bila belum ada service yang dipilih (bukan bug; pilihan sudah tersinkron, hanya labelnya kurang jelas).

### N.1 — v3.8.1: log wslc dan test flaky

Diuji di Windows (21 November 2026, v3.8.0): start/stop satu service dari popup tray (status "starting…"/"stopping…", service lain tidak ikut berubah) dan `wslc stop -t 30`. Lolos.

- [x] Logs: output wslc yang hanya mengulang nama container setelah start/stop/remove tidak ditampilkan.
- [x] Test `port_checks_see_a_listener` tidak lagi bergantung pada port yang baru dilepas (bisa direbut test paralel).

### N.2 — v3.8.2: onboarding sesuai canvas, pengecekan update yang jujur

Audit ulang canvas (21 November 2026, per artboard, di level markup): selisih besar hanya di onboarding A1–A5 dan konsep daftar Services. Services tetap memakai model toggle (canvas yang diperbarui).

- [x] Onboarding satu kartu: dua baris engine dengan hasil pemeriksaan, pilihan Engine (WSL containers / Docker / Auto), banner WSL terlalu lama, Docker belum ada/berhenti, WSL tidak merespons, Administrator.
- [x] Runtimes: judul dan state A3–A5, winget tidak ada, pasang sendiri dengan Copy.
- [x] Pengecekan update gagal tampil sebagai error dengan Retry (dulu "You have the latest version"); hasil lama disembunyikan saat memeriksa; cek berkala 6 jam dan saat fokus.

### N.3 — v3.8.3: output winget langsung di onboarding

- [x] Output winget tampil baris per baris di kartu Install mise (A4), progres unduhan di bawah bar; baris yang sama masuk Logs.

### N.4 — v3.8.4: Logs, Services, Settings sesuai canvas

- [x] Logs: All / Errors & warnings (segmented), switch Follow, footer "Last 500 lines per source".
- [x] Services: profil kosong dengan Choose services.
- [x] Settings: WINDOW & QUIT, COMMAND LINE, "Keep running in the tray when the window closes".
- Tidak diubah, karena label di aplikasi lebih tepat: "Start Kova when you sign in" (berlaku lintas OS) dan "Start services" (memulai pilihan tersimpan). Canvas yang diperbarui.

### N.5 — v3.8.5: paste bulk dan Edit as .env

- [x] Paste teks `.env` ke kolom nama/nilai dipecah menjadi baris; nama yang ada diganti; ringkasan added/replaced/skipped dengan alasan.
- [x] Edit as .env / Edit as rows; Save dari mode teks. Parser: komentar, `export`, kutip, `=` pertama, `PORT` dilewati.
- [x] Canvas Flow H (Environments, model B: Default + override) digambar; H3 memakai placeholder nilai Default tanpa chip (masukan 21 November).

### N.6 — v3.8.6: tata letak sesuai artboard

Masukan 21 November: fungsi sudah sesuai canvas, tetapi susunan layar terlalu polos. Audit sebelumnya membandingkan markup dan teks, sehingga kepadatan visual (ikon di tombol, chip, kotak output, kartu pengaturan) tidak tertangkap.

- [x] `UiIcon` (ikon stroke canvas) di tombol utama semua layar.
- [x] Projects: pencarian selalu ada, titik status di kartu; detail: runtime + chip sumber, chip service, kotak output, menu ⋯ di judul, footer Open folder / Terminal / VS Code.
- [x] Services, Logs, Settings: judul layar; Settings berupa kartu per bagian dalam dua kolom. Runtimes: PHP extensions sebagai panel kanan.

### O — v3.9.0: Environments per project

Keputusan 21 November: model B (Default + override), nama "Environments", H3 memakai placeholder nilai Default tanpa chip.

- [x] Config: `envs` (nama + nilai yang berbeda dari Default) dan `activeEnv`; ditulis hanya bila dipakai. `Project::effective_env` = Default + override; nama usang = Default.
- [x] Start/restart memakai environment aktif; log `env (<nama>): …`; status proses membawa `envName`.
- [x] Tab Environment: pemilih environment, New environment (salin perubahan dari environment lain), baris Default dengan placeholder, × = kembali ke Default, Delete environment, paste bulk dan Edit as .env per environment.
- [x] Banner "Running with … · Restart to use …"; environment aktif di kartu project, status detail, Overview, dan popup tray.

### P — v3.10.0: komponen, font, dan penempatan sesuai canvas

Masukan 21 November: teks terasa terlalu besar, dan audit harus mencakup komponen UI, font, serta penempatan layout di lima layar. Ukuran yang dirender diukur langsung terhadap `kova.css`.

- [x] Komponen: kartu project 56 px/r8, tombol sm 26 px/500 dan md 32 px, navigasi 34 px, toggle 34×20, tab 36 px, panel detail `surface` padding 16, RAM abu.
- [x] Font: body 13 px/1.45 (dulu 14/1.5); nama project/service 14 px, versi runtime 14/600, mono detail 12 px, sub-navigasi Settings 13 px.
- [x] Penempatan: padding Projects 18/20; footer detail satu baris; ringkasan Services; judul + pilihan tool Runtimes satu baris; ikon search Logs; Settings dua kolom seperti canvas.
- [x] Interface size (Compact / Default / Large) lewat zoom webview.

### P.1 — v3.10.1: RAM realtime yang hemat

- [x] Polling `stats` per mode: 2 s saat layar Services terlihat, 5 s di layar lain, jeda saat jendela tersembunyi (`stats_set_mode`, bangun lebih awal lewat `Notify`).
- [x] Snapshot kosong ikut dikirim, sehingga nilai lama terhapus setelah semua service berhenti.
- [x] Tooltip RAM: "measured at …" untuk nilai asli, "Estimate …" untuk perkiraan.

### P.2 — v3.10.2: `composer run dev` dan start yang lambat

- [x] Port tetap dicek setelah batas 90 detik (tiap 2 s); `unresponsive` naik ke `running` begitu app menjawab.
- [x] `SERVER_PORT` dan `SERVER_HOST` disuntik bersama `PORT`, sehingga `php artisan serve` di dalam `composer run dev` mengikuti port project.
- [x] Settings → About: kartu bersarang dihapus, baris update diberi ruang bawah.
- [x] v3.10.3: Settings → Services: teks pembuka Profiles/Restore database tidak menempel ke tepi kartu, baris profil tanpa kartu bersarang, ruang bawah form profil.
- [x] Kandidat minor (pilih script dari `composer.json`/`package.json`, chip sumber log `[server]`/`[queue]`/`[vite]`, petunjuk bila `composer` tidak ditemukan): selesai di v3.11.0.

## Setelah v3.10

### Q — Penutup revamp: milestone per minor (disepakati 21 November 2026)

Dasar: audit flow A–H canvas terhadap aplikasi (v3.10.3). Semua minor, tanpa perubahan yang memutus kompatibilitas; yang memutus kompatibilitas tetap di v4.0. Bukti uji di [docs/testing/test-cases.md](docs/testing/test-cases.md).

- [ ] **Baseline uji.** Semula dengan v3.10.3; dipindah ke putaran 1 dengan **v3.15.x** di Windows (wslc) dan Linux (Docker Engine, tanpa Docker Desktop). Temuan Linux awal sudah menjadi v3.15.2–v3.15.3; tabel test case masih kosong.
- [x] **v3.11.0 — Scripts & `composer run dev`.** Pilih script dari `composer.json`/`package.json`; chip sumber log dari prefiks `concurrently` (`[server]`/`[queue]`/`[vite]`); petunjuk bila `composer`/`npm` tidak ditemukan; keputusan default Laravel. Menutup TC-S*, TC-G*.
- [x] **v3.12.0 — Linux Docker.** Pesan jelas untuk `docker.sock` permission denied (`usermod -aG docker`), plugin Compose v2 tidak ada, daemon mati; kartu onboarding Linux menyesuaikan. Menutup TC-L*, TC-A2/L, TC-D*/L.
- [x] **v3.13.0 — Runtimes & Update.** Chip `new` setelah install (E3), teks rollback extension (E8), Later = pasang saat Kova ditutup (F3), What's new setelah update (F4). Menutup TC-E*, TC-F*.
- [x] **v3.14.0 — Penutup revamp.** Keputusan final D2 (Start profile vs toggle), semua ◐ di canvas diselesaikan, canvas final, uji NVDA, regresi penuh A–H di dua OS. Selesai bila tidak ada ◐ tersisa dan semua baris test case ✅/➖. *Dirilis bersama v3.11.0–v3.13.0 sebagai satu tag v3.14.0; draft rilis menggabungkan catatannya (`scripts/release-notes.sh`). Uji di perangkat menyusul (lihat docs/testing).*

### R — v3.14.1: popup tray untuk banyak project

- [x] Popup tray menampilkan maks. 5 project; yang berjalan, memulai, tidak menjawab, atau exited naik ke atas. "Show all N projects" membuka daftar bergulir (±8 baris) dengan Find a project; Esc mengosongkan pencarian dulu.
- [x] Tinggi popup dibatasi tinggi layar (maks. 760 px); yang menyusut hanya daftar project, jadi Services, versi global, Open Kova, dan Quit Kova selalu terlihat.
- [x] Menu tray Linux: 5 project teratas langsung, sisanya di submenu "More projects (N)".

### S — v3.15.0: kelompok project, logo framework, RAM Kova

Canvas B8–B12 dan "Tray popup · v3.15".

- [x] Deteksi Go, React (tanpa Vite), Hono, Express, AdonisJS, Fastify, NestJS; backend menang atas frontend; alasan deteksi di Add project. Tombol Detect di Project settings ikut memperbarui jenis.
- [x] Chip berlogo framework (simple-icons 13.21.0, CC0, dibundel di `src/utils/frameworkIcons.ts`) di kartu, detail, Add project, tray, dan palet.
- [x] Kelompok project: New group, lipat (diingat), Start all, Rename, Stop all, Delete group; Ungrouped selalu terakhir; pencarian juga mencocokkan nama kelompok.
- [x] Urutan lewat seret (pegangan ⋮⋮) dan Alt+↑/↓; menu ⋯ Move to group / Move up / Move down; diumumkan ke pembaca layar.
- [x] Klik kartu terpilih menutup panel detail; tombol ‹ dan Esc.
- [x] Palet: Start/Stop group, New group, Hide/Show project details. Tray dan menu Linux mengikuti kelompok.
- [x] RAM di status bar (service + dev server + Kova, tiap 2 detik selama jendela terlihat). Config: `groups`/`groupId` opsional.

### S.1 — v3.15.1: jendela sempit, rincian RAM

- [x] Header dan kartu Projects mengikuti lebar daftar (container query): tidak ada scroll horizontal saat panel detail terbuka; New group jadi ikon di bawah 600 px.
- [x] Status bar menulis rincian `RAM … (services … + Kova …)`; angka Kova dan project memakai memori privat (Windows private working set, Linux `smaps_rollup`), bukan working set.
- [x] Pojok scrollbar tidak lagi putih di WebView2.

### S.2 — v3.15.2: AppImage di distro lama

- [x] Build Linux dikunci ke Ubuntu 22.04 (glibc 2.35); `scripts/check-glibc.sh` menahan build dan `latest.json` bila AppImage butuh glibc lebih baru.

### S.3 — v3.15.3: perbaikan dari uji Linux

- [x] RAM Kova di Linux tidak lagi menghitung tiap thread sebagai proses.
- [x] Port Docker di-publish di `127.0.0.1` saja (sama dengan WSL containers); tidak bentrok dengan program yang mendengarkan port yang sama di alamat lain (mis. Tailscale), dan service tidak lagi terbuka ke LAN. Container lama dibuat ulang otomatis; volume tetap.
- [x] Pesan port bentrok menyebut port dan service-nya; log pull image tidak lagi membanjiri layar.
- [x] Program yang dijalankan dari AppImage (mise, docker, dev server, terminal, editor) mendapat lingkungan sistem, bukan library AppImage; gagal build PHP di Linux menyertakan daftar paket build.

### S.4 — v3.15.4: install runtime yang tidak hilang

- [x] Status install runtime disimpan di luar halaman (`src/composables/useRuntimeInstall.ts`): banner, Cancel, dan progres tetap ada setelah pindah halaman; toast selesai dan chip `new` tetap muncul.
- [x] Versi pertama sebuah tool langsung dijadikan global (`mise use -g`) bila belum ada versi global.

### T — v3.16.0: sisa selisih kecil dengan canvas

- [x] Use in project hanya untuk project yang memakai tool itu (jenis terdeteksi atau `mise.toml`), radio + tombol "Use PHP x", Show all projects (E5).
- [x] Panel PHP extensions mengikuti versi yang dipasang, dijadikan global, atau dipakai di project (E6); toggle yang sedang diperiksa menampilkan *checking…* tanpa mengunci yang lain (E7).
- [x] Toast "… is running on localhost:PORT [with <env>]" dengan Open (A9, C6, H6); badge Logs menghitung error yang belum dilihat dan bukan dari project yang sudah pulih (C6).
- [x] Add project di palet (B1); tip Connect di tab Environment (C4); "Starting N services…" (D3); "Default + N changes" (H6); Show all services di profil kosong; error config dengan path dan Open folder; switch "Start projects marked start on launch" dengan daftarnya; konfirmasi ganti engine dan restore `.sql`; baris Command line di Windows.

### U — v3.16.1: tab Environment lebih jelas

- [x] Search bila lebih dari 10 variabel; override di environment bernama tampil paling atas; teks menyatakan bahwa nilai Kova menang atas `.env` project.

### V — v3.16.2: folder WSL dan restart update

- [x] Folder UNC di Windows dimasuki lewat `pushd` (drive dilepas setelah proses selesai); petunjuk untuk `RPC_S_SERVER_UNAVAILABLE`.
- [x] Restart now menghentikan project dan (sesuai setelan) service sebelum installer, dan menunggu proses selesai.
- [x] Dukungan penuh project di distro WSL: selesai di v3.17.0 (lihat W).

### W — v3.17.0: project di dalam distro WSL

- [x] Switch *Run inside WSL* per project (default menyala untuk folder WSL baru); start lewat `wsl.exe -d <distro> --cd`, ENV lewat `WSLENV`, Stop TERM/KILL grup proses di distro.
- [x] Overview: *Runs in* dan versi tool dari distro; Terminal here dan VS Code Remote WSL.
- [ ] Uji di Windows sungguhan (TC-W7–W11), termasuk localhost forwarding untuk server yang listen di 127.0.0.1.
- [x] Runtimes untuk distro (v3.21.0). PHP extensions untuk distro: belum.

### X — v3.18.0: port dan Terminal here (canvas Flow I)

- [x] Pemilik port (nama + PID) dengan Use port lain / Stop program (konfirmasi, PID diverifikasi dengan waktu mulai).
- [x] Not answering: banner menyebut port yang dicetak app, Use <port>.
- [x] Services › Change port (port di PC; container dibuat ulang, volume tetap).
- [x] Terminal here membawa ENV project dan versi mise.

### Y — v3.19.0: custom service dan menu ⋯ (canvas Flow J)

- [x] Add / Edit / Remove custom service (image, port, ENV, data, Ready when, Connect values), dirapikan backend.
- [x] Menu ⋯: Restart, Open shell, Change port, View logs, Delete data (backup .sql untuk MySQL/PostgreSQL).

### Z — v3.20.0: project container mode (canvas Flow K)

- [x] Run with: Dockerfile (build + run, `-e NAMA`, network service di Docker) dan Compose (Docker saja, lewati service yang sama dengan Kova). Stop membersihkan container.

### AA — v3.21.0: Runtimes di distro WSL dan Add tool (canvas Flow L)

- [x] Runtimes › Windows | WSL · distro: daftar/install/global/use in/remove lewat mise di distro; Install mise di distro.
- [x] Add tool: tab untuk tool mise lain, versi terbaru dipasang di Windows atau distro.

### AB — v3.21.1–v3.21.2: patch dari pemakaian WSL

Kasus: project Go dengan *Run inside WSL* mencetak "Server started" lalu langsung `exit 0`. Penyebab akhirnya ada di app (`http.Server{Addr: os.Getenv("PORT")}` butuh `:8081`, error `ListenAndServe` diabaikan); solusinya command `PORT=":{port}" <command>`.

- [x] v3.21.1: stdin dev server berupa pipe yang tetap terbuka sampai proses selesai, jadi app yang membaca stdin tidak langsung keluar.
- [x] v3.21.2: Terminal here untuk project WSL (juga fallback PowerShell dan Open shell service tanpa Windows Terminal) tidak lagi memakai stdin/stdout `null`, jadi jendelanya tetap terbuka.
- [x] v3.21.2: petunjuk di log dan kartu bila proses keluar dengan exit 0 tanpa port pernah menjawab, dengan saran `PORT=":{port}"`.
- [ ] Uji di Windows: TC-C7, TC-C8, TC-W11.

### AC — v3.21.3: feedback UX dan review UI

- [x] Klik dua kali pemisah menutup panel detail; tab Environment: penjelasan di balik **?**, Save sebaris dengan pencarian dan menempel di atas.
- [x] Dari review UI: klik baris service membuka detail (bukan menyalakan service), Reset Kova menjelaskan apa yang dihapus, Export log menyimpan `kova-logs.txt`, banner port terpakai menawarkan Change port, teks dan aksesibilitas kecil.
- [x] v3.21.4: tombol bawah panel detail dan toolbar Environment tetap rapi di panel sempit.
- [x] Perubahan Environment yang belum disimpan hilang tanpa peringatan saat pindah project atau layar (v3.22.0).
- [x] Jendela 900–1000 px: panel detail Projects turun ke bawah daftar; Services dengan panel terbuka terlalu sempit (v3.23.0).
- [x] Toast error tanpa timer; tab sumber Logs dari data; Clear per sumber dengan Undo (v3.22.0).
- [x] Judul seksi Settings/Services sebagai heading (`h2`) dan relasi tab–panel (v3.22.0).

### AD — audit antislop 001 (v3.22.0–v3.25.0)

Sumber: audit antislop 001 (catatan lokal, tidak di repo), 25 nomor dalam empat milestone.

- [x] M1 · v3.22.0: dialog perubahan belum disimpan, tab Logs dari data, Clear per sumber + Undo, toast error, em dash, baris service sebagai tombol, kursor dasar, heading seksi, relasi tab–panel, fokus log, RAM service berhenti.
- [x] M2 · v3.23.0: layout 900–1000 px, label huruf biasa, kelompok baris Environment (tanpa accent per baris), Start/Stop profil di Services dengan Stop all di menu ⋯.
- [x] M3 · v3.24.0: perintah kova sekali di Settings dengan Reinstall/Add to PATH di Windows, tombol Install untuk versi runtime yang belum terpasang, komentar, folder duplikat saat dipilih, Ready when: Log line, Run with dari Dockerfile/compose (port dari EXPOSE).
- [x] M4 · v3.25.0: Runtimes di lokasi WSL (Version manager dan Repair di distro, penjelasan PHP extensions distro).
- [ ] Uji di Windows untuk v3.22.0–v3.25.0 (lihat "Catatan" di tiap file rilis).

### AE — audit 002: keamanan dan logika (v3.25.1)

Sumber: audit 002 (catatan lokal, tidak di repo).

- [x] Compose dan skrip terminal di folder per pengguna (0700/0600), nilai compose dikutip, token kontrol 0600.
- [x] Start ganda, id custom service dengan `-`, nama container project unik, config.json rusak disalin, penulisan config berurutan, Stop Docker tanpa file compose, timeout Docker/WSL.
- [x] Frontend: Undo log, Stop profil, start ganda custom service, config dibaca ulang, rollback saat gagal simpan, toast error, validasi port, perbandingan folder, dialog guard, cek distro.
- [ ] B11: lock WSLC tetap dipegang sepanjang pull/restore (lihat laporan).

### AF — audit 003: sisa artboard (v3.26.0)

Sumber: audit 003 (catatan lokal, tidak di repo).

- [x] Follow mati saat scroll ke atas, Retry install, setting gagal disimpan dikembalikan, project yang masih memakai port lama service, baris Environment di Overview.
- [x] WSL: versi di PATH distro tanpa mise, Open php.ini folder / Copy php --ini.
- [x] Mode container: Network, langkah build, banner build gagal, daftar container compose.
- [ ] Waktu build + ukuran image (K3), *Service that answers on the port* (K6), baris PATH di distro ber-mise (L3).

### AG · audit 004: tampilan dan komentar (v3.26.2)

Sumber: audit 004 (catatan lokal, tidak di repo).

- [x] Fokus dialog (Add service, Change port, Add tool), garis fokus menu ⋯, teks log kosong tanpa em dash.
- [x] Engine mati: hitungan `–`, RAM disembunyikan, Start/Stop nonaktif; banner Linux tanpa Docker Desktop.
- [x] Baris Port di Overview, ikon New group, Copy command mise di distro WSL, pesan config.json rusak dengan judul Projects, placeholder Add service.
- [x] Komentar basi di frontend dan backend (doc comment yang menempel di fungsi yang salah, label dan nama fungsi lama).
- [ ] Item RENDAH audit 004 (U11–U23, komentar yang terlalu panjang atau mengulang kode).

### AH · v3.27.0: proses tambahan, log service, notifikasi

- [x] Processes per project: status, Start/Stop/Restart per proses, restart otomatis dengan jeda dan batas, usulan queue/scheduler/Vite untuk Laravel, prefiks log dan chip `server`.
- [x] Log container service mengalir ke tab service di Logs (`logs -f`, cadangan baca berkala).
- [x] Notifikasi OS saat project, proses, atau service berhenti sendiri; setting untuk mematikannya.
- [ ] Uji di perangkat: TC-R1 sampai TC-R10.
- [x] v3.27.1: komentar dari audit 006 (em dash, campuran bahasa, docstring `migrate` yang basi).

### AH.1 · v3.28.0: dua fitur Experimental

- [x] Kova Editor (spike 1–3) dirilis sebagai Experimental, tombol tutup jendela diperbaiki, tombol berwarna terbalik.
- [x] Dumps (spike AQ) dirilis sebagai Experimental.
- [x] Logo VS Code; audit 007 M1 (`npm audit` dependency aplikasi = 0).
- [x] Uji di perangkat: TC-X1 sampai TC-X6 dan D1–D11 lulus (UAT pemilik, 1 Desember 2026).

### AH.2 · v3.29.0: fitur unggulan dan Kova Editor MVP

- [x] AR, AS, AT, AU, AV, AW (lihat "Fitur unggulan" di bawah) dan Kova Editor AL–AP (tetap Experimental).
- [x] Pemeliharaan audit 007: M1b, M5, M6, M7, M10, M11, M12.
- [x] Uji di perangkat: TC-Y, TC-MA, TC-NP, D1–D11, M1-1 sampai M5-4 lulus (UAT pemilik, 1 Desember 2026).
- [ ] TC-DG1–DG8 (Debug): belum diuji; v3.30 mengganti ke mode trigger supaya aman dicoba di project nyata.

### AH.3 · v3.30.0: responsive, lepas Experimental, dev server cepat, Doctor, Defender

Disepakati 1 Desember 2026 setelah UAT v3.29.0.

- [x] Responsive layar Projects: tombol header jadi ikon bertahap, tab detail satu baris dengan menu **More** (tab aktif selalu terlihat), toast di atas bar aksi.
- [x] Kova Editor dan Dumps lepas dari Experimental: saklar di Settings › General › Development tools, menyala secara bawaan.
- [x] Debug memakai `start_with_request=trigger` (request tanpa trigger tidak melambat).
- [x] Dumps: opsi per project **Also show dumps in the page** (Laravel, lewat provider Inspector).
- [x] **A · Dev server PHP lebih cepat:** OPcache untuk server bawaan PHP (dimuat Kova bila php.ini belum), realpath cache, `PHP_CLI_SERVER_WORKERS` di Linux/macOS. Per project, bawaan menyala, php.ini tidak diubah.
- [x] **B · Project Doctor (Health check):** `.env` dan kuncinya, `APP_KEY`, vendor/node_modules lebih lama dari lockfile, migrasi tertunda, `storage:link`; perbaikan satu klik.
- [x] **C · Pengecualian Windows Defender** untuk folder project, dengan konfirmasi dan UAC.
- [ ] Uji di perangkat: TC-V1 sampai TC-V12.

## Status per 24 November 2026

Versi terbaru: **v3.40.7**. Semua milestone fitur A–S selesai di kode. Yang terbuka di bawah ini adalah uji di perangkat, keputusan pemilik, dan selisih kecil dengan canvas yang ditemukan di audit 22 November.

### Uji di perangkat (prioritas tinggi)

- [ ] Putaran 1 test case dengan v3.15.x (tabel mencatat v3.15.3; pakai rilis terbaru) di Windows (wslc) dan Linux (Docker Engine): semua baris di [docs/testing/test-cases.md](docs/testing/test-cases.md) masih ⬜. Termasuk regresi v3.9–v3.15 yang belum pernah diuji di Windows sungguhan (Environments, Scripts, Later = pasang saat ditutup, What's new, kelompok project, RAM, install runtime v3.15.4).
- [ ] Restore `.sql` nyata ke MySQL dan PostgreSQL (TC-W4 / TC-L7).
- [ ] Pembaca layar NVDA (TC-U5) dan popup tray di multi-monitor.
- [ ] Pintasan webview yang dimatikan (`utils/webviewGuards.ts`) di WebView2 sungguhan.
- [ ] CLI `kova` di Linux/macOS sungguhan (`assets/cli/kova.sh`).
- [ ] macOS: build, updater, tray, CLI. Belum pernah dijalankan.
- [ ] Prioritas rendah: `wslc remove -f` saat definisi service berubah; apakah `.wslconfig` memengaruhi VM WSLC.

### Selisih dengan canvas (prioritas sedang, semua minor)

Hasil audit artboard canvas (flow A–H, S-*, C-*, sitemap) terhadap `src/` pada 22 November:

- [x] Add project dan Services: nama proses + PID yang memakai port; "Change port" untuk service (v3.18.0).
- [x] Banner "not answering" menyebut port yang dicetak app bila berbeda (v3.18.0).
- Item kecil (S) dari audit ini selesai di v3.16.0 (lihat T).

### Keputusan pemilik

- [ ] Ganti nama repo; lalu endpoint updater, README, dan tautan rilis dalam satu PR (lihat F).
- [ ] Code signing (G3): ditunda sampai ada adopsi atau pengguna yang terhalang SmartScreen; opsi berbayar belum diperiksa.
- [x] Menu ⋯ per service (v3.19.0). "Add tool": v3.21.0.
- [x] Services mengikuti canvas D2 (Start/Stop profil, Stop all di ⋯) sejak v3.23.0; Logs → Clear per sumber sejak v3.22.0.
- [x] Canvas status bar memakai format rincian RAM seperti aplikasi (diperbarui 5 Desember 2026, bersama penggantian nama klien di artboard lama).

### Batasan yang tetap berlaku

- WSLC tanpa network antar-container dan tanpa restart policy (lihat v1.6.0); `wslc compose` / Docker API masih menunggu Microsoft.
- Dependensi project (`vendor`, `node_modules`) tidak dipasang otomatis; `php -S` / `artisan serve` satu request sekaligus di Windows.
- Updater: private key hilang = pengguna terpasang tidak bisa auto-update; PECL tanpa checksum dari sumber.
- RAM Kova di macOS lebih kecil dari sebenarnya (proses WebKit tidak berada di bawah proses Kova).

### Ditunda — sampai ada kebutuhan pengguna

- ~~Dukungan Dockerfile/compose per project~~ — selesai di v3.20.0. Catatan lama: ditunda per 20 November 2026: belum ada kebutuhan dari pengguna; dibuka lagi bila permintaannya banyak. Bila dibuka, mulai dengan spike: verifikasi `wslc build`, bind mount folder project, dan jaringan ke service. Docker jelas bisa; dukungan wslc belum pasti dan `wslc compose` belum ada.

### Kova Editor · rilis bertahap di v3.x

Keputusan 27 November 2026: Kova Editor (VS Code Lite di dalam Kova, CodeMirror 6, Windows native dulu). Keputusan 28 November 2026: **Kova Editor tetap di v3.x**, tidak menunggu v4.0. Tiap milestone MVP menjadi rilis minor v3.x (nomor ditentukan saat rilis), tanpa memutus kompatibilitas apa pun. Desain di canvas (halaman 6 · Kova Editor); riset dan audit di catatan lokal.

- Isi: satu folder (Open Folder) dan workspace (grup Kova, import `.code-workspace` sebagai Preview), operasi file, LSP, Problems, rename dengan preview, terminal. Windows native dulu. PHP memakai Phpactor bila ada di PATH, selain itu Intelephense (fitur gratis, tanpa licence key), formatter diambil dari project (Laravel Pint, lalu PHP-CS-Fixer, lalu phpcbf), keybinding hanya gaya VS Code (tanpa Vim), tanpa UI git di MVP.

Milestone (8): tiga spike yang tidak dirilis, lalu lima milestone MVP. Selama spike dan MVP awal, Kova Editor disembunyikan di balik Settings › About › Kova Editor (spike) dan diuji dari build CI pull request. Checklist: [docs/testing/kova-editor-spike.md](docs/testing/kova-editor-spike.md).

- [x] **AI · Spike 1: jendela dan file.** Jendela editor per folder (satu folder satu jendela), Explorer, tab dengan preview, CodeMirror 6 (chunk terpisah, jendela utama hanya +3 KB), simpan atomik dengan deteksi konflik, file berubah/terhapus di disk, Quick Open, palet, pintasan browser WebView2 dimatikan di jendela editor. Perintah file hanya boleh menyentuh folder milik jendela itu.
- [x] **AJ · Spike 2: LSP.** Jembatan stdio di Rust (`editor/lsp.rs`): satu server per bahasa (Phpactor, vtsls, gopls); Vue dilayani vue_ls + vtsls yang digabung di Rust (sinkron dokumen ke keduanya, relay `tsserver/request`, diagnostics dan completion digabung); request server yang ditolak `lsp-client` dijawab Kova. Diagnostics, completion, hover, F12 (membuka file lain sebagai tab). Dibuktikan dengan server asli untuk Vue dan TypeScript; Phpactor menunggu uji Windows.
- [x] **AK · Spike 3: terminal, crash, hasil.** Lulus UAT pemilik (1 Desember 2026). Kode selesai: terminal PowerShell lewat ConPTY (`editor/term.rs`, xterm.js), pulih saat proses WebView2 mati (`ProcessFailed`: muat ulang renderer, buka ulang jendela bila browser process mati) dengan cadangan file belum disimpan di folder data Kova (`editor/backup.rs`), file dari Windows Explorer dibuka lewat drop Tauri, versi WebView2 di palet. Tersisa: uji di Windows dan keputusan lanjut / evaluasi ulang dari angka RAM nyata (target di canvas W8).
- [x] **AL · MVP 1: file dan folder.** Buat, rename, pindah, hapus ke Recycle Bin dengan undo, hot exit, watcher, encoding selain UTF-8. Kode selesai (`editor/ops.rs`, `watch.rs`, `encoding.rs`, `Explorer.vue`); menunggu uji Windows (M1-1 sampai M1-10).
- [x] **AM · MVP 2: buka dan cari.** Quick Open lengkap (`@simbol`, `:baris`), search seluruh workspace (ripgrep), split, breadcrumbs simbol. Kode selesai (`editor/search.rs`, `SearchPanel.vue`, dua grup editor; satu file satu grup); menunggu uji Windows (M2-1 sampai M2-5).
- [x] **AN · MVP 3: LSP lengkap.** Problems, rename dengan preview, code action, format on save, supervisor server, Language tools di Projects. Kode selesai (panel Problems/Output, F2 dengan pratinjau, Ctrl . dan lampu, formatter PHP dari project di `editor/format.rs`, restart dengan jeda); PHP memakai Intelephense bila Phpactor tidak ada. Language tools di Projects belum (opsional). Menunggu uji Windows (M3-1 sampai M3-8).
- [x] **AO · MVP 4: workspace dan Kova.** Grup sebagai workspace multi-root, import `.code-workspace` (Preview), tasks, path di Logs membuka baris kode, Settings › Editor. Kode selesai (`editor/kova.rs`, satu jendela beberapa folder, `LogPathLink.vue` di Logs, `EditorSettings.vue` di Settings); grup dibuka dari palet editor. Menunggu uji Windows (M4-1 sampai M4-5).
- [x] **AP · MVP 5: Kova Editor lepas dari spike.** Keadaan kosong/galat, keyboard dan aksesibilitas, terminal lengkap; toggle spike dihapus. Kode selesai (F6 antar bagian, tab dengan panah, fokus terkunci di dialog, terminal rename/kill/clear). Toggle dan label Experimental sengaja dipertahankan sampai pemilik memutuskan setelah uji Windows (M5-1 sampai M5-4).

**Dijeda 28 November 2026.** Kode spike 1–3 tetap di `main` dan ikut rilis sebagai **eksperimental** (toggle di Settings › About › Diagnostics). Arsip tetap di branch `kova-editor`. Sebelum rilis eksperimental pertama: **v3.30.0:** lulus UAT, label Experimental dilepas; saklar di Settings › General › Development tools, menyala secara bawaan.

- [x] Jendela editor tidak bisa ditutup (hanya lewat Quit). Penyebab: `onCloseRequested` di JS menutup jendela dengan `destroy()`, dan izin `core:window:allow-destroy` tidak ada di `core:default`. Perbaikan: capability `editor.json` khusus jendela `editor-*`.
- [x] Catatan rilis menyebut "experimental" dan daftar yang belum teruji di Windows (S1, S5, S10): `docs/releases/v3.28.0.md`.
- [x] PHP di Windows: Phpactor tidak mendukung Windows native. Diputuskan: Intelephense (fitur gratis, dipasang pengguna dengan `npm i -g intelephense`, tanpa licence key); Phpactor tetap dipakai bila ada di PATH.

## Fitur unggulan · setelah Kova Editor dijeda

Keputusan 28 November 2026: empat fitur dari riset paritas (Laravel Herd, ServBay, Laragon, Local, DDEV) masuk ke Kova. Semua memakai keunggulan yang sama: Kova yang menjalankan dev server, jadi Kova memegang env proses dan bisa menyambungkan fitur **tanpa mengubah file project**. Bukan MCP, bukan snapshot database, bukan share tunnel (tetap ditunda). Nomor versi ditentukan saat rilis; urutan di bawah adalah urutan kerja.

| Fitur | Di pesaing | Milestone |
|---|---|---|
| A. Dumps dan Inspector | Herd Pro (berbayar) | AQ, AR, AS |
| B. New project dari template | Laragon Quick app, Local Blueprints (WordPress saja) | AT, AU |
| C. Mail per project | Herd Pro | AV |
| D. Debug satu klik (Xdebug) | DDEV, Herd | AW |

### A · Dumps dan Inspector

Tangkap `dump()` dan `dd()` dari dev server dan proses pendamping (queue, scheduler), tampil di Kova per project dengan lompat ke file dan baris. Rancangan: Kova menyisipkan file PHP kecil lewat `auto_prepend_file` (ini milik Kova, bukan `php.ini` project) yang mengarahkan VarDumper ke pendengar lokal Kova. Data dump dibaca oleh PHP milik project itu sendiri (penerima kecil yang memakai `vendor/autoload.php` project) dan dikirim ke Kova sebagai JSON per baris, jadi Rust tidak perlu membaca format serialisasi PHP.

- [x] **AQ · Spike Dumps.** D1–D11 lulus UAT pemilik (1 Desember 2026). Kode selesai (`src-tauri/src/dumps/`, tab Dumps, saklar Settings › About › Diagnostics › Dumps (Experimental)); menunggu uji Windows dengan [docs/testing/dumps-spike.md](docs/testing/dumps-spike.md). Isi spike: Buktikan di Linux, Windows, dan project di WSL: (1) file prepend sampai ke worker `php artisan serve`, `composer run dev`, dan queue worker (ServeCommand Laravel menyaring env, jadi jalur `PHP_INI_SCAN_DIR` atau ini milik Kova harus diuji); (2) `$_SERVER['VAR_DUMPER_FORMAT']` dari prepend membuat Laravel tidak memasang dumper HTML/CLI-nya sendiri; (3) penerima JSON menangani `dd()` (request berhenti) dan dump besar; (4) halaman web project tidak berubah saat Kova tidak mendengar (dump kembali tampil seperti biasa). Hasil: keputusan lanjut atau rancangan ulang.
- [x] **AR · Dumps 1.** Tab **Dumps** di detail project: daftar dump terbaru (pohon nilai yang bisa dibuka, file:baris, URL request atau nama perintah, waktu), Open in VS Code / Kova Editor pada baris itu, Clear, Pause. Toggle per project, default menyala untuk project PHP. Batas jumlah dan ukuran dump di memori. Project non-PHP: tab tidak tampil. Kode selesai (pohon nilai dari `tree.php`, filter Requests/Commands dan cari, batas 200 dump / 16 MB); tetap Experimental sampai D1–D11 lulus di Windows. Kova Editor pada baris menunggu editor dilanjutkan.
- [x] **AS · Dumps 2: Inspector Laravel.** Per request: query (SQL, binding, durasi, tanda N+1), job, mail, log, dan exception dalam satu linimasa. Butuh spike kecil kedua: cara mendaftarkan listener event Laravel dari file prepend tanpa service provider di project. Spike dan rancangan: [docs/testing/inspector-spike.md](docs/testing/inspector-spike.md) (manifest paket milik Kova lewat `APP_PACKAGES_CACHE`, provider `kova/inspector`). Kode selesai: tampilan **Requests** di tab Dumps. Diuji dengan stub Laravel di Linux; belum dengan Laravel asli dan Windows.

### B · New project dari template

- [x] **AT · New project 1.** Tombol **New project** di Projects: Laravel, Vue (Vite), Nuxt, Go, Python. Kova memilih runtime lewat mise, menjalankan perintah resmi (`composer create-project`, `npm create vite@latest`, `npx nuxi init`, `go mod init`, `uv init` / venv) dengan output langsung di dialog, lalu project masuk ke Kova dengan port dan perintah start terdeteksi. Gagal di tengah: folder tidak dihapus diam-diam, pesan menyebut perintah yang gagal. Kode selesai (`src-tauri/src/scaffold.rs`, nama folder divalidasi, program + argumen tanpa string shell, versi lewat `mise exec` lalu `mise use`, Cancel). Go dan Python diuji otomatis di Linux; Laravel, Vue, Nuxt, dan Windows belum diuji sungguhan.
- [x] **AU · New project 2: tersambung ke service.** Pilih database (MySQL/Postgres) dan cache dari service Kova: database dibuat, `.env` diisi (`DB_*`, `REDIS_*`, `MAIL_*`), migrasi pertama ditawarkan, lalu Start. Project di WSL ikut didukung. Kode selesai untuk Laravel (template lain tanpa pilihan service). **Project di WSL belum didukung**: lokasi WSL/UNC ditolak dengan pesan. Cache Redis hanya dipakai bila PHP punya ekstensi redis. Belum diuji dengan Laravel dan service asli.

### C · Mail per project

- [x] **AV · Mail per project.** Mailpit tetap satu service; tiap project mengirim dengan penanda project (env `MAIL_*` diisi Kova ke proses dev server, tanpa mengubah `.env`). Tab **Mail** di detail project menampilkan inbox project itu (daftar, isi HTML aman, lampiran), dengan tautan ke Mailpit penuh. Kode selesai: penanda = username SMTP (Mailpit `MP_TAGS_USERNAME`), diisi hanya bila Mailpit menawarkan AUTH; rancangan dan batas di [docs/testing/mail-per-project.md](docs/testing/mail-per-project.md). Belum diuji dengan Mailpit asli dan di Windows; WSL dan container belum didukung.

### D · Debug satu klik

- [x] **AW · Debug satu klik.** Toggle **Debug** di project PHP: Xdebug (sudah diunduh Kova per versi PHP) aktif hanya untuk dev server project itu (`XDEBUG_MODE=debug`, `XDEBUG_CONFIG`), `.vscode/launch.json` dibuat bila belum ada (dengan konfirmasi), path mapping untuk project di WSL. Node: `--inspect` untuk dev server Vite/Nuxt menyusul bila diminta. Kode selesai (`src-tauri/src/debug.rs`, bagian Debug di Overview): Xdebug dimuat lewat ini milik Kova per project bila php.ini belum memuatnya, `launch.json` hanya dibuat setelah konfirmasi dan tidak pernah ditimpa. **Project di WSL dan container belum didukung** (pesan jelas, tanpa path mapping). Belum diuji dengan Xdebug asli dan Windows.

### Pemeliharaan (audit 007)

Dikerjakan di sela fitur, per nomor yang disetujui pemilik.

- [x] M2 · Logo resmi VS Code di tombol Open in VS Code (berkas Devicon, MIT; sumber di `src/assets/brand/README.md`); Kova Editor memakai ikon sendiri.
- [x] M1 · Celah `npm audit` di dependency aplikasi (5 high: `@vue/server-renderer`, `nanoid`, `postcss`, `source-map-js`) ditutup lewat `vue` 3.5.46 dan `npm audit fix` tanpa `--force`; `npm audit --omit=dev` kini 0.
- [x] M1b · Dev dependency naik versi mayor: `vite` 8.4, `@vitejs/plugin-vue` 6, `vue-tsc` 3.3, `vitest` 5.1 (vitest 3 membawa celah critical di `tinypool`). `npm audit` (termasuk dev) = 0. `package-lock.json` dibuat ulang bertahap karena bug resolver peer di npm 10.9.
- [x] M5 · `cargo clippy --all-targets` di job test CI, hanya laporan (`continue-on-error`) sampai temuannya dibereskan.
- [x] M6 · Vitest (`npm run test:unit`, juga di CI) untuk fungsi murni frontend: `shouldBlockKey`, `partOf` (dipindah ke `src/utils/logParts.ts`), dan helper Dumps, Inspector, Mail, New project. `src/editor` tidak diuji di sini.
- [x] M7 · Helper `lock()` / `lock_or_recover()` di `commands/util.rs` yang memakai data mutex yang poisoned alih-alih panic; dipakai untuk `ConfigState`, `SiteProcs`, `Workers` di `process.rs`, `workers.rs`, `lib.rs`, `tray.rs` (bukan `editor/`).
- [x] M11 · `#[allow(dead_code)]` di `autostart.rs` diganti `cfg` yang tepat (fungsi file entri hanya untuk macOS/Linux, `xml_escape` hanya untuk plist).
- [x] M10 · Tauri 2.11 → 2.12.7 (crate), plugin dialog 2.8.4, opener 2.7.3, notification 2.8.1 (kunci `~2.4` dilepas), updater 2.14.1; wry 0.57, `webview2-com` 0.39.1 (sama dengan wry). JS: `@tauri-apps/api` dan CLI ~2.12 supaya minor sama dengan crate. Tauri 2.13 belum bisa: plugin terbaru masih menuntut `tauri-utils` 2.10. Belum diuji di Windows.
- [ ] M8–M9 · putaran uji perangkat, pecah file besar saat disentuh.
- [x] M12 · Hook `KOVA_LSPDEBUG` di `editor/lsp.rs` dipertahankan dan didokumentasikan (docs/testing/kova-editor-spike.md, bagian Language server).


## Prioritas sesudah v3.39.2

- [x] **P0 · Batas 400 baris per file untuk seluruh repo.** [Inventaris, urutan migrasi dan skenario regresi](docs/tasks/refactor-400.md). Pisahkan perubahan struktur dari perubahan UX. Jalur pengguna, status, kontrak IPC dan data tersimpan harus tetap kompatibel.
- [x] **Kova utama · v3.39.3**. UX-01 sampai UX-07 mencakup hasil operasi project dan service, onboarding, cakupan aksi kelompok dan navigasi log.
- [x] **Kova utama · v3.39.4**. [UX-08 sampai UX-12](docs/tasks/v3.39.4-recovery.md) mencakup pemulihan, progres New project, tray dan log Laravel.
- [x] **Patch v3.39.5**. Panel detail sempit, tab Routes, nomor baris grid, daftar DB Redis, panel Columns. Uji: TC-UX22 sampai TC-UX26.
- [x] **Patch v3.39.6**. Warna status dari token tema, tint baris grid satu sumber, komentar kode dipersingkat (audit antislop 007 no. 3 sampai 7). Uji: TC-UX27 sampai TC-UX28.
- [x] **Patch v3.39.7**. Add missing keys ke environment Default, tab Database project dengan komponen jendela utama, filter tabel dan resize sidebar Kova Database, JSON berwarna, Console Redis, panel progres update, jendela terbuka lagi setelah update. Uji: TC-UX29 sampai TC-UX36.
- [x] **Patch v3.39.8**. Perbaikan review kode CR-01 sampai CR-08: antrean tulis config, Cancel New project, satu Open per project, urutan jawaban pemeriksaan, listener dan cancel gagal, docs serah terima. Uji: TC-UX37 sampai TC-UX41.
- [x] **Patch v3.39.9 · Kova Database: buka tabel langsung**. [Audit OT-01 sampai OT-09](docs/tasks/v3.39.9-kova-database-open-table.md): koneksi langsung ke daftar tabel, tab pratinjau, toolbar tabel satu baris, Refresh, ringkasan database, status bar. Uji: TC-KD-OT1 sampai TC-KD-OT5.
- [x] **Patch v3.39.10 · Kova Database: ringkasan, query, history, struktur**. [Audit AB-01 sampai AB-10](docs/tasks/v3.39.10-kova-database-artboard.md): size dan indexes di ringkasan, toolbar query satu baris, waktu history, toolbar struktur. Uji: TC-KD-AB1 sampai TC-KD-AB4.
- [x] **Patch v3.39.13 · Kova Database: angka, export, Open in grid, struktur**. [Audit DQ-01 sampai DQ-17](docs/tasks/v3.39.13-kova-database-data-query.md): pemisah ribuan dan NULL rata kanan (D1), Export Markdown, XLSX dan Selected rows (D4), Open in grid dan Ln/Col (Q1), kolom Key serta kartu index dan FK (S1); audit C8, C9, Q3, Q5. Uji: TC-KD-DQ1 sampai TC-KD-DQ5.
- [x] **Patch v3.39.14 · Koneksi project**. [Audit PC-01 dan PC-02](docs/tasks/v3.39.14-project-connections.md).
- [x] **Patch v3.39.15 · Kova Database: Advanced, CSV, alat schema, MongoDB, Settings**. [Audit SB-01 sampai SB-18](docs/tasks/v3.39.15-kova-database-tools.md): Advanced (C3, C10), opsi CSV (D4), banner production (X1), audit S2 sampai S5, R2, X2, X3; perbaikan MySQL tanpa password dan default MariaDB. Uji: TC-KD-SB1 sampai TC-KD-SB10.
- [x] **Patch v3.39.16 · Kova Database: TLS dan Windows auth SQL Server**. [Rincian MT-01 sampai MT-09](docs/tasks/v3.39.16-kova-database-mssql-tls.md): SSL Off, Prefer, Require dengan pemeriksaan sertifikat, Trust server certificate, dan masuk dengan akun Windows di Windows. Backend rustls (keputusan pemilik 22 Desember 2026). Uji: TC-KD-MT1 sampai TC-KD-MT6.
- [x] **Patch v3.39.17 · Kova Database: Explain dan edit struktur SQL Server**. [Rincian ME-01 sampai ME-14](docs/tasks/v3.39.17-kova-database-mssql-structure.md): Showplan XML, Analyze yang selalu di-rollback, Structure dengan DDL T-SQL, ER diagram, dan import CSV. Uji: TC-KD-ME1 sampai TC-KD-ME8.
- [x] **Patch v3.39.18 · Kova Database: crash Windows dan kesesuaian artboard**. [Rincian AP-01 sampai AP-10](docs/tasks/v3.39.18-kova-database-parity.md): stack main thread, Redis browser, Run SQL file, koneksi env, Settings, posisi kolom.
- [x] **Patch v3.39.19 · Kova Database: 25 artboard sisanya**. [Rincian AQ-01 sampai AQ-11](docs/tasks/v3.39.19-kova-database-parity-2.md): riwayat dan snippet, autocomplete, Pin to top, tab koneksi, MongoDB, jendela sempit.
- [ ] **Canvas Kova Database**. SSL dan akun Windows SQL Server, serta selisih yang disengaja, belum masuk canvas.
- [x] **Patch v3.39.11 · Kova Database: SQL Server**. [Driver tiberius](docs/tasks/v3.39.11-kova-database-mssql.md): koneksi, pohon, ringkasan, grid dengan edit, query editor, Export, `DB_CONNECTION=sqlsrv`. Diuji terhadap SQL Server 2022. Uji: TC-KD-MS1 sampai TC-KD-MS5.
- [x] **Patch v3.39.12 · Kova Database: alur koneksi**. [Audit CN-01 sampai CN-12](docs/tasks/v3.39.12-kova-database-connections.md): kartu tes hijau saat lulus, Ctrl+Klik baris env, menu dengan ikon, hasil cari `tabel.kolom`, filter cepat dari baris aktif. Uji: TC-KD-CN1 sampai TC-KD-CN5.
- [x] **Patch v3.39.20 · Mailpit dan alat schema SQL Server**. [Rincian AR-01 sampai AR-11](docs/tasks/v3.39.20-mailpit-mssql-tools.md): Recreate Mailpit, schema diff, data compare, transfer, database export, dan pemisah `GO`. Uji: TC-MA10, TC-MA11, TC-KD-AR1 sampai TC-KD-AR6.
- [ ] Lanjutkan milestone berikutnya setelah pekerjaan di atas diverifikasi. Nomor patch disesuaikan dengan urutan rilis aktual.

## Rencana v3.31+ · desain 4–5 Desember 2026

> **Mulai v3.37 dikerjakan oleh agent coding (Codex) per file tugas**, dengan review sebelum merge. Aturan kerja: [AGENTS.md](AGENTS.md). Tugas per versi dan backlog: [docs/tasks/](docs/tasks/README.md). Desain yang dirujuk diekspor ke [docs/design/artboards/](docs/design/README.md).

Disepakati 5 Desember 2026. Desain di canvas: halaman 2 (fitur Kova N-A sampai N-G), halaman 6 (Kova Editor K1 sampai K8 dan final flow), halaman 8 (Kova Database), halaman 7 (storyboard semua alur). Cakupan desain terhadap kode: audit 008 (catatan lokal). Nomor versi ditentukan saat rilis; urutan di bawah adalah urutan kerja. Tiap milestone ditutup dengan test case baru di [docs/testing/test-cases.md](docs/testing/test-cases.md) dan UAT pemilik.

Keputusan yang mengikat semua milestone di bawah:

- Tanpa Xdebug baru dan tanpa Run & Debug di Kova Editor (AW tetap seperti sekarang).
- Tanpa worktree, deploy, dan AI.
- Kova Database adalah jendela tersendiri seperti Kova Editor; fiturnya mengikuti padanan DBX, tampilannya milik Kova.
- Koneksi database project mengikuti environment project (`.env`, lalu Default, lalu environment terpilih); host remote selalu mulai Read-only.

| Milestone | Isi | Artboard |
|---|---|---|
| AX | Herd 2, Laravel log, pintu masuk editor | N-A, N-C, WS-S0/S1/S3/S4/W1 |
| AY | Kova Editor KE1: shell dan Tinker | WS-K1, K2, K5–K8, sisa final flow |
| AZ | Inspector Insights dan Profile request | N-B, N-E |
| BA | Laravel tools | N-D |
| BB | Kova Database 1: spike, koneksi, data | KD-C, KD-O, KD-D, KD-X1–X2 |
| BC | Kova Database 2: query | KD-Q |
| BD | Kova Database 3: schema, Redis, MongoDB, tab project | KD-S, KD-R, KD-X3, N-F |
| BH | Kova Database 4: koneksi dari env project, cari data | KD-C7–C9, KD-D5, KD-D6 |
| BE | Kova Editor KE2: Source Control | WS-K3 |
| BF | Kova Editor KE3–KE4: extensions | WS-K4 |
| BG | Template, Buka di HP, Sleep idle | N-G |

### AX · v3.31: Herd 2, Laravel log, pintu masuk editor

v3.31.0 (6 Desember 2026) berisi N-A1–N-A5 dan N-C1–N-C3. Sisa AX (pintu masuk editor, Flow K/L, keadaan N-A6/N-C4) dirilis sebagai v3.32.0. Uji: TC-AX1 sampai TC-AX16; pelengkap v3.31 (tray, Logs utama, Show in Laravel log, keadaan) TC-AX20 sampai TC-AX28.

- [x] **N-A1** Starter kit di New project Laravel (None, React, Vue, Livewire). Kode selesai: `composer create-project` repo starter kit resmi (`laravel/react-starter-kit`, dst.), lalu `npm install` dan `npm run build`; pratinjau perintah ikut kit. Belum diuji sungguhan.
- [x] **N-A2** `php artisan dev` (Laravel 13.16+) dikenali dari `vendor/.../Foundation/DevCommands.php`; jadi perintah utama di Linux/macOS, di Windows ditawarkan dengan catatan (pail butuh pcntl). Port lewat `SERVER_PORT` yang sudah di-set Kova.
- [x] **N-A3** Start on open: Open (detail, palet) dan Copy URL pada project yang berhenti menyalakan project dan service profilnya dulu, menunggu port menjawab, baru membuka browser; langkahnya tampil di Overview dengan Cancel. Tray juga: popup tray dan menu tray Linux memakai `site_open` (penantian di Rust, `sites/open.rs`, karena popup disembunyikan saat kehilangan fokus); baris "opening… · Cancel", gagal ditulis ke Logs project.
- [x] **N-A4** Self-healing (`heal.rs`): dev server yang mati setelah sempat menjawab dan container service yang berhenti tanpa diminta dinyalakan lagi, maksimal 3 kali dalam 5 menit; baris `[kova]` di Logs, toast dengan View log, notifikasi OS; saklar Restart after a crash per project dan per service. Hitungan direset saat pengguna menekan Start.
- [x] **N-A5** Health check jalan sendiri saat lockfile (`composer.lock`, `package-lock.json`, pnpm, yarn, bun) berubah, dengan sebabnya di Overview dan saklar per project; banner port bentrok menawarkan Use <port> and start. Info git (branch, jumlah commit) belum.
- [x] **N-A6** Keadaan kosong, gagal, dan batas restart tercapai. New project tanpa internet saat starter kit dipilih ("Starter kits aren't available offline", Try again, Create nonaktif; cek dilewati bila proxy di-set). Sejak v3.39.4: kartu "wasn't opened" dengan tahap service, dev server dan browser serta Use <port> (UX-08), kartu "Automatic restart stopped" dengan jumlah percobaan dan penyebab terakhir yang aman (UX-09), Hide pada New project (UX-10). Uji: TC-UX11 sampai TC-UX17.
- [x] **N-C1** Tab Logs project Laravel: pilihan Laravel log (`laravel.log` atau file harian terbaru, 2 MB terakhir), filter level, entri sama digabung, frame vendor diringkas, klik frame membuka Kova Editor di baris itu, Copy trace. Layar Logs utama: tab Laravel log dengan chip per project Laravel (memakai `LaravelLogPanel`).
- [x] **N-C2, N-C3** Link `kova://open?file=..&line=..`: provider Inspector mengisi `config('app.editor') = 'kova'` bila project belum mengatur editor (Laravel membuat link `kova://open?...` untuk nama editor yang tidak dikenal), Kova terdaftar sebagai pembuka `kova://` (Windows: HKCU, Linux: xdg-mime; macOS belum), link diteruskan ke Kova yang berjalan lewat kanal kontrol, file dibuka di Kova Editor. Hanya file di dalam folder project; selain itu ditolak dengan toast Copy path. Butuh Dumps menyala (provider Inspector). Editor menampilkan baris "Opened from a kova:// link / the Laravel log · <error>" (error dicari di Laravel log untuk link) dengan **Show in Laravel log** yang membuka jendela utama di Logs › Laravel log project itu (`editor_show_laravel_log`).
- [ ] **N-C4** Keadaan: log kosong, file tidak terbaca, protokol belum terdaftar. Selesai: log belum ada (Open storage/logs), file harian (Older days bisa dibuka), log besar (2 MB terakhir, Open in Kova Editor), link ditolak (toast Copy path, sejak v3.31.0), "Line N no longer exists … Opened at the end instead" di editor. Sejak v3.39.4: "Lines read" (5.000 baris terakhir dalam batas 2 MiB, maksimal 500 entri) dengan alasan pemotongan, tab Today dan Older days, "Unable to read log" dengan Retry (UX-12, TC-UX20). Belum: protokol belum terdaftar di macOS (UAT terpisah).
- [x] Audit 008 no. 1–2: menu **Open…** di Projects (Open folder Ctrl O, Open .code-workspace dengan pratinjau, Recent yang bisa dibersihkan), Projects kosong dengan Open folder dan Import, tombol Open grup sebagai workspace, Show window bila jendelanya sudah ada (satu folder satu jendela), banner Add to Kova untuk folder di luar Kova, Add folder to workspace yang membuat grup. Recent di `editor-recent.json`. Uji: TC-AX29 sampai TC-AX34.
- [x] Audit 008 no. 8–9: K3 baris Image di Overview mode Dockerfile (`built 11:02 in 38 s · 24.1 MB`): waktu dan ukuran dari `image list --format json` engine, lama build diukur skrip run (`Image built in N s`); nilai yang tidak dilaporkan engine ditulis "size not reported by wslc". K6 pilihan "Service that answers on the port" di Project settings mode Compose dengan Port on this PC / Port in the container; bila compose belum memetakan port project ke service itu, Kova menambah override `127.0.0.1:<port>:<port container>`; Overview menampilkan Answers on. L3 baris PATH (versi di luar mise, `apt · /usr/bin/go`) di Runtimes › WSL yang memakai mise. Uji: TC-AX13 sampai TC-AX16. Belum diuji dengan wslc sungguhan (nama subperintah image di wslc belum dipastikan).

### AY · v3.33: Kova Editor KE1, shell dan Tinker

- [x] **K1** Shell lengkap: baris atas (`TitleBar.vue`) dengan menu bar File, Edit, Selection, View, Go, Terminal, Help (`MenuBar.vue`, isi dari `menus.ts` menunjuk perintah palet; perintah Edit/Selection dan dev server baru di `shellCommands.ts`; Alt atau F10 memfokuskan, Alt+huruf membuka menu, panah dan Esc), command center yang membuka Quick Open, chip dev server project (`devServer.ts`: running :port, Starting, Start <nama>; menu Open in Browser, Restart, Stop; Ctrl Alt R) memakai `site_start`/`site_restart`/`site_stop`/`site_open` dan event `site-status-changed`. View **Outline** di activity bar (`OutlineView.vue`, pohon documentSymbol yang sama dengan breadcrumbs, mengikuti kursor). Explorer: chip jenis file per ekstensi (`fileIcons.ts`), huruf status git M/U/A/D/R/C dari command baru `editor_git_status` (`git status --porcelain=v1 -z --ignored`, parser diuji), file .gitignore redup, file nesting (`nesting.ts`: composer.lock, lockfile npm/yarn/pnpm/bun, .env.*). Jendela tetap memakai bingkai native (tombol jendela tidak digambar ulang); tombol Back/Forward belum (riwayat navigasi belum ada).
- [x] **K2** Quick Open: prefix `%` (cari teks lewat mesin search ripgrep yang sama dengan side bar Search, 200 hasil pertama lalu Open Search), `k ` (aksi Kova: start/stop/restart dev server, Open localhost, Start services, Open Logs, Open Services, Show in Kova, New Tinker scratch), daftar prefix saat kotak kosong dan saat mengetik `?`. Prefix `>`, `@`, `:` tetap. `k` tanpa spasi tetap mencari file. Kode: `src/editor/quickPrefixes.ts`, `quickModes.ts`. Uji: TC-AY20 sampai TC-AY27.
- [x] **K5** View Kova di activity bar (ikon keempat): status dev server tiap project Kova di jendela ini (workspace: semua project), perintah dan port, Start/Stop/Restart/Open, service profil dengan Start services, 5 baris Logs terakhir (sejak jendela dibuka, atau baris terakhir sebelum proses berhenti), Open Logs, Open Services, Show in Kova (event `kova-editor-show` ke jendela utama), Add to Kova untuk folder di luar Kova. Memakai `site_start`/`site_stop`/`site_restart`, `site-status-changed`, `services_status`, `cmd-output`. Kode: `src/editor/KovaView.vue`, `kovaStore.ts`. Uji: TC-AY28 sampai TC-AY31. Belum: Captured (Dumps, Mail, Health check) dan Problems gabungan dari canvas.
- [x] **K6** Tab Tinker untuk project Laravel (Ctrl Alt T, `k` › New Tinker scratch, tombol Tinker di view Kova). `php artisan tinker` dengan PHP project (`mise env`) dan environment project Kova, satu proses per project per jendela, berhenti saat tab ditutup, Stop, atau jendela ditutup. Ctrl Enter mengirim pilihan atau seluruh isi tab; Rust memecah pernyataan (kurung atau string belum ditutup ditolak dengan nomor baris), PHP menjalankan tiap pernyataan dengan protokol penanda sendiri, hasil per pernyataan (`= nilai`, keluaran, error dengan baris), berhenti di error pertama. Batas jujur: 30 s per run (lewat: sesi dimulai ulang), 64 KB per pernyataan, 256 KB per run, 60 s boot. Scratch disimpan per project di storage jendela, bukan file `scratch.php` di project. Kode: `src-tauri/src/editor/tinker.rs`, `src/editor/TinkerTab.vue`, `tinker.ts`. Uji: TC-AY32 sampai TC-AY39. Belum diuji dengan project Laravel sungguhan.
- [x] **K7, K8** Tampilan kosong (`Watermark.vue`): logo redup dan pintasan yang bisa diklik (Show all commands, Go to file, Find in files, Toggle terminal, Restart dev server untuk project Kova, New Tinker scratch bila perintah Tinker ada). Keadaan view baru: Outline tanpa file, tanpa language server, server belum terpasang (Copy install command), server berhenti (Restart), memuat, tanpa simbol; Explorer tanpa git di PATH, bukan repo git, git status gagal. Keadaan Source Control, Extensions, Tinker, dan view Kova di canvas K8 ikut fitur masing-masing.
- [x] Audit 008 no. 3–7, 10–12: Save as… (simpan gagal dan Ctrl Shift S), dialog Keep both / Replace saat memindah ke nama yang ada, error `.code-workspace` dengan baris, kolom dan potongan file plus Open in Kova Editor, Stop idle servers (Settings › Editor, bawaan 30 menit) dan RAM language server terpisah di status bar, Show window (v3.32), setting dari `.vscode/settings.json` dan `.code-workspace` diterapkan ke jendela dengan daftar What was applied. **Belum:** W6 task background sebagai project Kova (pindah ke milestone berikutnya), tautan permanen "Use settings" untuk `.code-workspace` satu folder, dan RAM per jendela editor (WebView berbagi proses dengan Kova). Uji: TC-AY40 sampai TC-AY47.

### AZ · v3.34: Inspector Insights dan Profile request

- [x] **N-B1** Penanda query slow (ambang per project, bawaan 100 ms), duplicate (SQL dan binding sama), N+1 (SQL sama, binding beda, 3 kali atau lebih) dengan saran `with('relasi')` dan baris kode app yang menjalankannya (Open line).
- [x] **N-B2** Only slow dan tab Views: view yang dirender, berapa kali, data yang dikirim (ringkasan tipe dan jumlah), Open file Blade. Waktu render per view belum diukur.
- [x] **N-B3** Timeline (boot sampai route, query, view, mail dengan durasi, job, log, exception, response) dengan catatan bila mail atau query memakan setengah request; Replay ke `127.0.0.1:<port project>` saja (`dumps/replay.rs`, header `X-Kova-Replay`, hasilnya ditandai replay) dan Copy as curl.
- [x] **N-B4** Konfirmasi Replay untuk selain GET (fokus awal Cancel), ringkasan body, header, cookie. Body di atas 64 KB atau upload file tidak direkam, jadi Replay mati untuk request itu.
- [x] **N-B5** Keadaan: belum ada request (Open localhost), Only slow kosong (Set to 50 ms, Turn off), Replay gagal (dev server berhenti: Start and replay; 419: sesi kedaluwarsa). Uji: TC-AZ1 sampai TC-AZ10.
- [x] **N-E1–E3** Profile request: ekstensi profiler diunduh per versi PHP (pola PECL yang ada), aktif hanya untuk request yang diminta; flame graph dan tabel fungsi. Mulai dengan spike: xhprof atau SPX, dan dukungan Windows. Selesai: spike memilih xhprof (build Windows di sumber PECL resmi, Apache 2.0; SPX tanpa build Windows dan GPL), catatan di `docs/testing/profile-spike.md`. Tab Profile per project PHP: Install xhprof (Windows, `pecl.rs`, php.ini tidak diubah; macOS/Linux lewat `pecl install`), saklar Load xhprof (ini milik Kova lewat `PHP_INI_SCAN_DIR`, stub prepend meneruskan ke prepend Dumps), Record next request dengan filter path, lewati aset, dan batas 5 menit (klaim `rename()` atomik, jadi hanya satu request). Rust (`profile/mod.rs`) membaca hasil `xhprof_disable()` menjadi tabel fungsi (calls, inclusive, exclusive, gabungan rekursi `@N`) dan flame graph SVG tanpa pustaka; klik fungsi membuka file:baris di Kova Editor. Tombol Profile next request di Inspector › Requests. Keadaan: belum terpasang, mengunduh, gagal unduh/tidak ada build, timeout, profil kosong, WSL/container tidak didukung. Menyimpang dari NE1: xhprof dimuat per project (saklar) karena ini hanya dibaca saat PHP mulai; perekaman tetap satu request. Test: TC-AZ20..TC-AZ39.

### BA · v3.35: Laravel tools

- [x] **N-D1** Artisan di palet: ketik `artisan` (atau pilih Artisan…), daftar perintah project terpilih dari `php artisan list --format=json` dengan PHP dan env project (`artisan.rs`), di-cache sampai `composer.lock` berubah, perintah terakhir di atas.
- [x] **N-D2** Form dari signature: argumen jadi isian, opsi tanpa nilai jadi checkbox, opsi bernilai jadi isian; pratinjau perintah selalu terlihat; Run mengalirkan output (juga ke Logs project), exit code dan durasi, Copy; file yang dibuat `make:*` bisa dibuka di Kova Editor. Pemakaian dari EXPLAIN/Structure menunggu Kova Database.
- [x] **N-D3** Route explorer: `route:list --json`, filter, buka controller di editor.
- [x] **N-D4** Queue & Schedule: job gagal (retry, forget), `schedule:list`, jalankan satu task.
- [x] **N-D5** Keadaan: membaca daftar perintah, app gagal boot (exit code, penyebab dengan file dan baris di project, Laravel log, Try again), kosong (routes, job gagal, schedule), queue `sync` (banner ke tab Environment). Uji: TC-BA1 sampai TC-BA8, TC-BA20 sampai TC-BA39.

### BB · v3.36: Kova Database 1, spike, koneksi, data

v3.36.0 (9 Desember 2026). Jendela Kova Database (`src/database/`, `src-tauri/src/db/`, label `kova-db`, chunk sendiri); kontrak `db/types.rs` ⇄ `database/api.ts`. Pintu masuk: tombol Database di detail project, tray, palet. Uji: TC-BB1 sampai TC-BB20.

- [x] **Spike** sqlx 0.8 (MySQL/MariaDB, PostgreSQL, SQLite bundled; rustls), redis 1.8, mongodb 3.10 (bson 3), russh 0.66 untuk tunnel SSH, keyring 3. Catatan di `docs/testing/kova-database-spike.md`. Ukuran binary belum diukur (perkiraan +8–12 MB). Redis/MongoDB: hanya Test dan connect; browsing di BD.
- [x] **KD-C1–C6** Welcome dengan koneksi dari .env project, pemilih tipe (kategori, cari, keyboard), form General/SSL/Tunnel dengan Test per langkah, import DBeaver (`data-sources.json` + kredensial) dan Navicat `.ncx` (password 12+), menu koneksi. Password dan rahasia SSH hanya di keyring OS (layanan `kova-database`); koneksi di `db-connections.json` tanpa rahasia. Bagian Advanced (timeout, charset, init SQL) belum.
- [x] **KD-O1–O3** Pohon lazy dengan jumlah per grup, kolom dan index; menu tabel (Copy CREATE, Truncate, Drop dengan mengetik nama); cari objek dan kolom (Ctrl P).
- [x] **KD-D1–D4** Grid berhalaman (100/200/500), sort multi kolom, filter WHERE terstruktur dan menu header, edit tertampung dengan preview SQL lalu Apply dalam satu transaksi (update/delete harus tepat 1 baris), penampil sel panjang/biner, export CSV/JSON/INSERT (halaman atau semua). Tabel tanpa PK dan view baca saja.
- [x] **KD-X1–X2** Kunci production di backend (tulis ditolak sampai Unlock 5–60 menit, dengan mengetik nama koneksi; chip hitung mundur) dan keadaan gagal per jenis error dengan Copy details; sambung ulang otomatis saat koneksi putus.
- [x] Koneksi dari project Kova: `project:<id>` dari `.env` dengan nilai Environment Kova lebih kuat; password dibaca saat terhubung; `APP_ENV=production` menandai production. Belum diuji dengan server MySQL/PostgreSQL, Redis, MongoDB, atau SSH sungguhan.

### BC · v3.37: Kova Database 2, query

- [x] **KD-Q1** Editor SQL (CodeMirror yang sama dengan Kova Editor) dengan autocomplete dari skema.
- [x] **KD-Q2** History per koneksi (bawaan 1000) dan snippet.
- [x] **KD-Q3** EXPLAIN sebagai pohon; di BD, Suggest index membuka rancangan index di Structure.
- [x] **KD-Q4** Preview perubahan: UPDATE/DELETE dijalankan dulu sebagai SELECT, jumlah baris dikonfirmasi.
- [x] **KD-Q5** File `.sql`: buka, simpan, jalankan sebagian.

### BD · v3.38: Kova Database 3, schema, Redis, MongoDB, tab project

- [x] **KD-S1** Structure editor; project Laravel menghasilkan migration, selain itu ALTER.
- [x] **KD-S2** ER diagram.
- [x] **KD-S3** Schema diff dengan sync SQL (production: lewat kunci X1).
- [x] **KD-S4** Data compare dan transfer.
- [x] **KD-S5** Import CSV/Excel dan ekspor database SQL.
- [x] **KD-R1, R2** Redis (SCAN, TTL, semua tipe) dan MongoDB (dokumen, filter).
- [x] **KD-X3** Settings Kova Database, termasuk pintasan keyboard sesuai artboard X3 (disetujui pemilik, 6 Desember 2026).
- [x] **N-F1–F10** Tab Database di detail project tetap ada sebagai tampilan cepat, dengan tombol Open in Kova Database (keputusan pemilik, 6 Desember 2026).

#### Patch v3.38.1

- [x] Menu bawaan webview dibatasi di Editor dan Database. Menu konteks Kova dan area pengeditan tetap bisa dipakai.
- [x] Filter, projection, dan sort MongoDB production menolak `$where`, `$function`, dan `$accumulator`.

#### Patch v3.38.2

- [x] Konfirmasi fingerprint SSH sebelum menyimpan host baru. Uji tunnel terpisah dan hasil uji koneksi mengikuti konfigurasi yang diuji.
- [x] Konfirmasi perubahan tertunda sebelum meninggalkan tab Database project.
- [x] Seleksi rentang grid dengan Shift dan pemilihan beberapa baris dengan Ctrl atau Cmd.

### BH · v3.39: Kova Database 4, koneksi dari env project, cari data

Keputusan pemilik 11–12 Desember 2026: koneksi project tidak lagi dibuat otomatis dari `DB_*`. Pengguna memilih sumber env (file `.env*` atau environment Kova), memblok baris yang membentuk satu koneksi, memilih tipe, dan Kova menyimpan nama key (nilai dibaca saat terhubung). Satu project boleh punya banyak koneksi. Cari data mengikuti padanan DbGate (cari di server, sintaks filter) dan DBX (Highlight, Replace, cari di seluruh database), kode ditulis sendiri. Tugas rinci: [docs/tasks/v3.39-BH-kova-database-connections-search.md](docs/tasks/v3.39-BH-kova-database-connections-search.md).

- [x] **KD-C7, C8** Add connection from env: sumber, blok baris (rahasia tidak dikirim ke UI), tipe dan pemetaan key, Test, Add.
- [x] **KD-C9** Koneksi tertaut sebagai entitas biasa; sidebar By project / folder / type; Edit keys, Copy values, Remove; tab Database project memakai koneksi tertaut; migrasi `project:<id>` lama dengan Query history ikut pindah.
- [x] **KD-D5** Cari di tabel: Filter rows di server (OR semua kolom, sintaks `^ $ ~ = > NULL TODAY`, spasi = dan, koma = atau), Highlight dengan next/prev, Replace lewat daftar perubahan.
- [x] **KD-D6** Cari di seluruh database: tabel bertahap, read-only, batas waktu per tabel, Stop, hasil per tabel dengan Open row / Open all.

### v3.40: kesesuaian Kova dan Kova Editor dengan canvas

Keputusan pemilik 25 Desember 2026: didahulukan dari Source Control, yang mundur ke v3.41 (extensions v3.42, template v3.43). Dasarnya [checklist audit 126 artboard](docs/tasks/kova-artboard-checklist.md). Tombol utama dan font kode mengikuti canvas; Services tetap tabel dengan saklar; bagian yang lebih baru di aplikasi dipertahankan dan canvas yang diperbarui.

- [x] **v3.40.0** Bug dan bagian yang berulang. [Rincian AS-01 sampai AS-12](docs/tasks/v3.40.0-kova-parity.md).
- [x] **v3.40.1** Services, Runtimes, Logs, Settings, dan alur project. [Rincian AT-01 sampai AT-12](docs/tasks/v3.40.1-kova-screens.md).
- [x] **v3.40.2** Inspector, Laravel log, Queue, Profile, dan tab Database. [Rincian AU-01 sampai AU-11](docs/tasks/v3.40.2-kova-tools.md).
- [x] **v3.40.3** Audit 48 artboard Kova Editor dan perbaikan 11 bug-nya ([rincian](docs/tasks/v3.40.3-kova-editor-fixes.md)).
- [x] **v3.40.4** Kova Editor: gaya bersama jendela editor. [Rincian AW-01 sampai AW-09](docs/tasks/v3.40.4-kova-editor-shell.md).
- [x] **v3.40.5** Keamanan data: menyimpan file di Kova Editor, pilihan kolom di Export, daftar koneksi project, dan tes editor di CI. [Rincian DS-01 sampai DS-32](docs/tasks/v3.40.5-data-safety.md).
- [x] **v3.40.6** Integritas data dan keandalan editor: Infinity dan NaN, Search, hard link, dan Trash di Linux. [Rincian DI-01 sampai DI-20](docs/tasks/v3.40.6-data-integrity.md).
- [x] **v3.40.7** Kova Editor: import `.code-workspace`, panel workspace, halaman Settings Editor, dan Open Recent. [Rincian EW-01 sampai EW-26](docs/tasks/v3.40.7-editor-workspace.md).
- [ ] **v3.40.8** Uji integrasi dengan database sungguhan, Export dengan cursor atau snapshot, dan hasil yang konsisten saat data berubah selama Export. Juga CR-147-08: Explain dari Inspector memakai teks float dari sisi PHP, karena `precision` PHP membulatkan binding (1.234567890123456 menjadi 1.2345678901235). Dan CR-148-05: kunci Recent dan jendela editor di Linux membedakan huruf besar. Tes autocomplete SQL (`query.test.ts`) bergantung pada batas waktu parsing CodeMirror, jadi bisa gagal di mesin yang sibuk.
- [ ] **QA otomatis** (menunggu keputusan): Playwright dengan IPC tiruan, lalu tauri-driver, lalu aplikasi terpasang. Isolasi data harus ada lebih dulu.

### BE · v3.41: Kova Editor KE2, Source Control

- [ ] **K3** Source Control: perubahan, stage/unstage, commit, diff, branch, pull/push lewat git di PATH. Tanpa UI merge conflict lanjutan di versi pertama.

### BF · v3.42: Kova Editor KE3–KE4, extensions

- [ ] **K4 · KE3** Extensions dari Open VSX yang deklaratif saja (tema, ikon, snippet, grammar), dipasang per pengguna.
- [ ] **KE4 · Spike extension host.** Bisakah extension berbasis kode berjalan (Node terpisah, API minimum)? Hasil: keputusan lanjut atau berhenti di KE3.

### BG · v3.43: template, Buka di HP, Sleep idle

- [ ] **N-G1, G2** Save as template dari project yang ada; muncul di New project.
- [ ] **N-G3** Buka di HP: alamat LAN + QR, dengan peringatan firewall.
- [ ] **N-G4** Sleep idle projects: dev server dihentikan setelah tidak dipakai, bangun saat dibuka.
- [ ] **N-G5** Keadaan.

### v4.0 · pemutusan kompatibilitas Servel (belum dijadwalkan)

Hanya berisi perubahan yang memutus kompatibilitas. **Nama repo tidak diganti**: tetap `devhardiyanto/servel`.

- Perintah terminal `servel` dihapus; hanya `kova`. Pemberitahuan di terminal ("keeps working until v4.0") merujuk ke rilis ini.
- Kandidat, masing-masing butuh migrasi dan keputusan terpisah: nama container/volume `servel_*` → `kova_*`, folder data dengan bundle id lama (`com.devhardiyanto.servel`), field config lama (`versionProvider`), migrasi config v7.
