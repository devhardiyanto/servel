# Kova Database: kondisi dan peta pengetahuan

Rujukan tetap untuk siapa pun (agent atau manusia) yang melanjutkan Kova Database dari sesi lain. Aturan umum tetap di [AGENTS.md](../AGENTS.md), [coding-architecture.md](coding-architecture.md) dan [development-pattern.md](development-pattern.md); dokumen ini hanya berisi yang khusus jendela Kova Database. Perbarui bagian 1 setiap kali satu patch Kova Database dirilis.

## 1. Kondisi sekarang

Diperbarui 22 Desember 2026 bersama PR v3.39.17.

| Hal | Status |
|---|---|
| Versi rilis terakhir | v3.39.16 · [catatan rilis](releases/v3.39.16.md). v3.39.17 menunggu review · [catatan](releases/v3.39.17.md) |
| Driver | MySQL, MariaDB, PostgreSQL, SQLite, SQL Server, Redis, MongoDB |
| Artboard dibangun | 34 dari 34 (termasuk C10 Advanced) |
| Artboard diaudit terhadap aplikasi | 34 dari 34 · [checklist](tasks/kova-database-artboard-checklist.md) |
| Selisih terbuka | C8 (tipe bersegmen, petunjuk tebakan), D6 dan Q4 (belum dibandingkan), Q5 (log ringkas), R1 (Add key, Rename, Raw, Filter fields, ukuran, Flush), S1 (posisi kolom baru), X2 (artisan migrate), X3 (On start, Remote start read-only). SSL dan akun Windows SQL Server belum ada di canvas |
| SQL Server belum ada | Schema diff, data compare, transfer, dump, named instance (`host\INSTANCE`), Windows auth di macOS dan Linux |
| UAT di perangkat belum dijalankan | TC-KD-OT1 sampai OT5, AB1 sampai AB4, MS1 sampai MS5, CN1 sampai CN5, DQ1 sampai DQ5, PC1 sampai PC3, SB1 sampai SB10, MT1 sampai MT6, ME1 sampai ME8, TC-UX42 |
| Keputusan yang menunggu pemilik | Tidak ada. Backend TLS SQL Server diputuskan rustls (22 Desember 2026) |

Urutan patch berikutnya: v3.39.18 (34 artboard dibandingkan berdampingan dan selisihnya diselesaikan), v3.39.19 (schema diff, compare, transfer, dump SQL Server). Setelah itu v3.40 (Kova Editor Source Control). Urutan ini bisa diubah pemilik; ROADMAP.md yang berlaku.

## 2. Peta kode frontend (`src/database/`)

Jendela sendiri (`?view=database`), dipasang oleh `main.ts` yang menambahkan kelas `kova-db` ke `<html>`.

| Lapisan | File | Catatan |
|---|---|---|
| Shell | `DatabaseApp.vue`, `components/StatusBar.vue`, `databaseShortcuts.ts`, `databaseLayout.css` | Menu, sidebar, tab, status bar, pintasan |
| State bersama | `databaseState.ts` (objek reaktif `db`, tipe `Tab`, `Dialog`), `store.ts` (aksi: buka tab, koneksi, dialog, kunci) | Satu sumber kebenaran. `tabCommands` (Map, tidak reaktif) menyimpan perintah per tab: `refresh`, `save`, `exportData`, `dispose` |
| Kontrak backend | `api.ts`, `toolsApi.ts`, `nosqlApi.ts`, `searchApi.ts`, `projectApi.ts` | Sama persis dengan `src-tauri/src/db/types.rs` dan `types/*.rs` |
| Tab | `TableTab`, `QueryTab`, `StructureTab`, `ObjectTab`, `ConnectionTab`, `WelcomeTab`, `SearchTab`, `RedisTab`, `MongoTab`, `DiagramTab`, `FindDataTab`, `SchemaDiffTab`, `DataCompareTab`, `TransferTab`, `TabularImportTab`, `DatabaseDumpTab`, `DatabaseSettings` | Semua di `components/` |
| Composable | `components/useTableRows.ts`, `useQueryDocument.ts`, `useConnectionRows.ts`, `useSearch.ts`, `useProjectDatabase.ts` | State per tab, bukan global |
| Logika murni (dengan tes di sebelahnya) | `cells.ts`, `filterText.ts`, `exportText.ts`, `gridSource.ts`, `structureKeys.ts`, `tabPlacement.ts`, `openFlow.ts`, `envLink.ts`, `treeFormat.ts`, `historyFormat.ts`, `gridSelection.ts`, `tableSearch.ts`, `columnFilter.ts`, `redisKeys.ts`, `jsonTokens.ts`, `schemaDiagram.ts`, `mysqlTree.ts`, `schemaDiffView.ts`, `sqlTokens.ts`, `mongoCommand.ts`, `planView.ts` | Diletakkan langsung di `src/database/`, bukan `src/utils/`. Tes lama gabungan ada di `logic.test.ts` dan `query.test.ts`; util baru dapat file tes sendiri |
| Dipakai juga dari jendela utama | `useProjectDatabase.ts`, `projectDatabaseOptions.ts`, komponen tab dengan `tab.embedded` | Tab Database di Project memakai komponen yang sama |

