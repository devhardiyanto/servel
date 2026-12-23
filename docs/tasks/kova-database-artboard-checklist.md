# Checklist artboard Kova Database

Status setiap artboard `KD-*` di [docs/design/artboards/](../design/artboards/) (canvas halaman 8 · Kova Database). Diperbarui di v3.39.17 (22 Desember 2026).

Ada dua lapis status:

- **Dibangun**: fitur artboard ada di kode, sejak milestone yang tercantum.
- **Audit kesesuaian**: tampilan dan alur sudah dibandingkan langsung dengan artboard lewat Playwright (mulai v3.39.9). Audit sebelum v3.39.17 tidak memakai gambar berdampingan, jadi ✅ lama perlu dibuktikan ulang di v3.39.18. Kosong berarti belum dibandingkan; fiturnya bisa saja sudah benar.

Keterangan: ✅ selesai · 🟡 sebagian, ada selisih terbuka · ⬜ belum.

## Ringkasan

| Kelompok | Artboard | Dibangun | Audit kesesuaian |
|---|---|---|---|
| C · Koneksi | C1 sampai C10 | 10 dari 10 | 10 dari 10; C8 masih ada selisih |
| O · Objek | O1 sampai O3 | 3 dari 3 | 3 dari 3 |
| D · Data | D1 sampai D6 | 6 dari 6 | 6 dari 6; D6 masih ada selisih |
| Q · Query | Q1 sampai Q5 | 5 dari 5 | 5 dari 5; Q4, Q5 masih ada selisih |
| S · Schema tools | S1 sampai S5 | 5 dari 5 | 5 dari 5; S1 masih ada selisih |
| R · Redis, MongoDB | R1, R2 | 2 dari 2 | 2 dari 2; R1 masih ada selisih |
| X · Keadaan khusus | X1 sampai X3 | 3 dari 3 | 3 dari 3; X2, X3 masih ada selisih |
| **Total** | **34** | **34 dari 34** | **34 dari 34** |

## C · Koneksi

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| C1 | Pertama dibuka (Welcome, Recent) | ✅ v3.36 (BB) | ✅ v3.39.9 | Tab Welcome diganti tab pertama (OT-01). |
| C2 | New connection: pilih tipe | ✅ v3.36 (BB); SQL Server v3.39.11 | ✅ v3.39.12 | Cari di header. Tipe yang direncanakan (TiDB, Oracle, Elasticsearch) belum ditampilkan. |
| C3 | Form koneksi: General | ✅ v3.36 (BB) | ✅ v3.39.15 | Kartu tes hijau saat lulus. Advanced ada di C10. |
| C4 | Tunnel / Proxy SSH | ✅ v3.36 (BB) | ✅ v3.39.12 | Tinggi dialog tetap. |
| C5 | Import dari DBeaver dan Navicat | ✅ v3.36 (BB); SQL Server dari DBeaver v3.39.11 | ✅ v3.39.12 | Tab .env file digantikan alur C7. |
| C6 | Sidebar koneksi dan menu klik kanan | ✅ v3.36 (BB) | ✅ v3.39.12 | Ikon, pintasan, New query, Remove merah. |
| C7 | Koneksi dari env project: blok baris | ✅ v3.39.0 (BH); Ctrl+Klik v3.39.12 | ✅ v3.39.12 | |
| C8 | Pilih tipe, cocokkan key | ✅ v3.39.0 (BH); `sqlsrv` v3.39.11 | 🟡 v3.39.13 | Tabel Field, Environment key, Value now, Override sesuai. Terbuka: tipe sebagai tombol bersegmen, petunjuk "Guessed from DB_CONNECTION", alasan default Production. |
| C9 | Satu project, beberapa koneksi | ✅ v3.39.0 (BH) | ✅ v3.39.13 | Sidebar per project dan tab detail koneksi tertaut sesuai. |
| C10 | Advanced: timeout, charset, perintah awal | ✅ v3.39.15 | ✅ v3.39.15 | Hanya SET atau PRAGMA sesi (SB-02). |

## O · Objek

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| O1 | Pohon objek dan ringkasan database | ✅ v3.36 (BB) | ✅ v3.39.9, v3.39.10 | Pohon terbuka sampai Tables (OT-02), angka `~1,284`, kolom size dan indexes, New query dan ER diagram. |
| O2 | Menu klik kanan tabel | ✅ v3.36 (BB) | ✅ v3.39.9 | Sesuai. |
| O3 | Cari objek di semua koneksi (Ctrl P) | ✅ v3.36 (BB) | ✅ v3.39.12 | Hasil kolom `tabel.kolom`, ikon per jenis. |

