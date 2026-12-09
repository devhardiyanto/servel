# Backlog: sisa dari milestone yang sudah rilis

Item kecil yang tertinggal. Boleh dikerjakan dalam PR mana pun yang menyentuh area yang sama, atau dikumpulkan jadi rilis patch (`X.Y.1`). Centang di sini dan di ROADMAP.md bila selesai.

## Kova Database (BB, v3.36)

- [ ] Bagian **Advanced** di form koneksi (connect timeout, charset, init SQL); butuh field baru di kontrak `types.rs` ⇄ `api.ts`.
- [ ] Konfirmasi host SSH baru (tampilkan fingerprint, simpan ke `known_hosts` setelah disetujui) di `src-tauri/src/db/tunnel.rs`; sekarang host baru diterima diam-diam.
- [ ] `mongodb+srv` (resolver DNS SRV) dan password Navicat 11 (Blowfish).
- [ ] Ukur ukuran binary release dengan dan tanpa driver; perbarui `docs/testing/kova-database-spike.md`.
- [ ] Sembunyikan koneksi project dari sidebar; export "selected rows"; grid virtual untuk halaman besar; gaya merah untuk item berbahaya di `ContextMenu.vue`.

## Jendela utama

- [ ] **N-A6 keadaan** (`N-A6.html`): kartu "wasn't opened" dengan langkah per service dan tombol Use <port bebas>, kartu "gave up" setelah batas restart (error terakhir, Start manual), langkah New project yang bisa disembunyikan (Hide).
- [ ] **N-A5**: info git di Overview (branch, jumlah commit sejak pull terakhir).
- [ ] **N-C4** (`N-C4.html`): keadaan protokol `kova://` belum terdaftar, jumlah baris log yang dibaca.
- [ ] **`kova://` di macOS**: daftar URL scheme di bundle macOS dan teruskan ke instance yang berjalan (`src-tauri/src/deeplink.rs`).
- [ ] **Perintah `kova db`** di CLI (`assets/cli/`) untuk membuka Kova Database (dan `kova db <project>`), memakai kanal kontrol yang sama dengan `kova` lainnya (`src-tauri/src/control.rs`).
- [ ] **BA**: job pending per driver antrean (database, redis), kolom Last run dan saklar "Run scheduler every minute" di tab Queue.
- [ ] **AZ**: waktu render per view Blade di tab Views Inspector (`src-tauri/src/dumps/inspector.php`).
- [ ] **W6**: background task (queue worker, scheduler) sebagai proses project Kova; "Use settings" sebagai tautan permanen.

## Pengujian di perangkat (pemilik, bukan agent)

Test case manual yang belum dijalankan di Windows/Linux/macOS sungguhan ada di `docs/testing/test-cases.md` (semua ⬜). Agent tidak bisa menjalankannya; jangan menandainya ✅.
