# AV · Mail per project · rancangan dan batas

Mailpit tetap satu service. Kova memisahkan inbox per project tanpa mengubah file project.

## Cara kerja

1. Service Mailpit bawaan Kova kini dijalankan dengan env `MP_SMTP_AUTH_ACCEPT_ANY=1`, `MP_SMTP_AUTH_ALLOW_INSECURE=1`, dan `MP_TAGS_USERNAME=1`: Mailpit menerima username/password SMTP apa pun tanpa TLS dan memberi tag dari username itu. Container Mailpit lama perlu dijalankan ulang sekali (Docker compose dan WSLC membuat ulang container karena definisinya berubah). Container WSLC yang tidak tercatat dibuat Kova tidak ikut dibuat ulang, dan restart tidak menambah env; sejak v3.39.20 tab Mail menawarkan **Recreate Mailpit** untuk itu.
2. Saat dev server atau proses pendamping di-start (mode command, bukan WSL, bukan container) dan Mailpit sedang jalan, Kova mengisi env: `MAIL_MAILER=smtp`, `MAIL_HOST=127.0.0.1`, `MAIL_PORT=<port SMTP Mailpit>`, `MAIL_USERNAME=<penanda project>`, `MAIL_PASSWORD=kova`, `MAIL_ENCRYPTION=null`. Penanda project = slug nama + 8 karakter id (sama dengan nama container project), mis. `shop-api-1a2b3c4d`.
3. Sebelum mengisi username, Kova mengirim `EHLO` ke Mailpit dan memeriksa ada `AUTH`. Tanpa `AUTH` (Mailpit lama yang belum di-restart), username diisi `null`: mail tetap sampai ke Mailpit, hanya belum bertanda, dan tab Mail menampilkan semua mail dengan peringatan. Alasannya: Symfony Mailer gagal ("Failed to find an authenticator") bila username diisi tetapi server tidak menawarkan AUTH.
4. Urutan env: mise, lalu `MAIL_*` dari Kova, lalu Environment project. Nilai di tab Environment selalu menang; `.env` project kalah dari env proses (perilaku Dotenv yang immutable di Laravel).
5. Tab **Mail** memanggil API Mailpit lewat Rust (`src-tauri/src/mail.rs`), karena CSP aplikasi tidak mengizinkan localhost: `GET /api/v1/search?query=tag:"<penanda>"`, `GET /api/v1/message/<id>`, `DELETE /api/v1/search?query=…` (Clear, hanya pesan project ini).
6. Isi HTML tampil di `<iframe sandbox="" srcdoc>`: tanpa script, form, popup, atau navigasi; CSP di dalam dokumen (`default-src 'none'; img-src data:`) memblokir gambar dan font dari internet. Lampiran didaftar (nama, jenis, ukuran); unduhan lewat Mailpit.

## Batas yang diketahui

- `MP_TAGS_USERNAME` (opsi `--tags-username` Mailpit) belum diverifikasi dengan image Mailpit terbaru. Bila Mailpit tidak memberi tag, daftar project kosong walaupun mail sampai; tombol **Show all mail** menampilkan semua.
- Hanya aplikasi yang membaca `MAIL_*` (Laravel dan yang memakai nama yang sama). Aplikasi Node/Go dengan nama variabel sendiri perlu mengisi variabelnya di tab Environment; tanpa username SMTP mail tidak bertanda.
- Project yang sengaja memakai `MAIL_MAILER=log` atau SMTP lain: env Kova menimpa `.env`. Matikan **Send this project's mail to Mailpit** di tab Mail, atau isi `MAIL_*` di tab Environment.
- `MAIL_URL` di `.env` (Laravel 11) tetap dipakai Laravel dan mengalahkan `MAIL_HOST`; Kova tidak mengisinya.
- Project di WSL dan mode container belum didukung (env tidak disuntikkan).
- Mail yang dikirim sebelum fitur ini aktif tidak bertanda.

## Belum diuji

- Mailpit asli dan project Laravel asli (tidak bisa memasang paket dari Packagist di lingkungan pengembangan). Yang diuji: unit test Rust (penanda, env, parsing jawaban HTTP termasuk chunked, deteksi AUTH dengan server SMTP palsu).
- Windows.
