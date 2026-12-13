# Desain Kova (ekspor artboard)

Salinan statis artboard dari canvas desain Kova, untuk rujukan saat mengerjakan [docs/tasks/](../tasks/README.md). Buka file `.html` di browser; CSS ada di folder yang sama. Tiap artboard punya judul, ringkasan, layar, dan baris **Aksi** yang menjelaskan interaksi. Angka di layar hanya contoh.

## Galeri dan simulasi

[Galeri Artboard Review](artboards/index.html) memuat 61 layar. Gunakan pencarian berdasarkan judul atau ID, panah untuk berpindah layar, dan tombol persentase untuk menyesuaikan lebar. Pilih **Artboard** untuk melihat desain asli atau **Simulasi** untuk mencoba interaksi pada lima layar berikut.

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
| `KD-C7`–`KD-C9`, `KD-D5`, `KD-D6` | Kova Database 4: koneksi dari env project, cari di tabel dan di database (v3.39). KD-C9 menggantikan sidebar "Kova projects" di artboard KD lama |
| `N-F*` | Tab Database di detail project (v3.38) |
| `WS-K3`, `SB-K3` | Kova Editor Source Control (v3.40) |
| `WS-K4`, `SB-K4` | Kova Editor extensions (v3.41) |
| `N-G*` | Template, Open on phone, Sleep idle (v3.42) |
| `N-A6`, `N-C4` | Keadaan yang masih tersisa (backlog) |
| `SB-DB`, `SB-KD*`, `FM-2` | Storyboard dan peta alur Kova Database (diperbarui untuk v3.39) |
| `C-KovaDB`, `C-Tokens` | Komponen dan token desain |

Bila desain berbeda dengan file tugas, ikuti file tugas.