File yang sudah dekat batas 400 baris dan **harus dipecah dulu** sebelum ditambah fitur: `store.ts` (386), `DatabaseApp.vue` (386), `QueryTab.vue` (395), `TableTab.vue` (372), `useProjectDatabase.ts` (368). Pemecahan dikerjakan sebagai commit refaktor terpisah, tanpa mengubah perilaku.

Komponen alat (KD-S3 sampai S5) berbagi `PairPicker`, `DatabasePicker`, `TargetNotice`, `SyncSql`, dan `SqlCode`, dengan CSS `bd-*` di `tools.css`. Koleksi MongoDB dipecah menjadi `MongoQuery`, `MongoEditor`, dan `MongoIndexes`.

## 3. Peta kode backend (`src-tauri/src/db/`)

| Domain | Modul |
|---|---|
| Kontrak | `types.rs`, `types/{grid,query,schema,environment,nosql}.rs` |
| Koneksi dan sesi | `session.rs`, `session/`, `store.rs` (koneksi tersimpan), `secret.rs` (keyring), `tunnel.rs` (SSH), `lock.rs` (kunci production), `errors.rs` (`DbError`) |
| Dialek dan SQL | `sql.rs`, `sql/` (pembuat SELECT, pemilihan, MSSQL), selalu berparameter |
| Katalog | `catalog.rs`, `catalog/` (completion, ddl, search, stats, mssql), `schema_catalog.rs`; metadata edit struktur SQL Server di `schema_catalog/mssql.rs` |
| Perintah grid dan koneksi | `commands.rs`, `commands/{grid,connections}.rs` |
| Query editor | `query.rs` (hasil disimpan ke file sementara per halaman), `query/`, `query_commands.rs`, `query_explain.rs` (`query_explain/showplan.rs` untuk SQL Server), `query_preview.rs`, `query_file.rs`, `query_script.rs`, `query_history.rs` |
| Export dan import | `export.rs` (CSV, JSON, INSERT, Markdown; `FileExporter`), `xlsx.rs` (XLSX streaming lewat `zip`), `import.rs`, `tabular.rs`, `db_dump.rs` |
| Schema tools | `schema.rs`, `schema/mssql.rs` (DDL T-SQL), `structure_commands.rs`, `migration.rs`, `schema_diff.rs`, `schema_diff/`, `data_move.rs`, `data_move/`, `compare_commands.rs` |
| Env project | `env_link.rs`, `env_link/`, `env_commands.rs`, `project.rs`, `project_commands.rs` |
| Driver khusus | `mssql/` (tiberius; `connect.rs` untuk TLS dan cara masuk, `plan.rs` untuk Showplan), `redis_browser.rs`, `redis_databases.rs`, `mongo_browser.rs`, `nosql_commands.rs` |
| Tes | `sqlite_tests.rs` dan `sqlite_tests/` (ujung ke ujung dengan SQLite), `nosql_tests.rs`, `mssql/live_tests.rs`, `mssql/tls_live_tests.rs`, `mssql/structure_live_tests.rs` dan `session/live_tests.rs` (`#[ignore]`, butuh server) |

Perintah baru didaftarkan di `src-tauri/src/ipc.rs`. Field baru di kontrak memakai `#[serde(default)]` atau `Option` supaya klien dan data lama tetap terbaca.

## 4. Sistem tampilan Kova Database

Kova Database **tidak** memakai komponen `Ui*` jendela utama (kecuali `PanelSplitter` dan tipe `MenuItem`). Tampilannya dibangun dari:

