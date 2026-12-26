# Kova Database · Serah terima desain untuk Claude Code

## Mulai di sini

Baca AGENTS.md, docs/development-pattern.md, docs/coding-architecture.md, docs/kova-database.md dan docs/tasks/kova-database-artboard-checklist.md. PR #130 sudah masuk main. Dasar implementasi desktop saat serah terima ini adalah v3.40.3 (1b00d91). Bandingkan kode sebelum menambah fitur. Prioritaskan selisih aktual dan pertahankan peningkatan Claude di v3.39.15–v3.40.3.

[Galeri](https://kova-artboards-d727278.happy-shark-9732.chatgpt.site/#KD-C3/demo) dan sumber docs/design/artboards/review/sites/ mengacu ke commit Sites 9c0f671. Gunakan Artboard untuk membandingkan tampilan asli dan Simulasi untuk alur interaktif. Pertahankan integrasi ENV dan perlindungan production. Seluruh data, koneksi, waktu dan hasil server dalam simulasi adalah contoh.

## Peta revisi untuk implementasi

Buka galeri lokal hasil build dengan fragmen seperti `#KD-D4/demo`. Semua sumber ada di
[review/sites](../design/artboards/review/sites/), kecuali dialog KD-D4 yang ditautkan di bawah.
Sumber galeri mengikuti revisi 9c0f671. Dialog tambahan mengikuti revisi 002b4b1.
Pembaruan simulasi di PR #144 juga disertakan di sini. Hindari menerapkan patch yang sama dua kali.

| Acuan | Bagian yang perlu diperiksa | Sumber dan status |
|---|---|---|
| Kova, Kova Editor, Kova Database | Navigasi, pencarian, pilihan Artboard dan Simulasi | `viewer.js`, `guide.js`, `atlas.css`. Pertahankan canvas terbaru dari checkout. |
| N-F9, KD-C1–C9 | Daftar koneksi project, manual, ENV, override, TLS dan SSH | `connections.js`, `profile.js`. Pembaruan mengarahkan Connect ke workspace sesuai driver. |
| KD-O1–O3 | Pohon objek, menu kontekstual, pencarian dan inspector | `explorer.js`. Acuan yang sudah ada. |
| KD-D1–D3, D5–D6 | Filter, visibilitas dan lebar kolom, pratinjau perubahan, pencarian | `smart-grid.js`, `demo.js`. Periksa mana yang sudah tersimpan per tabel di desktop. |
| KD-D4 | Unduhan XLSX dari sampel dan [dialog pemilihan kolom](../design/artboards/review/KD-D4-columns.html) | `data-tools.js`, `workbook.js`. Dialog tambahan hanya menyimulasikan cakupan. |
| KD-Q1–Q3, S1, S3–S4 | Riwayat, Explain, perbandingan schema dan transfer | `data-tools.js`. Periksa tujuan transfer dan penguncian operasi tulis. |
| KD-R1–R2 | Redis, MongoDB, pemilihan driver, batas operasi saat terkunci | `stores.js`, `workspace.js`. Uji dengan driver asli secara terpisah. |

Jangan menyimpulkan fitur desktop sudah selesai dari hasil simulasi. Cocokkan tiap perubahan
dengan checklist modul dan catat hasil sebelum dan sesudah. Untuk patch berikutnya, dahulukan
keamanan ekspor dan daftar koneksi project. Pilihan fitur tambahan tetap milik pemilik produk.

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

## KD-D4 · Export Columns

Usulan v3.40.5. Buka [dialog interaktif](../design/artboards/review/KD-D4-columns.html)
dan bandingkan dengan [artboard awal](../design/artboards/KD-D4.html).
Uji dengan tabel dan hasil query. Implementasi desktop dan audit visual masih terbuka.

| Langkah | Hasil yang diharapkan |
|---|---|
| Buka Export dengan satu kolom tersembunyi | Visible aktif. Lima dari enam kolom masuk, tanpa customer_id. |
| Pilih All | Enam kolom masuk. Tampilkan peringatan bahwa customer_id ikut diekspor. |
| Pilih Custom pertama kali | Mulai dari Visible. Tandai kolom tersembunyi dengan “Hidden in grid”. |
| Hapus semua centang | Export dan Copy nonaktif. Tampilkan “Select at least one column.” |
| Centang hanya customer_id | Kedua aksi hanya memakai kolom itu. Peringatan tetap terlihat. |
| Pilih All matching, lalu Copy page | File berisi 311 baris, clipboard 200 baris. Himpunan dan urutan kolom sama. |
| Pilih Selected lalu XLSX | Ekspor hanya tiga baris sampel. Copy nonaktif untuk XLSX. |
| Batalkan lalu buka kembali | Visible aktif lagi. Visibilitas kolom di grid tidak berubah. |

Gunakan identitas kolom berdasarkan posisi sumber dan pertahankan urutan tampilan grid.
Terapkan pilihan yang sama pada header dan nilai di CSV, JSON, Markdown, XLSX serta INSERT.
Uji dua kolom bernama sama pada hasil JOIN. JSON harus mempertahankan keduanya
dengan nama keluaran unik atau menolak ekspor dengan penjelasan yang jelas.
Periksa isi berkas dan clipboard pada desktop. Prototipe hanya menampilkan ringkasan.
