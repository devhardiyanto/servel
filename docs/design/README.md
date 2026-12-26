# Desain Kova (ekspor artboard)

Salinan statis artboard dari canvas desain Kova, untuk rujukan saat mengerjakan [docs/tasks/](../tasks/README.md). Buka file `.html` di browser; CSS ada di folder yang sama. Tiap artboard punya judul, ringkasan, layar, dan baris **Aksi** yang menjelaskan interaksi. Angka di layar hanya contoh.

## Sinkron dengan canvas

Ekspor terakhir: 26 Desember 2026, sesuai Kova v3.40.3, seluruh halaman canvas (1 Sitemap, 2 User flows, 3 Screens & states, 4 Components, 6 Kova Editor, 7 Peta alur UI, 8 Kova Database, 9 Kova UX recovery; canvas tidak punya halaman 5). 242 artboard, ditambah 8 file CSS.

| Halaman canvas | Artboard |
|---|---|
| 1 · Sitemap | `Main` |
| 2 · User flows | `FA*` sampai `FH*`, `FI-Port`, `FJ-Services`, `FK-Container`, `FL-Wsl`, `A4-*`, `N-A*` sampai `N-G*` |
| 3 · Screens & states | `S-*` (prototipe `App` tidak diekspor, lihat di bawah) |
| 4 · Components | `C-*` |
| 6 · Kova Editor | `WS-*` |
| 7 · Peta alur UI | `FM-*`, `SB-*` |
| 8 · Kova Database | `KD-*` |
| 9 · Kova UX recovery | `K-UX01` sampai `K-UX16` |

Cara ekspor: file `<ID>.dc.html` dari canvas disimpan sebagai `<ID>.html` tanpa baris `support.js`. Artboard yang menyisipkan artboard lain (`<dc-import>`, misalnya storyboard `SB-*`) disisipi isi artboard itu sebagai satu baris supaya tampil tanpa runtime canvas dan tetap di bawah batas 400 baris.

Batasan ekspor statis:

- `App` (prototipe yang bisa diklik, 1.149 baris) hanya berjalan di runtime canvas, jadi tidak diekspor. Artboard yang memakai `App` (`FA*` sampai `FH*`, `S-*`, sebagian layar di `SB-K*` dan `FI-*` sampai `FL-*`) menampilkan judul, ringkasan, dan baris Aksi, tetapi area layarnya kosong. Lihat layar itu di canvas.
- `C-Controls` memakai nilai dinamis dari canvas; teks `{{…}}` tampil apa adanya.
- `KD-C10` (Advanced: timeout, charset, perintah awal) ada di aplikasi sejak v3.39.15. Hal yang belum ada di aplikasi ditulis di catatan canvas halaman 8.
- `K-UX01` sampai `K-UX12` kini mengikuti canvas (tampilan utama plus "Keadaan lain"). `build-core.mjs` membuat versi lama dari `review/core.js`; jangan dijalankan kecuali ingin kembali ke versi itu.

## Galeri dan simulasi

[Galeri Artboard Review](artboards/index.html) memuat 242 layar. Gunakan pencarian berdasarkan judul atau ID, panah untuk berpindah layar, dan tombol persentase untuk menyesuaikan lebar. Pilih **Artboard** untuk melihat desain asli atau **Simulasi** untuk mencoba interaksi pada lima layar berikut.

| No. | ID | Interaksi dengan data contoh |
|---|---|---|
| 1 | [KD-C7](artboards/KD-C7.html) | Pilih sumber env dan blok baris dengan seret, Shift + klik atau Shift + panah. |
| 2 | [KD-C8](artboards/KD-C8.html) | Coba Override, Change source, SSL, Tunnel / Proxy dan Save and connect. |
| 3 | [KD-C9](artboards/KD-C9.html) | Tinjau tautan project, buka Edit connection langsung ke KD-C8 atau lanjut ke tabel lewat Connect. |
| 4 | [KD-D5](artboards/KD-D5.html) | Cari `INV-004`, telusuri hasil dengan F3, lalu coba Replace dan Review changes. |
| 5 | [KD-D6](artboards/KD-D6.html) | Cari `Credit` di beberapa tabel, coba Stop dan buka hasil invoices. |

Simulasi menggunakan data contoh di memori browser. Muat ulang halaman untuk mengembalikan contoh awal. Simulasi tidak membaca file env project, menyimpan kredensial, atau menjalankan SQL. Buka **Cakupan simulasi** untuk melihat batas tiap layar.

### Membuka galeri

Dari root repo, pilih salah satu cara berikut.

