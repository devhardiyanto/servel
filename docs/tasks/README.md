# Tugas untuk agent coding

Aturan kerja (perintah uji, alur PR, versi, larangan): [AGENTS.md](../../AGENTS.md). Baca itu dulu.

## Serah terima setelah v3.39.7

v3.39.4 sampai v3.39.9 sudah masuk main (#117 sampai #122). v3.39.10 melanjutkan kesesuaian artboard Kova Database. v3.39.11 menambah driver SQL Server. Sebelum mulai, baca juga [CLAUDE.md](../../CLAUDE.md), [docs/coding-architecture.md](../coding-architecture.md) dan [docs/development-pattern.md](../development-pattern.md). Gunakan satu penugasan per PR. Setelah pemilik menggabungkan PR sebelumnya, ambil main terbaru dan gunakan baris berikutnya.

Berikutnya, menunggu persetujuan pemilik: kesesuaian Kova Database dengan artboard KD-C sampai KD-X (dimulai dari alur membuka tabel langsung), lalu driver MSSQL. Keduanya belum punya file tugas.

| Target | Branch | Penugasan siap salin |
|---|---|---|
| v3.41.0 | `codex/be-source-control` | Kerjakan docs/tasks/v3.41-BE-source-control.md sesuai AGENTS.md. Ikuti WS-K3 dan SB-K3, uji operasi Git di repo sementara dan buka PR ke main tanpa merge atau release. |
| v3.42.0 | `codex/bf-extensions` | Kerjakan docs/tasks/v3.42-BF-extensions.md sesuai AGENTS.md. Ikuti WS-K4 dan SB-K4, uji siklus instalasi dan batas dukungan ekstensi, lalu buka PR ke main tanpa merge atau release. |
| v3.43.0 | `codex/bg-templates` | Kerjakan docs/tasks/v3.43-BG-templates-phone-sleep.md sesuai AGENTS.md. Ikuti N-G1 sampai N-G5, uji template, akses ponsel dan sleep idle, lalu buka PR ke main tanpa merge atau release. |

Setiap versi mengikuti checklist masing-masing, batas 400 baris, pengujian dan dokumentasi di AGENTS.md. Cantumkan hasil aktual dan UAT yang masih diperlukan.

## Urutan

| Versi | Milestone | File | Status | Bergantung pada |
|---|---|---|---|---|
| v3.36.0 | BB · Kova Database 1: koneksi dan data | (sudah dikerjakan, lihat ROADMAP) | selesai | - |
| v3.37.x | BC · Kova Database 2: query | [v3.37-BC-kova-database-query.md](v3.37-BC-kova-database-query.md) | selesai | - |
| v3.38.x | BD · Kova Database 3: schema, Redis, MongoDB, tab project | [v3.38-BD-kova-database-schema.md](v3.38-BD-kova-database-schema.md) | selesai | - |
| v3.39.0 | BH · Kova Database 4: koneksi dari env project, cari data | [v3.39-BH-kova-database-connections-search.md](v3.39-BH-kova-database-connections-search.md) | selesai | v3.38.1 |
| v3.39.2 | Pengaturan koneksi | [catatan rilis](../releases/v3.39.2.md) | [PR #114](https://github.com/devhardiyanto/servel/pull/114) | v3.39.1 |
| P0 | Refaktor seluruh kode, maksimal 400 baris per file | [refactor-400.md](refactor-400.md) | v3.39.3 | v3.39.2 |
| v3.39.3 | Kova utama · status dan hasil operasi | [UX-01 sampai UX-07](refactor-400.md#setelah-refaktor) | [catatan rilis](../releases/v3.39.3.md) | P0 |
| v3.39.4 | Kova utama · pemulihan dan konsistensi | [UX-08 sampai UX-12](v3.39.4-recovery.md) | selesai | v3.39.3 |
| v3.39.5 | Patch: panel sempit, Routes, grid, Redis, Columns | [catatan rilis](../releases/v3.39.5.md) | selesai | v3.39.4 |
| v3.39.6 | Patch: warna dari token, komentar ringkas | [catatan rilis](../releases/v3.39.6.md) | selesai | v3.39.5 |
| v3.39.7 | Patch: env health check, tab Database, Kova Database, progres update | [catatan rilis](../releases/v3.39.7.md) | selesai | v3.39.6 |
| v3.39.8 | Patch: temuan review CR-01 sampai CR-08 | [catatan rilis](../releases/v3.39.8.md) | selesai | v3.39.7 |
| v3.39.9 | Patch: Kova Database, buka tabel langsung | [v3.39.9-kova-database-open-table.md](v3.39.9-kova-database-open-table.md) | selesai | v3.39.8 |
| v3.39.10 | Patch: Kova Database, ringkasan, query, history, struktur | [v3.39.10-kova-database-artboard.md](v3.39.10-kova-database-artboard.md) | selesai | v3.39.9 |
| v3.39.11 | Kova Database: driver SQL Server | [v3.39.11-kova-database-mssql.md](v3.39.11-kova-database-mssql.md) | selesai | v3.39.10 |
| v3.39.12 | Kova Database: alur koneksi, cari objek, filter cepat | [v3.39.12-kova-database-connections.md](v3.39.12-kova-database-connections.md) | selesai | v3.39.11 |
| v3.39.13 | Kova Database: angka, export, Open in grid, struktur | [v3.39.13-kova-database-data-query.md](v3.39.13-kova-database-data-query.md) | selesai | v3.39.12 |
| v3.39.14 | Koneksi project | [Audit PC](v3.39.14-project-connections.md) | selesai | v3.39.13 |
| v3.39.15 | Kova Database: Advanced, CSV, alat schema, MongoDB, Settings | [Audit SB](v3.39.15-kova-database-tools.md) | selesai | v3.39.14 |
| v3.39.16 | Kova Database: TLS dan Windows auth SQL Server | [Rincian MT](v3.39.16-kova-database-mssql-tls.md) | selesai | v3.39.15 |
| v3.39.17 | Kova Database: Explain dan edit struktur SQL Server | [Rincian ME](v3.39.17-kova-database-mssql-structure.md) | selesai | v3.39.16 |
| v3.39.18 | Kova Database: crash Windows dan kesesuaian artboard | [Rincian AP](v3.39.18-kova-database-parity.md) | selesai | v3.39.17 |
| v3.39.19 | Kova Database: 25 artboard sisanya | [Rincian AQ](v3.39.19-kova-database-parity-2.md) | selesai | v3.39.18 |
| v3.39.20 | Mailpit dan alat schema SQL Server | [Rincian AR](v3.39.20-mailpit-mssql-tools.md) | selesai | v3.39.19 |
| v3.39.21 | Scrollbar bar tab | [catatan rilis](../releases/v3.39.21.md) | selesai | v3.39.20 |
| v3.40.0 | Kesesuaian Kova: bug dan bagian yang berulang | [Rincian AS](v3.40.0-kova-parity.md) | selesai | v3.39.21 |
| v3.40.1 | Kesesuaian Kova: Services, Runtimes, Logs, Settings, alur project | [Rincian AT](v3.40.1-kova-screens.md) | selesai | v3.40.0 |
| v3.40.2 | Kesesuaian Kova: Inspector, Laravel log, Queue, Profile, tab Database | [Rincian AU](v3.40.2-kova-tools.md) | selesai | v3.40.1 |
| v3.40.3 | Kova Editor: perbaikan bug hasil audit | [Rincian AV](v3.40.3-kova-editor-fixes.md) | selesai | v3.40.2 |
| v3.40.4 | Kova Editor: gaya bersama jendela editor | [Rincian AW](v3.40.4-kova-editor-shell.md) | selesai | v3.40.3 |
| v3.40.5 | Keamanan data: simpan, Export, daftar koneksi, CI | [Rincian DS](v3.40.5-data-safety.md) | selesai | v3.40.4 |
| v3.40.6 | Integritas data dan keandalan editor | [Rincian DI](v3.40.6-data-integrity.md) | Menunggu review | v3.40.5 |
| v3.40.7 | Kova Editor: Open Recent, Settings Editor, layar workspace | [checklist](kova-editor-artboard-checklist.md) | menunggu | v3.40.6 |
| v3.40.8 | Uji integrasi database sungguhan, Export dengan cursor atau snapshot | [Rincian DS](v3.40.5-data-safety.md) | menunggu | v3.40.7 |
| - | Ringkasan status ketiga checklist | [artboard-status.md](artboard-status.md) | acuan | - |
| - | Checklist artboard Kova (jendela utama) | [kova-artboard-checklist.md](kova-artboard-checklist.md) | acuan | - |
| - | Checklist artboard Kova Editor | [kova-editor-artboard-checklist.md](kova-editor-artboard-checklist.md) | acuan | - |
| - | Checklist artboard Kova Database | [kova-database-artboard-checklist.md](kova-database-artboard-checklist.md) | acuan | - |
| - | Kondisi dan peta pengetahuan Kova (jendela utama) | [../kova.md](../kova.md) | acuan | - |
| - | Kondisi dan peta pengetahuan Kova Editor | [../kova-editor.md](../kova-editor.md) | acuan | - |
| - | Kondisi dan peta pengetahuan Kova Database | [../kova-database.md](../kova-database.md) | acuan | - |
| v3.41.0 | BE · Kova Editor: Source Control | [v3.41-BE-source-control.md](v3.41-BE-source-control.md) | menunggu | v3.39.13 |
| v3.42.0 | BF · Kova Editor: extensions | [v3.42-BF-extensions.md](v3.42-BF-extensions.md) | menunggu | BE |
| v3.43.0 | BG · Template, Open on phone, Sleep idle | [v3.43-BG-templates-phone-sleep.md](v3.43-BG-templates-phone-sleep.md) | menunggu | BF |
| patch | Sisa kecil | [backlog.md](backlog.md) | kapan saja | - |

Nomor versi mengikuti urutan merge. Bila milestone paralel selesai lebih dulu, ia mengambil nomor versi berikutnya yang belum dipakai, dan nama file/ROADMAP disesuaikan di PR yang sama.

## Cara mengerjakan satu file tugas

1. Branch baru dari `main` sesuai nama di file tugas.
2. Baca desain yang dirujuk di `docs/design/artboards/` dan kode yang disebut.
3. Kerjakan checkbox berurutan; commit kecil per item. Centang di file tugas dan di ROADMAP.md.
4. Jalankan semua perintah uji di AGENTS.md.
5. Bump versi (`scripts/bump-version.sh X.Y.Z`), tulis `docs/releases/vX.Y.Z.md`, tambah test case manual.
6. Buka PR ke `main`. Jangan merge sendiri.

## Review

Setiap PR direview sebelum merge. Yang diperiksa: kesesuaian dengan file tugas dan desain, keamanan (SQL berparameter, rahasia di keyring, kunci production, path traversal), keadaan kosong/gagal, keyboard dan aksesibilitas, tes untuk logika baru, versi dan catatan rilis, tidak ada nama klien/project sungguhan.
