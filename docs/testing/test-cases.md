# Test case Kova

Panduan, arti status, dan aturan bukti: [README.md](README.md). Langkah dan hasil yang diharapkan diambil dari artboard flow di canvas desain *Servel v3 UI* (A1–H6; nama canvas dari sebelum ganti nama ke Kova), ditambah kasus khusus OS dan regresi dari rilis 3.10.x sampai v3.16.0.

Kolom **W** = Windows, **L** = Linux. Bukti: `evidence/<versi>/<ID>-<W|L>.<ext>`.

## Catatan putaran

| Putaran | Versi Kova | OS (W / L) | Engine | mise | Tanggal | Penguji |
|---|---|---|---|---|---|---|
| 1 | v3.15.3 | Windows 11 … / Ubuntu … | wslc … / Docker Engine … + Compose … | … | … | … |

## Ringkasan

| Bagian | Jumlah | W ✅ | L ✅ | Milestone yang menutup |
|---|---|---|---|---|
| A · Onboarding | 9 | 0 | 0 | v3.10.x, v3.12.0 |
| B · Add project | 13 | 0 | 0 | v3.10.x, v3.15.0, v3.24.0, v3.25.1 |
| C · Project gagal | 10 | 0 | 0 | v3.10.x, v3.21.1–v3.21.3 |
| D · Services | 10 | 0 | 0 | v3.12.0, v3.14.0, v3.15.3, v3.25.1, v3.26.2 |
| E · Runtimes | 14 | 0 | 0 | v3.13.0, v3.15.4, v3.16.0, v3.24.0, v3.26.0 |
| F · Update | 7 | 0 | 0 | v3.13.0, v3.16.2 |
| G · Logs | 10 | 0 | 0 | v3.11.0, v3.16.0, v3.22.0, v3.25.1, v3.26.0 |
| H · Environments | 10 | 0 | 0 | v3.10.x, v3.16.1, v3.22.0 |
| I · Port & Terminal | 8 | 0 | 0 | v3.18.0, v3.26.0, v3.26.2 |
| J · Custom service & menu | 9 | 0 | 0 | v3.19.0, v3.24.0, v3.25.1, v3.26.2 |
| K · Container mode | 7 | 0 | 0 | v3.20.0, v3.25.1, v3.26.0 |
| L2 · Runtimes WSL & Add tool | 8 | 0 | 0 | v3.21.0, v3.25.0, v3.26.0, v3.26.2 |
| S · Scripts / dev server | 7 | 0 | 0 | v3.11.0 |
| P · Kelompok & urutan project | 11 | 0 | 0 | v3.15.0, v3.26.2 |
| T · Tray & jendela | 9 | 0 | 0 | v3.10.x, v3.14.1, v3.15.0 |
| U · Tampilan & aksesibilitas | 21 | 0 | 0 | v3.14.0, v3.15.0, v3.15.1, v3.16.0, v3.22.0, v3.23.0, v3.26.0, v3.26.2 |
| R · Proses tambahan, log service, notifikasi | 10 | 0 | 0 | v3.27.0 |
| X · Fitur Experimental | 6 | 6 | 0 | v3.28.0 |
| Y · Dumps 1 dan Inspector | 11 | 11 | 0 | v3.29.0 |
| MA · Mail per project | 9 | 9 | 0 | v3.29.0 |
| NP · New project | 14 | 14 | 0 | v3.29.0 |
| DG · Debug satu klik | 8 | 0 | 0 | v3.29.0 |
| V · Peningkatan v3.30 | 12 | 0 | 0 | v3.30.0 |
| BB · Kova Database 1 | 20 | 0 | 0 | v3.36.0 |
| BC · Kova Database query | 14 | 0 | 0 | v3.37.0–v3.37.1 |
| BD · Kova Database 3 | 35 | 0 | 0 | v3.38.0 |
| BDP · Menu konteks dan MongoDB production | 4 | 0 | 0 | v3.38.1 |
| BDP2 · SSH, navigasi dan grid | 7 | 0 | 0 | v3.38.2 |
| BH · Koneksi dari env dan pencarian data | 12 | 0 | 0 | v3.39.0 |
| BHP · PostgreSQL, Redis dan koneksi dari env | 10 | 0 | 0 | v3.39.1 |
| BHU · Pengaturan koneksi | 8 | 0 | 0 | v3.39.2 |
| UX · Kova utama dan regresi | 10 | 0 | 0 | v3.39.3 |
| UX · Pemulihan dan konsistensi | 11 | 0 | 0 | v3.39.4 |
| UX · Panel sempit, Routes, grid dan Redis | 5 | 0 | 0 | v3.39.5 |
| UX · Warna dari token | 2 | 0 | 0 | v3.39.6 |
| UX · Env health check, tab Database dan Kova Database | 8 | 0 | 0 | v3.39.7 |
| UX · Perbaikan review kode | 5 | 0 | 0 | v3.39.8 |
| KD · Buka tabel langsung | 5 | 0 | 0 | v3.39.9 |
| KD · Ringkasan, query, history, struktur | 4 | 0 | 0 | v3.39.10 |
| KD · SQL Server | 5 | 0 | 0 | v3.39.11 |
| KD · Alur koneksi dan filter cepat | 5 | 0 | 0 | v3.39.12 |
| KD · Angka, export, Open in grid, struktur | 6 | 0 | 0 | v3.39.13 |
| KD · Koneksi project | 3 | 0 | 0 | v3.39.14 |
| KD · Advanced, opsi CSV, alat schema, MongoDB | 10 | 0 | 0 | v3.39.15 |
| KD · TLS dan Windows auth SQL Server | 6 | 0 | 0 | v3.39.16 |
| KD · Explain dan edit struktur SQL Server | 8 | 0 | 0 | v3.39.17 |
| KD · Crash Windows dan kesesuaian artboard | 9 | 0 | 0 | v3.39.18 |
| KD · Kesesuaian artboard, bagian 2 | 8 | 0 | 0 | v3.39.19 |
| KE · Kova Editor, bug hasil audit | 7 | 0 | 0 | v3.40.3 |
| KE · Kova Editor, gaya jendela | 13 | 0 | 0 | v3.40.4 |
| DS · Keamanan data | 17 | 0 | 0 | v3.40.5 |
| DI · Integritas data | 10 | 0 | 0 | v3.40.6 |
| EW · Workspace dan Settings Editor | 12 | 0 | 0 | v3.40.7 |
| W · Khusus Windows | 12 | 0 | ➖ | v3.10.x, v3.16.2, v3.17.0, v3.21.2, v3.24.0 |
| L · Khusus Linux | 13 | ➖ | 0 | v3.12.0, v3.15.2, v3.15.3, v3.25.1, v3.26.2 |

---

## A · Onboarding (canvas A1–A9)

Persiapan: lihat README → *Cara menyiapkan ulang*.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-A1 | Buka Kova pertama kali, atau Settings → General → Run setup again. | Onboarding terbuka. Engine diperiksa otomatis tanpa klik; Continue nonaktif sampai hasil keluar. | ⬜ | ⬜ | | |
| TC-A2 | Tunggu hasil cek engine, lalu klik Continue. | **W:** baris WSL containers siap dengan versi WSL ≥ 3.0.1; Docker tidak wajib. **L:** baris Docker siap (Docker Engine, bukan Desktop). Continue aktif. | ⬜ | ⬜ | | |
| TC-A3 | Langkah Runtimes dengan mise belum terpasang. | **W:** tombol Install mise; "I'll install it myself" menampilkan `winget install jdx.mise` + Check again. **L:** perintah `curl https://mise.run \| sh` + Copy + Check again. | ⬜ | ⬜ | | |
| TC-A4 | **W:** klik Install mise. | Output winget tampil baris per baris di kartu, beserta progres; tombol dikunci selama proses, Back tetap ada. Gagal → status *mise install failed* dengan Retry. | ⬜ | ➖ | | |
| TC-A5 | Setelah mise terpasang (W: lewat A4; L: pasang manual lalu Check again). | Versi mise tampil; log tetap terlihat; Continue aktif. | ⬜ | ⬜ | | |
| TC-A6 | Langkah First project: klik Choose folder, lalu ulangi dengan Skip for now. | Dialog folder bawaan OS terbuka. Skip for now → Projects dengan empty state. | ⬜ | ⬜ | | |
| TC-A7 | Pilih folder project Laravel (ada `artisan` dan `composer.json`). | Terdeteksi Laravel; perintah `php artisan serve --host=127.0.0.1 --port={port}`; port bebas terisi; versi PHP dari `mise.toml` bila ada. | ⬜ | ⬜ | | |
| TC-A8 | Klik Add & start. | Onboarding tertutup, Projects menjadi layar pertama, project berstatus Starting. | ⬜ | ⬜ | | |
| TC-A9 | Tunggu sampai berjalan, lalu klik Open localhost:port. | Status Running, toast konfirmasi; browser default membuka `http://localhost:<port>`. Buka ulang Kova → langsung ke Projects, tanpa onboarding. | ⬜ | ⬜ | | |

## B · Add project (canvas B1–B7)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-B1 | Di Projects klik Add project; ulangi dari empty state Projects (tanpa project). | Keduanya membuka dialog pilih folder, lalu alur Add project. | ⬜ | ⬜ | | |
| TC-B2 | Di dialog folder klik Cancel. | Kembali ke Projects tanpa perubahan. | ⬜ | ⬜ | | |
| TC-B3 | Pilih folder project Node (mis. Nuxt/Vite). | Modal Add project dengan skeleton selama deteksi; Save dikunci sampai deteksi selesai. | ⬜ | ⬜ | | |
| TC-B4 | Periksa hasil deteksi, klik Save (tanpa start). Lalu tambah project lain dengan port yang sudah dipakai. | Semua field terisi. Save menyimpan tanpa menjalankan. Port bentrok → pesan jelas sebelum start. | ⬜ | ⬜ | | |
| TC-B5 | Add project dengan pilihan Services = sebuah profil dan *Start services with project* dinyalakan, lalu Save & start. | Modal tertutup, project baru terpilih, output tampil di panel kanan; service di profil itu ikut menyala. | ⬜ | ⬜ | | |
| TC-B6 | Tunggu sampai Running. | Port tampil di kartu dan panel detail; tombol utama Open localhost:port. | ⬜ | ⬜ | | |
| TC-B7 | Klik Open. | Browser default membuka `http://localhost:<port>`; tidak ada domain `.test` atau HTTPS lokal. | ⬜ | ⬜ | | |
| TC-B8 | Add project untuk folder backend Node: `shop-api` (Hono), `acme-api` (Express), `billing-worker` (Fastify), `acme-admin` (NestJS), `docs-api` (AdonisJS, ada `ace`), masing-masing dengan script `dev`. | Terdeteksi Hono / Express / Fastify / NestJS / AdonisJS dengan logo 28 px; perintah `npm run dev` (pnpm/yarn/bun mengikuti lockfile); alasan mis. "hono in package.json dependencies · src/index.ts · Node … from mise.toml". | ⬜ | ⬜ | | v3.15.0 |
| TC-B9 | Add project `acme-web` yang `package.json`-nya memuat `react` + `vite` + `express` dan script `dev`. Ulangi dengan React tanpa backend (Vite, lalu `react-scripts`), dan dengan folder Go (`go.mod`). | Campuran React + Express → **Express** (backend menang), `npm run dev`. React + Vite → "Vite · React" dengan logo React, `--port {port} --strictPort`. `react-scripts` → "React", `npm run start`. Go → "Go", `go run .` (atau `air`). | ⬜ | ⬜ | | v3.15.0 |
| TC-B10 | Lihat chip jenis di kartu, panel detail (Type), dan Project settings → Detect pada project lama. | Chip berlogo dengan garis/latar warna merek dan teks normal; Express/Fastify/Next.js terlihat jelas (logo warna teks). Jenis tanpa logo = chip abu-abu. Detect memperbarui jenis setelah Save. Tidak ada permintaan jaringan untuk ikon. | ⬜ | ⬜ | | v3.15.0 |
| TC-B11 | Add project, pilih folder yang sudah menjadi project (juga dengan garis miring di akhir atau huruf besar-kecil berbeda). | Dialog *<project> already uses this folder*; Show <project> menutup dialog dan memilih project itu; Choose another folder membuka pemilih folder lagi; tidak ada project ganda. | ⬜ | ⬜ | | v3.24.0 (canvas B13) |
| TC-B12 | Add project untuk folder dengan `Dockerfile` (`EXPOSE 9000`) dan `compose.yaml`. | *Run with* (Command / Dockerfile / Compose) dan *Found in the folder: Dockerfile compose.yaml*. Dockerfile: *Port in the container* = 9000 dengan keterangan *From EXPOSE in the Dockerfile*; Save & start menjalankan container. Folder tanpa keduanya tidak menampilkan Run with. | ⬜ | ⬜ | | v3.24.0 (canvas K1) |
| TC-B13 | Add project dengan port `80`; lalu ketik port yang dipakai MySQL dan langsung Save. Di Project settings, Change folder ke folder project lain. | Port 80 ditolak (1024–65535). Save cepat menunggu hasil cek port ("Still checking…"), lalu menolak port yang terpakai. Change folder ke folder milik project lain ditolak dengan nama project-nya. | ⬜ | ⬜ | | v3.25.1 |

## C · Project gagal → perbaiki (canvas C1–C6)

Persiapan: project yang gagal karena env, mis. Laravel tanpa `DB_*` padahal butuh database, atau perintah `php -r "fwrite(STDERR, 'DATABASE_URL missing'); exit(1);"`.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-C1 | Start project yang pasti gagal. | Kartu menunjukkan `exited (1)` berwarna merah; badge merah di nav Logs. | ⬜ | ⬜ | | |
| TC-C2 | Klik kartunya. | Banner error berisi baris terakhir output; ada View log. | ⬜ | ⬜ | | |
| TC-C3 | Klik View log, lalu Open project. | Logs terbuka dengan sumber project itu terpilih, baris error berwarna merah; Open project kembali ke panel detail. | ⬜ | ⬜ | | |
| TC-C4 | Tab Environment: tambah variabel yang hilang, klik Save & restart. | Tersimpan, project di-restart. | ⬜ | ⬜ | | |
| TC-C5 | Amati saat restart. | Banner error hilang; output baru menggantikan yang lama. Bila gagal lagi → kembali ke C2 dengan baris baru. | ⬜ | ⬜ | | |
| TC-C6 | Tunggu sampai Running. | Status Running; badge Logs berkurang; toast hilang sendiri dan bisa ditutup manual. | ⬜ | ⬜ | | |
| TC-C7 | Project yang membaca stdin sebagai penahan (mis. command `echo started; read x`, atau app Go dengan `fmt.Scanln()`). Start, tunggu 10 detik. | Proses tetap hidup sampai Stop; tidak ada `the process ended (exit 0)` tepat setelah start. | ⬜ | ⬜ | | v3.21.1 |
| TC-C9 | Tab Environment dengan 90+ variabel: ubah satu nilai di bawah, scroll; klik **?**. | Save / Save & start tetap terlihat di atas sebaris dengan pencarian; **?** membuka dan menutup penjelasan (Esc juga menutup). | ⬜ | ⬜ | | v3.21.3 |
| TC-C10 | Klik dua kali garis pemisah di Projects dan di Services (panel detail terbuka). | Panel detail tertutup; tombol ‹ di tepi kanan membukanya lagi dengan lebar sebelumnya. | ⬜ | ⬜ | | v3.21.3 |
| TC-C8 | Project yang keluar dengan exit 0 tanpa listen (mis. Go `http.Server{Addr: os.Getenv("PORT")}` dengan command tanpa `PORT=":{port}"`, atau `echo "Server started on $PORT"`). | Log: `the process ended (exit 0)` lalu petunjuk "The app ended without listening on port …" dengan saran `PORT=":{port}"`; petunjuk yang sama di kartu. Dengan `PORT=":{port}" <command>` project Running. | ⬜ | ⬜ | | v3.21.2 |

## D · Services (canvas D1–D5, ditambah RAM v3.10.1)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-D1 | Buka Services. | Semua service tampil (grup core/additional) dengan toggle; pemilih profil di header. | ⬜ | ⬜ | | |
| TC-D2 | Ganti profil, lalu klik tombol utama; setelah semua berjalan klik lagi. | Toggle mengikuti profil; tombol *Start <profil>* dengan jumlah yang belum berjalan; setelah semua berjalan tombolnya *Stop <profil>* dan hanya menghentikan pilihan itu. Pilihan berbeda dari profil = *Start selected* / *Stop selected*. | ⬜ | ⬜ | | v3.23.0 (canvas D2) |
| TC-D3 | Amati saat service mulai (pertama kali: image belum ada). Ulangi dengan port service dipakai program lain. | Tiap baris punya status sendiri; image diunduh dulu. Port bentrok → banner "Port … is already in use" di detail service; bila start tetap gagal, pesan menyebut port dan service-nya ("Ports 3306 (mysql) … already used by another program"), bukan "docker compose failed (exit …)". | ⬜ | ⬜ | | |
| TC-D4 | Buka detail MySQL → Connect. Pilih format Laravel, Copy .env, lalu Copy URL. | Host, port, user, password, database tampil; potongan `.env` sesuai format; URL `mysql://root@127.0.0.1:3306/…`. | ⬜ | ⬜ | | |
| TC-D5 | Tempel hasil Copy .env ke project. | Toast menyebut jumlah baris yang disalin; nilai bisa langsung dipakai project (lihat C4). | ⬜ | ⬜ | | |
| TC-D6 | Dengan service berjalan, diamkan di layar Services; arahkan kursor ke angka RAM. Lalu sembunyikan jendela ke tray. | Angka RAM berubah sekitar tiap 2 detik; tooltip "measured at HH:MM:SS". Service berhenti → angka `~` dengan tooltip estimasi. | ⬜ | ⬜ | | v3.10.1 |
| TC-D7 | Menu ⋯ di samping tombol utama → Stop all services. | Semua berhenti, termasuk yang tidak dipilih; RAM di ringkasan dan status bar menjadi 0. Item nonaktif bila tidak ada yang berjalan. | ⬜ | ⬜ | | v3.10.1, v3.23.0 |
| TC-D8 | Engine Docker (**W:** Docker Desktop, **L:** Docker Engine). Pasang v3.15.2 atau lebih lama, start MySQL dan isi satu tabel; update ke v3.15.3+, Start lagi. Lalu `docker port servel_mysql`. Dari perangkat lain di LAN coba sambung ke port 3306. | Container dibuat ulang sekali saat start; tabel tetap ada (volume sama). `docker port` menunjukkan `127.0.0.1:3306`, bukan `0.0.0.0`; dari LAN tidak bisa tersambung. Log pull image hanya berisi baris Pulling/Pulled dan status container. | ⬜ | ⬜ | | v3.15.3 |
| TC-D9 | Engine Docker: nyalakan MySQL, hapus folder `~/.local/state/kova` (atau reboot pada versi lama yang memakai `/tmp`), lalu matikan switch MySQL dan Stop all services. | Keduanya menghentikan container (tidak ada pesan "compose file not found"). File compose baru berada di `~/.local/state/kova/servel/` dengan izin 0600, bukan di `/tmp`. | ⬜ | ⬜ | | v3.25.1 |
| TC-D10 | Dengan satu service berjalan, matikan engine (**W:** tutup Docker Desktop atau `wsl --shutdown`; **L:** `sudo systemctl stop docker`), tunggu status engine berubah. Lalu nyalakan lagi. | Header Services dan status bar menulis `–/N`, ringkasan menulis *Status unknown until <engine> answers*, angka RAM di status bar hilang, tombol Start/Stop di header nonaktif. Setelah engine kembali, angka dan tombol normal lagi. | ⬜ | ⬜ | | v3.26.2 |

## E · Runtimes (canvas E1–E8)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-E1 | Runtimes → PHP. Ketik versi (mis. 8.4) di Install version, klik Install. | Daftar versi: global, dipakai project, tidak dipakai. Instalasi dimulai. | ⬜ | ⬜ | | |
| TC-E2 | Amati selama instalasi; ulangi lalu klik Cancel. | Baris progres + baris terakhir output mise; navigasi lain tetap bisa dipakai. Cancel menghentikan proses. Gagal → baris merah dengan pesan mise + Retry. | ⬜ | ⬜ | | |
| TC-E3 | Setelah terpasang. | Versi baru muncul dengan status Not used dan chip `new`. | ⬜ | ⬜ | | v3.13.0 |
| TC-E4 | Klik ⋯ pada versi itu. | Menu: Set as global, Use in project…, Remove. | ⬜ | ⬜ | | |
| TC-E5 | Pilih Use in project…, pilih project, konfirmasi. | Hanya project PHP yang muncul. `mise.toml` project berisi `php = "<versi>"` (lampirkan isi file). | ⬜ | ⬜ | | |
| TC-E6 | Nyalakan extension `intl`. | Toast berhasil, menawarkan Restart project. | ⬜ | ⬜ | | |
| TC-E7 | Nyalakan `xdebug`. | Status *checking…* selama backup `php.ini` → tulis → `php -m`; toggle lain tetap bisa dipakai. | ⬜ | ⬜ | | |
| TC-E8 | Nyalakan extension yang tidak cocok dengan versi PHP (bila ada). | Toggle kembali off; `php.ini` dikembalikan; banner "<ext> was not turned on. Nothing changed." berisi penyebab dan cara memperbaikinya. | ⬜ | ⬜ | | v3.13.0 |
| TC-E9 | Runtimes → PHP → Install 8.4 (atau Node 22 bila PHP lama). Saat banner "Installing …" tampil, buka Logs, tunggu beberapa detik, kembali ke Runtimes. Ulangi, tetapi tetap di Logs sampai install selesai. | Kembali saat install berjalan: banner, baris progres mise, dan Cancel masih tampil; field Install nonaktif. Selesai saat di Logs: toast tetap muncul, dan saat kembali versi baru tampil dengan chip `new`. | ⬜ | ⬜ | | v3.15.4 |
| TC-E10 | (a) Tool tanpa versi global (`mise ls --current` tidak menampilkannya), Install satu versi. (b) Tool yang sudah punya versi global, Install versi lain. | (a) Versi baru bertanda Global; toast "… and set it as the global version"; `php -v` (atau tool itu) di terminal baru langsung jalan; tray ikut menampilkan versi itu. (b) Versi global lama tidak berubah; toast hanya "Installed …". | ⬜ | ⬜ | | v3.15.4 |
| TC-E11 | Runtimes → PHP → ⋯ pada satu versi → Use in project…, dengan project Laravel, project Vite, dan project tanpa jenis. | Hanya project PHP (atau yang mise.toml-nya sudah menyebut PHP) yang tampil sebagai radio; **Show all projects** menampilkan semuanya; tombol **Use PHP x** menulis mise.toml; panel extension pindah ke versi itu. | ⬜ | ⬜ | | v3.16.0 |
| TC-E12 | Nyalakan dua extension berurutan dengan cepat. | Baris pertama menampilkan *checking…* dan terkunci; toggle kedua tetap bisa diklik; keduanya selesai dengan hasil benar. | ⬜ | ⬜ | | v3.16.0 |
| TC-E13 | Project dengan `mise.toml` yang meminta versi PHP/Node belum terpasang; buka Runtimes. | Baris versi itu bertanda *not installed* dengan tombol Install langsung (bukan menu ⋯); Install menampilkan banner progres. Saat memuat tertulis *Loading installed … versions…*. | ⬜ | ⬜ | | v3.24.0 |
| TC-E14 | Install versi yang tidak ada (mis. PHP 9.9). | Banner *Could not install PHP 9.9* dengan pesan mise dan tombol Retry; Retry mengulang install. | ⬜ | ⬜ | | v3.26.0 |

## F · Update aplikasi (canvas F1–F5)

Persiapan: pasang versi sebelumnya dari Releases.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-F1 | Buka Kova versi lama. | Banner "update available" muncul setelah cek saat launch; Release notes membuka halaman rilis; × menyembunyikan banner. | ⬜ | ⬜ | | |
| TC-F2 | Klik Update. | Progres unduhan di banner; aplikasi tetap bisa dipakai. | ⬜ | ⬜ | | |
| TC-F3 | Saat siap, klik Later; cek Settings → About; Quit Kova dari tray; buka lagi. | About menulis "Kova X will be installed when you quit Kova." Setelah Quit, update terpasang; Kova dibuka lagi di versi baru. | ⬜ | ⬜ | | v3.13.0 |
| TC-F4 | Klik Restart now. | Kova terbuka lagi di versi baru; status bar menampilkan versi itu; What's new membuka catatan rilis. | ⬜ | ⬜ | | What's new: v3.13.0 (toast "Kova updated to X") |
| TC-F5 | Putus jaringan, lalu Settings → About → Check for updates. | "Could not check for updates" dengan pesan error, Retry, dan Open release page; tidak tampil sebagai "latest version". | ⬜ | ⬜ | | |
| TC-F6 | Jaringan normal, Check for updates. | "You have the latest version · checked HH:MM", di dalam kartu About tanpa kartu bersarang. | ⬜ | ⬜ | | v3.10.2 |
| TC-F7 | Jalankan satu project dan satu service, lalu update dengan Restart now (Stop services when Kova quits menyala). Ulangi dengan setelan itu mati. | Log mencatat "update: stopping services" / "services stopped"; setelah Kova terbuka lagi, port project bebas dan Start langsung berhasil. Dengan setelan mati, service tetap berjalan. | ⬜ | ⬜ | | v3.16.2 |

## G · Logs (canvas G1–G4)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-G1 | Buka Logs dengan beberapa project dan service berjalan. | Semua sumber digabung dan diurutkan waktu; warna kolom sumber sesuai jenisnya. | ⬜ | ⬜ | | |
| TC-G2 | Tab Projects → chip satu project. | Hanya output project itu; badge di chip = jumlah error; tombol Open project muncul. | ⬜ | ⬜ | | |
| TC-G3 | Pilih Errors & warnings (All / Errors & warnings). | Baris biasa disembunyikan; footer menandai hasil terfilter. | ⬜ | ⬜ | | |
| TC-G4 | Ketik teks di filter, klik Copy, lalu Clear. | Filter teks dan level bisa digabung; Copy hanya menyalin baris yang terlihat; di tab All tombolnya *Clear all* dan mengosongkan semua sumber. Project dan service tetap berjalan. | ⬜ | ⬜ | | v3.22.0 |
| TC-G5 | Matikan Follow lalu scroll ke atas; nyalakan lagi. Export logs. | Follow off = tidak lompat ke bawah; on = ikut baris baru. Footer "Last 500 lines per source". Export menghasilkan file. | ⬜ | ⬜ | | |
| TC-G7 | Pilih MySQL dan Mailpit di Services, tambah satu custom service, jalankan semuanya; buka Logs. | Tab: All, Projects, MySQL, Mailpit, nama custom service, mise (bila ada baris mise), Kova. Tidak ada tab PHP atau Node. Tiap tab hanya berisi baris sumber itu. Hapus custom service saat tabnya terbuka → kembali ke All. | ⬜ | ⬜ | | v3.22.0 |
| TC-G8 | Tab MySQL → **Clear MySQL**; lalu Undo. Ulangi di tab Projects dengan chip satu project. | Hanya baris MySQL hilang; toast "Cleared MySQL logs (N lines)" dengan Undo mengembalikannya, baris baru yang masuk sesudahnya tetap ada. Di chip project tombolnya *Clear <project>*. | ⬜ | ⬜ | | v3.22.0 |
| TC-G9 | Clear MySQL saat sebuah project terus mencetak log; tunggu ±10 baris baru; Undo. Ulangi: Clear MySQL, Clear Kova, lalu Undo pada toast pertama. | Baris MySQL kembali di posisi waktunya, baris project yang baru tetap ada. Undo pada toast lama menampilkan "Only the latest Clear can be undone." dan tidak mengubah daftar. Badge error Logs tidak naik lagi untuk error yang sudah dilihat. | ⬜ | ⬜ | | v3.25.1 |
| TC-G6 | Buat satu project gagal start (error di Logs), lihat badge Logs. Perbaiki dan start lagi sampai running. Lalu buka Logs dan kembali. | Badge naik saat error; turun setelah project running kembali; nol setelah Logs dibuka. Saat project running muncul toast "… is running on localhost:PORT" dengan tombol Open yang membuka browser. | ⬜ | ⬜ | | v3.16.0 |
| TC-G10 | Logs dengan banyak baris; scroll ke atas, tunggu baris baru, lalu scroll ke paling bawah. | Follow mati saat scroll ke atas (baris baru tidak menarik ke bawah), menyala lagi di dasar. Menyalakan Follow langsung lompat ke baris terbaru. | ⬜ | ⬜ | | v3.26.0 |