- **Token** yang sama dengan jendela utama: `src/assets/styles/tokens.css` (`--bg`, `--surface`, `--surface2`, `--surface3`, `--border`, `--border-strong`, `--text`, `--muted`, `--faint`, `--accent`, `--green`, `--red`, `--amber`, `--radius-*`, `--space-*`, `--font-sans`, `--font-mono`). Teks redup memakai `--faint`, bukan `--dim` (kontras terlalu rendah untuk teks).
- **Kelas bersama** di `db.css`, hanya berlaku di bawah `html.kova-db`:
  - tombol `kd-btn` (varian `sm`, `pri`, `quiet`, `danger`, `danger solid`) dan tombol ikon `kd-ib`;
  - input `kd-input`, kontrol bersegmen `kd-seg` (dengan `role="radio"` atau `aria-pressed`), toggle `kd-tog`, checkbox `kd-check`;
  - tag `kd-tag` (`warn`, `err`, `ok`), chip `kd-chip`, banner `kd-banner`, kartu `kd-card`, baris `kd-row`, pengisi `kd-sp`, teks bantu `kd-help`, teks redup `kd-faint`, `kd-mono`, `kd-kbd`;
  - dialog `kd-dlg`, `kd-dh`, `kd-dbody`, `kd-df`, `kd-scrim`; field `kd-f`; memuat `kd-spin`, `kd-skel`; kosong `kd-empty`;
  - area query `dq-*` (toolbar, hasil, ringkasan, notice, history, plan, file), struktur `st-*` (`structure.css`), diagram dan Settings `bs-*`, tools database `bd-*`.
- **Komponen milik Kova Database** di `components/`: `Modal.vue`, `ConfirmDialog.vue`, `Icon.vue` (ikon SVG sendiri), `ErrorState.vue`, `LockChip.vue`, `ProductionLockDialog.vue`, `DataGrid.vue`, serta `ContextMenu.vue` dari `src/editor/` (mendukung ikon, pintasan, judul, item `danger`).
- **CSS per komponen** besar diekstrak ke file sendiri: `tools.css` (alat schema, import, tabel `bd-grid`, tab `bd-tabs`), `components/connectionForm.css`, `components/tableTab.css`, `nosql.css`, `databaseLayout.css`.

Aturan untuk patch tampilan dan komponen baru:

1. Ubah tampilan lewat kelas bersama dan token, bukan nilai literal di tiap komponen. Ukuran huruf dan tinggi kontrol di `db.css` saat ini masih angka literal (12px, 13px, 26px, 30px); patch tampilan besar sebaiknya memindahkannya ke variabel di bawah `.kova-db` lebih dulu.
2. Komponen baru yang dipakai di dua tempat atau lebih masuk ke `src/database/components/` dengan props dan emits bertipe. Komponen yang hanya dipakai sekali tetap di komponen induk.
3. Jangan mengimpor `src/components/ui/` ke Kova Database, dan jangan memakai `kd-*` di jendela utama. Bila komponen perlu ada di kedua jendela, ekstrak logikanya ke fungsi murni bersama dan buat dua komponen tampilan.
4. Setiap layar tetap punya keadaan memuat, kosong, gagal (`ErrorState`), dan nonaktif dengan tooltip yang menjelaskan alasannya.
5. Aksi destruktif memakai `confirm()` dari `store.ts`; untuk DROP dan TRUNCATE pakai `typeText`. Tulis ke koneksi production lewat `withWriteLock`.
6. Angka di UI diformat `en-US` (`toLocaleString('en-US')`), sesuai teks UI berbahasa Inggris.
7. Desain yang sengaja berbeda dari artboard dicatat di file tugas (kolom keputusan) dan di checklist artboard.

## 5. Pola satu patch Kova Database

1. Sinkronkan branch dengan `main`, baca checklist artboard dan file tugas terakhir.
2. Audit artboard yang dituju terhadap aplikasi: buka `docs/design/artboards/KD-*.html`, lalu jalankan aplikasi di browser dengan IPC tiruan (Playwright, `window.__TAURI_INTERNALS__.invoke` diganti fungsi yang mengembalikan data contoh netral). Harness ini belum ada di repo; tulis di folder sementara dan jangan di-commit.
3. Tulis file tugas `docs/tasks/vX.Y.Z-kova-database-<topik>.md` berisi tabel temuan dengan ID berawalan dua huruf per patch (OT, AB, MS, CN, DQ, berikutnya pilih awalan baru), kolom Layar, Selisih, dan Status (Dikerjakan, Ditunda, Tidak dikerjakan, Terbuka, Sesuai).
4. Kerjakan per tanggung jawab, satu commit per item atau kelompok item. Logika baru masuk fungsi murni dengan tes.
5. Perbarui checklist artboard, `docs/testing/test-cases.md` (bagian baru `## KD · <judul> (vX.Y.Z)`, ID `TC-KD-<awalan><n>`, plus baris ringkasan), ROADMAP.md, `docs/tasks/README.md`, catatan rilis, dan bagian 1 dokumen ini.
6. Jalankan semua quality gate di AGENTS.md, buka PR, pantau CI sampai hijau.
