# Checklist artboard Kova Database

Status setiap artboard `KD-*` di [docs/design/artboards/](../design/artboards/) (canvas halaman 8 · Kova Database). Dibandingkan di v3.39.19 (25 Desember 2026); artboard diperbarui 26 Desember 2026.

Ada dua lapis status:

- **Dibangun**: fitur artboard ada di kode, sejak milestone yang tercantum.
- **Audit kesesuaian**: tampilan dan alur sudah dibandingkan langsung dengan artboard lewat Playwright (mulai v3.39.9). Sejak v3.39.19 semua artboard sudah dibandingkan memakai gambar berdampingan. Kosong berarti belum dibandingkan; fiturnya bisa saja sudah benar.

Keterangan: ✅ selesai · 🟡 sebagian, ada selisih terbuka · ⬜ belum.

## Ringkasan

| Kelompok | Artboard | Dibangun | Audit kesesuaian |
|---|---|---|---|
| C · Koneksi | C1 sampai C10 | 10 dari 10 | 10 dari 10 |
| O · Objek | O1 sampai O3 | 3 dari 3 | 3 dari 3 |
| D · Data | D1 sampai D6 | 6 dari 6 | 6 dari 6 |
| Q · Query | Q1 sampai Q5 | 5 dari 5 | 5 dari 5 |
| S · Schema tools | S1 sampai S5 | 5 dari 5 | 5 dari 5 |
| R · Redis, MongoDB | R1, R2 | 2 dari 2 | 2 dari 2 |
| X · Keadaan khusus | X1 sampai X3 | 3 dari 3 | 3 dari 3 |
| **Total** | **34** | **34 dari 34** | **34 dari 34** |

## C · Koneksi

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| C1 | Pertama dibuka (Welcome, Recent) | ✅ v3.36 (BB) | ✅ v3.39.19 | Tab Welcome diganti tab pertama (OT-01). |
| C2 | New connection: pilih tipe | ✅ v3.36 (BB); SQL Server v3.39.11 | ✅ v3.39.19 | Cari di header. Tipe yang direncanakan (TiDB, Oracle, Elasticsearch) belum ditampilkan. |
| C3 | Form koneksi: General | ✅ v3.36 (BB) | ✅ v3.39.19 | Kartu tes hijau saat lulus. Advanced ada di C10. |
| C4 | Tunnel / Proxy SSH | ✅ v3.36 (BB) | ✅ v3.39.19 | Tinggi dialog tetap. |
| C5 | Import dari DBeaver dan Navicat | ✅ v3.36 (BB); SQL Server dari DBeaver v3.39.11 | ✅ v3.39.19 | Tab .env file digantikan alur C7. |
| C6 | Sidebar koneksi dan menu klik kanan | ✅ v3.36 (BB) | ✅ v3.39.19 | Ikon, pintasan, New query, Remove merah. |
| C7 | Koneksi dari env project: blok baris | ✅ v3.39.0 (BH); Ctrl+Klik v3.39.12 | ✅ v3.39.19 | |
| C8 | Pilih tipe, cocokkan key | ✅ v3.39.0 (BH); `sqlsrv` v3.39.11 | ✅ v3.39.18 | Dibandingkan berdampingan. Disengaja: SQL Server, tab Advanced, dan Group. |
| C9 | Satu project, beberapa koneksi | ✅ v3.39.0 (BH) | ✅ v3.39.19 | Sidebar per project dan tab detail koneksi tertaut sesuai. |
| C10 | Advanced: timeout, charset, perintah awal | ✅ v3.39.15 | ✅ v3.39.19 | Hanya SET atau PRAGMA sesi (SB-02). |

## O · Objek

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| O1 | Pohon objek dan ringkasan database | ✅ v3.36 (BB) | ✅ v3.39.19 | Pohon terbuka sampai Tables (OT-02), angka `~1,284`, kolom size dan indexes, New query dan ER diagram. |
| O2 | Menu klik kanan tabel | ✅ v3.36 (BB) | ✅ v3.39.19 | Sesuai. |
| O3 | Cari objek di semua koneksi (Ctrl P) | ✅ v3.36 (BB) | ✅ v3.39.19 | Hasil kolom `tabel.kolom`, ikon per jenis. |

## D · Data

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| D1 | Data tabel: WHERE, ORDER BY, paging | ✅ v3.36 (BB) | ✅ v3.39.19 | Tab pratinjau, toolbar satu baris, Refresh, status bar, NULL rata kanan di kolom angka, pemisah ribuan desimal. |
| D2 | Edit grid, preview SQL, simpan | ✅ v3.36 (BB) | ✅ v3.39.19 | Sesuai. |
| D3 | Detail sel dan filter cepat dari header | ✅ v3.36 (BB); panel Columns v3.39.5 | ✅ v3.39.19 | Nilai dari baris aktif, judul menu. |
| D4 | Export hasil | ✅ v3.36 (BB); Markdown, XLSX, Selected v3.39.13 | ✅ v3.39.19 | Delimiter, NULL as, Header row (SB-03). Columns sejak v3.40.5, mengikuti rancangan KD-D4-columns; canvas belum memuatnya. |
| D5 | Cari, sorot, ganti di tabel | ✅ v3.39.0 (BH) | ✅ v3.39.19 | Search kini muncul lewat Ctrl F atau tombol Search (OT-04). |
| D6 | Cari di seluruh database | ✅ v3.39.0 (BH) | ✅ v3.39.18 | Dibandingkan berdampingan. Disengaja: nama kolom ikut tampil di konteks baris. |

