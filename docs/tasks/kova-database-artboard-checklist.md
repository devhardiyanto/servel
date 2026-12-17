# Checklist artboard Kova Database

Status setiap artboard `KD-*` di [docs/design/artboards/](../design/artboards/) (canvas halaman 8 · Kova Database). Diperbarui di v3.39.13 (17 Desember 2026).

Ada dua lapis status:

- **Dibangun**: fitur artboard ada di kode, sejak milestone yang tercantum.
- **Audit kesesuaian**: tampilan dan alur sudah dibandingkan langsung dengan artboard lewat Playwright (mulai v3.39.9). Kosong berarti belum dibandingkan; fiturnya bisa saja sudah benar.

Keterangan: ✅ selesai · 🟡 sebagian, ada selisih terbuka · ⬜ belum.

## Ringkasan

| Kelompok | Artboard | Dibangun | Audit kesesuaian |
|---|---|---|---|
| C · Koneksi | C1 sampai C9 | 9 dari 9 | 9 dari 9; C3 dan C8 masih ada selisih |
| O · Objek | O1 sampai O3 | 3 dari 3 | 3 dari 3 |
| D · Data | D1 sampai D6 | 6 dari 6 | 6 dari 6; D4 dan D6 masih ada selisih |
| Q · Query | Q1 sampai Q5 | 5 dari 5 | 5 dari 5; Q3, Q4, Q5 masih ada selisih |
| S · Schema tools | S1 sampai S5 | 5 dari 5 | 1 dari 5 (S1) |
| R · Redis, MongoDB | R1, R2 | 2 dari 2 | 1 dari 2 (R1) |
| X · Keadaan khusus | X1 sampai X3 | 3 dari 3 | 1 dari 3 (X1, sebagian) |
| **Total** | **33** | **33 dari 33** | **26 dari 33** |

## C · Koneksi

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| C1 | Pertama dibuka (Welcome, Recent) | ✅ v3.36 (BB) | ✅ v3.39.9 | Tab Welcome diganti tab pertama (OT-01). |
| C2 | New connection: pilih tipe | ✅ v3.36 (BB); SQL Server v3.39.11 | ✅ v3.39.12 | Cari di header. Tipe yang direncanakan (TiDB, Oracle, Elasticsearch) belum ditampilkan. |
| C3 | Form koneksi: General | ✅ v3.36 (BB) | 🟡 v3.39.12 | Kartu tes hijau saat lulus. Terbuka: bagian Advanced (timeout, charset, init SQL). |
| C4 | Tunnel / Proxy SSH | ✅ v3.36 (BB) | ✅ v3.39.12 | Tinggi dialog tetap. |
| C5 | Import dari DBeaver dan Navicat | ✅ v3.36 (BB); SQL Server dari DBeaver v3.39.11 | ✅ v3.39.12 | Tab .env file digantikan alur C7. |
| C6 | Sidebar koneksi dan menu klik kanan | ✅ v3.36 (BB) | ✅ v3.39.12 | Ikon, pintasan, New query, Remove merah. |
| C7 | Koneksi dari env project: blok baris | ✅ v3.39.0 (BH); Ctrl+Klik v3.39.12 | ✅ v3.39.12 | |
| C8 | Pilih tipe, cocokkan key | ✅ v3.39.0 (BH); `sqlsrv` v3.39.11 | 🟡 v3.39.13 | Tabel Field, Environment key, Value now, Override sesuai. Terbuka: tipe sebagai tombol bersegmen, petunjuk "Guessed from DB_CONNECTION", alasan default Production. |
| C9 | Satu project, beberapa koneksi | ✅ v3.39.0 (BH) | ✅ v3.39.13 | Sidebar per project dan tab detail koneksi tertaut sesuai. |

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
| D4 | Export hasil | ✅ v3.36 (BB); Markdown, XLSX, Selected v3.39.13 | 🟡 v3.39.13 | Terbuka: opsi Delimiter, NULL as, Header row. |
| D5 | Cari, sorot, ganti di tabel | ✅ v3.39.0 (BH) | ✅ v3.39.9 | Search kini muncul lewat Ctrl F atau tombol Search (OT-04). |
| D6 | Cari di seluruh database | ✅ v3.39.0 (BH) | 🟡 v3.39.10 | Isian sesuai; progres dan hasil belum dibandingkan (butuh server sungguhan). |

