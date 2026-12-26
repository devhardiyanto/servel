# Status artboard ketiga aplikasi

Satu halaman untuk melihat seberapa jauh aplikasi mengikuti desain. Rincian per layar ada di checklist masing-masing. Diperbarui 26 Desember 2026, sesudah v3.40.3 dan sesudah canvas diperbarui.

Status: ✅ isi dan susunan sama · 🔵 berbeda karena keputusan atau bukan layar · 🟡 masih ada selisih · ⬜ belum dibangun atau belum bisa dicek.

| Aplikasi | Artboard | ✅ | 🔵 | 🟡 | ⬜ | Rincian |
|---|---|---|---|---|---|---|
| Kova | 126 | 80 | 1 | 43 | 2 | [checklist](kova-artboard-checklist.md) |
| Kova Editor | 48 | 4 | 2 | 37 | 5 | [checklist](kova-editor-artboard-checklist.md) |
| Kova Database | 34 | 34 | 0 | 0 | 0 | [checklist](kova-database-artboard-checklist.md) |
| **Total** | **208** | **118** | **3** | **80** | **7** | |

"Sesuai" berarti isi dan susunannya sama, bukan sama per piksel. Angka Kova dan Kova Database berasal dari perbandingan gambar berdampingan (v3.40.2 dan v3.39.19). Angka Kova Editor berasal dari audit v3.40.2, dikurangi 11 bug yang diperbaiki di v3.40.3; layarnya dibandingkan ulang di v3.40.4.

Kova Database: SSL dan akun Windows SQL Server ada di aplikasi, tetapi belum digambar di canvas.

## Yang berubah di canvas pada 26 Desember 2026

- Kova: header Projects, panel project, tabel Services dengan saklar, Commands di kaki navigasi, Routes, dan keadaan Logs.
- Kova Editor: semua layar memakai shell yang sama dengan `WS-K1`; Tinker bukan lagi file di project.
- Kova Database: layar yang sengaja dibuat berbeda di v3.39.18 dan v3.39.19.

Selisih yang memang perlu diperbaiki di aplikasi tidak diubah di canvas, jadi tetap tampil 🟡.

## Cara memperbarui

1. Bandingkan layar dengan artboard-nya, lalu ubah baris di checklist aplikasi itu.
2. Perbarui tabel ringkasan di checklist, lalu angka di halaman ini.