## D · Data

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| D1 | Data tabel: WHERE, ORDER BY, paging | ✅ v3.36 (BB) | ✅ v3.39.13 | Tab pratinjau, toolbar satu baris, Refresh, status bar, NULL rata kanan di kolom angka, pemisah ribuan desimal. |
| D2 | Edit grid, preview SQL, simpan | ✅ v3.36 (BB) | ✅ v3.39.10 | Sesuai. |
| D3 | Detail sel dan filter cepat dari header | ✅ v3.36 (BB); panel Columns v3.39.5 | ✅ v3.39.12 | Nilai dari baris aktif, judul menu. |
| D4 | Export hasil | ✅ v3.36 (BB); Markdown, XLSX, Selected v3.39.13 | ✅ v3.39.15 | Delimiter, NULL as, Header row (SB-03). |
| D5 | Cari, sorot, ganti di tabel | ✅ v3.39.0 (BH) | ✅ v3.39.9 | Search kini muncul lewat Ctrl F atau tombol Search (OT-04). |
| D6 | Cari di seluruh database | ✅ v3.39.0 (BH) | 🟡 v3.39.10 | Isian sesuai; progres dan hasil belum dibandingkan (butuh server sungguhan). |

## Q · Query

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| Q1 | Query editor: autocomplete, run, hasil | ✅ v3.37 (BC); Open in grid v3.39.13 | ✅ v3.39.13 | Toolbar satu baris, `Ln/Col` dan jumlah statement di status bar, ringkasan dan Export sebaris dengan tab hasil. Terbuka: warna kata kunci SQL di editor ungu, di desain biru. |
| Q2 | History dan snippets | ✅ v3.37 (BC) | ✅ v3.39.10 | Waktu pendek, status berwarna. |
| Q3 | Explain plan visual | ✅ v3.37 (BC); SQL Server v3.39.17 | ✅ v3.39.17 | Dibandingkan berdampingan. Disengaja: kotak Analyze (di desain Explain selalu menjalankan query), tab Messages digabung ke tab hasil (Q1). |
| Q4 | Preview UPDATE/DELETE | ✅ v3.37 (BC) | 🟡 v3.39.10 | Layar preview belum dibandingkan (butuh server sungguhan). |
| Q5 | Jalankan file .sql | ✅ v3.37 (BC) | 🟡 v3.39.13 | Alur sesuai. Terbuka: info file, progres `n of m`, statement sukses digabung, statement dilewati, potongan SQL di sekitar baris gagal, ringkasan akhir. |

## S · Schema tools

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| S1 | Editor struktur tabel | ✅ v3.38 (BD); SQL Server v3.39.17 | 🟡 v3.39.17 | Dibandingkan berdampingan. Disengaja: kolom auto increment dan tombol hapus, ikon Data dan ER diagram, baris index bisa diedit. Terbuka: memilih posisi kolom baru (`AFTER`); kolom baru selalu di akhir. |
| S2 | ER diagram | ✅ v3.38 (BD) | ✅ v3.39.15 | Sesuai (SB-05). |
| S3 | Schema diff | ✅ v3.38 (BD) | ✅ v3.39.15 | SQL dibuat lewat Preview SQL, bukan otomatis (SB-07). Tidak tersedia untuk SQL Server. |
| S4 | Data compare dan transfer | ✅ v3.38 (BD) | ✅ v3.39.15 | Transfer berupa tab, bukan dialog (SB-09). Tidak tersedia untuk SQL Server. |
| S5 | Import CSV/Excel dan export database | ✅ v3.38 (BD) | ✅ v3.39.15 | Import dan export dua tab terpisah; import selalu satu transaksi (SB-12). Export database tidak tersedia untuk SQL Server. |

## R · Redis dan MongoDB

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| R1 | Redis browser | ✅ v3.38 (BD); daftar DB v3.39.5; Browse keys dan Command console v3.39.7 | 🟡 v3.39.17 | Audit v3.39.10 keliru menyebutnya sesuai. Terbuka: Add key, Rename, tampilan Raw, Filter fields, ukuran key, Flush database. |
| R2 | MongoDB workspace | ✅ v3.38 (BD); JSON berwarna v3.39.7 | ✅ v3.39.15 | Sesuai (SB-13). |

## X · Keadaan khusus

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| X1 | Kunci production | ✅ v3.36 (BB) | ✅ v3.39.15 | Banner dengan ikon, DDL dan tab query disebut (SB-04). |
| X2 | Gagal, memuat, kosong, error query, putus | ✅ v3.36 (BB) | 🟡 v3.39.17 | Go to line di galat query (SB-14). Terbuka: "Run php artisan migrate" pada database kosong. |
| X3 | Settings | ✅ v3.38 (BD) | 🟡 v3.39.15 | Terbuka: On start dan Remote connections start read-only (SB-16). |

## Urutan berikutnya

1. Perapian C8 (tipe bersegmen, petunjuk tebakan), Q3 (baris per node), Q5 (log ringkas).
2. "Referenced by" di S1, On start dan Remote connections start read-only di X3.
3. D6 dan Q4 dengan server sungguhan.

Rincian audit per patch: [v3.39.9](v3.39.9-kova-database-open-table.md), [v3.39.10](v3.39.10-kova-database-artboard.md), [v3.39.11](v3.39.11-kova-database-mssql.md), [v3.39.12](v3.39.12-kova-database-connections.md), [v3.39.13](v3.39.13-kova-database-data-query.md), [v3.39.15](v3.39.15-kova-database-tools.md), [v3.39.16](v3.39.16-kova-database-mssql-tls.md), [v3.39.17](v3.39.17-kova-database-mssql-structure.md).
