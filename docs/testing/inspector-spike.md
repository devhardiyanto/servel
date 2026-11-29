# Spike AS · Inspector Laravel tanpa service provider di project

Pertanyaan: bagaimana file prepend milik Kova mendaftarkan listener event Laravel (`QueryExecuted`, `JobProcessed`/`JobFailed`, `MessageSent`, `MessageLogged`, exception yang dilaporkan) **tanpa** menambah service provider atau file apa pun ke project?

## Pilihan yang ditimbang

| Cara | Hasil | Alasan |
|---|---|---|
| Autoloader milik prepend yang menunggu `Illuminate\Foundation\Application` dibuat, lalu `$app->booted(...)` | Ditolak | Composer mendaftarkan autoloader-nya dengan `prepend = true`, jadi autoloader Kova hanya dipanggil untuk kelas yang **tidak** ditemukan Composer. Tidak ada jaminan ada kelas yang gagal dimuat setelah `Application` dibuat. |
| Membaca `Container::$instance` dari `register_tick_function` atau shutdown | Ditolak | Tick butuh `declare(ticks)` di file project; shutdown terlambat (query sudah lewat). |
| Stream wrapper `file://` yang membungkus `vendor/autoload.php` | Ditolak | Semua operasi file app lewat PHP userland: lambat dan rapuh. |
| `APP_EVENTS_CACHE` ke file milik Kova | Ditolak | Laravel menganggap event sudah di-cache dan mematikan event discovery project. |
| **`APP_PACKAGES_CACHE` ke manifest paket milik Kova** | **Dipakai** | Lihat di bawah. |

## Rancangan yang dipakai

1. Laravel membaca daftar provider paket dari `bootstrap/cache/packages.php` (hasil `package:discover`). Lokasinya bisa diganti dengan env `APP_PACKAGES_CACHE` (sejak Laravel 5.5), dan file itu di-`require` sebagai PHP.
2. Saat start, Kova menulis `<data>/dumps/laravel/<hash>/packages.php` untuk project itu: file PHP yang membaca manifest asli project lalu menambahkan paket `kova/inspector` dengan provider `Kova\Inspector\InspectorServiceProvider`. Manifest asli dibaca ulang tiap request, jadi `composer update` tetap terlihat.
3. `prepend.php` mengisi `$_SERVER`/`$_ENV` `APP_PACKAGES_CACHE` dan `APP_SERVICES_CACHE` (manifest provider ikut dipindah ke folder Kova, supaya `bootstrap/cache/services.php` project tidak ditulis ulang bergantian dengan dan tanpa Kova), lalu mendaftarkan autoloader kecil untuk namespace `Kova\Inspector\` yang memuat `inspector.php`. Composer tidak mengenal namespace itu, jadi autoloader Kova pasti terpanggil.
4. Provider Inspector, di `boot()`, mendaftarkan listener ke `$app['events']`, `reportable()` di exception handler, `terminating()` dan `register_shutdown_function` (untuk `dd()`/`exit`). Per request (atau per job di queue worker) satu batch JSON dikirim ke penerima Dumps yang sama lewat `Connection` VarDumper dengan konteks `kova`. `receiver.php` meneruskannya ke Kova sebagai baris `{"type":"inspect", …}`.

Pengaman:

- Inspector hanya menyala bila `bootstrap/cache/packages.php` project sudah ada. Tanpa itu salinan Kova akan menghapus semua provider paket project.
- Bila project sudah memakai `APP_PACKAGES_CACHE` / `APP_SERVICES_CACHE` sendiri (env proses), Inspector tidak menyala.
- Batas 400 event per batch; teks dipotong 4000 karakter; binding 50 per query.
- Semua kode Inspector dibungkus `try/catch`; kegagalan tidak sampai ke app.

## Trade-off

- Bergantung pada nama env dan bentuk manifest paket Laravel (stabil sejak 5.5, tetapi internal).
- Windows: Laravel hanya menganggap absolut path yang diawali `/` atau `\`. Path `C:\…` digabung ke folder project, jadi Kova memakai path **relatif** dari folder project ke folder data Kova. Project di drive lain dari folder data Kova (mis. `D:\dev`): Inspector mati dengan baris log `[dumps] Inspector is off…`.
- `php artisan optimize:clear` / `clear-compiled` yang dijalankan **di dalam proses Kova** menghapus salinan Kova; Laravel lalu membangun manifest biasa di lokasi itu dan Inspector mati sampai project di-start ulang (Kova menulis salinannya lagi).
- Request pertama setelah start menyusun ulang manifest provider di folder Kova (sekali).
- `.env` project yang mengisi `APP_PACKAGES_CACHE` kalah dari nilai Kova (prepend berjalan sebelum `.env` dibaca). Jarang dipakai.
- N+1 ditandai dari SQL yang sama (dengan `?`) yang berjalan 3 kali atau lebih dalam satu request; itu petunjuk, bukan kepastian.

## Yang sudah diuji

- `php -l` semua file PHP Kova; `prepend.php` dengan env Kova (Inspector hanya menyala bila manifest ada); salinan manifest dijalankan PHP sungguhan (paket project tetap ada, provider Kova ditambahkan); `inspector.php` dengan stub Laravel (query, log, exception, status, satu batch walau `terminating` dan shutdown sama-sama flush). Semua di unit test Rust (`src-tauri/src/dumps/mod.rs`), dengan PHP 8.3 di Linux.

## Belum diuji

- Project Laravel asli (tidak bisa memasang paket dari Packagist di lingkungan pengembangan), Laravel 8 sampai 12, Windows, queue worker sungguhan.

## Checklist uji (Windows dan Linux)

| No | Langkah | Yang diharapkan | Hasil |
|---|---|---|---|
| I1 | Dumps nyala, start project Laravel yang sudah `composer install`, buka satu halaman. | Tab Dumps › **Requests** menampilkan `GET /…` dengan status, durasi, dan jumlah query. | ⬜ |
| I2 | Halaman yang memuat relasi di loop (`@foreach ($posts as $p) {{ $p->user->name }}`). | Query `select * from users where id = ?` bertanda "possible N+1" dengan jumlah ulangan. | ⬜ |
| I3 | Kirim mail, tulis `Log::warning`, lempar exception. | Linimasa memuat Mail (subjek, penerima), Log, dan Exception (kelas, pesan, file:baris); baris request bergaris merah. | ⬜ |
| I4 | `php artisan queue:work` sebagai proses pendamping, dispatch job yang sukses dan yang gagal. | Satu baris per job dengan nama job, queue, durasi; job gagal menampilkan error. | ⬜ |
| I5 | `dd()` di controller. | Dump tampil di Dumps; request tetap tercatat di Requests (flush saat shutdown). | ⬜ |
| I6 | Hapus `bootstrap/cache/packages.php`, restart project. | App tetap jalan normal (provider paket tidak hilang); Requests kosong. | ⬜ |
| I7 | Bandingkan `bootstrap/cache/services.php` project sebelum dan sesudah memakai Kova. | Tidak berubah oleh Kova. | ⬜ |
| I8 | Windows: project di drive lain dari `%APPDATA%`. | Log `[dumps] Inspector is off…`; Dumps tetap bekerja. | ⬜ |