## H · Environments (canvas H1–H6)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-H1 | Detail project → tab Environment. | Pemilih Environment dengan Default; ada New environment. | ⬜ | ⬜ | | |
| TC-H2 | New environment: nama `tenant-acme`, Copy changes from = Nothing, Create environment. Coba juga Esc. | Environment dibuat dan terpilih; Esc/Cancel membatalkan. Nama tidak valid ditolak. | ⬜ | ⬜ | | |
| TC-H3 | Di `tenant-acme` ubah satu nilai dan tambah satu variabel baru; Save & restart. | Nilai Default tampil sebagai placeholder (tanpa badge); hanya yang berbeda disimpan. Mengosongkan override = kembali ke Default. | ⬜ | ⬜ | | |
| TC-H4 | Edit as .env, tempel beberapa baris termasuk `PORT=…` dan `export X=1`; Save. Lalu tempel blok `.env` langsung di kolom Name. | Ringkasan "N added · N replaced · N skipped"; `PORT` dilewati; Edit as rows kembali ke daftar. | ⬜ | ⬜ | | |
| TC-H5 | Saat project berjalan dengan Default, pilih `tenant-acme`. | Banner "Running with Default · Restart <project> to use tenant-acme. Nothing changes until then." dengan tombol Restart; proses tetap memakai Default sampai Restart. | ⬜ | ⬜ | | |
| TC-H6 | Klik Restart. | Kartu project, header detail, dan popup tray menampilkan `tenant-acme`; log mencatat `env (tenant-acme): …`. | ⬜ | ⬜ | | |
| TC-H7 | Isi `APP_ENV=local` di Default, sementara `.env` project berisi `APP_ENV=production` dan `DB_HOST=…`. Start project (Laravel), cek `env('APP_ENV')` dan `env('DB_HOST')`. | `APP_ENV` = `local` (dari Kova); `DB_HOST` tetap dari `.env`. Teks tab menjelaskan aturan ini. | ⬜ | ⬜ | | v3.16.1 |
| TC-H8 | Default dengan lebih dari 10 variabel; ketik sebagian nama atau nilai di Search. Lalu Add variable saat Search terisi. | Search hanya muncul di atas 10 baris; daftar tersaring; "No variable matches" bila kosong; baris baru tetap tampil. | ⬜ | ⬜ | | v3.16.1 |
| TC-H10 | Ubah satu nilai di tab Environment tanpa Save, lalu: klik project lain; klik kartu yang sama; klik dua kali pemisah; tekan Esc di daftar; buka Services; ganti environment. | Setiap kali muncul *Save changes to Default?* (atau nama environment). Stay here = tetap di tempat dengan isian utuh; Discard changes = isian kembali ke yang tersimpan lalu lanjut; Save = tersimpan lalu lanjut. Nama variabel tidak valid saat Save = dialog tertutup, tetap di tab Environment dengan pesan error. | ⬜ | ⬜ | | v3.22.0 |
| TC-H9 | Di environment bernama, override dua nilai Default dan tambah satu variabel baru; Save, pindah ke Default lalu kembali. | Kelompok *Set in <env>* berisi dua override lalu variabel baru; kelompok *From Default* berisi baris Default lain. Tidak ada garis accent per baris. Baris tidak berpindah saat mengetik; Add variable menambah baris di kelompok pertama dan memfokuskannya. | ⬜ | ⬜ | | v3.16.1, v3.23.0 |

## I · Port & Terminal (canvas Flow I1–I11)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-I1 | Jalankan `npx http-server -p 3001` di terminal, lalu Start project yang memakai 3001. | Banner "Port 3001 is used by another program" menyebut `node.exe`/`node` dan PID-nya; tombol Use 3002, Stop node…, Check again. | ⬜ | ⬜ | | v3.18.0 |
| TC-I2 | Dari TC-I1 klik Stop node… lalu Stop program and start. Ulangi dengan Use 3002. | Dialog menampilkan program, command, PID; program berhenti dan project jalan di 3001. Use 3002: port tersimpan, project jalan di 3002, program lain tetap jalan. | ⬜ | ⬜ | | v3.18.0 |
| TC-I3 | Project Vite dengan command `npm run dev` (tanpa `--port`), port project 5174. | Status not answering; banner "Nothing answers on :5174 · The app printed http://localhost:5173/"; Use 5173 mengganti port dan restart → running. | ⬜ | ⬜ | | v3.18.0 |
| TC-I4 | Jalankan MySQL lokal (atau program lain) di 3306, Start service MySQL. | Banner menyebut program + PID; Change port… membuka dialog dengan port bebas; Change port and start → MySQL jalan di port baru, Connect dan Copy .env memakai port baru. | ⬜ | ⬜ | | v3.18.0 |
| TC-I5 | Dari TC-I4 buka Change port… lagi, klik Use the default port. | MySQL kembali ke 3306 (container dibuat ulang, data tetap). | ⬜ | ⬜ | | v3.18.0 |
| TC-I6 | Project dengan variabel di tab Environment: Terminal here (panel dan menu ⋯). Cek `echo $env:APP_ENV` / `echo $APP_ENV`, `php -v`. Ulangi untuk project Run inside WSL. | Baris pertama "Kova: … from <project> > Default"; nilai sama dengan tab Environment; versi PHP/Node sesuai project; script sementara sudah terhapus. WSL: terminal di distro dengan variabel yang sama. | ⬜ | ⬜ | | v3.18.0 |
| TC-I12 | Isi `DB_PORT=3306` di Environment dua project; Services › MySQL › Change port… ke 3307. Ulangi lewat menu ⋯ di daftar Services. | Connect menampilkan *2 projects use 3306* dengan nama keduanya dan ajakan memperbarui ke 3307; Done menutupnya. Dari menu ⋯, panel MySQL terbuka dengan pesan yang sama. | ⬜ | ⬜ | | v3.26.0 |
| TC-I13 | Buka Overview project yang berhenti dengan port 3000, lalu project tanpa port. | Baris Port menulis `localhost:3000`; project tanpa port menulis *Not set*. | ⬜ | ⬜ | | v3.26.2 |

## J · Custom service & menu ⋯ (canvas Flow J1–J8)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-J1 | Services › Add service: Elasticsearch, `elasticsearch:8.15.0`, port 9200/9200, ENV `discovery.type=single-node` + `xpack.security.enabled=false`, data `/usr/share/elasticsearch/data`, Ready when HTTP `/_cluster/health`, Connect `ELASTICSEARCH_URL=http://localhost:{port}`. Add and start. | Grup *custom* berisi Elasticsearch (chip custom); status starting → running setelah HTTP menjawab; Connect menampilkan URL dan nama network; `curl localhost:9200` menjawab. | ⬜ | ⬜ | | v3.19.0 |
| TC-J2 | Tambahkan Elasticsearch ke profil, Stop all, Start profil; restart Kova. | Ikut start bersama profil; definisinya tetap ada setelah restart Kova; data index tetap ada. | ⬜ | ⬜ | | v3.19.0 |
| TC-J3 | Menu ⋯ MySQL › Open shell. Juga pada Elasticsearch. | Terminal baru di dalam container (prompt bash/sh); `mysql -uroot` jalan. | ⬜ | ⬜ | | v3.19.0 |
| TC-J4 | Menu ⋯ MySQL › Delete data… dengan backup dicentang. | Fokus awal Cancel; setelah Delete data: file `kova-mysql-<waktu>.sql` di Downloads, MySQL start lagi kosong (database lama hilang); toast menyebut lokasi backup. | ⬜ | ⬜ | | v3.19.0 |
| TC-J5 | Menu ⋯ Elasticsearch › Edit service… ganti port di PC ke 9201, Save and restart. Lalu Remove service… tanpa dan dengan Also delete its data. | Port baru dipakai; Remove menghapus container dan definisi; dengan centang, volume `servel_elasticsearch_data` ikut terhapus. | ⬜ | ⬜ | | v3.19.0 |
| TC-J6 | Menu ⋯ › Restart dan View logs pada service yang berjalan. | Restart = stop lalu start; View logs membuka panel service di tab Logs. | ⬜ | ⬜ | | v3.19.0 |
| TC-J7 | Add service dengan image yang lama siap (mis. `postgres:17` sebagai custom), Ready when: **Log line** = `ready to accept connections`; Add and start. Coba juga teks yang tidak pernah muncul. | Status *starting* sampai teks muncul di log container, lalu running. Teks yang tidak muncul: setelah 120 detik baris log "readiness check has not passed…" dan service dianggap siap. Field kosong ditolak. | ⬜ | ⬜ | | v3.24.0 |
| TC-J8 | Add service dengan nama `Acme Search` (id `acme-search`) dan env `PASSWORD=Pa$sw0rd #1`; Add and start. Edit service, lalu nyalakan Redis. | Baris tampil running dan RAM terukur; `docker exec servel_acme_search env` menulis `PASSWORD=Pa$sw0rd #1` utuh; Edit menampilkan nilai yang sama; menyalakan Redis tidak menghapus container acme-search. Hanya satu start di log. | ⬜ | ⬜ | | v3.25.1 |
| TC-J9 | Services › Add service, jangan isi apa pun. Lalu isi Name dan Image saja. | Kolom kosong menampilkan contoh berawalan *e.g.*; Environment menampilkan `KEY=value`. Di samping tombol tertulis *Name, image and port are required.*; Add dan Add and start nonaktif. Setelah mengetik, baris itu diganti pesan validasi yang spesifik. | ⬜ | ⬜ | | v3.26.2 |

## K · Project container mode (canvas Flow K1–K7)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-K1 | Project Go dengan Dockerfile (app listen di 8080). Project settings › Run with: Dockerfile, Save, Start. | Log menampilkan `$ … build -t kova/<nama> …` lalu `$ … run --rm --name kova-<nama> …`; status Running; `localhost:8080` menjawab; Overview: Runs in Container. | ⬜ | ⬜ | | v3.20.0 |
| TC-K2 | Isi `APP_ENV=local` di tab Environment; cetak dari app di container. | Nilai terbaca di container; `PORT` = port project. | ⬜ | ⬜ | | v3.20.0 |
| TC-K3 | Stop, lalu Start lagi; ulangi 3 kali. Cek `docker ps -a` / `wslc list`. | Tidak ada container `kova-<nama>` yang tertinggal setelah Stop; Start berikutnya langsung jalan. | ⬜ | ⬜ | | v3.20.0 |
| TC-K4 | Buat error kompilasi di kode, Start. | Status exited; banner dengan baris error terakhir; View log menampilkan output build. Perbaiki, Restart → jalan. | ⬜ | ⬜ | | v3.20.0 |
| TC-K5 | Engine Docker: Run with: Compose pada folder dengan `compose.yaml` (api + redis), nyalakan *Use Kova's redis*. Start, lalu Stop. Ganti engine ke WSL containers dan buka Run with: Compose. | `compose up --build --scale redis=0`; api menjangkau Kova redis sebagai `servel_redis`; Stop = compose down. Di WSL containers muncul peringatan "Compose needs the Docker engine". | ⬜ | ⬜ | | v3.20.0 |
| TC-K6 | Dua project Dockerfile bernama `Acme API` dan `acme-api`; start keduanya (port berbeda), stop yang pertama. | Container `kova-acme-api-<id>` berbeda untuk tiap project; keduanya berjalan bersamaan; menghentikan satu tidak memengaruhi yang lain. | ⬜ | ⬜ | | v3.25.1 |
| TC-K7 | Project Dockerfile: Start dan amati status saat build; buat error kompilasi lalu Start. Project Compose: Start dan buka Overview. | Status *building image · step N of M*; build gagal = banner *The image did not build* dengan langkah + View log, Open in VS Code, Retry. Overview menulis Network; compose mendaftar container dengan port dan status. | ⬜ | ⬜ | | v3.26.0 |

## L2 · Runtimes WSL & Add tool (canvas Flow L1–L6)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-RW1 | Windows dengan distro Ubuntu-24.04 tanpa mise: Runtimes › Go › WSL · Ubuntu-24.04. | Empty state "mise is not installed in Ubuntu-24.04"; Install mise memasang mise (log di Logs › MISE); halaman lalu menampilkan versi Go di distro. | ⬜ | ➖ | | v3.21.0 |
| TC-RW2 | Di WSL · Ubuntu-24.04, Install Go 1.23; Set as global; Use in project (project WSL). | Versi terpasang di distro (`go version` di terminal Ubuntu); global di `~/.config/mise`; `mise.toml` project di distro berisi go. | ⬜ | ➖ | | v3.21.0 |
| TC-RW3 | Add tool › Bun › Install on Windows. Ulangi dengan Install on WSL. | Tab Bun muncul dan aktif; Bun latest terpasang dan jadi global; `bun --version` jalan di terminal baru. | ⬜ | ⬜ | | v3.21.0 |
| TC-RW4 | Add tool: ketik `java`, pilih; install versi `temurin-21`. | Diterima (bukan "version is not valid"); terpasang. | ⬜ | ⬜ | | v3.21.0 |
| TC-RW5 | Tab Bun › Remove tab; restart Kova. | Tab hilang dan tetap hilang; versi Bun yang terpasang masih ada di `mise ls`. | ⬜ | ⬜ | | v3.21.0 |
| TC-RW6 | Runtimes › PHP › WSL · Ubuntu-24.04 (mise terpasang di distro). Klik Reshim lalu Doctor. Kembali ke Windows. | Seksi menjadi *Version manager in Ubuntu-24.04* dengan versi mise distro; log Logs › mise menulis `mise reshim  (in Ubuntu-24.04)` dan laporan doctor distro. Panel samping *PHP extensions in Ubuntu-24.04* menjelaskan `php --ini`, tanpa daftar extension Windows. Di Windows, seksi dan panel kembali ke milik Windows. | ⬜ | ➖ | | v3.25.0 (canvas L8) |
| TC-RW7 | Distro tanpa mise yang punya `go`/`node` dari apt: Runtimes › WSL. Lalu distro dengan PHP: tab PHP › Open php.ini folder dan Copy php --ini. | Empty state menulis *Found on PATH in <distro>: go … · node …*. Open php.ini folder membuka folder php.ini distro di Explorer; tanpa PHP muncul toast error. Copy menyalin `php --ini`. | ⬜ | ➖ | | v3.26.0 |
| TC-RW8 | Runtimes › WSL · distro tanpa mise. Klik Copy command, tempel di terminal distro. | Perintah `curl https://mise.run \| sh` di baris sendiri dengan ikon tumpukan; toast *Copied. Run it in <distro>…*; isi clipboard sama dengan perintah. | ⬜ | ➖ | | v3.26.2 |

## S · Scripts & dev server (regresi v3.10.2, persiapan v3.11.0)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-S1 | Project Laravel dengan Command `composer run dev`, Port 8001; Start. | Log `[server]` menampilkan `127.0.0.1:8001`; status Running; Open membuka :8001. | ⬜ | ⬜ | | v3.10.2 (`SERVER_PORT`) |
| TC-S2 | Command yang lambat menjawab > 90 detik. **W:** `powershell -c "Start-Sleep 100; php -S 127.0.0.1:{port}"`. **L:** `sh -c "sleep 100; python3 -m http.server {port}"`. | Setelah 90 detik status *not answering*; sekitar 10 detik kemudian berubah sendiri menjadi Running. | ⬜ | ⬜ | | v3.10.2 |
| TC-S3 | Stop project `composer run dev` dari TC-S1. | Semua proses anak berhenti (`php`, `node`/vite, queue, scheduler); port bebas. **W:** tidak ada `php.exe`/`node.exe` sisa di Task Manager. **L:** `pgrep -fa artisan` kosong. | ⬜ | ⬜ | | |
| TC-S4 | Tutup paksa Kova (Task Manager / `kill -9`) saat project berjalan, lalu buka lagi. | Dev server sisa dari sesi sebelumnya dibersihkan; project bisa di-start lagi tanpa "port in use". | ⬜ | ⬜ | | |
| TC-S5 | Project settings project Laravel yang punya script `dev` di `composer.json`. | Di bawah Command tampil Suggestions: perintah deteksi, `composer run dev`, `npm run dev` (bila ada). Klik mengisi field. **W:** bila script memuat `pail`, muncul peringatan pcntl. | ⬜ | ⬜ | | v3.11.0 |
| TC-S6 | Jalankan `composer run dev`, buka Logs → Projects → chip project itu. | Baris chip kedua: All processes, server, queue, vite, … dengan jumlah error; klik satu = hanya baris proses itu. | ⬜ | ⬜ | | v3.11.0 |
| TC-S7 | Command `programtidakada run dev`, Start. | Exit 127 (L) / 9009 (W); banner project dan log: "programtidakada was not found. …". | ⬜ | ⬜ | | v3.11.0 |

## P · Kelompok & urutan project

Persiapan: 6+ project, misalnya `acme-api`, `acme-web`, `shop-api`, `shop-web`, `billing-worker`, `docs-site`.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-P1 | Projects → New group, ketik "Acme", Enter. Ulangi, lalu Esc tanpa mengetik. | Kelompok Acme muncul dengan petunjuk putus-putus "Drag projects here, or use ⋯ → Move to group." Esc pada nama kosong membatalkan tanpa menyimpan. | ⬜ | ⬜ | | v3.15.0 |
| TC-P2 | ⋯ kelompok → Rename, ubah nama, Enter. Restart Kova. | Nama baru tampil dan bertahan setelah restart. | ⬜ | ⬜ | | v3.15.0 |
| TC-P3 | Lipat kelompok dengan panah, restart Kova. | Kelompok tetap terlipat; panah punya aria-expanded yang benar. | ⬜ | ⬜ | | v3.15.0 |
| TC-P4 | ⋯ kelompok berisi project → Delete group. | Kelompok hilang; project-nya pindah ke Ungrouped (terakhir). Ungrouped tidak punya Start all, Rename, atau Delete. | ⬜ | ⬜ | | v3.15.0 |
| TC-P5 | Kelompok dengan sebagian project berhenti: Start all; lalu ⋯ → Stop all. | Start all menjalankan yang bisa dijalankan dan hilang saat semua berjalan; meta "N · M running" berubah; Stop all menghentikan semuanya. | ⬜ | ⬜ | | v3.15.0 |
| TC-P6 | Seret pegangan ⋮⋮ `acme-web` ke atas `acme-api` di kelompok yang sama, lalu restart. | Kartu terangkat (latar lebih terang, garis aksen, bayangan), garis aksen 2 px di posisi tujuan; urutan baru bertahan. **W:** WebView2. **L:** WebKitGTK. | ⬜ | ⬜ | | v3.15.0 |
| TC-P7 | Seret `shop-web` dari Ungrouped ke kelompok Shop; tekan Esc di tengah seretan lain. | Project masuk ke Shop di posisi garis. Esc membatalkan seretan tanpa perubahan. | ⬜ | ⬜ | | v3.15.0 |
| TC-P8 | Tab ke pegangan `shop-api` ("Reorder shop-api. Alt+Up or Alt+Down to move"), tekan Alt+↓ dan Alt+↑. Coba juga ⋯ panel detail → Move up / Move down / Move to group › Shop, Ungrouped, New group…. | Project bergeser satu langkah di kelompoknya, fokus tetap di pegangan, pembaca layar mengumumkan "shop-api moved to position 2 of 3 in Shop". Item menu nonaktif di ujung. New group… membuat kelompok berisi project itu. | ⬜ | ⬜ | | v3.15.0 |
| TC-P9 | Ketik nama project dari kelompok yang terlipat di pencarian; lalu ketik nama kelompok. | Kelompok berisi hasil tampil terbuka, kelompok tanpa hasil tersembunyi; nama kelompok menampilkan project-nya. Menghapus pencarian mengembalikan status lipat semula. | ⬜ | ⬜ | | v3.15.0 |
| TC-P10 | Klik kartu yang sedang terpilih; klik lagi. Lalu Esc saat fokus di daftar. | Klik kedua menutup panel detail dan daftar melebar (kartu aria-pressed=false); tombol ‹ di tepi kanan membuka project yang sama. Esc juga menutup panel. | ⬜ | ⬜ | | v3.15.0 |
| TC-P11 | Lihat header Projects di jendela 900 px dengan minimal satu project. | New group memakai ikon folder dengan plus, Add project ikon plus; keduanya bisa dibedakan tanpa melihat warna. | ⬜ | ⬜ | | v3.26.2 |

## T · Tray & jendela

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-T1 | Tutup jendela dengan "Keep running in the tray" aktif. | Jendela tersembunyi; project dan service tetap jalan. | ⬜ | ⬜ | | |
| TC-T2 | **W:** klik kiri/kanan ikon tray. **L:** klik ikon tray. | **W:** popup berisi project dan service dengan start/stop per baris, versi PHP/Node global. **L:** menu native. | ⬜ | ⬜ | | L: GNOME butuh ekstensi AppIndicator |
| TC-T3 | Quit dari tray dengan "Stop services when Kova quits" aktif. | Service berhenti sebelum Kova keluar; data volume tetap ada. | ⬜ | ⬜ | | |
| TC-T4 | Aktifkan "Start Kova when you sign in", logout/login. | Kova mulai sendiri (di tray bila minimize to tray aktif). | ⬜ | ⬜ | | |
| TC-T5 | Buka Kova untuk kedua kalinya. | Hanya satu instance; jendela yang ada muncul ke depan. | ⬜ | ⬜ | | |
| TC-T6 | Tambahkan lebih dari 5 project (idealnya 10+), jalankan 1–2 di antaranya; buka tray. | **W:** popup hanya menampilkan 5 baris project, yang berjalan/keluar di atas, lalu "Show all N projects". Klik → daftar lengkap bergulir di dalam kotak, kolom "Find a project" ikut muncul; Esc mengosongkan pencarian. Services, versi global, Open/Quit Kova tetap terlihat tanpa menggulir popup. **L:** 5 project di menu, sisanya di submenu "More projects (N)" (tanpa kelompok; dengan kelompok lihat TC-T9). | ⬜ | ⬜ | | v3.14.1 |
| TC-T7 | Dengan kelompok Acme dan Shop serta 10+ project, buka popup tray. | Tiap baris: titik status, logo framework 13 px, nama, petunjuk. 5 baris: yang aktif dulu, sisanya urut kelompok lalu Ungrouped. "Show all" menampilkan judul "ACME · 4 · 1 running", …, Ungrouped terakhir; kelompok yang terlipat di Kova tetap terbuka di tray. Tanpa kelompok tidak ada judul. | ⬜ | ➖ | | v3.15.0 |
| TC-T8 | Di Show all ketik "shop" di Find a project; Esc dua kali. NVDA: baca satu baris. | Semua project Shop tampil, judul tanpa hasil disembunyikan. Esc pertama mengosongkan, kedua menutup. NVDA membaca mis. "shop-api, running, Shop. Open localhost:3000". | ⬜ | ➖ | | v3.15.0 |
| TC-T9 | **L:** buat 2 kelompok dan 10+ project, buka menu tray. Hapus semua kelompok, buka lagi. | 5 project teratas langsung di menu; sisanya di submenu "Acme (N)", "Shop (N)", "Ungrouped (N)". Tanpa kelompok: satu submenu "More projects (N)". | ➖ | ⬜ | | v3.15.0 |

## U · Tampilan & aksesibilitas

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-U1 | Settings → General → Appearance → Interface size: Compact, Default, Large. | Teks dan kontrol di semua jendela ikut berubah; pilihan tersimpan setelah restart. | ⬜ | ⬜ | | |
| TC-U2 | Buka semua tab Settings (General, Services, About). | Tidak ada kartu bersarang; teks tidak menempel ke tepi kartu. | ⬜ | ⬜ | | v3.10.2–3.10.3 |
| TC-U3 | Ctrl K, ketik nama project / perintah. | Palet terbuka, hasil bisa dipilih dengan keyboard, Esc menutup. | ⬜ | ⬜ | | |
| TC-U4 | Navigasi seluruh aplikasi hanya dengan keyboard (Tab, Shift+Tab, Enter, Space, Esc). | Fokus selalu terlihat; semua tombol dan toggle bisa dijangkau; modal mengunci fokus. | ⬜ | ⬜ | | |
| TC-U5 | **W:** jalankan NVDA, buka Projects, Services, Logs. | Nama tombol, status project, dan badge error dibacakan; perubahan status diumumkan. | ⬜ | ➖ | | v3.14.0 |
| TC-U6 | Ctrl K, ketik nama kelompok (mis. "shop"). | Project di kelompok itu tampil dengan logo 13 px dan label kanan "Shop"; Start group Shop / Stop group Shop muncul sesuai status. New group membuka Projects dengan kolom nama terfokus. Di Projects ada Hide/Show project details. | ⬜ | ⬜ | | v3.15.0 |
| TC-U7 | Jalankan 1 service dan 1 project; amati status bar di Projects dan Settings selama 10 detik. | "RAM <total> (services … + projects … + Kova …)" berubah kira-kira tiap 2 detik tanpa teks bergeser; tooltip "Services … · Projects … · Kova … — measured at HH:MM:SS". Angka Kova tetap ada tanpa service. | ⬜ | ⬜ | | v3.15.0 |
| TC-U8 | Sembunyikan jendela ke tray 30 detik, lalu buka lagi (pantau `docker stats`/`wslc stats` dan CPU Kova). | Saat tersembunyi tidak ada pengukuran; begitu jendela terlihat angka diperbarui lagi dalam ±2 detik. | ⬜ | ⬜ | | v3.15.0 |
| TC-U9 | **W:** NVDA aktif di Projects selama 30 detik tanpa interaksi. | NVDA tidak membacakan angka RAM berulang; perubahan status engine tetap diumumkan. | ⬜ | ➖ | | v3.15.0 |
| TC-U10 | Buka Projects dengan panel detail terbuka di jendela ±1100 px, project bernama panjang (≥ 24 karakter). | Tidak ada scroll horizontal; New group tampil sebagai ikon; nama project satu baris dengan elipsis (tooltip nama lengkap); port tetap terlihat di panel detail. Tidak ada kotak putih di pojok scrollbar. | ⬜ | ⬜ | | v3.15.1 |
| TC-U11 | Jalankan beberapa service, lihat footer Services dan status bar. | Status bar menulis `RAM <total> (services <X> + Kova <Y>)`; X sama dengan angka di footer Services. Y kira-kira sama dengan jumlah grup Kova + WebView2 Manager di Task Manager (W) atau Private di `smem`/smaps_rollup (L), selisih ≤ 15%. | ⬜ | ⬜ | | v3.15.1 |
| TC-U12 | (a) Ctrl K → "Add project". (b) Settings → Engine, pilih engine lain. (c) Services › MySQL › Data → Restore database, pilih file. (d) Settings → On launch, matikan "Start projects marked start on launch", tutup dan buka Kova. (e) Rusak config.json (mis. hapus satu kurung), buka Kova. | (a) Dialog Add project terbuka. (b) Dialog konfirmasi; Cancel tidak mengubah engine. (c) Dialog konfirmasi menyebut nama file sebelum restore berjalan. (d) Project bertanda tidak start; deskripsi menyebut nama project-nya. (e) Banner menyebut path config.json dan tombol Open folder; Services dan Runtimes tetap bisa dibuka. | ⬜ | ⬜ | | v3.16.0 |
| TC-U14 | Picu error: Services › ⋯ › Delete data… pada service yang sedang dipakai, atau Settings › About › Data folder › Open setelah folder dihapus. | Toast error bergaris merah, dibacakan NVDA sebagai alert, tetap tampil lebih dari 10 detik, Copy menyalin pesannya, × menutupnya. | ⬜ | ⬜ | | v3.22.0 |
| TC-U15 | Keyboard dan pembaca layar di Services dan Settings: Tab ke baris service lalu Enter; navigasi heading (NVDA: H) di Settings; tab di detail project. | Enter di nama service membuka detail; heading *On launch*, *Container engine*, dst. terbaca sebagai heading level 2; tab mengumumkan panelnya. Service yang berhenti menulis "–" di kolom RAM, tooltip menyebut perkiraan. | ⬜ | ⬜ | | v3.22.0 |
| TC-U16 | Perkecil jendela ke 900 px. Projects: klik kartu lain. Services: buka detail MySQL. | Panel detail Projects tetap di kanan dan menampilkan project yang diklik; Add project jadi ikon, pencarian di baris sendiri, tidak ada scroll horizontal. Services: status dan ⋯ setiap baris terlihat utuh; tombol header terbungkus, tidak terpotong. Label kelompok dan judul bagian ditulis huruf biasa. | ⬜ | ⬜ | | v3.23.0 |
| TC-U13 | Buka Services, panel detail satu service, popup tray, dan Ctrl K → ketik nama service. | MySQL, PostgreSQL, Redis, RabbitMQ, MongoDB, MinIO memakai logo resminya (bukan emoji); Mailpit dan Gotenberg ikon garis; logo jelas terbaca di tema gelap dan terang; nama service tetap tertulis di sampingnya. | ⬜ | ⬜ | | v3.16.0 |
| TC-U17 | Buat config.json read-only, lalu ubah satu toggle di Settings. | Setelah ±0,5 detik toggle kembali ke nilai semula dan toast error *Could not save the setting, so it was changed back…* muncul. | ⬜ | ⬜ | | v3.26.0 |
| TC-U18 | Buka Services › Add service, Services › ⋯ › Change port…, dan Runtimes › Add tool. Di tiap dialog tekan Tab beberapa kali, lalu Esc. | Fokus langsung di kolom pertama dialog (Change port: angka port terpilih, bisa langsung ditimpa); Tab berputar di dalam dialog; Esc menutup dan fokus kembali ke tombol pembuka. | ⬜ | ⬜ | | v3.26.2 |
| TC-U19 | Buka tab Output project yang belum pernah dijalankan. | Teks *No output yet. Command output appears here.*, tanpa em dash. | ⬜ | ⬜ | | v3.26.2 |
| TC-U20 | Buka menu ⋯ di Projects atau Services, pindah item dengan panah. | Item terfokus punya garis aksen 2 px, terlihat jelas dibanding item lain; hover mouse tanpa garis. | ⬜ | ⬜ | | v3.26.2 |
| TC-U21 | Rusak config.json (hapus satu kurung), buka Projects. Lalu buka Projects saat daftar masih dimuat (start Kova). | Judul Projects tetap ada; banner menulis *config.json could not be read: <alasan>. Kova did not change the file.* Saat memuat, judul tampil di atas skeleton. | ⬜ | ⬜ | | v3.26.2 |

