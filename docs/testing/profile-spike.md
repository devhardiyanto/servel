# Spike N-E: profiler untuk Profile request (xhprof atau SPX)

Tujuan: memilih ekstensi profiler yang bisa Kova pasang per versi PHP dengan
pola PECL yang sudah ada (`src-tauri/src/pecl.rs`), aktif hanya untuk satu
request yang diminta, dan hasilnya bisa dibaca Rust.

## Catatan cara kerja spike

- Sandbox spike tidak bisa membuka `downloads.php.net`, `pecl.php.net`, maupun
  GitHub (proxy menolak, HTTP 403). Daftar build di bawah berasal dari pola
  sumber yang sudah dipakai Kova dan dari dokumentasi proyek masing-masing,
  bukan dari listing yang diambil saat spike. Karena itu Kova tidak menyimpan
  daftar versi atau URL tetap: build dicari saat pemasangan dari indeks
  `https://downloads.php.net/~windows/pecl/releases/xhprof/` (sumber yang sama
  dengan redis, xdebug, imagick), dicocokkan dengan PHP mayor.minor, TS/NTS,
  dan x64/x86. Bila tidak ada build untuk PHP project, Kova mengatakannya dan
  tidak memasang dari sumber lain.
- Uji jaringan sungguhan tersedia sebagai test `#[ignore]` yang sama dengan
  PECL lain: `cargo test pecl -- --ignored` (redis, xdebug, imagick). Untuk
  xhprof perlu dijalankan di mesin Windows dengan akses internet sebelum rilis.

## Perbandingan

| Kriteria | xhprof (PECL `xhprof`) | SPX (`php-spx`) |
| --- | --- | --- |
| Lisensi | Apache 2.0 | GPL-3.0 |
| Build Windows di `downloads.php.net/~windows/pecl/releases/` | Ada folder `xhprof/` dengan build `php_xhprof-<versi>-<php>-<ts\|nts>-<vs>-<x64\|x86>.zip` (pola yang sama dengan redis). Versi PHP terbaru yang punya build ditentukan saat pasang. | Tidak ada. README SPX menyebut GNU/Linux, macOS, FreeBSD; Windows tidak didukung. |
| TS dan NTS | Keduanya dibangun oleh pipeline PECL Windows | Tidak relevan di Windows; ZTS ditandai eksperimental |
| PHP 8.2 sampai 8.5 | 8.2 sampai 8.4 umumnya tersedia; 8.5 bergantung pada pipeline PECL. Bila belum ada, Kova menampilkan "No xhprof build for PHP 8.5 yet" dan menawarkan versi PHP lain. | Linux/macOS saja |
| Aktif per request | Tidak punya pemicu bawaan; profil dimulai dengan `xhprof_enable()` dari kode. Kova memanggilnya dari prepend miliknya hanya bila ada penanda "armed". | Punya pemicu bawaan (cookie/query `SPX_ENABLED`, `SPX_KEY`) |
| Format keluaran | `xhprof_disable()` mengembalikan array `"parent==>child" => {ct, wt, mu, pmu}`. Prepend Kova menulisnya sebagai JSON; Rust membacanya dengan serde. | File trace biner/teks terkompresi milik SPX plus metadata; perlu parser khusus |
| Pemasangan non-Windows | `pecl install xhprof` (atau paket distro) | `pecl install spx` atau kompilasi |

## Keputusan

**xhprof.** Alasan utama: Kova berjalan terutama di Windows, dan hanya
xhprof yang punya DLL di sumber PECL resmi yang sudah dipakai Kova. Lisensi
Apache 2.0 aman untuk diunduhkan Kova. Format keluarannya sederhana dan
dibaca langsung oleh Rust (parser `profile::parse_run`, dengan unit test).

SPX lebih nyaman (pemicu dan UI bawaan), tetapi tanpa build Windows dan
berlisensi GPL; tidak dipakai.

## Desain yang dipilih

- Pemasangan (Windows): `pecl::install("xhprof", ...)` menaruh
  `php_xhprof.dll` di folder extension PHP project. `php.ini` tidak diubah.
  macOS/Linux: Kova tidak mengunduh; pengguna memasang dengan `pecl install
  xhprof`, lalu Kova memuatnya bila file `xhprof.so` ada di folder extension.
- Memuat: saklar "Load xhprof for this project" (config `profiler`). Saat dev
  server dijalankan Kova, ini milik Kova di `PHP_INI_SCAN_DIR` memuat
  `extension=...xhprof` (bila php.ini belum memuatnya) dan
  `auto_prepend_file` ke stub Kova. Stub itu meneruskan ke prepend Dumps (atau
  `auto_prepend_file` milik php.ini project) supaya keduanya tetap jalan.
  Ekstensi yang dimuat tanpa `xhprof_enable()` tidak merekam apa pun; beban
  per request hanya satu `is_file()` pada penanda.
- Satu request: tombol Record next request menulis `armed.json` (filter path,
  lewati aset/Vite, kedaluwarsa 5 menit). Request pertama yang cocok
  mengklaim penanda dengan `rename()` (atomik, jadi hanya satu request),
  merekam, lalu menulis `runs/<id>.json` saat shutdown. Penanda yang lewat
  5 menit dibuang dan UI menampilkan "Recording timed out".
- Penyimpangan dari desain NE1: desain menyebut ekstensi dimuat hanya selama
  merekam. Itu butuh restart dev server tiap rekaman karena ini dibaca saat
  proses PHP mulai. Kova memuatnya sekali per project (saklar), dan merekam
  hanya satu request; teks UI menjelaskan ini.
- Tidak didukung: project di WSL dan mode container (pesan jujur di tab
  Profile), sama dengan Debug.
