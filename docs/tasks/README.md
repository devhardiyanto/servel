# Tugas untuk agent coding

Aturan kerja (perintah uji, alur PR, versi, larangan): [AGENTS.md](../../AGENTS.md). Baca itu dulu.

## Urutan

| Versi | Milestone | File | Status | Bergantung pada |
|---|---|---|---|---|
| v3.36.0 | BB · Kova Database 1: koneksi dan data | (sudah dikerjakan, lihat ROADMAP) | selesai | - |
| v3.37.x | BC · Kova Database 2: query | [v3.37-BC-kova-database-query.md](v3.37-BC-kova-database-query.md) | selesai | - |
| v3.38.x | BD · Kova Database 3: schema, Redis, MongoDB, tab project | [v3.38-BD-kova-database-schema.md](v3.38-BD-kova-database-schema.md) | selesai | - |
| v3.39.0 | BH · Kova Database 4: koneksi dari env project, cari data | [v3.39-BH-kova-database-connections-search.md](v3.39-BH-kova-database-connections-search.md) | **berikutnya** | v3.38.1 |
| v3.40.0 | BE · Kova Editor: Source Control | [v3.40-BE-source-control.md](v3.40-BE-source-control.md) | siap (paralel) | - |
| v3.41.0 | BF · Kova Editor: extensions | [v3.41-BF-extensions.md](v3.41-BF-extensions.md) | menunggu | BE |
| v3.42.0 | BG · Template, Open on phone, Sleep idle | [v3.42-BG-templates-phone-sleep.md](v3.42-BG-templates-phone-sleep.md) | siap (paralel) | - |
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
