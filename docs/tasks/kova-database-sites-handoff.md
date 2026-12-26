# Kova Database · Serah terima desain untuk Claude Code

## Mulai di sini

Baca AGENTS.md, docs/development-pattern.md, docs/coding-architecture.md, docs/kova-database.md dan docs/tasks/kova-database-artboard-checklist.md. PR #130 sudah masuk main. Dasar implementasi desktop saat serah terima ini adalah v3.40.3 (1b00d91). Bandingkan kode sebelum menambah fitur. Prioritaskan selisih aktual dan pertahankan peningkatan Claude di v3.39.15–v3.40.3.

[Galeri](https://kova-artboards-d727278.happy-shark-9732.chatgpt.site/#KD-C3/demo) dan sumber docs/design/artboards/review/sites/ mengacu ke commit Sites 9c0f671. Gunakan Artboard untuk membandingkan tampilan asli dan Simulasi untuk alur interaktif. Pertahankan integrasi ENV dan perlindungan production. Seluruh data, koneksi, waktu dan hasil server dalam simulasi adalah contoh.

## Acuan tampilan (keputusan pemilik, 22 Desember 2026)

- Tampilan mengikuti artboard asli `docs/design/artboards/KD-*.html`: identitas Kova, token warna, hierarki dan kepadatan.
- Simulasi di Sites hanya referensi alur interaksi. Bila simulasi dan artboard berbeda, artboard yang benar.
- Merapikan simulasi adalah pekerjaan Codex. Implementasi desktop tidak menunggu simulasi dan tidak menyalin parser SQL demo atau data contohnya.
- Fitur yang hanya ada di simulasi (Pub/Sub, Slow log, pilihan database yang tampil, kepadatan baris, lompat ke kolom, data contoh) adalah ide. Pemilik memilihnya dulu sebelum masuk patch.

## Reproduksi lokal

Dari akar repo, gunakan Node 22 atau lebih baru. Dependensi pengujian DOM dapat dipasang di direktori sementara terpisah.

```bash
node docs/design/build-review.mjs
node docs/design/build-review.mjs --sites
qa_dir=$(mktemp -d)
npm install --prefix "$qa_dir" --no-save jsdom@26
NODE_PATH="$qa_dir/node_modules" node docs/design/test-sites.cjs
npm run check:lines
```

Buka docs/design/dist/sites/index.html dengan fragmen #KD-C3/demo. Dua mode build masing-masing harus berisi 242 artboard. Uji DOM tidak mengukur layout.

## Tugas pertama · Audit visual yang masih terbuka

Relay preview Cloud gagal pada port 4173. Belum ada bukti screenshot final. Jalankan audit lokal di Chromium atau WebView2 dengan ukuran 1102×752, 1366×768, dan 1920×1010. Ambil screenshot sebelum dan sesudah perbaikan. Uji sidebar terbuka dan tertutup, Fit dan 100%. Periksa apakah penskalaan kanvas menyembunyikan masalah pada ukuran asli. Catat ukuran viewport, ID, langkah, hasil dan bukti untuk setiap temuan.

| Urutan | Layar dan skenario | Kriteria penerimaan |
|---|---|---|
| 1 | C2–C4, C7–C9, N-F9 · manual, ENV, nama panjang, SSH, timeout offline.test | Tab sumber, input, pesan gagal dan footer tidak bertumpuk. Tombol simpan terjangkau. Fokus terlihat. URL dan preview tidak membuka rahasia. |
| 2 | O1–O3 · cari amount, klik kanan, buka relasi orders ke customers | Menu tidak terpotong di tepi kanvas. Inspector bisa dilipat. Nama panjang tidak menggeser toolbar. |
| 3 | D1–D3 · tambah kondisi AND/OR, pindah ke SQL, lebar 480 px, edit amount | Scroll horizontal hanya di grid. Header mengikuti kolom. Pratinjau sesuai baris dan nilai. Rollback tidak mengubah data. |
| 4 | D4, Q1–Q3, S1, S3–S4 · pilih kolom tersembunyi, ekspor, jalankan SELECT, transfer | Tampilkan cakupan data, konfirmasi tujuan dan larangan perubahan production. Periksa file hasil secara terpisah. |
| 5 | R1–R2 · ganti DB, cari key, ubah TTL, filter dokumen dan masukkan JSON salah | Panel detail mengikuti pilihan. Kesalahan terlihat tanpa menghapus input. Kontrol tulis terkunci saat read-only. |

Bandingkan jarak, tipografi, kontras, kepadatan, navigasi keyboard dan hierarki dengan token Kova. Rujukan interaksi DBX mencakup pemilihan kolom, detail DDL dan opsi grid. Navicat menjadi rujukan saran nilai filter dan cakupan ekspor. Perbaiki desain dahulu dan sinkronkan sumber Sites serta GitHub. Jangan tandai audit selesai sebelum bukti diperiksa.

## Kesenjangan yang perlu diselesaikan

- C3–C8 memakai pengaturan dan pengujian jaringan tiruan. Verifikasi perilaku driver asli, sertifikat, tunnel, penyimpanan aman, pembatalan dan pemulihan.
- D1–D3 hanya mendukung perbandingan sederhana dengan satu jenis penghubung per filter. Commit dan Rollback hanya mengubah sampel. Uji transaksi nyata, batas production dan kegagalan parsial secara terpisah.
- D4 menghasilkan CSV, JSON, Markdown dan SQL INSERT dari sampel. XLSX mengunduh satu lembar Results dengan teks inline dan angka. Periksa implementasi XLSX desktop yang sudah ada. Uji NULL, delimiter, kutipan, formula spreadsheet dan cakupan kolom.
- Q1–Q3 hanya menerima SELECT contoh. Explain ilustratif. S3 memakai perbedaan skema tetap. S4 melakukan append dalam memori dengan pengecekan ID duplikat. Belum ada simulasi lengkap Q4–Q5, S2 atau S5.
- R1 menyediakan 16 DB contoh, TTL tanpa jam kedaluwarsa, PING, DBSIZE, TTL, KEYS *, HGETALL, EXPIRE, kanal pesan lokal dan slow log dengan waktu ilustratif. R2 mendukung pencarian teks dan JSON kesetaraan, proyeksi satu field, urutan amount, validasi dokumen, pembuatan dan penghapusan collection dan indeks contoh. Filter BSON lengkap dan pengelolaan indeks lanjutan belum disimulasikan.

## Setelah review pemilik

Petakan selisih dengan kode asli sebelum mengubah desktop. Susun PR terpisah sesuai AGENTS.md untuk koneksi, Explorer, grid, query dan ekspor, lalu Redis dan MongoDB. Pertahankan perilaku yang sudah benar. Gunakan composable Vue dan modul Rust per domain, maksimal 400 baris per file. UI bahasa Inggris. Catatan rilis dan kasus uji bahasa Indonesia. Jangan menyalin parser SQL demo atau data contoh ke runtime. Jalankan seluruh quality gate untuk perubahan aplikasi, laporkan keterbatasan native dan driver nyata. Jangan merge atau merilis sendiri.


## Prompt implementasi desktop setelah review desain

Kerjakan satu area per PR dari main mengikuti AGENTS.md. Gunakan artboard KD dan checklist desktop terbaru sebagai dasar. Simulasi Sites memperlihatkan usulan interaksi tambahan. Jangan menyalin penyimpanan dalam memori, parser SQL atau data demo ke aplikasi. Mulai dengan menguji apakah ekspor data menghormati pilihan kolom dan filter. Tambahkan tes regresi sebelum mengubah perilaku. Pertahankan dukungan SQL Server, pengamanan production, integrasi ENV dan kemampuan ekspor desktop. Laporkan perubahan kontrak, pengujian native dan risiko tersisa.

Catatan versi: mode Sites menyimpan lencana audit historis v3.39.13 (33 papan). Daftar terkini terdapat di docs/tasks/kova-database-artboard-checklist.md (34 papan termasuk KD-C10). Galeri offline memakai ekspor di checkout saat build. Audit visual aplikasi desktop tidak memvalidasi simulasi Sites.