## Q · Query

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| Q1 | Query editor: autocomplete, run, hasil | ✅ v3.37 (BC); Open in grid v3.39.13 | ✅ v3.39.19 | Toolbar satu baris, `Ln/Col` dan jumlah statement di status bar, ringkasan dan Export sebaris dengan tab hasil. Warna kata kunci sesuai sejak v3.39.18. |
| Q2 | History dan snippets | ✅ v3.37 (BC) | ✅ v3.39.19 | Waktu pendek, status berwarna. |
| Q3 | Explain plan visual | ✅ v3.37 (BC); SQL Server v3.39.17 | ✅ v3.39.17 | Dibandingkan berdampingan. Disengaja: kotak Analyze (di desain Explain selalu menjalankan query), tab Messages digabung ke tab hasil (Q1). |
| Q4 | Preview UPDATE/DELETE | ✅ v3.37 (BC) | ✅ v3.39.18 | Dibandingkan berdampingan. Disengaja: transaksi selalu dipakai, tanpa kotak centang. |
| Q5 | Jalankan file .sql | ✅ v3.37 (BC) | ✅ v3.39.18 | Dibandingkan berdampingan. Disengaja: isian From statement. |

## S · Schema tools

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| S1 | Editor struktur tabel | ✅ v3.38 (BD); SQL Server v3.39.17 | ✅ v3.39.18 | Dibandingkan berdampingan. Disengaja: kolom auto increment dan tombol hapus, ikon Data dan ER diagram, baris index bisa diedit. Posisi kolom (`AFTER`) untuk MySQL dan MariaDB. |
| S2 | ER diagram | ✅ v3.38 (BD) | ✅ v3.39.19 | Sesuai (SB-05). |
| S3 | Schema diff | ✅ v3.38 (BD) | ✅ v3.39.19 | SQL dibuat lewat Preview SQL, bukan otomatis (SB-07). SQL Server sejak v3.39.20, hanya antar SQL Server. |
| S4 | Data compare dan transfer | ✅ v3.38 (BD) | ✅ v3.39.19 | Transfer berupa tab, bukan dialog (SB-09). SQL Server sejak v3.39.20. |
| S5 | Import CSV/Excel dan export database | ✅ v3.38 (BD) | ✅ v3.39.19 | Import dan export dua tab terpisah; import selalu satu transaksi (SB-12). Export SQL Server sejak v3.39.20, dengan daftar yang tidak ikut terexport. |

## R · Redis dan MongoDB

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| R1 | Redis browser | ✅ v3.38 (BD); daftar DB v3.39.5; Browse keys dan Command console v3.39.7 | ✅ v3.39.18 | Dibandingkan berdampingan. Disengaja: daftar key di dalam tab, hapus lewat dialog biasa. |
| R2 | MongoDB workspace | ✅ v3.38 (BD); JSON berwarna v3.39.7 | ✅ v3.39.19 | Sesuai (SB-13). |

## X · Keadaan khusus

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| X1 | Kunci production | ✅ v3.36 (BB) | ✅ v3.39.19 | Banner dengan ikon, DDL dan tab query disebut (SB-04). |
| X2 | Gagal, memuat, kosong, error query, putus | ✅ v3.36 (BB) | ✅ v3.39.18 | Database kosong dibandingkan berdampingan; tiga keadaan lain dari audit SB-14. |
| X3 | Settings | ✅ v3.38 (BD) | ✅ v3.39.18 | Dibandingkan berdampingan. Disengaja: Rows per page, bukan Default row limit. |

## Urutan berikutnya

1. Selisih yang disengaja dicatat di [v3.39.18](v3.39.18-kova-database-parity.md) dan [v3.39.19](v3.39.19-kova-database-parity-2.md). Canvas sudah diperbarui mengikutinya pada 26 Desember 2026 (C3, C4, C5, C8, O1, O3, D6, Q1 sampai Q5, S1, S4, S5, R1, X3).
2. Tambahkan SSL dan akun Windows SQL Server ke canvas.

Rincian audit per patch: [v3.39.9](v3.39.9-kova-database-open-table.md), [v3.39.10](v3.39.10-kova-database-artboard.md), [v3.39.11](v3.39.11-kova-database-mssql.md), [v3.39.12](v3.39.12-kova-database-connections.md), [v3.39.13](v3.39.13-kova-database-data-query.md), [v3.39.15](v3.39.15-kova-database-tools.md), [v3.39.16](v3.39.16-kova-database-mssql-tls.md), [v3.39.17](v3.39.17-kova-database-mssql-structure.md), [v3.39.18](v3.39.18-kova-database-parity.md), [v3.39.19](v3.39.19-kova-database-parity-2.md).