## R · Proses tambahan, log service, notifikasi (v3.27.0)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-R1 | Project Laravel dengan Command `php artisan serve --port={port}`. Buka Overview. | Bagian Processes kosong dengan penjelasan; tombol Add queue, Add scheduler, dan Add vite (bila ada script `dev`). | ⬜ | ⬜ | | |
| TC-R2 | Project dengan Command `composer run dev`. | Hanya Add scheduler yang diusulkan (queue dan Vite sudah di `composer run dev`). | ⬜ | ⬜ | | |
| TC-R3 | Add queue, lalu Start project. | Dev server dan queue sama-sama Running; Logs project berisi baris `[queue] …`; chip `server` dan `queue` di Logs › Projects. | ⬜ | ⬜ | | |
| TC-R4 | Stop project. | Dev server dan queue berhenti; tidak ada `php` sisa (W: Task Manager, L: `pgrep -fa artisan`). | ⬜ | ⬜ | | |
| TC-R5 | Tambah proses `crash` dengan perintah yang langsung keluar (W: `cmd /c exit 1`, L: `sh -c "exit 1"`), restart otomatis nyala; Start. | Log "restarting in 1 s", 2 s, 5 s, …; setelah 6 kali crash dalam 2 menit statusnya *Keeps crashing · not restarted* dan log menjelaskan. | ⬜ | ⬜ | | |
| TC-R6 | Proses yang sama dengan restart otomatis dimatikan. | Exit sekali, status *Exited (exit 1)* dengan baris terakhir; tidak dijalankan ulang. | ⬜ | ⬜ | | |
| TC-R7 | Saat proses sedang menunggu restart, tekan Stop. | Tidak dijalankan ulang; status Stopped. | ⬜ | ⬜ | | |
| TC-R8 | Start MySQL, buka Logs › tab MySQL. | 50 baris terakhir log container lalu baris baru mengalir; berhenti mengalir saat MySQL di-stop. | ⬜ | ⬜ | | WSLC: bila `logs -f` tidak ada, baris baru tetap muncul tiap ±3 detik |
| TC-R9 | Sembunyikan Kova ke tray; matikan container service dari terminal (`docker stop servel_mysql` / `wslc stop …`). | Notifikasi OS "MySQL stopped". Stop dari Kova tidak memberi notifikasi. | ⬜ | ⬜ | | |
| TC-R10 | Settings › Notify me when something stops on its own dimatikan; ulangi TC-R9. | Tidak ada notifikasi; Logs tetap mencatat DOWN. | ⬜ | ⬜ | | |

## X · Fitur Experimental (v3.28.0)

Ringkasan untuk putaran rilis. Uji rinci: [kova-editor-spike.md](kova-editor-spike.md) (S1–S12) dan [dumps-spike.md](dumps-spike.md) (D1–D11).

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-X1 | Detail project tanpa menyalakan apa pun. | Tidak ada tombol Kova Editor dan tidak ada tab Dumps. Open in VS Code memakai logo VS Code. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-X2 | Settings › About › Diagnostics › Kova Editor (Experimental) nyala; klik **Kova Editor** di detail project. | Tombol berwarna terbalik; jendela editor terbuka untuk folder project; status bar menulis Experimental. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-X3 | Ubah file tanpa menyimpan, klik X di jendela editor, pilih Don't save. Ulangi tanpa perubahan. | Jendela tertutup di kedua kasus tanpa Quit Kova; jendela utama tetap hidup. | ✅ | ⬜ | | Regresi v3.28.0 |
| TC-X4 | Dumps (Experimental) nyala; start project Laravel; buka route yang memanggil `dump()`. | Tab Dumps muncul; dump tampil dengan URL request; halaman tidak menampilkan dump. | ✅ | ⬜ | | D1, D2 |
| TC-X5 | Klik `file:baris` di kartu dump. | VS Code terbuka di baris itu. | ✅ | ⬜ | | D3 |
| TC-X6 | Dumps dimatikan; buka route yang sama. | Dump tampil di halaman seperti biasa; proses penerima `receiver.php` berhenti. | ✅ | ⬜ | | D8 |

## Y · Dumps 1 dan Inspector (AR, AS)

Lanjutan TC-X4–X6. Belum diuji di Windows dan belum diuji dengan project Laravel asli (pohon nilai baru diuji dengan stub VarDumper).

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-Y1 | `dump(['id' => 42, 'user' => User::first(), 'roles' => ['admin']])` dari route. | Kartu dump menampilkan pohon: dua tingkat pertama terbuka, properti objek bertanda `+` / `#` / `-`, string hijau, angka biru. Tombol panah membuka dan menutup simpul; Tab dan Enter/Space bekerja. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y2 | Klik **Text** di kartu yang sama, lalu **Tree**. | Teks CliDumper tampil, lalu kembali ke pohon. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y3 | `dump(range(1, 50000))`. | Pohon menulis "… more not shown" atau hanya teks (pohon di atas 512 KB tidak dikirim); teks dipotong di 256 KB; Kova tetap responsif. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y4 | Dump dari request dan dari `php artisan queue:listen`; pilih **Requests**, lalu **Commands**, lalu ketik sebagian isi dump di Search. | Daftar tersaring sesuai asal dan teks; filter tanpa hasil menulis "No dump matches these filters." | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y5 | Matikan **Catch dumps for this project** saat project berjalan. | Muncul "Restart … to apply."; setelah restart dump tampil di halaman lagi; menyalakan kembali memulihkan tangkapan. Settings › Dumps tetap menjadi saklar utama. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y6 | Kirim lebih dari 200 dump (loop `dump($i)`). | Hanya 200 terbaru yang tersimpan; badge tab berhenti di 200. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y7 | Project Vue atau Go (tanpa `vendor/symfony/var-dumper`). | Tab Dumps tidak muncul. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y8 | Project Laravel: tab Dumps › **Requests**, buka beberapa halaman. | Satu baris per request (metode, URL, status, durasi, ringkasan); dibuka: linimasa query (SQL, binding, durasi), log, mail, exception. Rincian: [inspector-spike.md](inspector-spike.md) I1–I8. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y9 | Halaman dengan N+1 (relasi di loop). | Query yang diulang 3 kali atau lebih bertanda "possible N+1" dan ringkasan menulis "1 possible N+1". | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y10 | Queue worker sebagai proses pendamping; job sukses dan gagal. | Baris per job; job gagal bergaris merah dengan pesan error. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-Y11 | Project Laravel tanpa `bootstrap/cache/packages.php`. | App tetap normal; log `[dumps] Inspector is off…`; Dumps tetap jalan. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |

## MA · Mail per project (AV)

Rancangan dan batas: [mail-per-project.md](mail-per-project.md). Belum diuji dengan Mailpit dan Laravel asli.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-MA1 | Mailpit berhenti; buka tab **Mail** project Laravel. | Banner "Mailpit is not running" dengan **Start Mailpit**; klik: Mailpit masuk ke pilihan service dan menyala. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-MA2 | Mailpit lama (sebelum versi ini) masih jalan; start project. | Log project `[mail] … (open the Mail tab to sort mail per project)`; tab Mail menulis "Mailpit cannot sort mail per project yet" dan **Recreate Mailpit** (sebelum v3.39.20: Restart Mailpit). | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-MA3 | Setelah Mailpit di-restart, restart project, kirim mail (`Mail::raw('hi', fn ($m) => $m->to('a@example.com'))`). | Log `[mail] sending to Mailpit on 127.0.0.1:1025 as <penanda>`; mail muncul di tab Mail dalam 5 detik; di Mailpit penuh mail bertag penanda itu. `.env` project tidak berubah. | ✅ | ⬜ | | Verifikasi `MP_TAGS_USERNAME` |
| TC-MA4 | Dua project mengirim mail. | Tab Mail tiap project hanya menampilkan mail project itu; **Show all mail** menampilkan semuanya. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-MA5 | Buka mail HTML dengan gambar dari internet, `<script>`, dan form. | Isi tampil di bingkai putih; script tidak jalan, gambar luar tidak dimuat, form tidak terkirim. **Text** menampilkan bagian teks. **Open in Mailpit** membuka pesan itu di browser. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-MA6 | Mail dengan lampiran. | Nama, jenis, dan ukuran lampiran tampil. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-MA7 | **Clear** di tab Mail. | Hanya mail project ini yang terhapus; mail project lain tetap ada di Mailpit. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-MA8 | Isi `MAIL_MAILER=log` di tab Environment, restart. Lalu hapus, matikan **Send this project's mail to Mailpit**, restart. | Environment project menang (mail ke log). Saklar mati: Kova tidak mengisi `MAIL_*`; muncul "Restart … to apply." saat diubah ketika berjalan. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-MA9 | Project WSL atau mode container. | Tab Mail tidak muncul. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-MA10 | Mailpit dari container lama tanpa setelan Kova (mis. dibuat lewat skrip) sedang jalan; buka tab **Mail**, klik **Recreate Mailpit**, setujui. | Dialog menyebut jumlah mail yang terhapus. Setelah selesai peringatan hilang, dan project yang sedang jalan diminta di-restart. Tidak ada notifikasi crash. Bila gagal, alasannya tampil. | ⬜ | ⬜ | | v3.39.20 |
| TC-MA11 | Mailpit menyala; di terminal jalankan `wslc remove -f servel_mailpit` (atau `docker rm -f servel_mailpit`). | Notifikasi "Mailpit was removed outside Kova", bukan crash; container dibuat lagi dan menyala. | ⬜ | ⬜ | | v3.39.20 |

## NP · New project (AT, AU)

Template Go dan Python diuji otomatis di Linux (unit test `scaffold::go_and_python_templates_run_end_to_end`). Laravel, Vue, dan Nuxt belum dijalankan sungguhan (butuh Packagist/npm saat uji); Windows belum diuji.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-NP1 | Projects › **New project**, pilih Laravel, nama `shop-api`, pilih folder induk, Create project. | Dialog menampilkan langkah dan output `composer create-project` langsung; selesai: project masuk ke daftar dengan perintah `php artisan serve …` dan port bebas; **Start** menjalankannya. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP2 | Vue: nama `docs-site`. Lalu nama `DocsSite`. | Vite vue-ts dibuat, `npm install` jalan, perintah `npm run dev -- --port {port}` terdeteksi. Nama dengan huruf besar ditolak sebelum mulai ("Use lowercase letters…"). | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP3 | Nuxt: nama `web`. | nuxi init selesai tanpa prompt yang menggantung; perintah Nuxt terdeteksi. | ✅ | ⬜ | | Prompt nuxi di non-TTY belum diverifikasi |
| TC-NP4 | Go dan Python. | Go: `go.mod` dan `main.go`, perintah `go run .`; Python: `main.py` dengan http.server; Start lalu buka localhost menampilkan "Hello from …". | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP5 | Pilih versi runtime dari daftar (mis. Node 22). | Perintah dijalankan lewat `mise exec node@22 -- …`; folder baru berisi `mise.toml`. Tanpa mise: pilihan versi hanya "Tools on PATH". | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP6 | Nama `a&b`, `con`, `../x`, dan nama folder yang sudah ada. | Ditolak dengan pesan di bawah kolom; tombol Create project mati. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP7 | Putus jaringan, buat project Vue. | Gagal dengan pesan yang menyebut perintah (`npm create … failed: …`) dan bahwa folder disimpan bila sudah ada; **Open folder** dan **Back** bekerja; folder tidak dihapus. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP8 | Klik **Cancel** saat `npm install` berjalan. | Proses berhenti (tidak ada `node` tertinggal), pesan "Cancelled. The folder … was kept…". | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP9 | Composer tidak ada di PATH, buat Laravel. | Pesan "composer was not found. Install Composer…" sebelum apa pun dibuat. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP10 | Laravel dengan Database MySQL, Cache Redis, Send mail to Mailpit, Run the first migration. | MySQL dan Redis dinyalakan (service lain yang sedang jalan tidak berhenti), database `shop_api` dibuat, `.env` project baru berisi `DB_*` (mysql, port service), `REDIS_*`, `MAIL_*`; `php artisan migrate --force` jalan; Start berhasil dan halaman Laravel terbuka. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP11 | Sama dengan TC-NP10 tetapi PostgreSQL; jalankan dua kali dengan nama berbeda. | Database dibuat bila belum ada (`DB_CONNECTION=pgsql`); `.env` Laravel 11 yang berisi `# DB_HOST=…` diganti di tempat, bukan digandakan. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP12 | Cache Redis dengan PHP tanpa ekstensi redis. | Selesai dengan catatan "Redis values are in .env, but the cache stays as it was…"; `CACHE_STORE` tidak diubah. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP13 | MySQL berhenti dan port-nya dipakai program lain. | Gagal dengan "Could not start MySQL: …" dan folder tetap ada; project tidak ditambahkan. | ✅ | ⬜ | | UAT pemilik 1 Des 2026 |
| TC-NP14 | Windows: pilih lokasi `\\wsl.localhost\<distro>\home\dev`. | Ditolak: "Creating projects in WSL or network folders is not supported yet…". | ✅ | ➖ | | UAT pemilik 1 Des 2026 |

## DG · Debug satu klik (AW)

Kova tidak mengubah `php.ini`. Bila Xdebug belum dimuat php.ini, Kova memuat file extension yang sudah diunduh (Runtimes › PHP › Extensions) lewat ini milik Kova per project (`<data>/debug/<id>/kova-xdebug.ini`, `PHP_INI_SCAN_DIR`), plus `XDEBUG_MODE=debug` dan `XDEBUG_CONFIG=client_host=127.0.0.1 client_port=9003 start_with_request=trigger` (sejak v3.30: Xdebug hanya tersambung untuk request yang membawa trigger, jadi request lain tidak melambat). Belum diuji dengan Xdebug asli, VS Code, dan Windows.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-DG1 | Project PHP, Xdebug belum terpasang. Buka Overview. | Bagian **Debug**: "Xdebug is not installed for PHP x…"; saklar mati dan tidak bisa dinyalakan. | ⬜ | ⬜ | | |
| TC-DG2 | Pasang Xdebug di Runtimes › PHP › Extensions (tanpa mengaktifkannya), nyalakan **Debug with Xdebug**, Start. | Log `[debug] Xdebug on for this project…`; `php -m` dari Terminal here (tanpa Kova) tidak memuat xdebug; `php.ini` tidak berubah. | ⬜ | ⬜ | | |
| TC-DG3 | **Create launch.json** → dialog → Create file. Ulangi saat file sudah ada. | `.vscode/launch.json` berisi "Listen for Xdebug (Kova)" port 9003; bagian Debug menulis file punya konfigurasi PHP. File yang sudah ada tidak pernah ditimpa; tombol tidak muncul. | ⬜ | ⬜ | | |
| TC-DG4 | VS Code: PHP Debug, F5 Listen for Xdebug, pasang breakpoint di controller, buka halaman dengan `?XDEBUG_TRIGGER=1` (atau ekstensi Xdebug helper). | Breakpoint berhenti di VS Code. | ⬜ | ⬜ | | `php artisan serve`: Xdebug lewat ini Kova perlu `PHP_INI_SCAN_DIR` sampai ke worker (lihat D7 dumps-spike) |
| TC-DG5 | Debug menyala untuk project A, mati untuk project B (PHP sama). | Breakpoint hanya berhenti di project A. | ⬜ | ⬜ | | |
| TC-DG6 | Ubah saklar saat project berjalan. | "Restart … to apply." muncul; setelah restart berlaku. | ⬜ | ⬜ | | |
| TC-DG7 | Project di WSL atau mode container. | WSL: "Debug for projects that run inside WSL is not supported yet."; container: "Debug for projects that run in a container is not supported yet."; saklar tidak tampil. | ⬜ | ⬜ | | |
| TC-DG8 | Debug menyala, buka halaman **tanpa** trigger beberapa kali; bandingkan waktu muat dan CPU dengan Debug mati. | Tidak ada jeda menunggu debugger; waktu muat dan CPU hampir sama. Bagian Debug menjelaskan cara memakai trigger. | ⬜ | ⬜ | | v3.30: `start_with_request=trigger` |

## V · Peningkatan v3.30 (responsive, Dumps, A, B, C)

Kova Editor dan Dumps lulus UAT pemilik (1 Desember 2026) dan tidak lagi berlabel Experimental: saklarnya pindah ke Settings › General › Development tools dan menyala secara bawaan.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-V1 | Jendela 1366 px, lebarkan panel detail Projects sampai batas, lalu sempitkan; ulangi di jendela 1000 px. | Header daftar tidak terpotong: New group dan New project jadi ikon lebih dulu, lalu Add project. Tab detail tetap satu baris; yang tidak muat masuk ke **More**, tab aktif selalu terlihat. | ⬜ | ⬜ | | |
| TC-V2 | Start project (toast muncul) saat panel detail terbuka. | Toast muncul di atas bar Open folder / Terminal here / VS Code, tidak menutupinya. | ⬜ | ⬜ | | |
| TC-V3 | Upgrade dari v3.29 dengan Kova Editor dan Dumps belum pernah dinyalakan. | Keduanya menyala; tombol Kova Editor berwarna biasa; tidak ada teks "Experimental". Mematikan Dumps di Settings bertahan setelah restart Kova. | ⬜ | ⬜ | | |
| TC-V4 | Tab Dumps › **Also show dumps in the page** (Laravel dengan Inspector aktif), restart, buka route dengan `dump()` lalu `dd()`. | Dump muncul di tab Dumps **dan** di halaman; `dd()` menampilkan isinya di halaman, bukan halaman kosong. Saklar mati: kembali seperti sebelumnya. | ⬜ | ⬜ | | |
| TC-V5 | Overview › Performance pada project Laravel di Windows, start, buka beberapa halaman. | Log `[speed] faster PHP dev server: OPcache`; `opcache_get_status()` di halaman menulis enabled; php.ini tidak berubah; perintah `php artisan` di Terminal here tidak memuat ini Kova. | ⬜ | ⬜ | | Bandingkan waktu muat sebelum/sesudah |
| TC-V6 | Sama di Linux/macOS. | Log menyebut jumlah worker; beberapa request paralel (Vite + API) tidak antre. `PHP_CLI_SERVER_WORKERS` di tab Environment menang. | ➖ | ⬜ | | |
| TC-V7 | Matikan **Faster PHP dev server**, restart. | Tidak ada baris `[speed]`; dev server memakai setelan PHP sendiri. | ⬜ | ⬜ | | |
| TC-V8 | Health check: hapus `.env`, kosongkan `APP_KEY`, hapus satu kunci dari `.env`, sentuh `composer.lock` dan `package-lock.json`, hapus `public/storage`. | Temuan muncul dengan tingkat yang benar; tiap tombol perbaikan berjalan (output di Logs) dan temuan hilang setelah **Check again**. Isi nilai `.env` tidak pernah tampil. | ⬜ | ⬜ | | |
| TC-V9 | Migrasi baru belum dijalankan; database menyala. Lalu database dimatikan. | "1 pending migration" dengan Run migrations. Database mati: catatan "Migrations were not checked…", bukan error. | ⬜ | ⬜ | | |
| TC-V10 | Windows, Defender aktif: Settings › Development tools › **Exclude N project folders…**, hilangkan centang satu folder, lanjut, setujui UAC. | Hanya folder yang dicentang masuk `Get-MpPreference \| Select -Expand ExclusionPath` (PowerShell admin); baris Settings dan Health check tidak lagi menyarankan folder itu. | ⬜ | ➖ | | |
| TC-V11 | Ulangi TC-V10 tetapi tolak UAC. | Pesan "Windows did not get administrator approval, so nothing changed."; tidak ada yang tercatat. | ⬜ | ➖ | | |
| TC-V12 | Debug menyala, buka halaman tanpa trigger lalu dengan `?XDEBUG_TRIGGER=1`. | Tanpa trigger tidak ada jeda; dengan trigger breakpoint VS Code berhenti. | ⬜ | ⬜ | | Sama dengan TC-DG4, TC-DG8 |

## AX · Peningkatan v3.31 (Start on open, restart otomatis, Laravel log, kova://)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-AX1 | Project Laravel berhenti, profil berisi MySQL yang mati. Klik **Open localhost:<port>**. | Overview menampilkan langkah: service, start, menunggu port (detik berjalan). Browser baru terbuka setelah port menjawab. | ⬜ | ⬜ | | |
| TC-AX2 | Ulangi TC-AX1, klik **Cancel** saat menunggu port. | Dev server berhenti, browser tidak terbuka, service tetap menyala. | ⬜ | ⬜ | | |
| TC-AX3 | Menu ⋯ › **Copy URL** pada project yang berhenti. | URL tersalin, project menyala, toast "<nama> is running at …" setelah port menjawab. | ⬜ | ⬜ | | |
| TC-AX4 | Project berjalan, matikan prosesnya dari Task Manager / `kill`. | Logs: `[kova] crash detected, restarting automatically (1 of 3 in 5 min)`; toast dengan View log; project berjalan lagi. | ⬜ | ⬜ | | |
| TC-AX5 | Ulangi TC-AX4 empat kali dalam 5 menit. | Crash ke-4: Kova berhenti mencoba, toast error "crashed 4 times in 5 minutes". Start manual mereset hitungan. | ⬜ | ⬜ | | |
| TC-AX6 | Overview › matikan **Restart after a crash**, ulangi TC-AX4. | Project tetap berhenti; notifikasi lama "stopped". | ⬜ | ⬜ | | |
| TC-AX7 | Service Redis berjalan, hentikan containernya dari luar Kova (`wslc stop` / `docker stop`). | Tab Logs REDIS: baris `[kova]`; Redis menyala lagi; saklar di Services › Data mematikannya. | ⬜ | ⬜ | | |
| TC-AX8 | Detail project terbuka, ubah `composer.lock` (mis. `git pull` atau sentuh file). | Dalam ±10 detik Health check jalan sendiri dengan keterangan "ran because composer.lock changed". Saklar mati: tidak jalan sendiri. | ⬜ | ⬜ | | |
| TC-AX9 | New project › Laravel › **React**, buat project. | Perintah: `composer create-project laravel/react-starter-kit …`, `npm install`, `npm run build`; project masuk Kova dan halaman awal tampil. Ulangi Vue dan Livewire. | ⬜ | ⬜ | | Butuh internet |
| TC-AX10 | Add project Laravel 13.16+ (ada `vendor/.../Foundation/DevCommands.php`). | Linux: command `php artisan dev`, port mengikuti Kova. Windows: `php artisan serve` terdeteksi, `php artisan dev` di Suggestions dengan catatan pail. | ⬜ | ⬜ | | |
| TC-AX11 | Project Laravel dengan error di `laravel.log`. Tab Logs › **Laravel log**. | Entri dikelompokkan dengan ×N, filter level bekerja, frame vendor tersembunyi sampai Show, klik frame membuka Kova Editor di baris itu. Log belum ada: penjelasan, bukan layar kosong. | ⬜ | ⬜ | | |
| TC-AX12 | Dumps menyala, buka route yang error di browser, klik nama file di halaman error. | Browser meminta izin membuka Kova (sekali); Kova Editor terbuka di file dan barisnya. Link yang diubah ke file di luar project (mis. hosts): toast "Kova didn't open …" dengan Copy path. | ⬜ | ⬜ | | macOS belum |
| TC-AX13 | Project Run with: **Dockerfile**, engine Docker. Start, tunggu Running. | Overview › Image: `built <jam> in <N> s · <ukuran>` (mis. `built 11:02 in 38 s · 24.1 MB`); Logs berisi baris `Image built in N s` setelah build. Selama build baris Image tidak tampil. | ⬜ | ⬜ | | |
| TC-AX14 | Ulangi TC-AX13 dengan engine WSL containers. | Baris Image memakai data wslc; bagian yang tidak dilaporkan wslc tertulis jujur (`size not reported by wslc` / `build time not reported by wslc`), bukan angka karangan. wslc tanpa daftar image: "wslc did not report the image: …". | ⬜ | ➖ | | Butuh wslc |
| TC-AX15 | Project dengan `compose.yaml` (service `api` dengan `ports: ["9000:3000"]`, `worker`), port project 8080. Project settings › Run with **Compose**. | Pilihan **Service that answers on the port** berisi api, worker (api terpilih otomatis); Port on this PC 8080, Port in the container placeholder 3000; catatan "Kova adds 127.0.0.1:8080 to api:3000 when it starts compose." Save, Start: Running di :8080, Overview › Answers on: `api · localhost:8080`. Ganti ports menjadi `"${PORT}:3000"`: catatan berubah menjadi "publishes ${PORT}", tanpa override. | ⬜ | ⬜ | | Docker saja |
| TC-AX16 | Distro WSL dengan mise dan `apt install golang-go`. Runtimes › Go › **WSL · <distro>**. | Selain versi mise, ada baris `1.22.x` dengan chip **PATH** dan `apt · /usr/bin/go`, tanpa menu aksi; catatan di bawah tabel menjelaskan Kova tidak bisa mengganti atau menghapusnya. Distro tanpa apt Go: baris PATH tidak ada. | ⬜ | ➖ | | |
| TC-AX20 | Dua project Laravel (acme-shop, acme-api) dengan error di `laravel.log`. Layar **Logs** › tab **Laravel log**. | Tab muncul hanya bila ada project Laravel. Chip per project; isi sama dengan tab Logs project (level, ×N, frame vendor diringkas, Copy trace). Filter, Follow, Copy, Clear disembunyikan; Open project membuka project itu. | ⬜ | ⬜ | | |
| TC-AX21 | Popup tray, project acme-shop berhenti (hint "Open"). Klik barisnya. | Baris menjadi "opening… · Cancel"; service profil dan dev server menyala; browser terbuka setelah port menjawab, popup tertutup. Popup ditutup di tengah penantian: browser tetap terbuka saat siap. | ⬜ | ⬜ | | Linux: menu tray "start and open" |
| TC-AX22 | Ulangi TC-AX21, klik baris lagi saat "opening… · Cancel". | Dev server berhenti, browser tidak terbuka, service tetap menyala. | ⬜ | ⬜ | | |
| TC-AX23 | Ulangi TC-AX21 dengan command yang langsung keluar (mis. `php artisan nope`). | Browser tidak terbuka; popup (bila masih terbuka) menulis "acme-shop wasn't opened: …"; Logs project berisi baris `[kova] … so the browser was not opened.` | ⬜ | ⬜ | | |
| TC-AX24 | Laravel log › buka entri › klik frame `app/…:42`. Lalu klik link kova:// di halaman error untuk baris yang sama. | Kova Editor: baris info "Opened from the Laravel log · ErrorException: …" (dari link: "Opened from a kova:// link · …" bila entrinya ada di log). **Show in Laravel log** membawa jendela utama ke depan di Logs › Laravel log project itu; × menyembunyikan baris info. | ⬜ | ⬜ | | |
| TC-AX25 | Buka file lewat frame/link dengan baris lebih besar dari panjang file (mis. hapus baris setelah error tercatat). | Kursor di akhir file; banner "Line 42 no longer exists. The file has 38 lines now. Opened at the end instead." dengan Dismiss. | ⬜ | ⬜ | | |
| TC-AX26 | Project Laravel tanpa `storage/logs/laravel.log`. Laravel log. | "acme-shop hasn't written a log yet" + penjelasan + **Open storage/logs** (membuka folder; bila belum ada, folder project). | ⬜ | ⬜ | | |
| TC-AX27 | `LOG_CHANNEL=daily` dengan beberapa file harian; lalu `laravel.log` > 2 MB. | Daily: "LOG_CHANNEL=daily: Kova follows the newest file, laravel-YYYY-MM-DD.log…", Older days bisa diklik (Kova Editor). File besar: "Kova reads only the last 2 MB of this … file" dengan **Open in Kova Editor**. | ⬜ | ⬜ | | |
| TC-AX28 | Putuskan internet. New project › Laravel › starter kit **React**. Sambungkan lagi, **Try again**. | Kotak "Starter kits aren't available offline" dengan Try again, Create project nonaktif. Setelah online: kotak hilang, Create aktif. Dengan `HTTPS_PROXY` di-set cek dilewati. | ⬜ | ⬜ | | |
| TC-AX29 | Projects › **Open…** › Open folder… (atau Ctrl O di layar mana pun), pilih folder yang bukan project. | Kova Editor terbuka untuk folder itu; Projects tidak bertambah. Banner "<folder> is not a Kova project" dengan **Add to Kova** dan Dismiss. | ⬜ | ⬜ | | |
| TC-AX30 | Pada banner TC-AX29 klik **Add to Kova**. | Jendela utama maju, Add project terbuka dengan folder itu dan hasil deteksi, tanpa dialog folder. | ⬜ | ⬜ | | |
| TC-AX31 | Open… › Open .code-workspace…, pilih file dengan satu folder yang hilang. | Pratinjau menyebut folder yang hilang (dilewati) dan setting yang tidak diterapkan; Open membuka satu jendela dengan folder yang ada. | ⬜ | ⬜ | | |
| TC-AX32 | Buka beberapa folder dan workspace, lalu Open… › Recent. Ganti nama salah satu folder di disk dan pilih item itu. | Recent terbaru di atas, label folder / workspace / not in Kova. Item yang hilang: toast "folder not found" dengan **Remove from Recent**. | ⬜ | ⬜ | | |
| TC-AX33 | Grup acme dengan 3 project: klik **Open** di header grup, lalu kembali ke Kova. Pilih acme-api › Kova Editor. | Satu jendela berisi 3 folder; tombol grup menjadi **Show window**; tombol project juga Show window dan memfokuskan jendela grup itu (bukan jendela kedua). | ⬜ | ⬜ | | |
| TC-AX34 | Kova Editor satu folder (shop-api) › Explorer › **Add folder to workspace…**, pilih shop-web (belum project), nama `shop`, Make workspace. | Grup shop berisi shop-api dan shop-web (shop-web ditambah dengan hasil deteksi, tidak dijalankan); jendela workspace terbuka, jendela shop-api tertutup. Tidak ada file .code-workspace yang ditulis. | ⬜ | ⬜ | | |

