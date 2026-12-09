# Spike BB: driver Kova Database

Tujuan: memilih driver Rust untuk Kova Database (MySQL/MariaDB, PostgreSQL,
SQLite penuh di BB; Redis dan MongoDB hanya Test connection + Connect, browse
di BD), plus tunnel SSH dan penyimpanan rahasia. Syarat: TLS lewat rustls +
ring (sama dengan updater dan PECL), tanpa OpenSSL, tanpa aws-lc (butuh
CMake/NASM di Windows).

## Keputusan

| Bagian | Crate | Versi (Cargo.lock) | Fitur |
| --- | --- | --- | --- |
| MySQL/MariaDB, PostgreSQL, SQLite | `sqlx` | 0.8.6 (`libsqlite3-sys` 0.30.1 bundled) | `runtime-tokio`, `tls-rustls-ring-webpki`, `mysql`, `postgres`, `sqlite`; tanpa `macros`, `any`, `json`, `migrate` |
| Redis | `redis` | 1.8.4 | `tokio-rustls-comp`, `tls-rustls-webpki-roots`; tanpa fitur bawaan |
| MongoDB | `mongodb` | 3.10.2 (`bson` 3.1.0) | `compat-3-3-0`, `bson-3`, `rustls-tls`; tanpa `dns-resolver` (berarti `mongodb+srv` belum bisa) |
| Tunnel SSH | `russh` | 0.66.1 | `ring`, `flate2`, `cipher-aes-ctr`, `cipher-aes-gcm`, `kex-ecdh`, `key-ecdsa`, `key-rsa`, `key-encryption`, `hash-sha1`; tanpa `aws-lc-rs` dan ML-KEM |
| Keyring OS | `keyring` | 3.6.3 | `apple-native`, `windows-native`, `async-secret-service` + `tokio` + `crypto-rust` (Secret Service lewat zbus, tanpa libdbus) |
| Impor DBeaver/Navicat | `aes` 0.8, `cbc` 0.1, `quick-xml` 0.39, `base64` 0.22, `hex` 0.4 | | |

Alasan memilih sqlx daripada `mysql_async` + `tokio-postgres` + `rusqlite`:

- Satu API pool + transaksi untuk tiga dialek; kode transaksi, bind parameter,
  dan pembacaan baris ditulis sekali lewat makro kecil.
- rustls + ring tersedia di ketiganya tanpa crate TLS tambahan; `rsa` untuk
  `caching_sha2_password` MySQL 8 tanpa TLS sudah ikut di 0.8.
- Nilai dinamis dibaca tanpa fitur `chrono`/`rust_decimal`: integer, float,
  teks, biner dibaca mentah (`try_get_unchecked`/`as_bytes`); tipe lain
  (tanggal, decimal Postgres, uuid, json, array, enum) di-CAST ke teks di
  SELECT. Kolom asli tetap dipakai untuk WHERE/ORDER BY (alias tabel `t.`),
  jadi urutan tanggal tetap benar.
- Kekurangan: sqlx 0.9 sudah keluar (rust 1.94, `mysql-rsa` jadi opsional);
  0.8 dipilih karena API-nya stabil. Naik versi bisa dilakukan terpisah.

Catatan penting dari spike:

- `mongodb` dengan `compat-3-0-0` (bson 2) menyalakan fitur `serde_json/preserve_order`
  untuk seluruh app, dan dua test editor yang bergantung pada urutan key
  serde_json gagal. Dengan `bson-3` fitur itu tidak ikut; dipakai `bson-3`.
- `keyring` 3 di Linux membawa `zbus` 4 di samping `zbus` 5 yang sudah ada
  (dari notifikasi). Duplikat ini hanya di Linux. `keyring` 4 memakai store
  terpisah (`keyring-core`) dan API baru; belum dipakai.
- Pemanggilan keyring blocking (zbus blocking); selalu lewat `spawn_blocking`.
- russh tanpa `aws-lc-rs` cukup untuk ed25519, RSA (sha2), ECDSA, kunci
  terenkripsi passphrase, agent (SSH_AUTH_SOCK, named pipe OpenSSH, Pageant).
  Kunci host diperiksa terhadap `~/.ssh/known_hosts`: kunci yang berubah
  ditolak, host baru diterima (belum ada dialog konfirmasi).

## Ukuran

`cargo build --release` app penuh tidak dijalankan: disk sandbox tersisa
sekitar 9.5 GB setelah build debug + test (batas aman 8 GB), sedangkan build
release Tauri penuh plus probe biner per driver butuh beberapa GB lagi.
Probe biner per fitur sudah disiapkan (crate kecil dengan fitur `sqlx`,
`redis`, `mongo`, `ssh`, `keyring`) tapi belum dibangun.

Perkiraan (bukan pengukuran) tambahan ukuran biner release ter-strip, dari
jumlah crate baru dan ukuran umum crate tersebut di proyek lain:

| Bagian | Crate baru (kira-kira) | Tambahan biner (perkiraan) |
| --- | --- | --- |
| sqlx 3 dialek + SQLite bundled | ~60 | 3 sampai 4 MB (SQLite C sendiri ~1 MB) |
| mongodb + bson 3 | ~40 | 2.5 sampai 4 MB |
| russh + kripto RustCrypto | ~50 | 1.5 sampai 2.5 MB |
| redis | ~15 | 0.5 sampai 1 MB |
| keyring + zbus 4 (Linux) | ~30 | 0.3 sampai 1 MB |
| **Total** | | **sekitar 8 sampai 12 MB** |

Cargo.lock bertambah ~2.500 baris. Bila ukuran jadi masalah, kandidat
pertama untuk feature gate adalah `mongodb` (BB hanya ping + buildInfo;
bisa diganti handshake OP_MSG + SCRAM sendiri). Feature gate belum dipasang
karena semua bagian dibutuhkan di BB.

## Yang diuji di spike

- SQLite sungguhan (file sementara): pohon, cari, DDL, baris dengan filter,
  sort, potong teks, biner, transaksi sukses dan rollback, export CSV/JSON/INSERT.
- MySQL, PostgreSQL, Redis, MongoDB, SSH: tidak ada server di sandbox; hanya
  diuji sampai langkah `connect` (port tertutup → `network`). Perlu dicoba di
  mesin dev sebelum rilis.