- Untuk meninjau file sumber, jalankan `python3 -m http.server 8047 --bind 127.0.0.1 --directory docs/design/artboards`, lalu buka [galeri lokal](http://127.0.0.1:8047/). Tambahkan `#KD-D5/demo` ke URL untuk langsung membuka simulasi pencarian.
- Untuk membuat salinan offline, jalankan `node docs/design/build-review.mjs`, lalu buka `docs/design/dist/index.html`. Salin seluruh folder `dist` bila ingin memindahkannya. Jalankan ulang perintah setelah mengubah desain.

File HTML dan CSS di `artboards/` menjadi sumber kedua mode. Saat menambah layar, daftarkan ID, judul, lebar dan tinggi di [katalog](artboards/review/catalog.js). Interaksi ada di [demo.js](artboards/review/demo.js). Folder hasil build tidak disimpan di Git.

## Daftar desain

| Awalan | Isi |
|---|---|
| `KD-C*`, `KD-O*`, `KD-D*`, `KD-X1`, `KD-X2` | Kova Database 1 (v3.36, sudah dikerjakan) |
| `KD-Q*` | Kova Database 2: query (v3.37) |
| `KD-S*`, `KD-R*`, `KD-X3` | Kova Database 3: schema, Redis, MongoDB, settings (v3.38) |
| `KD-C7`–`KD-C9`, `KD-D5`, `KD-D6` | Kova Database 4: koneksi dari env project, cari di tabel dan di database (v3.39) |
| `KD-C10` | Bagian Advanced di form koneksi (sejak v3.39.15) |
| `N-F*` | Tab Database di detail project (v3.38) |
| `WS-K3`, `SB-K3` | Kova Editor Source Control (v3.41) |
| `WS-K4`, `SB-K4` | Kova Editor extensions (v3.42) |
| `N-G*` | Template, Open on phone, Sleep idle (v3.43) |
| `N-A6`, `N-C4` | Keadaan yang masih tersisa (backlog) |
| `SB-DB`, `SB-KD*`, `FM-2` | Storyboard dan peta alur Kova Database (diperbarui untuk v3.39) |
| `C-KovaDB`, `C-Tokens`, `C-Controls`, `C-Patterns`, `C-A11y`, `C-TrayPlan`, `C-KovaNew`, `C-Editor` | Komponen, token, aksesibilitas, rencana tray, komponen Kova Editor |
| `Main`, `S-*` | Sitemap dan layar jendela utama |
| `FA*`–`FH*`, `FI-Port`, `FJ-Services`, `FK-Container`, `FL-Wsl`, `A4-*` | Alur jendela utama: onboarding, add project, gagal start, services, runtimes, logs, update, port, container, WSL |
| `N-A*`–`N-E*` | Fitur unggulan: dev server, Inspector, Laravel log, Debug, Mail |
| `WS-*` | Kova Editor: titik masuk, workspace, editor, file, Source Control, extensions |
| `SB-K*`, `SB-ED*`, `FM-*` | Storyboard dan peta alur Kova serta Kova Editor |
| `K-UX01`–`K-UX16` | Kova UX recovery (v3.39.3 sampai v3.39.5) |

Bila desain berbeda dengan file tugas, ikuti file tugas.

### Simulasi Sites · Kova Database

Jalankan `node docs/design/build-review.mjs --sites` dari akar repo. Buka `docs/design/dist/sites/index.html`, pilih artboard, lalu klik **Simulasi**. Mode ini memakai [sumber Sites](artboards/review/sites/), katalog dan pencarian bersama, serta 242 artboard asli. Build tanpa opsi tetap menghasilkan galeri sebelumnya. Sinkronisasi ini manual, dari commit Sites `9c0f671`.

- KD-C1–C4, C6–C9 dan N-F9 memuat alur koneksi manual, ENV dan ringkasan project.
- KD-O1–O3 memuat pohon objek, inspector dan pencarian.
- [KD-D1](https://kova-artboards-d727278.happy-shark-9732.chatgpt.site/#KD-D1/demo) memuat filter AND/OR dan perbandingan WHERE sederhana. Pilih sel selain ID, ubah nilai, lalu klik Stage change.
- [KD-D4 · Export Columns](artboards/review/KD-D4-columns.html) bisa dibuka langsung atau lewat **KD-D4 → Simulasi → Preview export dialog**. Prototipe ini memakai contoh invoices terpisah dari grid simulasi. Tombol hanya menampilkan ringkasan. Lihat [kriteria penerimaan](../tasks/kova-database-sites-handoff.md#kd-d4--export-columns). Ekspor canvas KD-D4 tetap menjadi acuan versi sebelumnya.
- KD-D2 menampilkan pratinjau UPDATE. Commit to demo mengubah sampel dalam memori. Rollback membatalkan perubahan tertunda. KD-D3 mengatur kolom dan kepadatan. KD-D4 memakai hasil filter yang sudah di-commit.
- KD-Q1, S1, R1 dan R2 masih berupa simulasi dasar.

Gunakan data fiktif. Tidak ada koneksi server. Memuat ulang halaman menghapus perubahan data. Preferensi lebar kolom dan kepadatan disimpan bila browser mengizinkan penyimpanan lokal.

### Tahap 6–7 · Query, ekspor, Redis dan MongoDB

Lihat [brief implementasi dan pengujian](../tasks/kova-database-sites-handoff.md). Q1–Q3 menyertakan riwayat, snippet dan Explain ilustratif. D4 menambahkan pilihan kolom, format dan delimiter. S3–S4 menyimulasikan perbandingan dan penambahan data staging. R1–R2 menggunakan penyimpanan dalam memori.