## AY · Kova Editor KE1 (v3.33)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-AY1 | Buka acme-api di Kova Editor. Lihat baris atas. | Logo, menu bar File, Edit, Selection, View, Go, Terminal, Help; command center "acme-api · Search files  Ctrl P" di tengah; chip dev server di kanan. Bingkai jendela tetap native. | ⬜ | ⬜ | | |
| TC-AY2 | Klik **File**, arahkan mouse ke **Edit** dan **View**, klik di luar menu. | Menu berganti mengikuti mouse; isinya perintah palet dengan pintasannya (Save Ctrl S, Toggle Terminal Ctrl `). Klik di luar menutup menu. | ⬜ | ⬜ | | |
| TC-AY3 | Fokus di editor. Tekan dan lepas **Alt**, lalu panah kanan dua kali, panah bawah, panah bawah, Enter. | Alt memfokuskan File (huruf pertama bergaris bawah, cincin fokus terlihat); panah memindah ke Selection; panah bawah membuka menu dan item berpindah; Enter menjalankan perintah di editor, fokus kembali ke editor. | ⬜ | ⬜ | | |
| TC-AY4 | Tekan **F10**, lalu Esc. Tekan **Alt+V**, panah kiri, Esc, Esc. | F10 memfokuskan menu bar, Esc mengembalikan fokus ke editor. Alt+V membuka View; panah kiri membuka Selection; Esc pertama menutup menu (fokus di Selection), Esc kedua kembali ke editor. | ⬜ | ⬜ | | |
| TC-AY5 | Edit › Undo, Cut, Copy, Paste, Toggle Line Comment; Selection › Add Next Occurrence, Move Line Down pada file PHP. | Setiap item bekerja pada editor yang fokus sama seperti pintasannya. Tanpa file terbuka: toast "Open a file first." | ⬜ | ⬜ | | Paste butuh izin clipboard WebView |
| TC-AY6 | Klik command center. Lalu Go › Go to File… dan View › Command Palette…. | Quick Open terbuka dengan daftar file; Go to File sama; Command Palette membuka palet dengan `>`. | ⬜ | ⬜ | | |
| TC-AY7 | Project acme-api (Laravel) terdaftar di Kova dan berhenti. Klik chip **Start acme-api**. | Chip menjadi "Starting acme-api…" (titik berdenyut, tanpa animasi bila reduced motion), lalu hijau "acme-api :8000" saat Running. Jendela utama Kova menampilkan status yang sama. | ⬜ | ⬜ | | |
| TC-AY8 | Chip hijau: klik, pilih **Open in Browser**, lalu **Restart**, lalu **Stop**. Tekan **Ctrl Alt R** saat berhenti dan saat berjalan. | Menu chip berisi Open in Browser, Restart (Ctrl Alt R), Stop dan bisa dipakai dengan keyboard. Browser terbuka di localhost:8000; Restart kembali ke Running; Stop mengubah chip menjadi Start acme-api. Ctrl Alt R menyalakan bila berhenti dan restart bila berjalan. | ⬜ | ⬜ | | |
| TC-AY9 | Buka folder yang bukan project Kova (Open folder…). Jalankan Terminal › Restart Dev Server. | Chip tidak tampil. Toast "This folder is not a Kova project. Add it to Kova to run its dev server from here." Tambahkan ke Kova lalu fokuskan jendela editor lagi: chip muncul. | ⬜ | ⬜ | | |
| TC-AY10 | Activity bar › **Outline** pada `InvoiceController.php` dengan Phpactor berjalan. Pindahkan kursor ke method `store`. | Pohon simbol: C InvoiceController dengan ƒ index, store, show. Baris `store` disorot ("follows cursor"). Klik simbol memindah kursor; panah atas/bawah, kiri/kanan (lipat), Enter bekerja. | ⬜ | ⬜ | | |
| TC-AY11 | Outline untuk `README.md`, untuk file PHP tanpa Phpactor terpasang, dan tanpa tab terbuka. | Markdown: "No outline for Markdown. The outline comes from a language server…". PHP tanpa server: kalimat yang menyebut Phpactor dengan **Copy install command**. Tanpa tab: "Open a file to see its outline." | ⬜ | ⬜ | | K8 |
| TC-AY12 | Matikan proses language server dari Task Manager, buka Outline. | "Phpactor stopped, so there is no outline." dengan **Restart language server**; setelah klik, simbol tampil lagi. | ⬜ | ⬜ | | K8 |
| TC-AY13 | Explorer pada project Laravel. | Setiap file punya chip jenis: `php` ungu, `{}` kuning untuk JSON, `$` untuk `.env`, `·` untuk artisan. Folder tanpa chip. | ⬜ | ⬜ | | |
| TC-AY14 | Repo git: ubah `InvoiceController.php`, buat `scratch.php`, `git rm --cached` satu file. Fokuskan jendela editor. | Huruf M (kuning) di InvoiceController.php, U (hijau) di scratch.php, D (merah) di file yang dihapus dari index. Screen reader membaca "InvoiceController.php, Modified". Setelah `git commit` di terminal huruf hilang (watcher atau fokus jendela). | ⬜ | ⬜ | | |
| TC-AY15 | Repo dengan `.gitignore` berisi `vendor/`, `node_modules/`, `.env`, `storage/*.key`. | vendor, node_modules, .env dan isi folder yang diabaikan tampil redup (nama abu, chip pudar). File lain normal. | ⬜ | ⬜ | | |
| TC-AY16 | Folder yang bukan repo git (docs-site). Lalu jalankan Kova dengan git tidak ada di PATH. | Bukan repo: di bawah pohon "docs-site is not a git repository. Status letters show once it is one." Tanpa git: "Git was not found, so file status letters are off. Install Git, then reopen this window." Explorer tetap bekerja. | ⬜ | ⬜ | | K8 |
| TC-AY17 | Folder dengan `composer.json` + `composer.lock`, `.env` + `.env.example`, `package.json` + `package-lock.json`. | composer.lock, .env.example, package-lock.json tidak tampil sebagai baris sendiri; induknya punya panah dan teks redup "+ composer.lock". Klik panah atau panah kanan membuka anak di bawahnya; klik nama membuka file induk. Tanpa induk (hanya composer.lock): tampil biasa. | ⬜ | ⬜ | | |
| TC-AY18 | Tutup semua tab (Ctrl W berulang). Lalu buka jendela editor baru untuk folder lain. | Editor kosong: logo Kova redup, nama folder, dan pintasan Show all commands, Go to file, Find in files, Toggle terminal, Restart dev server (project Kova saja), New Tinker scratch (bila Tinker ada). Panel bawah tetap terbuka bila sebelumnya terbuka. | ⬜ | ⬜ | | K7 |
| TC-AY19 | Di tampilan kosong, Tab ke setiap pintasan dan tekan Enter; klik dengan mouse. | Fokus terlihat; setiap pintasan menjalankan perintahnya (palet, Quick Open, Search, terminal, dev server). | ⬜ | ⬜ | | K7 |
| TC-AY20 | Kova Editor, folder acme-api. Ctrl P tanpa mengetik. | Daftar dimulai dengan prefix: Go to File, Show and Run Commands `>`, Search for Text `%`, Go to Symbol in Editor `@`, Go to Line `:`, Kova actions `k`; di bawahnya file yang terbuka. Pilih satu prefix: kotak terisi prefix itu. | ⬜ | ⬜ | |  |
| TC-AY21 | Ctrl P, ketik `?`. | Hanya daftar prefix. Placeholder kotak kosong: "Search files by name. Type ? to see all prefixes". | ⬜ | ⬜ | |  |
| TC-AY22 | Ctrl P, ketik `%Invoice::latest`. | Setelah jeda singkat muncul baris yang cocok (isi baris, detail `app/...php:12`). Enter membuka file di baris dan kolom itu. Satu huruf saja (`%I`): pesan minta minimal 2 huruf. | ⬜ | ⬜ | |  |
| TC-AY23 | Ctrl P, `%` dengan kata yang muncul lebih dari 200 kali. | Hanya 200 hasil pertama, ditambah baris "Showing the first 200 matches. Open Search for all of them" yang membuka side bar Search dengan kata itu. | ⬜ | ⬜ | |  |
| TC-AY24 | Ctrl P, `>`, `@`, `:12`, dan `kernel`. | Perilaku lama tetap: perintah, simbol, Go to line 12, cari file `kernel` (bukan aksi Kova). | ⬜ | ⬜ | |  |
| TC-AY25 | acme-api berhenti. Ctrl P, ketik `k ` lalu `start`. | Aksi "Start dev server" (detail `acme-api · stopped`). Enter: dev server menyala, sama dengan Start di jendela Kova. | ⬜ | ⬜ | |  |
| TC-AY26 | acme-api berjalan. Ctrl P, `k restart`, lalu `k logs`, `k services`, `k show`. | Restart dev server, Open Logs (jendela utama ke depan di Logs project itu), Open Services (layar Services), Show in Kova (Projects dengan acme-api terpilih). | ⬜ | ⬜ | |  |
| TC-AY27 | Folder yang bukan project Kova (mis. docs-site). Ctrl P, `k `. | Hanya Show Kova view dan Show main window; teks kosong menjelaskan folder ini bukan project Kova bila tidak ada yang cocok. | ⬜ | ⬜ | |  |
| TC-AY28 | Klik ikon Kova (kubus) di activity bar. acme-api berhenti. | View Kova: Dev server stopped dengan perintah dan port, tombol **Start acme-api**, catatan Dumps dan Mail kosong sampai project berjalan; Services profil dengan status per service; Logs "No output since this window opened". | ⬜ | ⬜ | |  |
| TC-AY29 | Di view Kova klik Start, tunggu berjalan. Lalu Restart, Open, Stop. | Status berubah starting lalu running tanpa reload (event site-status-changed). Baris Logs terakhir ikut bertambah. Open membuka http://localhost:<port>. Stop: kembali stopped. Jendela Kova menampilkan status yang sama. | ⬜ | ⬜ | |  |
| TC-AY30 | Profil acme-api berisi MySQL dan Redis, Redis mati. View Kova. | Redis "stopped", MySQL ":3306"; **Start services** menyalakan service profil tanpa mematikan yang lain. Engine container mati: status service "unknown" dengan penjelasan, bukan "stopped". | ⬜ | ⬜ | |  |
| TC-AY31 | Workspace grup acme (acme-api, acme-shop, docs-site). View Kova. | Satu bagian per project Kova dengan nama project; docs-site di "Not in Kova" dengan Add to Kova. Tab dan Shift Tab mencapai semua tombol, fokus terlihat; F6 dari side bar mencapai tombol pertama view Kova. | ⬜ | ⬜ | |  |
| TC-AY32 | Project Laravel acme-api. Ctrl Alt T (atau `k tinker` › New Tinker scratch, atau tombol Tinker di view Kova). | Tab **Tinker** dengan label "Tinker acme-api" menggantikan area editor; tab Files kembali ke file yang terbuka. Tidak ada proses yang berjalan sebelum Run (status "Not started"). | ⬜ | ⬜ | |  |
| TC-AY33 | Tinker: tulis `Invoice::query()->count();` dan `Invoice::latest()->first()?->amount;`, Ctrl Enter tanpa pilihan. | Run pertama menyalakan php artisan tinker (PHP versi project dari mise, env project). Kolom Result: tiap pernyataan `› kode` lalu `= nilai`, judul run dengan waktu, lama ms, dan "booted Laravel in N ms". Run kedua lebih cepat, variabel dari run sebelumnya masih ada. | ⬜ | ⬜ | | Butuh project Laravel dengan database |
| TC-AY34 | Pilih satu baris saja, Ctrl Enter. | Hanya pernyataan yang dipilih berjalan; klik `› kode` memindah kursor ke barisnya. | ⬜ | ⬜ | |  |
| TC-AY35 | Tulis `Invoce::count();` lalu `$after = 1;`, Run. | Error "Class \"Invoce\" not found" dengan kelas Error dan link "scratch line N" yang menunjuk baris itu; `$after = 1;` ditandai Not run: an earlier statement failed. | ⬜ | ⬜ | | Butuh project Laravel dengan database |
| TC-AY36 | Tulis `foo(1,` (kurung tidak ditutup), Run. | Tidak ada yang dijalankan; pesan "Line N: a ( is not closed." | ⬜ | ⬜ | |  |
| TC-AY37 | Tulis `sleep(40);`, Run. | Setelah 30 detik: "Stopped after 30 s. Tinker was restarted, so variables from earlier runs are gone." Run berikutnya menyalakan sesi baru. `echo str_repeat('x', 300000);`: keluaran dipotong dengan catatan 64 KB / 256 KB. | ⬜ | ⬜ | |  |
| TC-AY38 | Folder tanpa `artisan`, atau project Laravel tanpa `vendor` / tanpa laravel/tinker. Buka Tinker. | Run nonaktif dengan alasan jujur: bukan project Laravel, "Run composer install", atau "composer require laravel/tinker --dev". | ⬜ | ⬜ | |  |
| TC-AY39 | Tinker berjalan. Tutup tab Tinker (×), lalu ulangi dan tutup jendela editor. | Proses php artisan tinker berhenti (Task Manager / `ps`), tidak tertinggal. Isi scratch tetap ada saat Tinker dibuka lagi untuk project yang sama. | ⬜ | ⬜ | |  |
| TC-AY40 | Buat file read-only (Properties › Read-only), edit di Kova Editor, Ctrl S. | Banner "Couldn't save … access denied" dengan **Save as…** dan Try again. Save as… ke nama lain: file baru terbuka di tab sendiri, tab asal tetap berisi perubahan. | ⬜ | ⬜ | | |
| TC-AY41 | Ctrl Shift S pada file biasa. | Dialog simpan Windows di folder file itu; nama sama = Save biasa. | ⬜ | ⬜ | | |
| TC-AY42 | Seret `routes/web.php` dari acme-admin ke `routes` acme-api yang sudah punya web.php. | Dialog "routes already has web.php" dengan ukuran dan umur kedua file. Keep both: web (1).php. Ulangi, Replace: file lama di Recycle Bin, file baru di tempatnya. Cancel: tidak ada yang berubah. | ⬜ | ⬜ | | |
| TC-AY43 | Import `.code-workspace` dengan nilai hilang di baris 41 (`"files.eol":` lalu `},`). | Dialog "The file could not be read" dengan baris 41 kolom 3, potongan baris 39–41 dengan baris 41 disorot, Open in Kova Editor (file terbuka di baris 41) dan Try again. | ⬜ | ⬜ | | |
| TC-AY44 | Settings › Editor › Stop idle servers = 10 min. Buka file PHP, tutup semua tab PHP, tunggu 11 menit. | Phpactor/Intelephense berhenti (Task Manager); status bar editor "stopped while idle". Buka file PHP lagi: server menyala. Never: tidak pernah berhenti. | ⬜ | ⬜ | | |
| TC-AY45 | Kova Editor dengan file PHP dan Vue terbuka. Lihat status bar jendela utama. | RAM menyebut `language servers N MB` terpisah dari projects dan Kova. Palet › Language Servers: Stop Idle menghentikan server tanpa file terbuka. | ⬜ | ⬜ | | |
| TC-AY46 | Folder dengan `.vscode/settings.json` berisi `"editor.tabSize": 2`, `"workbench.colorTheme"`, `"git.autofetch"`. Buka di Kova Editor, palet › What Was Applied. | Tab size 2 di jendela ini saja (Settings › Editor tidak berubah). Daftar: Used editor.tabSize = 2; Not used dengan alasan (one dark theme, no git yet). Copy list menyalin teks. | ⬜ | ⬜ | | |
| TC-AY47 | Import `.code-workspace` satu folder dengan settings. | Pratinjau: "One folder: it opens like a folder and no group is made" dan ringkasan setting; Open membuka satu folder dengan setting file itu diterapkan. | ⬜ | ⬜ | | |

## AZ · Inspector Insights dan Profile request (v3.34)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-AZ1 | Project Laravel dengan Dumps menyala. Buka halaman daftar yang memuat relasi tanpa `with()` (25 baris). Dumps › Requests. | Baris request: `GET /invoices · InvoiceController@index`, chip `N+1 ×25`, durasi. Buka: query customers bertanda N+1 dengan saran `with('customer')` dan `in app/Http/Controllers/InvoiceController.php:24 · Open line`. | ⬜ | ⬜ | | |
| TC-AZ2 | Klik **Open line**. | Kova Editor (atau VS Code bila editor dimatikan) terbuka di file dan baris itu. | ⬜ | ⬜ | | |
| TC-AZ3 | Query yang sama dengan binding sama dua kali (mis. `count(*)` dipanggil dua kali). | Chip `dup ×2` di query dan di baris request. | ⬜ | ⬜ | | |
| TC-AZ4 | Ubah **Slow at** ke 50, lalu nyalakan **Only slow**. | Penanda slow mengikuti ambang baru; hanya request dengan query di atas ambang yang tampil, dengan teks "Showing N of M". Ambang tersimpan setelah Kova dibuka ulang. | ⬜ | ⬜ | | |
| TC-AZ5 | Only slow dengan ambang di atas semua query. | "No query took N ms or more" dengan **Set to 50 ms** dan **Turn off Only slow**. | ⬜ | ⬜ | | |
| TC-AZ6 | Buka request halaman Blade › tab **Views**. | Satu baris per view dengan jumlah render dan data (`$invoices LengthAwarePaginator(25)`); klik nama menampilkan data lengkap; Open membuka file Blade. | ⬜ | ⬜ | | |
| TC-AZ7 | Request POST yang mengirim mail › tab **Timeline**. | Boot, Route, Query, View, Mail (dengan durasi), Response; bila mail memakan setengah request: catatan "sending runs inline, not on the queue". | ⬜ | ⬜ | | |
| TC-AZ8 | **Copy as curl** pada request POST, jalankan di terminal. | Perintah berisi method, URL localhost:port, header, cookie, dan body; menjalankannya mengulang request. | ⬜ | ⬜ | | |
| TC-AZ9 | **Replay** pada GET, lalu pada POST. | GET langsung dikirim ulang dan muncul sebagai baris baru dengan chip replay. POST: dialog konfirmasi (fokus di Cancel); Replay POST mengirim; Esc membatalkan. | ⬜ | ⬜ | | |
| TC-AZ10 | Hentikan project, Replay. Lalu replay request lama setelah logout (sesi kedaluwarsa). | "Nothing answers on localhost:port … Nothing was sent." dengan **Start and replay**. Sesi kedaluwarsa: "Replay answered 419 …". Upload file: Replay mati dengan alasan "not recorded (file upload)". | ⬜ | ⬜ | | |

Profile request (N-E1 sampai E3). Keputusan spike: xhprof (lihat `docs/testing/profile-spike.md`). Project contoh: acme-shop (Laravel, PHP 8.4 NTS x64, Windows).

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-AZ20 | Buka acme-shop (PHP) lalu project Node shop-web. | Tab **Profile** ada di acme-shop, tidak ada di shop-web. | ⬜ | ⬜ | | |
| TC-AZ21 | Windows, xhprof belum ada: buka tab Profile. | Kosong "Profiling needs the xhprof extension" dengan versi PHP project dan tombol **Install xhprof**. | ⬜ | ➖ | | N-E3 |
| TC-AZ22 | Klik **Install xhprof**. Setelah selesai cek folder `ext` PHP dan `php.ini`. | Saat mengunduh tampil "Downloading xhprof for PHP 8.4.x (8.4, NTS, x64)" (role status). Setelah selesai `php_xhprof.dll` ada di folder `ext`; `php.ini` tidak berubah (tanggal ubah sama, tanpa backup baru); teks "xhprof ... installed". | ⬜ | ➖ | | N-E3 |
| TC-AZ23 | Install dengan jaringan mati, lalu dengan PHP yang belum punya build xhprof di PECL (mis. 8.5 bila belum ada). | Banner error "xhprof was not installed" dengan pesan jujur ("No xhprof build for PHP 8.5.x ... yet. Nothing was changed in php.ini."), tombol **Try again** dan **Open PECL page** (membuka pecl.php.net/package/xhprof di browser). | ⬜ | ➖ | | N-E3 |
| TC-AZ24 | macOS/Linux tanpa xhprof: buka tab Profile. Lalu `pecl install xhprof`, klik **Check again**. | Teks menjelaskan Kova mengunduh xhprof hanya di Windows dan memberi perintah `pecl install xhprof`; tanpa tombol Install. Setelah dipasang, Check again menampilkan saklar Load xhprof. | ➖ | ⬜ | | |
| TC-AZ25 | Project di `\\wsl.localhost\...` dan project mode compose: buka tab Profile. | Banner "Profile is not available for this project" dengan alasan WSL atau container; tidak ada tombol install atau rekam. | ⬜ | ➖ | | |
| TC-AZ26 | Nyalakan **Load xhprof for this project** saat acme-shop berjalan. | Teks amber "Restart acme-shop to load it." dengan tombol **Restart**; setelah restart log berisi `[profile] xhprof loaded for this project`. `php.ini` tidak berubah. | ⬜ | ⬜ | | |
| TC-AZ27 | Setelah restart, buka beberapa halaman tanpa merekam. Cek folder data Kova `profile/<id>/runs`. | Halaman berjalan normal; tidak ada file rekaman baru. | ⬜ | ⬜ | | Rekam hanya saat diminta |
| TC-AZ28 | Kosongkan filter, klik **Record next request**, lalu buka localhost:8801/invoices. | Kartu "Recording armed for the next request" (sisa detik, tombol Open localhost, Cancel recording). Setelah halaman terbuka, hasil muncul sendiri: "GET /invoices recorded hh:mm · N ms while recording · N function calls". Request berikutnya tidak direkam. | ⬜ | ⬜ | | N-E1, N-E2 |
| TC-AZ29 | Isi **Only requests to** `/invoices`, Skip assets menyala, Record. Buka `/`, lalu `/build/app.css`, lalu `/invoices?page=2`. | `/` dan aset tidak direkam (kartu armed tetap); `/invoices?page=2` direkam. | ⬜ | ⬜ | | |
| TC-AZ30 | Isi filter `/tidak-ada`, Record, tunggu 5 menit. | Kartu armed hilang dan banner "Recording timed out. No request matched /tidak-ada in 5 minutes." | ⬜ | ⬜ | | N-E3 |
| TC-AZ31 | Record lalu **Cancel recording**, buka halaman. | Tidak ada rekaman baru. | ⬜ | ⬜ | | |
| TC-AZ32 | Pada hasil, tab Functions: klik header Calls, Inclusive, Exclusive, Function. Ketik "Invoice" di pencarian, nyalakan "Only this project's code". | Urutan berganti dan `aria-sort` ikut; baris disaring; fungsi milik project (bukan vendor/) tebal. Bar Share of request sebanding dengan inclusive. | ⬜ | ⬜ | | N-E2 |
| TC-AZ33 | Klik `App\Http\Controllers\InvoiceController::index` (Tab lalu Enter juga). Klik `PDOStatement::execute`. | Kova Editor terbuka di file controller pada baris fungsi. Fungsi bawaan PHP tidak berupa link. | ⬜ | ⬜ | | |
| TC-AZ34 | Pilih **Flame graph**. Klik kotak InvoiceController::index, lalu **Reset zoom**. Tab ke kotak berlabel, Enter. | Flame graph SVG: lebar sebanding waktu, label terpotong rapi, tooltip nama dan waktu. Klik memperbesar ke kotak itu, detail fungsi dan tombol Open in Kova Editor tampil di bawah. Reset zoom kembali. Keyboard bekerja. | ⬜ | ⬜ | | |
| TC-AZ35 | Rekam 3 request, pilih rekaman lama dari daftar, lalu **Discard**. Rekam 11 kali. | Daftar rekaman berisi waktu, method, path; Discard menghapusnya dan membuka yang terbaru. Hanya 10 rekaman terakhir disimpan. | ⬜ | ⬜ | | |
| TC-AZ36 | Rekam request yang dilayani sebagai file statis (mis. `/robots.txt` tanpa filter aset) atau yang berhenti sebelum PHP berjalan. | Bila tercatat tanpa fungsi: "This recording is empty" dengan penjelasan; tidak ada error. | ⬜ | ⬜ | | N-E3 |
| TC-AZ37 | Dumps menyala (Laravel): setelah Load xhprof dan restart, panggil `dump()` di halaman, cek tab Dumps dan Requests. | Dumps dan Inspector tetap bekerja bersama profiler (stub Kova meneruskan ke prepend Dumps). | ⬜ | ⬜ | | |
| TC-AZ38 | Tab Dumps › Requests, klik **Profile next request**. Ulangi saat xhprof belum dimuat. | Pindah ke tab Profile dan langsung armed. Bila belum siap, tab Profile menjelaskan langkah yang kurang (install, Load xhprof, restart) tanpa merekam. | ⬜ | ⬜ | | |
| TC-AZ39 | Navigasi tab Profile hanya dengan keyboard; aktifkan reduced motion. | Semua tombol, saklar, input, header tabel, dan link fungsi bisa difokus dengan cincin fokus; status armed dan mengunduh diumumkan (aria-live). Titik berdenyut dan spinner diam saat reduced motion. | ⬜ | ⬜ | | |

## BA · Laravel tools (v3.35)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-BA1 | Pilih acme-shop (Laravel) di Projects. Ctrl K, ketik `artisan make`. | Pertama kali: "Running php artisan list --format=json in acme-shop…", lalu daftar make:model, make:controller, make:migration… dengan deskripsi. Baris konteks "Artisan in acme-shop". | ⬜ | ⬜ | | |
| TC-BA2 | Tutup palet, Ctrl K, `artisan` lagi. Lalu `composer require` paket yang menambah perintah, ulangi. | Daftar langsung muncul (cache). Setelah composer.lock berubah, daftar dibaca ulang dan perintah baru ada. | ⬜ | ⬜ | | |
| TC-BA3 | Pilih make:model, Enter. | Form "artisan make:model": isian name (wajib), checkbox -m -f -s -c -r --policy …, isian --path; pratinjau `php artisan make:model` berubah saat diisi; Run nonaktif sampai name diisi. | ⬜ | ⬜ | | |
| TC-BA4 | Isi `Refund`, centang -m -f -c, Run. | Output mengalir, "exit 0 · N s", Copy menyalin perintah dan output; "Open in Kova Editor: Refund.php, create_refunds_table, RefundController.php" membuka file itu. Logs project berisi baris `[artisan]`. | ⬜ | ⬜ | | |
| TC-BA5 | Ctrl K, `artisan` tanpa teks lagi. | make:model ada di atas sebagai Recent. | ⬜ | ⬜ | | |
| TC-BA6 | Rusak app (controller di routes/web.php yang tidak ada), Ctrl K `artisan`, lalu tekan Refresh dengan cache dikosongkan (ubah composer.lock). | Baris merah "acme-shop didn't boot, so Artisan has no commands: exit 1: … does not exist. Check Logs › Laravel log." | ⬜ | ⬜ | | |
| TC-BA7 | Tidak ada project Laravel, atau project tanpa vendor. Ctrl K `artisan`. | "No Laravel project in Kova…" atau pesan "has no vendor folder yet. Run composer install first." | ⬜ | ⬜ | | |
| TC-BA8 | Jalankan perintah yang gagal (mis. `migrate` dengan database mati). | Output merah dari stderr, "exit 1"; Run again tersedia; modal tidak bisa ditutup saat masih berjalan. | ⬜ | ⬜ | | |
| TC-BA20 | Project Laravel (mis. `acme-shop`) dengan `vendor/` terpasang. Buka detail project. | Tab **Routes** dan **Queue** tampil. Project non-Laravel dan project WSL tidak punya tab itu. | ⬜ | ⬜ | |  |
| TC-BA21 | Buka tab Routes pertama kali. | Kartu "Running php artisan route:list --json in acme-shop" (aria-live), lalu tabel Method, URI, Name, Action, Middleware. Perintah dijalankan dengan PHP versi project (mise) dan Environment project. | ⬜ | ⬜ | | N-D3 |
| TC-BA22 | Pindah tab lalu kembali ke Routes tanpa mengubah file. | Daftar tampil seketika tanpa menjalankan artisan; footer menulis "(unchanged since)" dengan jam yang sama. | ⬜ | ⬜ | | Cache |
| TC-BA23 | Tambah route di `routes/web.php` (atau ubah `composer.lock`), buka tab Routes lagi. Klik **Refresh**. | Route baru tampil karena cache dibuang saat file berubah; Refresh selalu menjalankan ulang route:list. | ⬜ | ⬜ | | Cache |
| TC-BA24 | Filter: pilih PUT/PATCH, ketik `invoice`, pilih middleware `auth`, nyalakan/matikan **Hide package routes**. | Hanya route yang cocok; PUT/PATCH mencakup PATCH; teks mencari URI, nama, dan action; footer "N of M routes match "invoice"". Route paket (mis. Fortify, Sanctum) tersembunyi saat saklar menyala. | ⬜ | ⬜ | |  |
| TC-BA25 | Klik URI route `InvoiceController@show`, lalu **Open controller**. | Baris detail menampilkan `app/Http/Controllers/InvoiceController.php:33`; Kova Editor terbuka di baris method `show`. Controller invokable membuka `__invoke`; method di trait membuka kelasnya dengan catatan. | ⬜ | ⬜ | |  |
| TC-BA26 | Route GET dengan parameter `/invoices/{invoice}`: isi `1`, klik **Open /invoices/1** dan **Copy URL**. | Tombol Open/Copy nonaktif sampai parameter wajib diisi; browser membuka `http://localhost:<port>/invoices/1`; URL tersalin dengan toast. | ⬜ | ⬜ | |  |
| TC-BA27 | Route closure (`Route::get('/', fn () => ...)`). | Tidak ada Open controller; detail menulis "This route is a closure in a routes file." | ⬜ | ⬜ | |  |
| TC-BA28 | Buat controller yang dirujuk route tapi belum ada (mis. `RefundController`), buka tab Routes / Refresh. | Banner "php artisan route:list failed with exit code 1", pesan `Class ... does not exist`, `routes/web.php line N`; **Open routes/web.php:N** membuka baris itu; **Laravel log** pindah ke Logs › Laravel log; **Try again** menjalankan ulang. | ⬜ | ⬜ | | N-D5 |
| TC-BA29 | Project tanpa `vendor/` (belum composer install). | Banner info "The vendor folder is missing. Run composer install..."; artisan tidak dijalankan. | ⬜ | ⬜ | | N-D5 |
| TC-BA30 | Project tanpa route sama sekali. | "No routes" dengan penjelasan, bukan error. | ⬜ | ⬜ | | N-D5 |
| TC-BA31 | Buat 3 job gagal (mis. kirim mail saat Mailpit mati). Buka tab Queue. | Tabel Failed jobs (3): Job, Queue (`redis@mail`), Failed, Exception (bila versi Laravel mencetak JSON; kalau tidak catatan bahwa exception ada di Laravel log). Baris QUEUE_CONNECTION dan sumbernya (Environment, .env, atau config/queue.php). | ⬜ | ⬜ | | N-D4 |
| TC-BA32 | Klik **Retry** pada satu job; nyalakan Mailpit dulu. | Hanya job itu dijalankan ulang (`php artisan queue:retry <id>`), toast "Sent the job back to the queue.", daftar diperbarui; perintah dan hasil tercatat di Logs project (`[queue]`). | ⬜ | ⬜ | |  |
| TC-BA33 | Klik **Forget** pada satu job, lalu Cancel; ulangi dan konfirmasi. | Dialog konfirmasi (fokus awal di Cancel, Esc menutup) menjelaskan job tidak bisa di-retry lagi; Cancel tidak menjalankan apa pun; konfirmasi menjalankan `queue:forget <id>`. | ⬜ | ⬜ | |  |
| TC-BA34 | Dengan 2 job gagal atau lebih: **Retry all failed**, Cancel, lalu konfirmasi. | Tidak ada yang dijalankan sebelum konfirmasi; setelah konfirmasi `queue:retry all`, daftar kosong menjadi "No failed jobs". | ⬜ | ⬜ | |  |
| TC-BA35 | `QUEUE_CONNECTION=sync` di .env. | Banner "QUEUE_CONNECTION=sync" menjelaskan job jalan di dalam request; **Change it in Environment** membuka tab Environment; **Keep sync** menutup banner. Schedule tetap tampil. | ⬜ | ⬜ | | N-D5 |
| TC-BA36 | Project dengan task di `routes/console.php` (command, job, closure). Lihat bagian Schedule. | Satu baris per task: perintah, ekspresi cron, next run dari Laravel. Closure tanpa description: Run now nonaktif dengan penjelasan di tooltip. | ⬜ | ⬜ | |  |
| TC-BA37 | Klik **Run now** pada `php artisan model:prune`. Ulangi di Laravel 8. | Laravel 9+: `schedule:test --name=model:prune` dijalankan sekali, hasil dan output tampil di bawah tabel. Laravel 8: pesan jujur bahwa versi ini tidak bisa menjalankan satu task per nama, tidak ada yang dijalankan. | ⬜ | ⬜ | |  |
| TC-BA38 | App gagal boot (mis. sintaks error di config) lalu buka tab Queue. | Satu banner error (bukan dua) dengan file:baris penyebab bila di dalam project, tombol Laravel log dan Try again. | ⬜ | ⬜ | | N-D5 |
| TC-BA39 | Navigasi Routes dan Queue hanya dengan keyboard; aktifkan reduced motion. | Filter, toggle, tombol URI (aria-expanded), input parameter, Retry/Forget/Run now bisa difokus dengan cincin fokus; status memuat diumumkan; spinner diam saat reduced motion. | ⬜ | ⬜ | |  |

## BB · Kova Database 1: koneksi dan data (v3.36)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-BB1 | Buka Kova Database dari Ctrl K › Open Kova Database, dari tray › Open Kova Database, dan dari tombol **Database** di bar bawah detail project acme-shop. | Satu jendela "Kova Database" (label kova-db); dibuka lagi = fokus ke jendela yang sama. Dari detail project, koneksi `acme-shop` terpilih di sidebar. | ⬜ | ⬜ | | Pintu masuk |
| TC-BB2 | Project Laravel acme-shop dengan `DB_CONNECTION=mysql` dan DB_* di .env, service MySQL menyala. Buka Kova Database. | Grup **Kova projects** berisi acme-shop tanpa setup; Welcome menulis jumlah koneksi dari .env. Klik koneksi: terhubung, versi server di status bar. Password tidak tampil di mana pun. | ⬜ | ⬜ | | KD-C1, koneksi project |
| TC-BB3 | Ubah DB_DATABASE di Environment project (bukan .env), buka ulang koneksi. | Nilai Environment Kova menang atas .env. | ⬜ | ⬜ | |  |
| TC-BB4 | Ctrl N. Cari `postgres`, panah, Enter. | Pemilih tipe dengan kategori dan jumlah; Redis/MongoDB dan tipe lain redup "Coming in a later version"; Enter lanjut ke form PostgreSQL. | ⬜ | ⬜ | | KD-C2 |
| TC-BB5 | Isi form (host, port, user, password, database, warna, grup baru), Test connection, lalu Save and connect. Tutup Kova, buka lagi. | Test menulis "Connected · PostgreSQL 16.x · N ms". Koneksi tersimpan; password ada di keyring OS (Windows Credential Manager / Secret Service, layanan `kova-database`), tidak di `db-connections.json`. | ⬜ | ⬜ | | KD-C3 |
| TC-BB6 | Test dengan password salah, host salah, port tertutup. | Pesan per jenis (auth, network, timeout) dengan langkah yang gagal (connect/auth) dan Copy details. | ⬜ | ⬜ | | KD-X2 |
| TC-BB7 | Tab Tunnel / Proxy: SSH ke bastion dengan key file (dan passphrase), Test SSH tunnel, lalu Test connection. | Tunnel diuji terpisah, lalu seluruh rute. Kunci host berbeda dari known_hosts ditolak dengan pesan jelas. | ⬜ | ⬜ | | KD-C4 |
| TC-BB8 | Import dari DBeaver (lokasi bawaan) dan dari file .ncx Navicat. | Daftar koneksi dengan centang, tanda SSH/duplikat/tidak didukung; Import N connections; password DBeaver dan Navicat 12+ pindah ke keyring. | ⬜ | ⬜ | | KD-C5 |
| TC-BB9 | Klik kanan koneksi: Edit, Duplicate, Copy as URL, Disconnect, Remove. | Copy as URL tanpa password; Remove minta konfirmasi; koneksi project tidak bisa di-Remove, Duplicate menjadikannya koneksi tersimpan. | ⬜ | ⬜ | | KD-C6 |
| TC-BB10 | Buka pohon objek MySQL dan PostgreSQL sampai kolom dan index; pakai panah, Home/End, Enter. | Database › (schema) › Tables/Views/Routines/Triggers dengan jumlah; tabel berisi kolom dan index; pohon bisa dipakai penuh dengan keyboard. | ⬜ | ⬜ | | KD-O1 |
| TC-BB11 | Menu tabel: Copy CREATE statement, Truncate, Drop. | DDL tersalin. Truncate/Drop minta mengetik nama tabel. | ⬜ | ⬜ | | KD-O2 |
| TC-BB12 | Ctrl P, ketik nama kolom `email`. | Hasil tabel, view, dan kolom dari koneksi yang terhubung; memilih kolom membuka tabelnya dengan kolom itu disorot. | ⬜ | ⬜ | | KD-O3 |
| TC-BB13 | Buka tabel orders: sort (Shift untuk beberapa kolom), filter WHERE `status = 'paid'`, ganti ukuran halaman, Next. | SQL yang dijalankan tampil di bawah dan bisa disalin; NULL tampil miring; total baris (atau tanpa total untuk tabel sangat besar). | ⬜ | ⬜ | | KD-D1 |
| TC-BB14 | Edit 2 sel, tambah 1 baris, tandai 1 baris dihapus, Ctrl S, lalu Apply. | Sel kuning, baris baru hijau, baris dihapus dicoret. Preview menunjukkan SQL persis; Apply dalam satu transaksi. Buat satu perubahan gagal (mis. melanggar unique): semua dibatalkan dan statement yang gagal disebut. | ⬜ | ⬜ | | KD-D2 |
| TC-BB15 | Tabel tanpa primary key, dan sebuah view. | Grid baca saja dengan alasannya. | ⬜ | ⬜ | |  |
| TC-BB16 | Sel teks panjang / JSON / biner: Space atau dobel klik. | Penampil sel memuat nilai lengkap, tampilan JSON/Text/Hex, Copy, Set NULL. | ⬜ | ⬜ | | KD-D3 |
| TC-BB17 | Export halaman ini dan semua baris ke CSV, JSON, INSERT. | File tertulis, toast dengan Show in folder; CSV terbuka benar di spreadsheet (koma, kutip, baris baru). | ⬜ | ⬜ | | KD-D4 |
| TC-BB18 | Tandai koneksi Production. Coba edit lalu Apply. | Ditolak (terkunci); dialog Unlock writes 5/15/30/60 menit dengan mengetik nama koneksi; chip hitung mundur di title bar dan status bar; Lock now mengunci lagi; setelah waktu habis tulis ditolak lagi. | ⬜ | ⬜ | | KD-X1 |
| TC-BB19 | Matikan service MySQL saat tabel terbuka, nyalakan lagi. | Keadaan koneksi putus dengan sambung ulang otomatis (2, 4, 8, 15 s) dan Stop trying; perubahan yang belum disimpan tetap ada. | ⬜ | ⬜ | | KD-X2 |
| TC-BB20 | SQLite: New connection › SQLite, pilih file `database/database.sqlite` project. | Tabel tampil, edit dan export bekerja. | ⬜ | ⬜ | |  |

## BC · Kova Database query (v3.37)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-BC1 | Buka tab dari **+**, Ctrl T, dan **File › New query**. Pilih koneksi dan database dengan keyboard. | Tab punya dokumen dan target sendiri. Koneksi yang sedang dimuat atau gagal menampilkan status. | ⬜ | ⬜ | | KD-Q1 |
| TC-BC2 | Buat tabel `customers` berkolom `email`. Ketik `SELECT c. FROM customers c`, panggil autocomplete setelah titik. Ganti koneksi dan ulangi. | Kolom `email` beserta tipenya muncul. Saran berubah mengikuti skema target. **Format** dan Shift Alt F merapikan SQL. | ⬜ | ⬜ | | KD-Q1 |
| TC-BC3 | Pakai tiga statement termasuk string dan komentar yang berisi titik koma. Coba Ctrl Enter pada statement tengah, **Run selection**, lalu **Run all**. Ulangi dengan PostgreSQL dollar quote dan MySQL `DELIMITER`. | Mode eksekusi tepat. Hasil dan pesan tampil per statement dengan jumlah baris atau baris terdampak dan durasi. | ⬜ | ⬜ | | KD-Q1 |
| TC-BC4 | Jalankan SELECT dengan 201 baris, ubah sumber dari koneksi lain, klik **Load more**, lalu ekspor CSV dan JSON. Jalankan query panjang dan klik **Cancel query**. | Grid baca saja menampilkan 200 baris awal lalu baris ke-201 dari hasil yang sama. Ekspor berisi hasil yang sama. Cancel menghentikan query dan koneksi tetap bisa dipakai. | ⬜ | ⬜ | | KD-Q1 |
| TC-BC5 | Jalankan query berhasil dan gagal pada dua koneksi. Buka **Query history**, cari SQL, filter koneksi, dan klik **Open in new tab**. Ubah retensi, lalu buka ulang Kova. | Riwayat tersimpan per koneksi beserta waktu, durasi, status, dan jumlah baris jika tersedia. Retensi yang baru diterapkan. | ⬜ | ⬜ | | KD-Q2 |
| TC-BC6 | Buat snippet dengan prefix `sel`, isi `SELECT 1`, lalu gunakan Tab. Matikan **Active** dan ulangi. | Snippet aktif ditawarkan dan dapat disisipkan; snippet nonaktif hilang dari saran. | ⬜ | ⬜ | | KD-Q2 |
| TC-BC7 | Jalankan **Explain** pada SELECT dengan filter kolom tanpa index. Buka dan tutup keluaran mentah, lalu klik **Suggest index**. Ulangi dengan **Analyze** pada server yang mendukungnya. | Pohon dan indikator full scan tampil. SQL saran disalin dan skema tidak berubah. Angka aktual dan waktu muncul jika tersedia. | ⬜ | ⬜ | | KD-Q3 |
| TC-BC8 | Di PostgreSQL atau MySQL production, centang **Analyze**, lalu **Explain** sebuah UPDATE. Ulangi pada SELECT. | UPDATE hanya mendapatkan estimasi dan data tidak berubah. SELECT bisa dianalisis di mode baca saja. | ⬜ | ⬜ | | KD-Q3, KD-X1 |
| TC-BC9 | Dengan **Confirm writes** aktif, jalankan UPDATE berpredikat, cek nilai lama dan baru, lalu batalkan. Coba DELETE, ubah jumlah baris yang cocok dari sesi lain, lalu konfirmasi. | Pembatalan tidak menulis. DELETE mencoret baris pada preview. Perbedaan jumlah menyebabkan rollback dan kedua jumlah terlihat. | ⬜ | ⬜ | | KD-Q4 |
| TC-BC10 | Jalankan UPDATE JOIN atau CTE tulis. Gunakan target production. | Kova menjelaskan alasan preview tidak tersedia dan meminta konfirmasi. Penulisan baru berjalan setelah kunci X1 dibuka. | ⬜ | ⬜ | | KD-Q4 |
| TC-BC11 | Jalankan file SQLite dengan error di statement ketiga dan **Stop on first error** aktif. Klik **Open line N in editor**, perbaiki, Ctrl S, lalu buka lagi runner dan klik **Run again from #3**. | Log menunjuk error dan baris yang benar, baris disorot di editor, dan runner melanjutkan tanpa mengulang dua statement awal. | ⬜ | ⬜ | | KD-Q5 |
| TC-BC12 | Jalankan file SQL di atas 50 MiB dengan statement kecil. Matikan **Stop on first error**, amati progres, lalu klik **Stop**. Buka salah satu baris dari log. | Runner membaca file bertahap, melanjutkan setelah error sampai dihentikan, dan editor membuka cuplikan dengan nomor baris yang sesuai. | ⬜ | ⬜ | | KD-Q5 |
| TC-BC13 | Di Windows, buka Kova Database dari palet, tray, dan tombol Database pada detail proyek. Klik dua kali dengan cepat, tutup, lalu buka kembali. | Welcome atau koneksi proyek tampil. Permintaan buka yang berdekatan memfokuskan satu jendela. Jendela dapat dibuka kembali. | ⬜ | ➖ | | v3.37.1, WebView2 |
| TC-BC14 | Tutup Kova Database lewat tombol X dan Alt F4. Ulangi dengan minimize-to-tray aktif dan nonaktif. | Jendela Database tertutup dan Kova utama tetap berjalan. Menutup jendela utama masih mengikuti pengaturan minimize-to-tray. | ⬜ | ⬜ | | v3.37.1 |

## BD · Kova Database 3 (v3.38)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-BD1 | Buka **Structure** dari tab Data atau menu tabel. Tambahkan kolom dan index, ubah nama kolom, lalu hapus dan pulihkan sebuah baris. | Baris baru hijau, perubahan kuning, dan baris dihapus dicoret. **Review DDL** menampilkan perubahan sebelum penulisan. | ⬜ | ⬜ | | KD-S1 |
| TC-BD2 | Di SQLite, tambah kolom dengan default serta index. Konfirmasi DDL. Lalu ubah tipe kolom yang sudah ada. | Kolom serta index muncul setelah Apply. Perubahan tipe yang perlu rebuild ditolak dengan alasan. | ⬜ | ⬜ | | KD-S1 |
| TC-BD3 | Di target production, buka preview lalu **Apply ALTER**. Coba lagi setelah mengubah struktur dari sesi lain. | Kova meminta unlock sebelum menulis. Snapshot yang berubah ditolak agar DDL dapat ditinjau ulang. | ⬜ | ⬜ | | KD-S1, KD-X1 |
| TC-BD4 | Pada proyek Laravel, edit kolom, index, dan foreign key. Pilih **Create migration instead**. | File migration dibuka di Kova Editor dan berisi Blueprint untuk up/down. Database berubah setelah migration dijalankan lewat Artisan. | ⬜ | ⬜ | | KD-S1 |
| TC-BD5 | Buka **ER diagram** dari database dan tabel. Pilih tabel, geser dengan mouse dan Shift+panah, tutup lalu buka kembali. Gunakan Fit dan Export PNG. | Garis menghubungkan kolom foreign key ke kolom target. Posisi tersimpan, dobel klik atau Enter membuka Structure, PNG dapat dibuka. | ⬜ | ⬜ | | KD-S2 |
| TC-BD6 | Buka **Database settings**, ubah tema, font, tab size, batas halaman, retensi, konfirmasi tulis, dan durasi unlock. Buka ulang jendela. | Preferensi tersimpan dan berlaku pada editor, hasil query, dan dialog unlock. | ⬜ | ⬜ | | KD-X3 |
| TC-BD7 | Rekam shortcut yang sudah dipakai lalu coba kombinasi baru. Jalankan aksi dengan kombinasi baru dan pilih Reset to defaults. | Bentrok ditandai. Kombinasi baru menjalankan aksi dan ditampilkan di menu. Reset meminta konfirmasi. | ⬜ | ⬜ | | KD-X3 |
| TC-BD8 | Buka **Tools → Schema diff** dengan dua file SQLite sementara. Tambah tabel dan kolom di sumber, serta tabel lain hanya di target. Bandingkan, pilih perubahan, lalu buka preview di tab query. | Detail memuat tipe asal dan tujuan. Tabel yang hanya ada di target mulai tanpa centang. Tab query membuka SQL untuk objek yang dipilih. | ⬜ | ⬜ | | KD-S3 |
| TC-BD9 | Tandai koneksi tujuan sebagai production. Dari **Schema diff**, tinjau SQL, tekan **Run sync SQL**, lalu batalkan unlock. Ulangi dan beri unlock. | Langkah pertama tidak mengubah target. Setelah konfirmasi dan unlock, perubahan muncul di target. SQL lama ditolak bila struktur berubah. | ⬜ | ⬜ | | KD-S3, KD-X1 |
| TC-BD10 | Buka **Data compare** untuk dua tabel dengan kunci unik. Siapkan satu baris per kategori lalu klik setiap angka. Tinjau SQL dengan dan tanpa **Delete rows only in target**. | Setiap angka menyaring kategori terkait. Preview menyertakan DELETE hanya saat opsi diaktifkan. | ⬜ | ⬜ | | KD-S4 |
| TC-BD11 | Dari **Data transfer**, pilih sumber, tujuan, tabel, dan pemetaan. Lewatkan satu kolom. Mulai transfer pada tabel dengan banyak baris, lalu klik **Stop**. | Kolom yang dilewati disebut di langkah terakhir. Progres per tabel diperbarui. Stop menghentikan batch berikutnya, dan batch yang sudah dikomit tetap tersimpan. | ⬜ | ⬜ | | KD-S4 |
| TC-BD12 | Dari menu tabel, impor CSV dengan satu baris invalid. Ubah pemetaan di header, pilih separator desimal koma, lalu unduh baris gagal dan aktifkan **Skip those rows**. Ulangi dengan XLSX bersheet ganda dan format tanggal lokal. | Pilihan sheet dan format memperbarui preview. Nomor baris dan alasan muncul. CSV gagal berisi baris yang ditolak. Impor menulis baris valid setelah konfirmasi. | ⬜ | ⬜ | | KD-S5 |
| TC-BD13 | Dari menu database jalankan **Database export** tiga kali untuk Structure, Data, dan Structure and data. Pulihkan dump gabungan ke SQLite kosong. | Struktur hanya memuat DDL, data hanya memuat DML dan pengaturan sesi, dan dump gabungan memulihkan tabel, view, dan baris. | ⬜ | ⬜ | | KD-S5 |
| TC-BD14 | Sambungkan Redis uji dengan kunci String, Hash, List, Set, ZSet, dan Stream. Masukkan pola `user:*`, lanjutkan **Load next batch**, lalu pilih tipe dan buka kunci. | Kunci dikelompokkan bertingkat berdasarkan `:`. Batches digabung tanpa duplikat. Penampil membedakan nilai string, pasangan field atau skor, dan entri stream. | ⬜ | ⬜ | | KD-R1 |
| TC-BD15 | Pada Redis uji bertanda production, pilih kunci, isi TTL, dan tekan **Set**. Batalkan dialog unlock, lalu ulangi dan buka kunci. Pilih **Persist**. | Pembatalan mempertahankan TTL lama. Setelah unlock, TTL aktif. Persist menghapus masa berlaku dan kunci tetap ada. | ⬜ | ⬜ | | KD-R1, KD-X1 |
| TC-BD16 | Centang dua kunci Redis dan pilih **Delete**. Periksa nama, batalkan, lalu ulangi dan konfirmasi. Di **Console**, coba `TTL`, `SET`, `KEYS`, `FLUSHDB`, `CONFIG`, `SHUTDOWN`, dan `DEBUG`. | Konfirmasi memuat kedua nama. Baca berjalan pada koneksi terkunci. Tulis meminta unlock. Perintah administratif dan `KEYS` ditolak dengan arahan. | ⬜ | ⬜ | | KD-R1, KD-X1 |
| TC-BD17 | Buka koleksi MongoDB dari pohon. Jalankan filter Extended JSON, sort dua field, dan projection. Atur limit, pindah halaman, lalu ganti tampilan **JSON** ke **Table**. | Pohon menampilkan perkiraan jumlah dokumen bila tersedia. Hasil mengikuti filter, prioritas sort, dan projection. Tombol halaman mengikuti batas hasil. | ⬜ | ⬜ | | KD-R2 |
| TC-BD18 | Buka dokumen dari hasil projection yang menyertakan `_id`. Hapus koma di area editor, pulihkan, lalu simpan. Coba **Delete** pada dokumen tersebut. | Editor menampilkan dokumen lengkap, termasuk field yang tidak ada di projection. Kesalahan menunjukkan baris dan kolom serta menonaktifkan Save. Konfirmasi penghapusan memuat `_id`. | ⬜ | ⬜ | | KD-R2 |
| TC-BD19 | Pada koleksi MongoDB bertanda production, buka **Indexes** dan buat index gabungan. Coba hapus setelah unlock, lalu buka **Validation** pada koleksi yang memiliki validator. | Index baru tampil setelah konfirmasi dan unlock. Index bawaan `_id_` dilindungi. Validation menampilkan validator, level, dan action. | ⬜ | ⬜ | | KD-R2, KD-X1 |
| TC-BD20 | Jalankan project pada environment bernama. Buka tab **Database** lalu pilih environment lain dengan nilai host yang dioverride. | Pilihan awal sama dengan dev server. Asal dan nilai pengaturan yang aman ditampilkan sebelum Connect. Password tetap tersembunyi. Pergantian berlaku di tab Database dan proses dev server tetap berjalan. | ⬜ | ⬜ | | N-F9 |
| TC-BD21 | Buka tabel SQLite project. Sort melalui header, tambahkan filter dari kolom, edit sel, buka Review SQL, lalu konfirmasi. | Sort dan filter berlaku di grid. Perubahan tersimpan setelah review. Filter bisa dihapus lewat chip. Tabel tanpa primary key tetap hanya baca. | ⬜ | ⬜ | | N-F1, N-F2 |
| TC-BD22 | Pilih tabel Laravel dengan model di `app/Models`. Buka model lalu buat perubahan index dari **Structure** dan pilih **Create migration instead**. | Model terbuka di Kova Editor. File migration dihasilkan dan terbuka untuk ditinjau. | ⬜ | ⬜ | | N-F1, N-F5 |
| TC-BD23 | Dari **Query** project, jalankan SELECT dengan Ctrl Enter dan UPDATE terfilter. Di Inspector, buka Explain pada query lambat yang memiliki binding. | Draf SQL dan riwayat tersimpan per environment. Query tulis menampilkan review. Explain memakai binding asli, menunjukkan rencana estimasi, dan tidak menjalankan query yang dijelaskan. | ⬜ | ⬜ | | N-F3, N-F4 |
| TC-BD24 | Pilih Redis dari `REDIS_*`, lihat tipe nilai dan set TTL. Pilih MongoDB dari `MONGODB_URI`, filter dokumen lalu buka editor. | Workspace mengikuti pengaturan store. Redis menampilkan TTL dan MongoDB memvalidasi Extended JSON. | ⬜ | ⬜ | | N-F6, N-F7 |
| TC-BD25 | Buka project tanpa database, lalu gunakan konfigurasi dengan host yang tidak terjangkau dan tekan Retry. | Keadaan kosong dan gagal menjelaskan langkah berikutnya. Tab Environment dapat dibuka dari panel. | ⬜ | ⬜ | | N-F8 |
| TC-BD26 | Pilih target remote. Coba menulis, buka Allow writes, masukkan nama yang salah lalu benar. Tutup tab dan buka kembali. | Target bertanda Remote dan Read-only. Nama yang persis diperlukan. Membuka ulang tab memulai sesi baca saja. | ⬜ | ⬜ | | N-F10 |
| TC-BD27 | Pilih environment nonaktif lalu tekan **Open in Kova Database**. | Jendela Database membuka koneksi ke environment yang dipilih. Izin tulis di tab project tidak diwariskan. | ⬜ | ⬜ | | N-F9, N-F10 |
| TC-BD28 | Klik kanan area kosong di Editor dan Database, lalu klik kanan CodeMirror, input biasa, pohon, header grid, dan tab. | Area kosong tidak menampilkan menu webview. Area teks tetap bisa memakai menu pengeditan dan menu Kova tetap berfungsi. | ⬜ | ⬜ | | Audit v3.37.1, 1 |
| TC-BD29 | Buka Query pada tema gelap serta terang, lalu lihat pintasan pada tombol **Run**. | Huruf pintasan terbaca pada tombol primer di kedua tema. | ⬜ | ⬜ | | Audit v3.37.1, 2 |
| TC-BD30 | Pilih koneksi bernama panjang pada Query dan arahkan penunjuk ke pilihan yang aktif. | Nama lengkap dapat dibaca dari pilihan atau tooltip. | ⬜ | ⬜ | | Audit v3.37.1, 3 |
| TC-BD31 | Aktifkan sel, buka menu header kolomnya, lalu pilih sama dengan atau tidak sama dengan. Ulangi dari kolom lain tanpa sel aktif. | Opsi berbentuk item menu. Nilai sel aktif dipakai atau dialog meminta nilai. Kondisi WHERE ikut berubah. NOT LIKE tersedia pada menu yang sama. | ⬜ | ⬜ | | Audit v3.37.1, 4 |
| TC-BD32 | Klik kanan tabel di pohon. Jalankan **Structure** melalui menu atau Ctrl D, lalu pilih **New query on** nama tabel. | Struktur tabel terbuka. Tab query berisi SELECT dengan identifier yang dikutip sesuai dialek. | ⬜ | ⬜ | | Audit v3.37.1, 5 |
| TC-BD33 | Klik SQL di kaki grid, lalu tekan **Copy SQL**. | SQL yang sama terbuka di tab query. Aksi salin memasukkan SQL ke clipboard. | ⬜ | ⬜ | | Audit v3.37.1, 6 |
| TC-BD34 | Persempit sidebar sampai nama tabel terpotong dan arahkan penunjuk ke namanya. | Tooltip menampilkan nama tabel lengkap. | ⬜ | ⬜ | | Audit v3.37.1, 7 |
| TC-BD35 | Sambungkan MySQL atau MariaDB yang memperlihatkan database aplikasi dan database sistem. Perluas **System** dari bagian bawah pohon. | Database sistem yang tersedia berada di System. Database aplikasi tetap tampil pada tingkat utama. | ⬜ | ⬜ | | Audit v3.37.1, 8 |

## BDP · Menu konteks dan MongoDB production (v3.38.1)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-BDP1 | Klik kanan di area kosong Kova Database dan Kova Editor. Ulangi pada input, textarea, area contenteditable, dan editor SQL atau file di CodeMirror. | Area kosong tidak membuka menu bawaan webview. Area pengeditan tetap bisa menggunakan menu teksnya. | ⬜ | ⬜ | | v3.38.1 |
| TC-BDP2 | Klik kanan tabel di pohon Kova Database, header grid, file di Explorer Kova Editor, dan tab file di Kova Editor. Buka juga menu tabel dengan Shift F10. | Menu Kova yang sesuai tetap tampil dan bisa dipakai dengan keyboard. Menu bawaan webview tidak menimpanya. | ⬜ | ⬜ | | KD-O2, KD-D3 |
| TC-BDP3 | Pada koneksi MongoDB production, masukkan operator terlarang ke Filter, Projection, dan Sort secara bergantian. Coba operator di dokumen bersarang dan array. Ulangi saat izin tulis terbuka. | Kueri ditolak di setiap bagian. Pesan dalam panel MongoDB menunjukkan bagian kueri dan operator. Unlock tetap menerapkan batasan yang sama. | ⬜ | ⬜ | | KD-R2, KD-X1 |
| TC-BDP4 | Jalankan kueri MongoDB production dengan filter biasa, projection field, dan sort. Coba nilai teks `"$where"` sebagai data pencarian. Ulangi kueri aman di koneksi non-production. | Kueri biasa tetap berjalan. Nilai teks diperlakukan sebagai data. | ⬜ | ⬜ | | KD-R2 |

## BDP2 · SSH, navigasi dan grid (v3.38.2)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-BDP5 | Uji tunnel ke host SSH baru di lingkungan uji. Batalkan, lalu ulangi dan setujui setelah memeriksa fingerprint. Sambungkan ulang. | Dialog menyebut host, port, dan fingerprint SHA-256. Batal tidak menyimpan kunci. Setelah persetujuan, kunci tersimpan sekali dan koneksi berikutnya mengenali host. | ⬜ | ⬜ | | KD-C4 |
| TC-BDP6 | Pada profil uji, coba host dengan kunci berbeda dari entri yang sudah tersimpan. Ulangi dengan berkas known_hosts yang tidak dapat dibaca. | Koneksi ditolak dengan alasan yang sesuai. Kova tidak menawarkan penggantian kunci otomatis. | ⬜ | ⬜ | | KD-C4 |
| TC-BDP7 | Gunakan host SSH valid dengan database tujuan yang berhenti. Uji tunnel lalu uji koneksi lengkap. Ubah host saat pengujian dan sesudah hasil muncul. | Uji tunnel dapat berhasil saat database berhenti. Uji lengkap menunjukkan kegagalan database. Hasil lama tidak muncul untuk konfigurasi baru. | ⬜ | ⬜ | | KD-C3, C4 |
| TC-BDP8 | Edit grid tanpa menerapkan perubahan. Pilih Open Environment tab, lalu tekan Esc. Ulangi dengan tab lain dan perpindahan project. | Konfirmasi muncul sebelum keluar. Pembatalan menjaga tab dan edit tertunda. Memilih Discard and switch membuang edit lokal tanpa mengubah database. | ⬜ | ⬜ | | N-F2 |
| TC-BDP9 | Buat perubahan struktur tanpa menerapkannya. Coba tutup panel project dan pindah layar. Batalkan setiap kali. | Rancangan struktur tetap tersedia setelah pembatalan. | ⬜ | ⬜ | | N-F5 |
| TC-BDP10 | Pilih baris ketiga. Tekan Shift + panah bawah dua kali, lalu Shift + panah atas tiga kali. Ulangi dengan Shift + klik. | Rentang awal mencakup 3–5. Titik awal tetap di baris ketiga saat rentang menyusut dan berbalik menjadi 2–3. | ⬜ | ⬜ | | KD-D1 |
| TC-BDP11 | Pilih beberapa baris terpisah lewat Ctrl + klik sel. Klik lagi salah satu baris dengan Ctrl. Ulangi memakai Cmd di macOS. | Baris yang diklik berganti status tanpa mengubah pilihan lain. | ⬜ | ⬜ | | KD-D1 |

## BH · Koneksi dari env dan pencarian data (v3.39.0)

Gunakan data uji, termasuk saat menandai koneksi sebagai production.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-BH1 | Tambahkan project baru dengan dua database di `.env` (DB dan DB_LOG). Buka tab Database dan Add connection from env. | Belum ada koneksi otomatis. Daftar sumber memuat file env tanpa `.env.example`. Password, token dan URL berkredensial tersamarkan. | ⬜ | ⬜ | | |
| TC-BH2 | Pilih blok DB dengan seret, Shift klik dan Shift panah. Tekan Esc, buka lagi dan lanjutkan ke pemetaan. | Esc membatalkan tanpa menyimpan. Jumlah dan daftar key mengikuti pilihan. Tipe dan field terisi sesuai blok dan bisa diubah. | ⬜ | ⬜ | | |
| TC-BH3 | Test lalu Add dua blok sebagai koneksi terpisah. Coba pilih ulang key terpakai. Ganti By project ke By type dan By folder lalu buka ulang. | Kedua koneksi bisa dipilih di tab project. Key terpakai menampilkan nama dan peringatan. Pengelompokan terakhir bertahan. | ⬜ | ⬜ | | |
| TC-BH4 | Pilih environment Kova staging dengan nilai berbeda di file, Default dan staging. Ubah nilai staging lalu sambungkan ulang. | Staging mengalahkan Default dan file. Nilai baru dipakai. Periksa bahwa file koneksi tertaut tidak menyimpan nilai env. | ⬜ | ⬜ | | |
| TC-BH5 | Hapus DB_LOG_HOST, sambungkan ulang, pilih Edit keys, perbaiki pemetaan. Salin ke Saved lalu hapus tautan. | Pesan menyebut key dan sumber. Blok lama terbuka. Salinan berdiri sendiri, password di keyring. Penghapusan perlu konfirmasi dan tidak mengubah env. | ⬜ | ⬜ | | |
| TC-BH6 | Dari v3.38 dengan riwayat query dan diagram yang sudah diatur, perbarui lalu buka Kova Database dua kali. Buka juga lewat palet project. | Satu koneksi utama tertaut, notifikasi sekali, riwayat dan posisi tetap ada. Palet membuka koneksi pertama atau pemilih blok bila kosong. | ⬜ | ⬜ | | |
| TC-BH7 | Di tabel, pasang WHERE lalu Ctrl F. Pilih kolom teks, angka dan tanggal. Coba `^acme >=5, "shop web"`, `NULL`, `THIS WEEK`, persen dan garis bawah. | Jumlah sesuai gabungan dengan WHERE. SQL di footer bisa dibuka. Persen dan garis bawah dicari secara harfiah. Esc menghapus pencarian. | ⬜ | ⬜ | | |
| TC-BH8 | Ketik kutip tak tertutup. Sembunyikan Syntax lalu buka ulang. Cari di tabel besar tanpa indeks teks lalu Stop. | Posisi kesalahan terlihat, kueri salah tidak dijalankan. Preferensi Syntax bertahan. Peringatan muncul sebelum pemindaian dan Stop menghentikannya. | ⬜ | ⬜ | | |
| TC-BH9 | Pilih Highlight, ubah Aa dan lompat dengan F3, Shift F3 serta panah sampai melewati area terlihat. | Tidak ada kueri baru. Sel aktif terlihat dan dibingkai. Jumlah dan navigasi mengikuti kapitalisasi. | ⬜ | ⬜ | | |
| TC-BH10 | Di koneksi production, coba Replace dan Replace all pada seleksi dan kolom. Tinjau SQL, buka kunci dan Apply. Ulangi di view. | Tidak ada penulisan saat terkunci. Setelah dibuka perubahan diterapkan dalam satu transaksi. View dan tabel tanpa primary key tidak menawarkan Replace. | ⬜ | ⬜ | | |
| TC-BH11 | Ctrl Shift F lalu pilih tiga tabel termasuk satu tanpa primary key. Coba Contains, Exact, Starts with, Views dan batas satu baris. Buka hasil. | Progres, sorotan, konteks dan tabel kosong terlihat. Open row memakai semua bagian primary key. Open all dan Open table membuka Search yang sesuai. | ⬜ | ⬜ | | |
| TC-BH12 | Dari menu database production pilih Find data. Batalkan, lalu setujui dan uji Stop serta tabel lambat. | Konfirmasi menyebut jumlah tabel. Batal tidak memindai. Stop mempertahankan hasil yang diterima. Tabel yang melewati batas waktu ditandai. Tidak ada data berubah. | ⬜ | ⬜ | | |


## BHP · PostgreSQL, Redis dan koneksi dari env (v3.39.1)

Gunakan server uji yang diizinkan dan kredensial khusus pengujian. Jangan lampirkan data akses pada bukti.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-BHP1 | Jalankan Test connection untuk PostgreSQL melalui PgBouncer yang menolak `extra_float_digits` pada port 6432. Sambungkan dan jalankan `SELECT 1`. | Sesi terbuka tanpa penolakan parameter startup. Hasil kueri adalah 1. | ⬜ | ⬜ | | |
| TC-BHP2 | Ulangi melalui PostgreSQL langsung pada port 5432 dan koneksi tersimpan. Putuskan lalu sambungkan kembali. | Koneksi dan kueri berhasil. Tipe dan port tersimpan tetap sama. | ⬜ | ⬜ | | |
| TC-BHP3 | Pilih blok `DB_HOST_REPORTING_APP`, `DB_PORT_REPORTING_APP`, `DB_DATABASE_REPORTING_APP`, `DB_USERNAME_REPORTING_APP`, `DB_PASS_REPORTING_APP` dengan contoh host `shop.postgres.database.azure.com` dan port 6432. | Tipe PostgreSQL dan kelima field terpilih. Password tersembunyi dan Production aktif. | ⬜ | ⬜ | | |
| TC-BHP4 | Pada tautan baru ubah Host dari localhost ke host jauh. Pilih SSL/TLS Require, simpan, buka Edit keys. Uji pula URL yang mewajibkan TLS. | Production aktif untuk host jauh. Require tersimpan. Koneksi ditolak bila server tidak mendukung TLS yang diwajibkan. | ⬜ | ⬜ | | |
| TC-BHP5 | Uji nama host `db.invalid`, port lokal tertutup, dan akun uji yang ditolak server. | Kegagalan DNS, TCP dan login terlihat pada tahap masing-masing beserta waktu. Tahap berikutnya belum dicoba. Mengubah pengaturan menghapus hasil lama. | ⬜ | ⬜ | | |
| TC-BHP6 | Buka tautan dari v3.39.0 melalui tab Database project yang tipenya salah. Ganti ke PostgreSQL lewat Edit keys di Kova Database, tes, simpan, dan buka kembali di project. | Tautan yang sama memakai tipe baru. Riwayat tetap ada. File env tidak berubah. | ⬜ | ⬜ | | |
| TC-BHP7 | Buka Add connection from env dari project dan Kova Database dengan 195 baris dan tiga sumber. Gulir ke akhir di 1102×752 dan 1920×1010. Pilih satu baris lalu perluas dengan Shift. | Source terlihat utuh, bisa diganti dan tidak tertutup daftar. Ringkasan seleksi serta tombol bawah tetap terlihat. | ⬜ | ⬜ | | |
| TC-BHP8 | Petakan host Azure Cache for Redis, port 6380 dan password tanpa user atau database. Uji Auto, simpan dan sambungkan kembali. Ulangi pada tautan lama serta tanpa key port. | Kova memakai TLS terverifikasi di port 6380 dengan database 0. Sertifikat tidak valid ditolak tanpa mencoba ulang lewat koneksi polos. | ⬜ | ⬜ | | |
| TC-BHP9 | Uji Redis lokal 6379 dengan Auto. Di server TLS uji port khusus dengan Require, URL `rediss://` dan `REDIS_HOST` bersama `REDIS_SCHEME=tls` secara bergantian. | Redis lokal tetap tersambung. Ketiga konfigurasi TLS membuka sesi terenkripsi. Mengganti pilihan menghapus hasil tes sebelumnya. | ⬜ | ⬜ | | |
| TC-BHP10 | Tambah `REDIS_PASSWD`, `DB_PASSWD_REPORTING` dan komentar berisi `PASSWD` dengan nilai dummy. Periksa pratinjau dan pemetaan setiap blok. | Nilai tidak muncul dalam respons pratinjau maupun UI. Key aktif dipetakan ke Password. | ⬜ | ⬜ | | |

## BHU · Pengaturan koneksi (v3.39.2)

Gunakan project dan server uji. Pakai kredensial khusus pengujian tanpa menyertakan nilainya dalam bukti.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-BHU1 | Di Database project, pilih koneksi kedua. Klik Edit connection, ganti nama lalu Save changes. | Pemetaan langsung terbuka. Hanya koneksi terpilih berubah dan tidak muncul duplikat. | ⬜ | ⬜ | | |
| TC-BHU2 | Sisipkan baris sebelum blok env. Pilih Edit connection di pohon dan tab detail. Coba Change source lalu Cancel. | Nama key lama tetap ditemukan. Pembatalan tidak mengubah koneksi atau env. | ⬜ | ⬜ | | |
| TC-BHU3 | Aktifkan Override pada Host, Port, User dan Database. Simpan, ubah env, sambungkan kembali lalu nonaktifkan override. | Nilai lokal didahulukan sampai dinonaktifkan. Nilai asli dibaca lagi dari env. Port di luar rentang ditolak. | ⬜ | ⬜ | | |
| TC-BHU4 | Atur override Password dan rahasia SSH. Buka kembali lalu kembalikan ke env dan matikan tunnel. | Rahasia tidak tampil di UI atau JSON. Keyring menyimpan lalu menghapus nilai lokal. File env tetap utuh. | ⬜ | ⬜ | | |
| TC-BHU5 | Di kedua jendela, uji SSH. Tolak sidik jari dahulu. Ulangi dengan host yang sudah diverifikasi. | Penolakan menghentikan koneksi. Setelah persetujuan, Test SSH tunnel dan Test connection memakai tunnel yang sama. | ⬜ | ⬜ | | |
| TC-BHU6 | Uji Add connection, Save changes dan Save and connect di kedua jendela. Gunakan koneksi production. | Hanya Save and connect langsung menyambung. Sesi baru tetap terkunci untuk penulisan. | ⬜ | ⬜ | | |
| TC-BHU7 | Dari New connection buat koneksi manual. Uji SSL, simpan, lalu edit tanpa menyentuh password. | Sumber Manual terlihat. Password di keyring tetap berlaku. Jalur Add connection from env tersedia saat memilih tipe. | ⬜ | ⬜ | | |
| TC-BHU8 | Gunakan file SQLite sementara dan ubah lokasi melalui override. Coba juga MongoDB memakai URL bersama SSH. | SQLite membuka file yang dipilih tanpa opsi jaringan. Kombinasi URI MongoDB dan SSH meminta pemetaan terpisah. | ⬜ | ⬜ | | |

## UX · Kova utama dan regresi (v3.39.3)

Gunakan profil uji dan project sementara. Untuk kegagalan tulis, gunakan simulasi IPC atau direktori konfigurasi uji tanpa izin tulis. Pulihkan izin sebelum mencoba ulang.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-UX1 | Tambahkan acme-shop dengan perintah yang gagal. Pilih Save & start. Ulangi dengan kegagalan simpan. | Saat start gagal, project tetap tersimpan satu kali dan kegagalan terlihat. Saat simpan gagal, start tidak dipanggil. | ⬜ | ⬜ | | |
| TC-UX2 | Gagalkan penulisan saat menyelesaikan setup lewat Skip dan setelah menambahkan project pertama. Pulihkan izin, klik Retry dan buka ulang Kova. | Setup tetap terbuka hingga simpan berhasil. Project pertama tidak ditambahkan atau dijalankan dua kali. Setelah sukses Kova membuka Projects. | ⬜ | ⬜ | | |
| TC-UX3 | Jalankan proses yang tidak menjawab di port project. Coba Open localhost. Ulangi ketika port yang benar sudah menjawab dan ketika server baru berhenti. | Browser hanya terbuka saat port menjawab. Bila log menunjukkan port lain, periksa saran port di detail project. | ⬜ | ⬜ | | |
| TC-UX4 | Ubah port service aktif. Simulasikan kegagalan simpan, stop, port terpakai dan start secara terpisah. Perbaiki penyebab dan klik Retry restart. | Gagal simpan tidak memicu restart. Jika port tersimpan tetapi restart gagal, dialog tetap terbuka dan menjelaskan hasilnya. Retry memakai port tersimpan. | ⬜ | ⬜ | | |
| TC-UX5 | Dalam satu kelompok buat tiga project yang siap dijalankan. Cari satu nama, periksa Start all lalu jalankan. Periksa Stop all dan hapus pencarian. | Sebelum tindakan, label menunjukkan tiga target termasuk dua yang tersembunyi. Hitungan mengikuti project yang memenuhi syarat. Label biasa kembali setelah pencarian dihapus. | ⬜ | ⬜ | | |
| TC-UX6 | Pada setup pilih instalasi mise secara manual. Klik Copy dengan izin clipboard aktif lalu ditolak. | Konfirmasi terlihat dan dibacakan. Saat ditolak, pesan menjelaskan cara menyalin sendiri. | ⬜ | ⬜ | | |
| TC-UX7 | Pilih log lain lalu klik View log dari pemberitahuan restart Redis. Ulangi saat Logs sudah terbuka dan dari pemberitahuan project. | Logs memilih Redis untuk service dan keluaran project terkait untuk project. Filter sebelumnya tidak menyembunyikan sumber tujuan. | ⬜ | ⬜ | | |
| TC-UX8 | Ubah pengaturan, beralih tab, batalkan perubahan Environment, buka kembali Settings dan coba CLI terpasang di Windows. | Preferensi bertahan, perlindungan draf tetap aktif dan CLI memuat modul service serta WSL dari paket. | ⬜ | ⬜ | | |
| TC-UX9 | Di Editor buka dua grup, edit, undo, ganti nama file, tutup lalu buka kembali. | Fokus dan isi dokumen sesuai sesi. Satu aksi tidak memicu event ganda. | ⬜ | ⬜ | | |
| TC-UX10 | Buka SQLite sementara dari panel Database project. Jalankan SELECT, ubah filter, buka tab kedua dan batalkan transaksi uji. | Grid dan tab mempertahankan status masing-masing. Rollback mengembalikan data awal. | ⬜ | ⬜ | | |

## UX · Pemulihan dan konsistensi (v3.39.4)

Gunakan project sementara acme-shop (Laravel) dengan profil berisi MySQL. Untuk konflik port, jalankan program lain di 3306 (mis. `python -m http.server 3306`). Kolom Catatan membedakan **mock** (tes otomatis), **nyata** (diuji di aplikasi) dan **UAT** (belum diuji di perangkat).

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-UX11 | Isi port 3306 dengan program lain. Klik Open pada acme-shop yang berhenti. | Kartu "acme-shop wasn't opened": MySQL · 3306 Failed, Development server Skipped, Browser Not opened. Dev server tidak dinyalakan dan browser tidak terbuka. | ⬜ | ⬜ | | mock: tes vitest dan cargo |
| TC-UX12 | Dari TC-UX11 klik Use 3307. Konfirmasi di dialog Change port lalu klik Retry. | Dialog menunjukkan 3307 bebas. Setelah konfirmasi, langkah MySQL Done dan muncul catatan env bila Environment project masih menyebut 3306. Env tidak berubah. Retry membuka browser setelah port menjawab. | ⬜ | ⬜ | | |
| TC-UX13 | Ubah perintah acme-shop menjadi perintah yang keluar dengan kode 1. Klik Open, lalu View log dan Retry. Ulangi dengan Cancel saat menunggu, dan dengan klik Open dua kali. | Development server Failed dengan penyebab. View log membuka Logs project. Cancel tidak membuka browser. Klik kedua tidak menyalakan project lagi. | ⬜ | ⬜ | | mock: Cancel dan klik ganda |
| TC-UX14 | Buat acme-shop mati tiga kali dalam lima menit setelah sempat menjawab. Ulangi untuk Redis. | Kartu "Automatic restart stopped · 3 attempts failed. Last error: …" tampil di detail project dan detail Redis secara terpisah, dengan View log dan Start again. | ⬜ | ⬜ | | mock: dua target |
| TC-UX15 | Klik Start again dua kali cepat saat penyebab belum diperbaiki, lalu perbaiki dan klik lagi. Ulangi dengan Stop sengaja. | Hanya satu start. Gagal = penyebab diperbarui. Berhasil = kartu hilang dan hitungan restart mulai dari nol. Stop sengaja tidak memunculkan kartu. | ⬜ | ⬜ | | mock: klik ganda |
| TC-UX16 | Buat project Laravel baru. Klik Hide saat npm install, pindah ke Services lalu kembali ke Projects. Klik View details. | Progres "Step 3 of 5 · npm install" tetap tampil. View details membuka langkah dan output yang sama. Selesai = satu project baru dan pemberitahuan. | ⬜ | ⬜ | | mock: satu job satu project |
| TC-UX17 | Ulangi TC-UX16 dengan registry terputus, lalu dengan Cancel saat dialog tersembunyi. | Gagal: pesan perintah dan Open folder. Batal: "Creation cancelled", folder dipertahankan, tidak dimulai ulang, tidak ada project baru. | ⬜ | ⬜ | | mock |
| TC-UX18 | Dengan kondisi TC-UX11, klik acme-shop di popup tray. Klik Show in Kova saat jendela utama tersembunyi. Ulangi saat server tidak menjawab dan saat siap. | Popup menyebut penyebab yang sama. Jendela utama muncul, acme-shop terpilih, dan kartu tahapnya sama dengan Open dari Projects. Saat siap, browser terbuka sekali. | ⬜ | ⬜ | | |
| TC-UX19 | Klik Open di Projects lalu segera klik acme-shop di tray. Klik Cancel di tray. Tutup popup di tengah penantian. | Tidak ada start atau browser ganda. Cancel dari tray menghentikan penantian di jendela utama. Tidak ada pemberitahuan ganda. | ⬜ | ⬜ | | mock: klaim dan Cancel |
| TC-UX20 | Laravel log: file 18 MB, file tepat 5.000 baris, file kosong, file dihapus, file tanpa izin baca, Retry, Older days lalu Today. Coba juga link kova:// ke file di luar project. | "Lines read: Latest 5,000 · 18.0 MB file" beserta alasan. Tepat 5.000 baris = tidak dipotong. Kosong = "No log entries yet". Tidak terbaca = "Unable to read log · Permission denied" dengan Retry. Older days membuka hari lain, Today kembali. Link di luar project ditolak. Protokol macOS: UAT terpisah. | ⬜ | ⬜ | | mock: cargo test laravel_log |
| TC-UX21 | Di tab Database project tanpa koneksi, klik Add connection manually…, pilih MySQL, isi host, user dan password lalu Save and connect. Edit lagi dari tab yang sama. Di Kova Database buat koneksi manual lain dan pilih Project. Ubah Project ke None. | Koneksi muncul di pilihan Connection project dan di kelompok project pada pohon. Password tersimpan di keyring dan tidak terbaca kembali. Edit membuka form manual, bukan pemetaan env. Project None melepas tautannya. | ⬜ | ⬜ | | mock: cargo test db::store, vitest |

## UX · Panel sempit, Routes, grid dan Redis (v3.39.5)

Gunakan jendela Kova selebar 1100 px dan 900 px. Untuk Redis, gunakan server lokal dengan key di db0 dan db2.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-UX22 | Pilih project, lebarkan dan sempitkan panel detail dari 380 sampai 700 px. Buka Overview, Environment, Routes dan Database. | Panel tidak pernah tergulir ke samping. Tombol bawah menjadi ikon di bawah 640 px dan tetap bisa dipakai dengan keyboard. Header Projects tidak terpotong. | ⬜ | ⬜ | | |
| TC-UX23 | Buka tab Routes di project Laravel dengan route bernama panjang dan middleware banyak. Buka satu route lalu tutup. | Setiap route dua baris tanpa teks terpecah per huruf. Tooltip menampilkan teks lengkap. Detail berisi action, name, middleware dan tombol yang sama seperti sebelumnya. | ⬜ | ⬜ | | |
| TC-UX24 | Di Kova Database buka tabel lebar tanpa primary key. Gulir ke samping, pilih baris, tambah baris, tandai hapus. | Nomor baris selalu terbaca di semua jenis baris dan tidak tertembus angka dari kolom lain. | ⬜ | ⬜ | | mock: Playwright statis |
| TC-UX25 | Sambungkan koneksi Redis. Buka db0 dan db2 dari pohon, hapus satu key di db2 pada koneksi production setelah membuka kunci. Ulangi pada Redis yang menolak CONFIG. | Pohon menampilkan db0 sampai db15 dengan jumlah key. Tiap DB terbuka di tab sendiri dan hanya berisi key DB itu. Kunci production berlaku sama. Tanpa CONFIG tetap 16 DB. | ⬜ | ⬜ | | mock: cargo test redis_databases |
| TC-UX26 | Di tabel dengan banyak kolom, buka Columns, ketik `_at`, klik Hide matching, lalu tutup dan buka lagi tab itu. Coba sembunyikan semua kolom. | Kolom yang cocok tersembunyi dan pilihan bertahan setelah tab dibuka lagi. Minimal satu kolom tetap tampil. Edit sel tetap bekerja. | ⬜ | ⬜ | | mock: vitest columnFilter |

## UX · Warna dari token (v3.39.6)

Bandingkan dengan v3.39.5 di jendela yang sama. Untuk tema terang, pilih Settings › General › Theme: Light di Kova Database.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-UX27 | Di Kova Database tema gelap lalu terang, buka tabel: pilih baris genap dan ganjil, tambah baris, tandai hapus, ubah satu sel. Lihat juga tombol hapus, tag status dan banner galat. | Tema gelap tampak sama dengan v3.39.5. Di tema terang semua warna status mengikuti palet terang dan teks tetap terbaca. Baris genap yang dipilih memakai warna terpilih. | ⬜ | ⬜ | | |
| TC-UX28 | Di Kova Editor buka Search dengan Replace, Outline, Explorer (pilih dan seret), Tinker dengan galat, dan chip dev server berjalan. | Warna sorotan, pilihan dan status sama dengan v3.39.5. | ⬜ | ⬜ | | |

## UX · Env health check, tab Database dan Kova Database (v3.39.7)

Gunakan project Laravel dengan `.env.example` yang punya key lebih banyak dari `.env`, satu koneksi PostgreSQL atau MySQL dengan banyak tabel, dan satu Redis.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-UX29 | Overview › Health check › Add to Default environment, lalu klik Show di toast. | Toast menyebut jumlah key. Tab Environment (Default) berisi key itu dengan nilai contoh; nilai yang sudah ada tidak berubah. File `.env` tidak berubah. Health check tidak lagi memperingatkan key itu. | ⬜ | ⬜ | | mock: cargo test doctor, vitest envMerge |
| TC-UX30 | Tab Database project tanpa koneksi, lalu dengan koneksi remote berproteksi. Sempitkan panel ke 380 px. | Tanpa koneksi: keadaan kosong dengan dua tombol, tanpa garis kosong. Dengan koneksi: pilihan koneksi, chip, menu ⋯ dan Open in Kova Database tidak bertumpuk; tabel sumber rapi. Semua aksi menu bekerja. | ⬜ | ⬜ | | mock: Playwright |
| TC-UX31 | Buka ringkasan skema, ketik `order, work` di Filter tables, lalu teks yang tidak cocok, lalu Esc. | Hanya tabel yang cocok, jumlahnya tertulis. Tanpa hasil ada Clear filter. Esc mengosongkan filter. Hanya satu garis di bawah tabel. | ⬜ | ⬜ | | mock: Playwright |
| TC-UX32 | Seret batas sidebar Kova Database ke kanan dan kiri, fokuskan pemisah dengan Tab lalu tekan panah. Tutup dan buka jendela lagi. | Lebar berubah antara 200 dan 560 px, nama tabel panjang terbaca. Lebar bertahan setelah dibuka lagi. | ⬜ | ⬜ | | mock: Playwright |
| TC-UX33 | Buka sel JSON di grid (tema gelap dan terang), nilai Redis berisi JSON, dan dokumen MongoDB. | Key, string, angka, boolean dan null berbeda warna dan terbaca di kedua tema. Teks bukan JSON tampil apa adanya. | ⬜ | ⬜ | | mock: vitest jsonTokens |
| TC-UX34 | Redis: buka db0, pindah ke Command console, jalankan `SCAN 0 COUNT 100`, lalu `KEYS *`. | Keadaan kosong rapi di atas. SCAN menampilkan hasil. KEYS ditolak dengan arahan ke Browse keys. | ⬜ | ⬜ | | |
| TC-UX35 | Saat update tersedia: Update, Hide di tengah unduhan, klik progres di status bar, tunggu sampai siap. | Panel kecil di kanan bawah, tidak menutupi tombol panel detail. Hide tidak menghentikan unduhan; status bar menampilkan persen dan membuka panel lagi. Restart now muncul setelah selesai. | ⬜ | ⬜ | | mock: vitest updateProgress, Playwright |
| TC-UX36 | Aktifkan Start Kova at login, log out lalu login (Kova mulai di tray). Saat update tersedia: Update, lalu Restart now. Ulangi dengan Kova yang dibuka biasa. | Setelah restart jendela Kova terbuka dan mendapat fokus pada kedua cara. Login biasa tanpa update tetap mulai di tray. | ⬜ | ⬜ | | mock: cargo test reopen |

## UX · Perbaikan review kode (v3.39.8)

Skenario ini memeriksa perilaku yang sebelumnya salah. Untuk menahan penulisan config, buat `config.json` hanya-baca sementara (Windows: Properties › Read-only; Linux: `chmod a-w`).

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-UX37 | Buat config hanya-baca, tambah project, lalu kembalikan izin tulis dan tambah project lain. Tutup dan buka Kova. | Project pertama ditolak dengan pesan. Project kedua tetap ada di daftar dan setelah Kova dibuka lagi; daftar di layar sama dengan isi config. | ⬜ | ⬜ | | mock: vitest configWriter, useConfig |
| TC-UX38 | New project, klik Create lalu langsung Cancel. Ulangi dengan Cancel di tengah `composer install`. | Cancel awal: "Nothing was created", tidak ada folder. Cancel di tengah: proses berhenti, folder dipertahankan, status Creation cancelled. | ⬜ | ⬜ | | mock: vitest useScaffoldJob, cargo test cancel_before_run_is_honoured |
| TC-UX39 | Project berjalan: klik Open localhost dua kali cepat, lalu Open dari tray dan jendela utama hampir bersamaan. | Hanya satu tab browser terbuka setiap kali. | ⬜ | ⬜ | | mock: vitest useProjectActions |
| TC-UX40 | New project: ketik nama folder yang sudah ada lalu cepat ubah ke nama baru; ganti template beberapa kali dengan cepat. | Pesan dan folder tujuan selalu sesuai nama terakhir; daftar versi sesuai template terakhir. | ⬜ | ⬜ | | mock: vitest useNewProjectChecks |
| TC-UX41 | New project berjalan, Hide, lalu Cancel dari baris progres di Projects. | Baris berubah ke Creation cancelled; bila cancel gagal, pesan dan Try cancel again tampil dan job tetap berjalan. | ⬜ | ⬜ | | mock: vitest useScaffoldJob |

## KD · Buka tabel langsung (v3.39.9)

Pakai koneksi MySQL atau PostgreSQL dengan beberapa tabel, misalnya `acme_shop`.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-KD-OT1 | Buka Kova Database, klik satu koneksi SQL di sidebar. | Tersambung, pohon terbuka sampai Tables, ringkasan database tampil di satu tab. Tab Welcome hilang, tidak ada tab koneksi. Gagal sambung membuka tab koneksi dengan pesan galat. | ⬜ | ⬜ | | mock: openFlow.test |
| TC-KD-OT2 | Klik tunggal satu tabel, lalu klik tabel lain, lalu dobel klik tabel itu. | Klik pertama membuka tab miring (pratinjau); klik kedua mengganti tab yang sama; dobel klik membuat judul tegak dan tab tetap. Mengedit sel juga membuat tab tetap. | ⬜ | ⬜ | | mock: tabPlacement.test |
| TC-KD-OT3 | Di tab tabel ukuran jendela 1280 px: periksa toolbar, tekan Ctrl F, ketik teks, lalu Esc. | Toolbar satu baris (WHERE, ORDER BY, Refresh, Columns, Search, Row, Delete, Import, Export, Structure). Kotak Search muncul dengan Ctrl F dan hilang setelah Esc. | ⬜ | ⬜ | | |
| TC-KD-OT4 | Ubah data di tabel dari tool lain, lalu klik Refresh di toolbar tabel. | Baris dimuat ulang dan menampilkan data terbaru. | ⬜ | ⬜ | | sebelumnya tidak melakukan apa pun |
| TC-KD-OT5 | Ringkasan database: klik New query dan ER diagram. Lihat status bar saat tab tabel aktif. | Tab query terbuka pada database itu; ER diagram terbuka. Status bar menampilkan `nama_tabel · N rows`. Angka di pohon memakai pemisah ribuan. | ⬜ | ⬜ | | |

## KD · Ringkasan, query, history, struktur (v3.39.10)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-KD-AB1 | Buka ringkasan database MySQL dan PostgreSQL dengan beberapa tabel berisi data. | Kolom rows, size (`64 KB`, `1.2 MB`) dan indexes terisi. Bila server menolak query ukuran, daftar tabel tetap tampil dengan kolom size kosong. | ⬜ | ⬜ | | |
| TC-KD-AB2 | Buka tab query pada jendela 1280 px. | Run, Run selection, Format, Explain, Preview changes, Analyze, koneksi dan database dalam satu baris. Run all ada di menu Query. | ⬜ | ⬜ | | |
| TC-KD-AB3 | Jalankan satu query sukses dan satu gagal, buka panel History. | Waktu pendek (`10:42`); OK hijau, Failed merah; tooltip waktu menampilkan tanggal lengkap. | ⬜ | ⬜ | | mock: historyFormat.test |
| TC-KD-AB4 | Buka Structure sebuah tabel ber-PK dengan index dan foreign key. | Satu baris toolbar; tag PK sebaris dengan nama kolom; tombol Indexes dan Foreign keys menampilkan jumlahnya. | ⬜ | ⬜ | | |

## KD · SQL Server (v3.39.11)

Server uji: `docker run -e ACCEPT_EULA=Y -e MSSQL_SA_PASSWORD=<password> -p 1433:1433 mcr.microsoft.com/mssql/server:2022-latest`, lalu jalankan [mssql-seed.sql](mssql-seed.sql).

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-KD-MS1 | New connection › SQL Server, host 127.0.0.1, port 1433, user sa, database acme_shop, SSL Off. Test connection, lalu Save and connect. | Langkah connect, auth, query hijau; versi `SQL Server 2022`. Pohon terbuka sampai acme_shop › dbo › Tables. SSL diuji di TC-KD-MT1 sampai MT3. | ⬜ | ⬜ | | mock: live_tests |
| TC-KD-MS2 | Buka invoices: sort amount, filter number starts with INV-00, Ctrl F `INV-012`, halaman berikutnya. | 250 rows; filter 99 rows; Search 10 rows; Next menampilkan id 51 dan seterusnya. | ⬜ | ⬜ | | |
| TC-KD-MS3 | Edit status satu baris, tambah satu baris, Save changes; lalu hapus baris baru. | SQL preview memakai `[dbo].[invoices]`; tersimpan dalam satu transaksi; galat menyebut pesan server. | ⬜ | ⬜ | | |
| TC-KD-MS4 | New query: `SELECT TOP 3 * FROM dbo.invoices`, lalu `UPDATE dbo.invoices SET status = 'void' WHERE id = 1` dengan Preview changes. Format. | Hasil tiga baris dengan tanggal terbaca; preview menampilkan 1 baris; Format memakai gaya T-SQL. | ⬜ | ⬜ | | |
| TC-KD-MS5 | Project Laravel dengan `DB_CONNECTION=sqlsrv`: buka tab Database. Di Kova Database klik Structure dan Explain. | Koneksi project terbaca sebagai SQL Server. Structure dan Explain menampilkan pesan belum tersedia, tanpa crash. | ⬜ | ⬜ | | |

## KD · Alur koneksi dan filter cepat (v3.39.12)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-KD-CN1 | Add connection from env, pilih blok, Test connection sampai lulus; lalu ubah host sampai gagal dan tes lagi. | Kartu langkah berbingkai hijau saat lulus dan merah saat gagal. | ⬜ | ⬜ | | |
| TC-KD-CN2 | Di pemilih baris env: klik satu baris, Ctrl+Klik dua baris lain, Ctrl+Klik salah satunya lagi, lalu Choose type. | Panel menampilkan `Lines a, b`; Ctrl+Klik kedua melepas baris; pemetaan hanya memakai baris terpilih. Klik biasa atau Shift+Klik kembali ke mode blok. | ⬜ | ⬜ | | mock: envLink.test, env_link tests |
| TC-KD-CN3 | New connection: ketik di kolom cari header; pilih SQL Server; pindah General ke Tunnel / Proxy. | Kolom cari di header; kartu SQL Server `host:1433`; tinggi dialog tetap. | ⬜ | ⬜ | | |
| TC-KD-CN4 | Klik kanan koneksi dan tabel di sidebar. | Ikon di setiap item, pintasan (Ctrl T, F5, Enter, Ctrl D), Remove/Truncate/Drop merah, New query di menu koneksi. | ⬜ | ⬜ | | |
| TC-KD-CN5 | Ctrl P ketik nama kolom; buka tabel, klik satu sel, klik kanan header kolom lain. | Hasil kolom `tabel.kolom`; menu berjudul "Filter kolom" dengan `= 'nilai'` dari baris aktif. | ⬜ | ⬜ | | |

## KD · Angka, export, Open in grid, struktur (v3.39.13)

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-KD-DQ1 | Buka tabel dengan kolom decimal, bigint nullable, dan id. | Desimal tampil `1,200.00`; NULL di kolom angka rata kanan; id tanpa pemisah. Edit sel desimal menampilkan nilai tanpa koma. | ⬜ | ⬜ | | mock: cells.test |
| TC-KD-DQ2 | Pilih tiga baris dengan Ctrl+Klik, Export › Selected › XLSX, buka file di Excel atau LibreOffice. Ulangi dengan Markdown dan Copy selected to clipboard. | File XLSX berisi header dan tiga baris; Markdown berupa tabel dengan `NULL`; clipboard berisi tiga baris. | ⬜ | ⬜ | | mock: xlsx, export tests |
| TC-KD-DQ3 | Di query editor jalankan `SELECT * FROM invoices WHERE status = 'open' ORDER BY due_at DESC`, klik Open in grid. Lalu jalankan query dengan JOIN. | Tab tabel baru dengan WHERE dan ORDER BY yang sama dan bisa diedit. Untuk JOIN tombol nonaktif dengan penjelasan. | ⬜ | ⬜ | | mock: gridSource.test |
| TC-KD-DQ4 | Gerakkan kursor di query editor; jalankan dua statement. | Status bar `Ln x, Col y` mengikuti kursor dan `2 statements ran`; tab `Result 1 · n rows`; ringkasan dan Export sebaris dengan tab. | ⬜ | ⬜ | | |
| TC-KD-DQ5 | Buka Structure tabel dengan PK, index unik satu kolom, dan foreign key. | Kolom Key berisi PK, UNI, FK; kartu Indexes dan Foreign keys di bawah daftar kolom; klik judul kartu pindah ke bagian edit. | ⬜ | ⬜ | | mock: structureKeys.test |
| TC-UX42 | Project › Environment: pilih environment selain Default, lalu klik ikon tong sampah di samping dropdown. Ubah satu variabel tanpa menyimpan, lalu arahkan kursor ke ikon itu. | Dialog Delete muncul dari atas daftar, tanpa scroll. Saat ada perubahan belum disimpan, ikon nonaktif dengan tooltip "Save or undo your changes first". Default tidak punya ikon hapus. | ⬜ | ⬜ | | |

## W · Khusus Windows

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-W1 | Settings → General → Container engine: Auto, lalu WSL containers, lalu Docker (bila Docker Desktop terpasang). | Auto memilih WSL containers; status Running dengan versi; catatan bahwa image/volume WSL containers terpisah dari Docker Desktop. | ⬜ | ➖ | | |
| TC-W2 | Buka terminal baru, jalankan `kova status` dan `kova help`. | Perintah ditemukan di PATH dan menampilkan status service. | ⬜ | ➖ | | |
| TC-W3 | Jalankan Kova sebagai Administrator. | Peringatan Administrator di onboarding. | ⬜ | ➖ | | |
| TC-W4 | Restore database: pilih file `.sql`, MySQL, Restore. | Service dinyalakan bila perlu, menunggu koneksi, dump dijalankan; hasil tampil di kartu. | ⬜ | ➖ | | Ulangi di L sebagai TC-L7 |
| TC-W5 | Project dengan folder `\\wsl.localhost\<distro>\…` dan command relatif (mis. `go run .`). Start, Stop, ulangi 3 kali; cek `net use`. | Tidak ada peringatan UNC; command berjalan di folder project; setelah Stop tidak ada drive sementara yang tertinggal di `net use`. | ⬜ | ➖ | | v3.16.2 |
| TC-W6 | Command yang mencetak `RPC_S_SERVER_UNAVAILABLE` (mis. `wslc` saat WSL bermasalah). | Log menampilkan petunjuk "WSL did not answer. Run `wsl --shutdown`…"; kartu project menampilkan petunjuk itu. | ⬜ | ➖ | | v3.16.2 |
| TC-W7 | Add project dari `\\wsl.localhost\Ubuntu-24.04\home\…` (project Go), command `go run .`, port 8080. | Switch *Run inside WSL (Ubuntu-24.04)* menyala; Overview menampilkan *Runs in: WSL · Ubuntu-24.04* dan versi Go dari distro; Start → log `(in Ubuntu-24.04:/home/… in WSL)`, status Running, `localhost:8080` terbuka dari browser Windows. | ⬜ | ➖ | | v3.17.0 |
| TC-W8 | Isi `HTTP_ADDR` dan satu variabel lain di tab Environment; Start; cetak variabelnya dari aplikasi (atau command `env \| grep HTTP_ADDR`). | Nilai dari Kova terbaca di dalam distro; `PORT` = port project. | ⬜ | ➖ | | v3.17.0 |
| TC-W9 | Stop project WSL yang sedang jalan, lalu Start lagi; ulangi 3 kali. Cek `ps -ef` di distro. | Tidak ada proses yang tertinggal; port bebas; Start berikutnya langsung berhasil. | ⬜ | ➖ | | v3.17.0 |
| TC-W10 | Project WSL: Terminal here, Open in VS Code. Project lama dengan command `wslc …`: switch mati, Start. | Terminal terbuka di distro pada folder project; VS Code membuka Remote WSL; project `wslc` tetap jalan dengan program Windows. | ⬜ | ➖ | | v3.17.0 |
| TC-W11 | Project WSL dengan variabel di tab Environment: Terminal here, lalu `echo $PORT` dan satu variabel project. Ulangi untuk service: menu ⋯ → Open shell tanpa Windows Terminal. | Jendela tetap terbuka di folder project dan bisa diketik; `PORT` dan variabel project terbaca; jendela shell service juga tetap terbuka. | ⬜ | ➖ | | v3.21.2 |
| TC-W12 | Hapus `…\Kova\cli\bin` dari PATH user (Environment Variables), buka Settings › General › Command line. Klik Add to PATH, buka terminal baru, `kova help`. | Baris kova command menulis *Not on your PATH* dan tombol *Add to PATH*; setelah diklik toast muncul, deskripsi menjadi *On your PATH…*, `kova help` jalan di terminal baru. Hanya ada satu penjelasan perintah kova di Settings, tanpa menyebut servel. | ⬜ | ➖ | | v3.24.0 |

## L · Khusus Linux (Docker Engine, tanpa Docker Desktop)

Catat di *Catatan putaran*: distro, desktop environment, `docker version`, `docker compose version`, `docker context ls`.

| ID | Langkah | Hasil yang diharapkan | W | L | Bukti | Catatan |
|---|---|---|---|---|---|---|
| TC-L1 | `chmod +x Kova_*.AppImage` lalu jalankan. | Kova terbuka. Bila gagal, catat pesan error dan paket yang hilang (mis. `libfuse2`). | ➖ | ⬜ | | |
| TC-L2 | Docker Engine aktif (`systemctl is-active docker`), user di grup `docker`. Buka Services, start MySQL. | Engine Docker berjalan; service start lewat `docker compose`; `docker context ls` menunjukkan `default`, bukan `desktop-linux`. | ➖ | ⬜ | | |
| TC-L3 | `sudo systemctl stop docker`, lalu buka Kova / Check again. | Instruksi `sudo systemctl start docker` dengan Copy; setelah daemon dinyalakan, Check again → siap. | ➖ | ⬜ | | |
| TC-L4 | User **tanpa** grup `docker` (`sudo gpasswd -d $USER docker`, login ulang). Buka Kova. | Pesan jelas berisi instruksi `sudo usermod -aG docker $USER` dan perlu login ulang. Status engine "No access" di Settings. | ➖ | ⬜ | | v3.12.0 |
| TC-L5 | Tanpa plugin Compose v2 (`docker compose version` gagal). Start service. | Pesan jelas bahwa plugin Compose v2 dibutuhkan dan cara memasangnya (`sudo apt install docker-compose-plugin`). Start service memberi pesan yang sama. | ➖ | ⬜ | | v3.12.0 |
| TC-L6 | Settings → General → Command line → kova command → Install, lalu buka terminal baru: `kova status`. | `kova` tersalin ke `~/.local/bin/kova` dan berjalan. Bila `~/.local/bin` belum ada di PATH, Settings menampilkan baris `export PATH=…` untuk profil shell. | ➖ | ⬜ | | |
| TC-L7 | Restore database seperti TC-W4. | Sama dengan TC-W4. | ➖ | ⬜ | | |
| TC-L8 | Jalankan `Kova_<versi>_amd64.AppImage` di distro dengan glibc 2.35 (mis. Ubuntu 22.04) dan di distro terbaru. | Aplikasi terbuka di keduanya, tanpa `GLIBC_x.y not found`. Bila gagal, kirim output `ldd --version`. | ➖ | ⬜ | | v3.15.2 |
| TC-L9 | (a) Dengan tailscaled mendengarkan 3306/6379/5432/5672 di IP Tailscale, Start profil berisi MySQL, Redis, PostgreSQL, RabbitMQ. (b) Dengan MySQL bawaan Linux di 127.0.0.1:3306, Start MySQL. | (a) Keempat service running; `ss -ltnp` menunjukkan docker-proxy di 127.0.0.1. (b) Peringatan port dipakai program lain sebelum start; bila dipaksa, pesan menyebut port dan service-nya, bukan "exit status". Log pull tanpa ratusan baris "Downloading". | ➖ | ⬜ | | v3.15.3 |
| TC-L10 | Lihat status bar setelah Kova terbuka ±1 menit. | Angka Kova ratusan MB, bukan GB; kira-kira sama dengan `ps`/System Monitor untuk proses kova + WebKit. | ➖ | ⬜ | | v3.15.3 |
| TC-L11 | (a) Runtimes → PHP → Install 8.4 dari AppImage, dengan paket build terpasang (dari terminal `mise install php@8.4` berhasil). (b) Ulangi tanpa paket build. (c) Buka Terminal here dari Kova, jalankan `echo $LD_LIBRARY_PATH $APPDIR`. | (a) Berhasil, sama dengan dari terminal. (b) Gagal dengan pesan yang menyertakan daftar paket apt/dnf. (c) Keduanya kosong. | ➖ | ⬜ | | v3.15.3 |
| TC-L12 | Rusak config.json (hapus satu kurung), buka Kova, lalu ubah satu setting. Juga Terminal here tanpa terminal yang dikenal. | Ada `config.json.corrupt-<waktu>` berisi isi lama sebelum config ditimpa. Terminal here gagal dengan pesan, tanpa skrip `kova-term-*` tertinggal; `control.json` berizin 0600. | ➖ | ⬜ | | v3.25.1 |
| TC-L13 | `sudo systemctl stop docker`, buka Services. Ulangi dengan Docker tidak terpasang. | Banner menulis *Start Docker to use services (`sudo systemctl start docker`).*; tanpa Docker *Install Docker Engine and the Compose plugin to use services.* Tidak ada kata Docker Desktop. | ➖ | ⬜ | | v3.26.2 |

## KD · Koneksi project (v3.39.14)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-KD-PC1 | Pilih koneksi kedua di tab Database lalu klik ikon Database di footer dua kali. | Jendela Database fokus ke koneksi kedua tanpa jendela ganda. | ⬜ | ⬜ | | v3.39.14 |
| TC-KD-PC2 | Tautkan koneksi manual dan ENV. Pilih masing-masing, lalu buka Edit connection. | Sumber dan penanda production sesuai. Nama panjang dapat dibaca lewat tooltip. Nilai ENV tidak muncul di daftar. | ⬜ | ⬜ | | v3.39.14 |
| TC-KD-PC3 | Dari Overview project tanpa koneksi, klik ikon Database. | Dialog ENV terbuka untuk project yang dipilih. | ⬜ | ⬜ | | v3.39.14 |

## KD · Advanced, opsi CSV, alat schema, MongoDB (v3.39.15)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-KD-SB1 | Edit koneksi MySQL, buka Advanced. Isi timeout 30 dan `SET time_zone = '+07:00'`, Test connection, Save and connect, lalu jalankan `SELECT @@session.time_zone`. | Tes lulus. Query mengembalikan `+07:00`, juga setelah koneksi putus dan tersambung lagi. | ⬜ | ⬜ | | v3.39.15 |
| TC-KD-SB2 | Di Advanced isi `SET GLOBAL max_connections = 10`, lalu `DELETE FROM users`, lalu timeout 0. | Ketiganya ditolak dengan pesan yang menyebut baris atau batasnya. Koneksi tidak tersimpan. | ⬜ | ⬜ | | v3.39.15 |
| TC-KD-SB3 | Export tabel ke CSV dengan Semicolon, NULL as `\\N`, tanpa Header row. Ulangi dari hasil query dan Copy to clipboard. | File dan clipboard memakai opsi yang sama. Delimiter kosong menonaktifkan Export. | ⬜ | ⬜ | | v3.39.15 |
| TC-KD-SB4 | Buka ER diagram, klik satu tabel, Keys only, Auto layout, zoom dengan Ctrl scroll, Export PNG. | Relasi dan kolom FK tersorot. Posisi tersimpan. PNG berisi tipe kolom, kunci, dan garis yang sama. | ⬜ | ⬜ | | v3.39.15 |
| TC-KD-SB5 | Schema diff dua database dengan kolom, index, dan tabel berbeda. Tukar arah, Compare, Preview SQL, Run. | Objek yang menghapus sesuatu tidak tercentang. Setelah Run, Compare menunjukkan objek itu identical. | ⬜ | ⬜ | | v3.39.15 |
| TC-KD-SB6 | Ulangi SB5 pada MariaDB dengan koneksi bertipe MySQL dan kolom `DEFAULT NULL`. | Kolom tetap `DEFAULT NULL`, bukan teks `'NULL'`. | ⬜ | ⬜ | | v3.39.15 |
| TC-KD-SB7 | Data compare, klik tiap kartu angka, hidupkan Delete rows only in target, Preview SQL. Lalu Transfer data dua tabel dan Stop di tengah. | Kartu menyaring baris. DELETE hanya ada saat saklar hidup. Batch yang selesai tetap ada setelah Stop. | ⬜ | ⬜ | | v3.39.15 |
| TC-KD-SB8 | Import CSV dengan dua baris salah. Coba Stop import, lalu Skip those rows, Download error rows, dan Import. | Sel salah ditandai. Stop menonaktifkan Import. Hanya baris benar yang masuk. | ⬜ | ⬜ | | v3.39.15 |
| TC-KD-SB9 | MongoDB: Filter, Sort, halaman berikutnya, Edit dengan JSON rusak, lalu buka Indexes. | Kaki menampilkan `find` setara, jumlah, dan waktu. Baris rusak ditandai dan Save mati. | ⬜ | ⬜ | | v3.39.15 |
| TC-KD-SB10 | Sambungkan user MySQL tanpa password. Jalankan SELECT dengan salah ketik di baris ketiga, klik Go to line. Buka Settings. | Koneksi berhasil. Editor memilih baris yang salah. Settings memuat enam driver built in. | ⬜ | ⬜ | | v3.39.15 |

## KD · TLS dan Windows auth SQL Server (v3.39.16)

Server uji: lihat bagian SQL Server di atas. MT4 dan MT5 butuh Windows dan SQL Server yang menerima akun Windows.

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-KD-MT1 | SQL Server bawaan (Docker, sertifikat buatan sendiri). Edit koneksi, buka SSL, pilih Require, Test connection. Lalu hidupkan Trust server certificate dan ulangi. | Tes pertama gagal di langkah auth dengan pesan sertifikat yang menyebut Trust server certificate. Tes kedua berhasil. | ⬜ | ⬜ | | v3.39.16 |
| TC-KD-MT2 | Pilih Prefer, Save and connect. Jalankan `SELECT encrypt_option FROM sys.dm_exec_connections WHERE session_id = @@SPID`. Ulangi dengan Off. | Prefer memberi `TRUE`, Off memberi `FALSE`. | ⬜ | ⬜ | | v3.39.16 |
| TC-KD-MT3 | SQL Server dengan sertifikat dari CA yang dipercaya komputer ini. SSL Require, Trust server certificate mati. Ulangi lewat tunnel SSH. | Keduanya tersambung. Sertifikat diperiksa terhadap nama host SQL Server, bukan 127.0.0.1. | ⬜ | ⬜ | | v3.39.16 |
| TC-KD-MT4 | Windows: koneksi baru SQL Server, Sign in with Windows account, User kosong, Save and connect. Jalankan `SELECT SUSER_SNAME()`. | Hasilnya akun Windows yang sedang login. | ⬜ | ⬜ | | v3.39.16 |
| TC-KD-MT5 | Windows: Windows account dengan User `DOMAIN\nama` dan password. Ulangi dengan password salah. | Pertama tersambung sebagai akun itu. Kedua ditolak dengan pesan user name atau password. | ⬜ | ⬜ | | v3.39.16 |
| TC-KD-MT6 | Setelah memasang versi ini: Check for updates, sambungkan Redis dan MongoDB dengan SSL. Di macOS atau Linux buka form SQL Server. | Tidak ada yang berhenti mendadak. Pilihan Windows account mati dengan keterangan. | ⬜ | ⬜ | | v3.39.16 |

## KD · Explain dan edit struktur SQL Server (v3.39.17)

Server uji: lihat bagian SQL Server di atas.

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-KD-ME1 | Tab query SQL Server, `SELECT` dengan JOIN dan WHERE, klik Explain. Hidupkan Analyze dan ulangi. | Pohon rencana dengan tabel, perkiraan baris, dan biaya. Dengan Analyze ada baris aktual dan waktu. | ⬜ | ⬜ | mock: structure_live_tests | v3.39.17 |
| TC-KD-ME2 | Hidupkan Analyze, jalankan Explain untuk `UPDATE`, setujui konfirmasi, lalu buka tabelnya. Matikan Analyze dan ulangi dengan `DELETE`. | Rencana tampil. Tidak ada baris yang berubah atau hilang. | ⬜ | ⬜ | mock: structure_live_tests | v3.39.17 |
| TC-KD-ME3 | Structure pada tabel dengan default: ganti `varchar(10)` ke `nvarchar(20)`, ganti nama kolom, isi Comment. Periksa DDL di bawah, Apply ALTER. | DDL melepas dan memasang lagi constraint default dengan nama yang sama. Setelah Apply, struktur termuat ulang dengan nilai baru. | ⬜ | ⬜ | mock: structure_live_tests | v3.39.17 |
| TC-KD-ME4 | Tambah kolom `nvarchar(255)` NOT NULL dengan default, index unik, dan foreign key. Apply. Lalu hapus semuanya. | Keduanya berhasil. Pilihan On delete tidak memuat RESTRICT. | ⬜ | ⬜ | mock: structure_live_tests | v3.39.17 |
| TC-KD-ME5 | Ubah tipe kolom yang dipakai index, atau tambah foreign key ke tabel yang tidak ada, bersama perubahan lain. | Pesan menyebut statement dan penyebabnya. Tidak ada perubahan yang tersimpan. | ⬜ | ⬜ | mock: structure_live_tests | v3.39.17 |
| TC-KD-ME6 | Buka ER diagram database dengan lebih dari satu schema. Import CSV ke tabel dengan kolom IDENTITY. | Diagram memuat semua schema dan relasinya. Kolom IDENTITY tidak ikut dipetakan dan diisi server. | ⬜ | ⬜ | mock: structure_live_tests | v3.39.17 |
| TC-KD-ME7 | MySQL dan PostgreSQL: Explain dengan Analyze untuk JOIN, klik langkah Sort dan Filter, Copy plan. Bandingkan dengan artboard KD-Q3. | Bagian SQL yang terkait tersorot. Tampilan sama dengan artboard. | ⬜ | ⬜ | | v3.39.17 |
| TC-KD-ME8 | Structure tabel MySQL: ubah tipe, tambah kolom dan index, Copy SQL, Discard. Ulangi lalu Apply. Hapus satu kolom. Bandingkan dengan artboard KD-S1. | DDL mengikuti perubahan. Discard mengembalikan semuanya. Menghapus kolom meminta konfirmasi. | ⬜ | ⬜ | | v3.39.17 |

## KD · Crash Windows dan kesesuaian artboard (v3.39.18)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-KD-AP1 | Windows: klik ikon database di detail project, untuk project dengan koneksi dan tanpa koneksi. Lalu sambungkan MySQL, PostgreSQL, SQL Server, Redis, dan MongoDB, termasuk yang gagal. | Kova tidak tertutup. Koneksi yang gagal menampilkan pesan. | ⬜ | ⬜ | | v3.39.18 |
| TC-KD-AP2 | Redis: Add key untuk tiap tipe, Rename ke nama yang sudah ada, tambah Field, Filter fields, ganti Table, JSON, Raw. | Key baru terbuka. Nama yang sudah ada ditolak dan nilainya tidak berubah. | ⬜ | ⬜ | mock: nosql_tests | v3.39.18 |
| TC-KD-AP3 | Redis: Tools › Flush database di db1, ketik `db1`. | Hanya db1 yang kosong. Koneksi production meminta unlock dulu. | ⬜ | ⬜ | mock: nosql_tests | v3.39.18 |
| TC-KD-AP4 | Tools › Run SQL file dengan file yang gagal di tengah. Lalu Open line in editor dan Run again. | Potongan SQL dan nomor baris benar, sisa statement ditandai skipped, dan ringkasannya cocok. | ⬜ | ⬜ | | v3.39.18 |
| TC-KD-AP5 | Tambah koneksi dari env dengan host lokal, lalu dengan host lain. Ganti tipe. | Keterangan tebakan dan alasan Production sesuai. Host lain dimulai sebagai production. | ⬜ | ⬜ | | v3.39.18 |
| TC-KD-AP6 | Settings: On start Reopen last tabs, buka dua tabel dan satu file SQL, tutup jendela, buka lagi. Ulangi dengan Welcome tab. | Tab yang sama terbuka lagi. Dengan Welcome, jendela mulai dari Welcome. | ⬜ | ⬜ | | v3.39.18 |
| TC-KD-AP7 | MySQL: Structure, tambah kolom, geser ke tengah, Apply. Ulangi dengan Create migration instead. | DDL memuat `AFTER` dan posisi kolomnya benar. Migration memuat `->after()`. | ⬜ | ⬜ | | v3.39.18 |
| TC-KD-AP8 | Buka database kosong milik project Laravel, klik Run php artisan migrate. | Konfirmasi menyebut project. Setelah selesai daftar tabel muncul; bila gagal, pesan menunjuk ke Logs. | ⬜ | ⬜ | | v3.39.18 |
| TC-KD-AP9 | Preview changes untuk `UPDATE` dan `DELETE`, lalu Find data. Bandingkan dengan artboard KD-Q4 dan KD-D6. | Nilai lama dan baru tampil di kolom yang diubah. Tampilan sama dengan artboard. | ⬜ | ⬜ | | v3.39.18 |

## KD · Kesesuaian artboard, bagian 2 (v3.39.19)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-KD-AQ1 | Snippets: buat `sel` dengan nama dan isi `SELECT * FROM ${1:table} WHERE ${2:condition}`. Di tab query ketik `sel`, tekan Tab, isi, Tab lagi. | Kursor melompat ke isian berikutnya. Nama snippet tampil di autocomplete. | ⬜ | ⬜ | | v3.39.19 |
| TC-KD-AQ2 | Jalankan satu query benar dan satu yang salah kolom, lalu buka Query history. Ganti This connection dan All. | Yang gagal bertanda merah dengan pesan server. Open in new tab membuka query-nya. | ⬜ | ⬜ | | v3.39.19 |
| TC-KD-AQ3 | Klik kanan tabel, Pin to top. Tutup dan buka lagi Kova Database. Lalu Unpin. | Tabel tetap di atas dengan ikon pin, dan kembali ke urutannya setelah Unpin. | ⬜ | ⬜ | | v3.39.19 |
| TC-KD-AQ4 | Tambah koneksi dari env dengan memilih baris yang sudah dipakai koneksi lain. | Lokasi file tampil, dan ada catatan bahwa ini membuat koneksi kedua. | ⬜ | ⬜ | | v3.39.19 |
| TC-KD-AQ5 | Buka koleksi MongoDB, lalu Copy dan Edit satu dokumen. | Dokumen tampil dengan ObjectId dan ISODate. Hasil Copy tetap Extended JSON. | ⬜ | ⬜ | | v3.39.19 |
| TC-KD-AQ6 | Tema terang: ketik di editor query sampai autocomplete muncul. | Semua pilihan terbaca, hanya yang berawalan sama yang ditawarkan. | ⬜ | ⬜ | | v3.39.19 |
| TC-KD-AQ7 | Kecilkan jendela ke 820x640 dan buka Welcome, Data compare, dan editor dokumen MongoDB. | Tidak ada tombol atau teks yang bertumpuk. | ⬜ | ⬜ | | v3.39.19 |
| TC-KD-AQ8 | Ctrl F di tabel, pilih Highlight, pindah hasil, lalu Replace. | Hasil disorot kuning, jumlah dan tombol pindah ada di kolom pencarian. | ⬜ | ⬜ | | v3.39.19 |

## KD · Alat schema SQL Server (v3.39.20)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-KD-AR1 | SQL Server: Tools, Schema diff antara dua database. Centang tabel baru, tabel berubah, dan satu view, Preview SQL, lalu jalankan. Compare lagi. | Semua yang dijalankan menjadi sama. Yang perlu dikerjakan sendiri diblokir dengan alasan. | ⬜ | ⬜ | | v3.39.20 |
| TC-KD-AR2 | SQL Server: Transfer data antara dua database di server yang sama, tabel dengan IDENTITY, mode Append, Skip, dan Update. Coba Stop di tabel besar. | Nilai id sama dengan sumbernya, transfer tidak macet, Stop berhenti dan koneksi tetap bisa dipakai. | ⬜ | ⬜ | | v3.39.20 |
| TC-KD-AR3 | Transfer dan Data compare dari MySQL atau PostgreSQL ke SQL Server, dengan kolom tanggal, boolean, dan UUID. | Nilai sama, dan Data compare tidak menandai baris yang isinya sama. | ⬜ | ⬜ | | v3.39.20 |
| TC-KD-AR4 | SQL Server: Database export Structure and data, lalu jalankan file-nya di database kosong lewat Run SQL file dan SSMS. | Tidak ada galat, jumlah baris sama, dan objek yang tidak ikut terexport disebutkan. | ⬜ | ⬜ | | v3.39.20 |
| TC-KD-AR5 | SQL Server: buka tabel dengan kolom `datetime` dan `money`, lalu ubah nilainya. | Detik dan empat angka desimal tampil dan tersimpan. | ⬜ | ⬜ | | v3.39.20 |
| TC-KD-AR6 | SQL Server: di editor query jalankan `CREATE PROCEDURE` yang berisi beberapa statement, `GO`, lalu `EXEC`. | Procedure terbuat utuh dan hasil `EXEC` tampil. | ⬜ | ⬜ | | v3.39.20 |
| TC-KD-AR7 | Buka lebih banyak tab daripada lebar jendela di Kova Database dan Kova Editor. | Scrollbar tipis tanpa tombol panah, sama dengan sidebar. Di Kova Database tab yang baru dibuka langsung terlihat utuh. | ⬜ | ⬜ | | v3.39.21 |

## KP · Kesesuaian Kova (v3.40.0)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-KP1 | Buka Projects, pilih project yang berjalan, gulir isi Overview. | Header satu baris dengan Add project bertulisan. Nama project, tombol, dan tab tetap terlihat. | ⬜ | ⬜ | | v3.40.0 |
| TC-KP2 | Buka tab Queue atau Database, ubah lebar panel, kembali ke Overview, lalu buka lagi. | Tab itu memakai lebar sendiri dan mengingatnya; Overview kembali ke lebar semula. | ⬜ | ⬜ | | v3.40.0 |
| TC-KP3 | Add project saat config.json dibuat read-only, lalu Save & start. | Pesan Could not save project tampil di dialog dan isian tetap ada. | ⬜ | ⬜ | | v3.40.0 |
| TC-KP4 | Environment, Edit as .env, tempel beberapa baris termasuk `PORT=8080`, Save. | Kartu menyebut jumlah yang ditambah dan baris PORT yang dilewati. | ⬜ | ⬜ | | v3.40.0 |
| TC-KP5 | Logs dan Recent output dengan baris error yang panjang. | Baris error berlatar merah, kata utuh, isi sejajar, font JetBrains Mono. | ⬜ | ⬜ | | v3.40.0 |
| TC-KP6 | Kecilkan jendela ke ukuran terkecil, buka Projects dengan panel detail, Services, dan Settings. | Tidak ada tombol atau teks yang terpotong atau bertumpuk. | ⬜ | ⬜ | | v3.40.0 |
| TC-KP7 | Buka Services di jendela lebar, tutup panel Connect, pindah layar, lalu kembali. | Panel terbuka sendiri pada pembukaan pertama dan tetap tertutup setelah ditutup. | ⬜ | ⬜ | | v3.40.1 |
| TC-KP8 | Pakai port project dari program lain, Start, lalu Use <port> and start. | Status "could not start", lalu kartu "Port changed to …" yang bisa ditutup. | ⬜ | ⬜ | | v3.40.1 |
| TC-KP9 | Start project Dockerfile, lalu ulangi dengan Dockerfile yang rusak. | Status building dengan bar dan Build output; setelah gagal, status build failed dan output tetap tampil. | ⬜ | ⬜ | | v3.40.1 |
| TC-KP10 | Runtimes: pasang versi PHP, klik Use in project… di toast, lalu Restart. | Dialog terbuka untuk versi itu, dan project berjalan lagi dengan versi baru. | ⬜ | ⬜ | | v3.40.1 |
| TC-KP11 | Runtimes: klik versi PHP lain, lalu nyalakan extension yang ditolak PHP. | Panel mengikuti versi yang diklik; kartu gagal muncul di atas dan bisa ditutup. | ⬜ | ⬜ | | v3.40.1 |
| TC-KP12 | Buat config.json read-only, ubah satu saklar di Settings, lalu Try again setelah file bisa ditulis. | Kartu menyebut nama setelan, saklar kembali, dan Try again menyimpannya. | ⬜ | ⬜ | | v3.40.1 |
| TC-KP13 | Inspector: buka halaman Laravel yang memuat relasi per baris, lalu buka request-nya. | Satu baris N+1 dengan jumlah, satu saran, dan Open line. Timeline punya sumbu waktu. | ⬜ | ⬜ | | v3.40.2 |
| TC-KP14 | Panggil dump() di sebuah halaman, lalu buka request itu di Requests. | Tab Dumps di dalam request menampilkan dump tersebut. | ⬜ | ⬜ | | v3.40.2 |
| TC-KP15 | Hentikan MySQL di Services, buka tab Database project, klik Start MySQL. | MySQL menyala, lalu tabel langsung tampil. | ⬜ | ⬜ | | v3.40.2 |
| TC-KP16 | Hentikan Mailpit, jalankan job yang mengirim email sampai gagal, buka Queue. | Kartu menyebut Mailpit dan port 1025, dengan Start Mailpit. | ⬜ | ⬜ | | v3.40.2 |
| TC-KP17 | Laravel log: ketik di Filter text, matikan Follow, lalu Clear view. | Daftar tersaring dan diam, lalu kosong. Isi laravel.log tidak berubah. | ⬜ | ⬜ | | v3.40.2 |
| TC-KP18 | Hentikan container Redis dari luar Kova, tunggu Kova menyalakannya lagi. | Panel Redis menyebut jamnya, dan daftar menulis restarted 1×. | ⬜ | ⬜ | | v3.40.2 |

## KE · Kova Editor (v3.40.3, v3.40.4)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-KE-AV1 | Buka file lewat Quick Open, F12, dan Ctrl Tab. | Explorer membuka foldernya dan barisnya terlihat. File di vendor tidak membuka folder vendor. | ⬜ | ⬜ | | v3.40.3 |
| TC-KE-AV2 | Buka workspace yang memuat folder induk dan project di dalamnya, lalu pakai Search dan Quick Open. | Tiap file muncul sekali, dan path dimulai dari nama project. | ⬜ | ⬜ | | v3.40.3 |
| TC-KE-AV3 | Buka dua file bernama sama dari folder berbeda. | Tab menampilkan folder yang membedakannya. | ⬜ | ⬜ | | v3.40.3 |
| TC-KE-AV4 | Ubah file di editor, ubah file yang sama di program lain, lalu Ctrl S. Coba Overwrite, Use disk version, dan Keep editing. | Kedua versi tampil berdampingan. Tidak ada yang tertulis sebelum dipilih. | ⬜ | ⬜ | | v3.40.3 |
| TC-KE-AV5 | Ubah file tanpa menyimpan, lalu hapus dari Explorer. Ulangi dengan foldernya. | Dialog menyebut perubahan yang belum disimpan. Tab tetap terbuka. | ⬜ | ⬜ | | v3.40.3 |
| TC-KE-AV6 | Rename symbol yang dipakai di beberapa file. | Baris lama dan baru terlihat penuh di pratinjau. | ⬜ | ⬜ | | v3.40.3 |
| TC-KE-AV7 | Buka terminal di Windows, jalankan perintah dengan keluaran panjang, ubah lebar jendela. | Huruf JetBrains Mono rapi, kursor tepat di posisinya. | ⬜ | ⬜ | | v3.40.3 |
| TC-KE-AW1 | Buat language server berhenti berulang (mis. matikan prosesnya enam kali), lalu buka file bahasanya. | Kartu merah menyebut kode keluar dan baris log terakhir. Restart menyalakannya lagi dan kartu hilang. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW2 | Ubah dua file tanpa menyimpan, tutup jendela editor, buka lagi. Coba Save all, ulangi dengan Discard all. | Satu kartu untuk kedua file. Discard meminta persetujuan, dan Ctrl Z mengembalikan perubahan. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW3 | Search kata yang juga ada di vendor, lalu klik Search them too dan Skip them. | Hasil dari vendor muncul lalu hilang. Hasil dikelompokkan per folder workspace. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW4 | Ketik di kotak Replace, buang centang satu baris, lalu Replace all. | Pratinjau tampil saat mengetik. Baris tanpa centang tidak berubah. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW5 | Buka tiga file, tutup semuanya, lalu Ctrl P. Tutup dan buka lagi jendela editor. | Ketiganya ada di "recently opened" dan bisa dibuka lagi. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW6 | Buka dua terminal, pindah lewat menu di baris tab, ganti nama dengan F2, lalu Kill dan Close. | Nama baru tampil. Kecilkan jendela: pemilih tetap bisa dipakai. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW7 | Arahkan kursor ke garis bawah merah, lalu klik Quick fix. Ketik nama method untuk membuka completion. | Kotak masalah menampilkan sumber dan Quick fix. Completion menampilkan jenis di kiri dan asal di kanan. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW8 | Isi Search dan Replace, klik Search them too, lalu langsung klik Replace all. | Replace all mati sampai pencarian selesai. Jumlah file di dialog sama dengan yang ditulis. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW9 | Kembalikan dua file dari sesi sebelumnya, simpan satu, lalu ubah lagi file itu. Klik Discard di kartu. | Hanya file yang belum disimpan yang disebut dan dibuang. Edit baru tetap ada. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW10 | Di hasil Search, lipat file. Dengan Replace terisi, buang centang file lalu centang satu barisnya. | Layar langsung berubah. Hanya baris yang dicentang yang diganti. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW11 | Ketik di Search lalu segera tekan Esc. Ulangi dari kotak Replace dan Files to include. | Pencarian tidak berjalan dan hasil lama tetap tampil. Enter mencari lagi. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW12 | Isi Search dan Replace, lepas semua centang, lalu centang satu baris. | Replace all mati saat 0 selected, lalu hidup dan dialog menyebut 1 occurrence. | ⬜ | ⬜ | | v3.40.4 |
| TC-KE-AW13 | Cari kata yang muncul di lebih dari 200 baris satu file. Isi Replace, klik Replace all, batalkan, lalu klik Show more sampai habis dan lepas satu centang di bagian akhir. | Dialog pertama menyebut jumlah yang belum tampil. Setelah dibuka semua, peringatan hilang dan baris tanpa centang tidak diganti. | ⬜ | ⬜ | | v3.40.4 |

## DS · Keamanan data (v3.40.5)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-DS1 | Buka file di folder jaringan atau WSL, Ctrl S, dan terus mengetik saat menyimpan. | Tanda belum tersimpan tetap ada sampai Ctrl S berikutnya. Isi di disk dan editor sama setelahnya. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS2 | Nyalakan Format on save di project dengan Pint. Ctrl S di file PHP lalu langsung mengetik. | Yang diketik tidak hilang. Muncul pemberitahuan, dan Ctrl S berikutnya memformat file. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS3 | Ubah file, Ctrl W, pilih Save. Ulangi dengan Ctrl S lalu langsung Ctrl W. | Tab tertutup setelah tersimpan, tanpa pertanyaan kedua bila tidak ada ketikan baru. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS4 | Sembunyikan satu kolom, buka Export, lalu ekspor CSV, JSON, dan XLSX. Coba juga Copy. | Kolom itu tidak ada di file dan clipboard. Dialog menyebut kolom yang ditinggalkan. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS5 | Di Export pilih All, lalu Custom tanpa centang. | All memberi tahu kolom tersembunyi ikut. Tanpa centang, Export dan Copy mati. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS6 | Jalankan SELECT dengan JOIN yang punya dua kolom id, lalu Export JSON. | Kedua id ada di file, yang kedua bernama id_2. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS7 | Urutkan tabel di atas 5.000 baris menurut kolom status, lalu Export semua. Bandingkan jumlah baris dan id unik dengan SELECT COUNT. | Jumlahnya sama dan tidak ada id berulang. Coba di MySQL, PostgreSQL, dan SQL Server. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS8 | Export ke file yang sedang dibuka di Excel, atau putuskan koneksi saat Export berjalan. | Muncul pesan galat. File lama tetap utuh dan tidak ada file .kova-part tertinggal. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS9 | Buka tab Database di project dengan beberapa koneksi. Pindah koneksi, lipat daftarnya, lalu buka ulang Kova. | Semua koneksi terlihat. Daftar tetap terlipat, dan baris ringkas menyebut koneksi aktif. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS10 | Di tabel tanpa primary key tetapi punya index, sembunyikan kolom lain, pilih baris pertama, lalu Export Selected. Ulangi setelah mengubah baris itu dari aplikasi lain. | Yang terekspor adalah baris yang dipilih. Setelah diubah, Export meminta Refresh dan file lama tetap utuh. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS11 | Ketik di file, ganti namanya dari Explorer, dan langsung mengetik lagi. Ulangi dengan Use disk version di kartu changed on disk. | Ketikan terbaru tetap ada dan tab tetap ditandai belum tersimpan. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS12 | Penuhi disk tempat data aplikasi Kova (atau buat foldernya hanya baca), ubah file, lalu tutup jendela Kova Editor. | Muncul dialog Unsaved changes couldn't be backed up. Keep open dan Esc membiarkan jendela terbuka, dan Save all menyimpan lalu menutup. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS13 | Ubah dua file. Tutup tab pertama, lalu tutup tab kedua selagi yang pertama masih disimpan. | Dialog muncul satu per satu, dan setiap tab ditutup sesuai jawabannya. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS14 | Ubah dua file di satu folder, ganti nama foldernya, lalu langsung tutup jendela Kova Editor. Buka lagi folder project itu. | Kedua file kembali di path baru dengan isi yang belum disimpan. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS15 | Ketik di file, tunggu dua detik, Ctrl Z sampai tanda belum tersimpan hilang, lalu tutup dan buka lagi. | File tampil seperti di disk, tanpa pemberitahuan perubahan yang dikembalikan. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS16 | Linux: buat notes.ts dan Notes.ts, ubah keduanya tanpa menyimpan, tutup jendela Kova Editor, lalu buka lagi. Setelah itu ganti nama notes.ts menjadi Notes.ts. | Kedua file kembali dengan isinya masing-masing. Ganti nama ditolak karena Notes.ts sudah ada. | ⬜ | ⬜ | | v3.40.5 |
| TC-DS17 | Ubah file, tunggu dua detik, lalu buat folder cadangan Kova hanya baca. Ctrl Z sampai bersih dan tutup jendela. | Muncul dialog Old backups couldn't be removed. Try again berhasil setelah izinnya dikembalikan. | ⬜ | ⬜ | | v3.40.5 |

## DI · Integritas data (v3.40.6)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-DI1 | SQLite atau PostgreSQL: buat tabel dengan kolom double, isi Infinity (`9e999` di SQLite), -Infinity, NULL, dan 1.5. Buka tabelnya. | Keempatnya tampil berbeda. Panel sel dan hasil di tab Query juga menampilkan Infinity. | ⬜ | ⬜ | | v3.40.6 |
| TC-DI2 | Di tabel itu, klik dua kali sel Infinity lalu tekan Enter tanpa mengubah. Setelah itu ketik `-inf` dan Save. | Yang pertama tidak menjadi perubahan. Yang kedua tersimpan sebagai -Infinity. | ⬜ | ⬜ | | v3.40.6 |
| TC-DI3 | Filter kolom itu dengan nilai Infinity. Ulangi di MySQL dengan kolom double yang berisi 0. | Baris Infinity ditemukan. Di MySQL muncul pesan bahwa nilai itu tidak didukung. | ⬜ | ⬜ | | v3.40.6 |
| TC-DI4 | Export tabel itu sebagai INSERT dan CSV, lalu jalankan INSERT dan Import CSV ke tabel kosong. | Nilainya kembali sama. Di SQLite `typeof` kolomnya tetap real. | ⬜ | ⬜ | | v3.40.6 |
| TC-DI5 | Kova Editor: cari kata yang muncul beberapa kali di file minified satu baris, dan isi Replace. | Baris menampilkan sisa kecocokan, misalnya +12. Dialog Replace all menyebut jumlah yang tidak terlihat. | ⬜ | ⬜ | | v3.40.6 |
| TC-DI6 | Cari kata yang ada di lebih dari 50 file, isi Replace, klik Replace all, batalkan, lalu klik Expand all. | Dialog pertama menyebut semua kecocokan belum terlihat. Setelah Expand all jumlahnya berkurang. | ⬜ | ⬜ | | v3.40.6 |
| TC-DI7 | Linux: hapus notes.ts dan Notes.ts dari Explorer satu per satu, lalu Undo dua kali. | Kedua file kembali dengan isinya masing-masing. | ⬜ | ⬜ | | v3.40.6 |
| TC-DI8 | PostgreSQL: di tabel dengan kolom double precision, ubah satu baris menjadi 1.5 dan baris lain menjadi 2, lalu Save sekaligus. Refresh. | Nilainya 1.5 dan 2. | ⬜ | ⬜ | | v3.40.6 |
| TC-DI9 | SQLite: di kolom REAL, isi satu baris dengan teks (`'Infinity'`) dan satu dengan `9e999`. Pilih masing-masing sel, lalu pakai menu header Equals. | Hanya baris yang dipilih yang tampil. Kotak WHERE memakai kutip hanya untuk yang teks. | ⬜ | ⬜ | | v3.40.6 |
| TC-DI10 | Project Laravel dengan PostgreSQL: buka Inspector, lalu klik Explain di dua query lambat yang sama dengan nilai binding berbeda, misalnya 1.5 lalu 2. | Rencana kedua menyebut nilai 2, bukan angka yang sangat kecil. | ⬜ | ⬜ | | v3.40.6 |

## EW · Workspace dan Settings Editor (v3.40.7)

| ID | Langkah | Hasil yang diharapkan | Windows | Linux | Catatan | Versi |
|---|---|---|---|---|---|---|
| TC-EW1 | Projects › Open… › Import .code-workspace…, pilih file dengan beberapa folder: project yang sudah ada, project baru, folder biasa, dan folder yang sudah dihapus. | Tabel menyebut Link, New project, Not a project, dan Folder not found. Belum ada yang berubah sebelum Import ditekan. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW2 | Di dialog itu klik Locate… untuk folder yang hilang, lalu Import. | Folder itu ikut diimpor. Grup baru berisi semua project dengan urutan seperti di file, dan folder biasa tampil Editor only. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW3 | Ubah nama grup itu, lalu import file yang sama lagi. | Kaki dialog menyebut grup yang diperbarui. Grup tidak menjadi dua, dan namanya tetap. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW4 | Import file dengan satu folder yang sudah menjadi project, klik Use settings. Buka Overview project itu. | Tidak ada grup baru. Baris Editor menyebut nama file, dengan What was applied dan Stop using. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW5 | Taruh editor.tabSize 8 di file itu, buka project di Kova Editor, tutup, lalu buka lagi dari Recent dan dari tautan di Logs. | Tab size 8 dipakai setiap kali. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW6 | Rusak file .code-workspace (hapus satu nilai), lalu import. | Pesan menyebut baris dan kolom. Open in Kova Editor membuka baris itu, dan Try again berhasil setelah diperbaiki. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW7 | Klik nama grup, buka di Kova Editor, buka satu file PHP dan satu file TypeScript, lalu jalankan dev server. | Panel menyebut jendela terbuka, jumlah language server, dan memori yang masuk akal dibanding Task Manager. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW8 | Kova Editor: tekan Ctrl R, pilih folder lain. Hapus satu folder dari disk lalu ulangi. | Folder terbuka di jendelanya. Yang dihapus tampil Folder not found, dan Enter menghapusnya dari daftar. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW9 | Hapus file dari Explorer dengan Don't ask again. Hapus file lain, lalu hapus file yang punya perubahan belum disimpan. Nyalakan lagi di Settings › Editor. | File kedua dihapus tanpa pertanyaan. File yang belum disimpan tetap ditanya. Setelah dinyalakan, pertanyaannya kembali. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW10 | Tulis folder yang sama dua kali di .code-workspace (`api` dan `./api`), lalu import. | Baris kedua tertulis Same folder as … dan Skipped. Hanya satu project yang dibuat. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW11 | Buat dua .code-workspace dengan folder yang sama tetapi editor.tabSize 2 dan 4, import keduanya, lalu buka grup kedua. Tanpa menutup jendelanya, buka grup pertama. | Tab size 4, lalu berganti menjadi 2 di jendela yang sama. | ⬜ | ⬜ | | v3.40.7 |
| TC-EW12 | Pindahkan satu folder dari grup hasil import, buka grupnya di Kova Editor, lalu lihat panel grup. | Folder lain tetap terbuka, dan panel menulis Open in one window. | ⬜ | ⬜ | | v3.40.7 |