## Q · Query

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| Q1 | Query editor: autocomplete, run, hasil | ✅ v3.37 (BC); Open in grid v3.39.13 | ✅ v3.39.13 | Toolbar satu baris, `Ln/Col` dan jumlah statement di status bar, ringkasan dan Export sebaris dengan tab hasil. |
| Q2 | History dan snippets | ✅ v3.37 (BC) | ✅ v3.39.10 | Waktu pendek, status berwarna. |
| Q3 | Explain plan visual | ✅ v3.37 (BC) | 🟡 v3.39.13 | Terbuka: baris per node dengan kolom `rows / est.`, cost, time dan batang porsi waktu; Copy plan; label mesin di header. Tidak tersedia untuk SQL Server. |
| Q4 | Preview UPDATE/DELETE | ✅ v3.37 (BC) | 🟡 v3.39.10 | Layar preview belum dibandingkan (butuh server sungguhan). |
| Q5 | Jalankan file .sql | ✅ v3.37 (BC) | 🟡 v3.39.13 | Alur sesuai. Terbuka: info file, progres `n of m`, statement sukses digabung, statement dilewati, potongan SQL di sekitar baris gagal, ringkasan akhir. |

## S · Schema tools

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| S1 | Editor struktur tabel | ✅ v3.38 (BD) | 🟡 v3.39.13 | Satu toolbar, kolom Key, kartu Indexes dan Foreign keys. Terbuka: daftar "Referenced by". Tidak tersedia untuk SQL Server. |
| S2 | ER diagram | ✅ v3.38 (BD) | ⬜ | |
| S3 | Schema diff | ✅ v3.38 (BD) | ⬜ | Tidak tersedia untuk SQL Server. |
| S4 | Data compare dan transfer | ✅ v3.38 (BD) | ⬜ | Tidak tersedia untuk SQL Server. |
| S5 | Import CSV/Excel dan export database | ✅ v3.38 (BD) | ⬜ | Export database tidak tersedia untuk SQL Server. |

## R · Redis dan MongoDB

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| R1 | Redis browser | ✅ v3.38 (BD); daftar DB v3.39.5; Browse keys dan Command console v3.39.7 | ✅ v3.39.10 | Sesuai. |
| R2 | MongoDB workspace | ✅ v3.38 (BD); JSON berwarna v3.39.7 | ⬜ | |

## X · Keadaan khusus

| Artboard | Isi | Dibangun | Audit | Catatan dan selisih terbuka |
|---|---|---|---|---|
| X1 | Kunci production | ✅ v3.36 (BB) | 🟡 v3.39.10 | Tag dan chip sesuai; banner "Writes are locked" belum terlihat karena data tiruan tidak mengunci. |
| X2 | Gagal, memuat, kosong, error query, putus | ✅ v3.36 (BB) | ⬜ | v3.39.9: grup Tables yang gagal kini menampilkan Retry (OT-07). |
| X3 | Settings | ✅ v3.38 (BD) | ⬜ | |

## Urutan audit berikutnya

1. **Berikutnya (v3.39.14)**: bagian Advanced C3, banner production X1, lalu audit S2 sampai S5, R2, X2, X3.
2. Perapian C8 (tipe bersegmen, petunjuk tebakan), Q3 (baris per node), Q5 (log ringkas).
3. Opsi CSV di D4 (Delimiter, NULL as, Header row), "Referenced by" di S1.
4. D6, Q4, X1 dengan server sungguhan.

Rincian audit per patch: [v3.39.9](v3.39.9-kova-database-open-table.md), [v3.39.10](v3.39.10-kova-database-artboard.md), [v3.39.11](v3.39.11-kova-database-mssql.md), [v3.39.12](v3.39.12-kova-database-connections.md), [v3.39.13](v3.39.13-kova-database-data-query.md).
