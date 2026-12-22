const revision = "7721965efc3acbfd364f0317840c8e3ad3866c40"
const audit = {
  "KD-C1": {
    "state": "Sesuai",
    "note": "Tab Welcome diganti tab pertama (OT-01).",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/WelcomeTab.vue",
      "src/database/store.ts"
    ]
  },
  "KD-C2": {
    "state": "Sesuai",
    "note": "Cari di header. Tipe yang direncanakan (TiDB, Oracle, Elasticsearch) belum ditampilkan.",
    "built": "v3.36 (BB); SQL Server v3.39.11",
    "files": [
      "src/database/components/ConnectionDialog.vue",
      "src/database/components/TypePicker.vue",
      "src/database/connections.ts"
    ]
  },
  "KD-C3": {
    "state": "Ada selisih",
    "note": "Kartu tes hijau saat lulus. Terbuka: bagian Advanced (timeout, charset, init SQL).",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/ConnectionForm.vue",
      "src/database/components/TestSteps.vue",
      "src-tauri/src/db/session.rs"
    ]
  },
  "KD-C4": {
    "state": "Sesuai",
    "note": "Tinggi dialog tetap.",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/ConnectionForm.vue",
      "src/database/components/SshPrompt.vue",
      "src-tauri/src/db/tunnel.rs"
    ]
  },
  "KD-C5": {
    "state": "Sesuai",
    "note": "Tab .env file digantikan alur C7.",
    "built": "v3.36 (BB); SQL Server dari DBeaver v3.39.11",
    "files": [
      "src/database/components/ImportModal.vue",
      "src-tauri/src/db/import.rs"
    ]
  },
  "KD-C6": {
    "state": "Sesuai",
    "note": "Ikon, pintasan, New query, Remove merah.",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/ConnectionTree.vue",
      "src-tauri/src/db/commands/connections.rs"
    ]
  },
  "KD-C7": {
    "state": "Sesuai",
    "note": "",
    "built": "v3.39.0 (BH); Ctrl+Klik v3.39.12",
    "files": [
      "src/database/components/EnvLinkDialog.vue",
      "src-tauri/src/db/env_commands.rs"
    ]
  },
  "KD-C8": {
    "state": "Ada selisih",
    "note": "Tabel Field, Environment key, Value now, Override sesuai. Terbuka: tipe sebagai tombol bersegmen, petunjuk \"Guessed from DB_CONNECTION\", alasan default Production.",
    "built": "v3.39.0 (BH); `sqlsrv` v3.39.11",
    "files": [
      "src/database/components/EnvMapping.vue",
      "src-tauri/src/db/env_link.rs"
    ]
  },
  "KD-C9": {
    "state": "Sesuai",
    "note": "Sidebar per project dan tab detail koneksi tertaut sesuai.",
    "built": "v3.39.0 (BH)",
    "files": [
      "src/database/components/ConnectionTree.vue",
      "src/database/components/ConnectionTab.vue",
      "src-tauri/src/db/project_commands.rs"
    ]
  },
  "KD-O1": {
    "state": "Sesuai",
    "note": "Pohon terbuka sampai Tables (OT-02), angka ~1,284, kolom size dan indexes, New query dan ER diagram.",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/ObjectTab.vue",
      "src/database/components/ConnectionTree.vue",
      "src-tauri/src/db/catalog.rs"
    ]
  },
  "KD-O2": {
    "state": "Sesuai",
    "note": "Sesuai.",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/ConnectionTree.vue",
      "src-tauri/src/db/commands/grid.rs"
    ]
  },
  "KD-O3": {
    "state": "Sesuai",
    "note": "Hasil kolom tabel.kolom, ikon per jenis.",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/SearchTab.vue",
      "src-tauri/src/db/catalog/search.rs"
    ]
  },
  "KD-D1": {
    "state": "Sesuai",
    "note": "Tab pratinjau, toolbar satu baris, Refresh, status bar, NULL rata kanan di kolom angka, pemisah ribuan desimal.",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/TableTab.vue",
      "src/database/components/DataGrid.vue",
      "src-tauri/src/db/commands/grid.rs"
    ]
  },
  "KD-D2": {
    "state": "Sesuai",
    "note": "Sesuai.",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/DataGrid.vue",
      "src/database/components/ChangesPreview.vue",
      "src-tauri/src/db/commands/grid.rs"
    ]
  },
  "KD-D3": {
    "state": "Sesuai",
    "note": "Nilai dari baris aktif, judul menu.",
    "built": "v3.36 (BB); panel Columns v3.39.5",
    "files": [
      "src/database/components/CellViewer.vue",
      "src/database/components/ColumnFilter.vue",
      "src/database/filterText.ts"
    ]
  },
  "KD-D4": {
    "state": "Ada selisih",
    "note": "Terbuka: opsi Delimiter, NULL as, Header row.",
    "built": "v3.36 (BB); Markdown, XLSX, Selected v3.39.13",
    "files": [
      "src/database/components/ExportModal.vue",
      "src-tauri/src/db/export.rs"
    ]
  },
  "KD-D5": {
    "state": "Sesuai",
    "note": "Search kini muncul lewat Ctrl F atau tombol Search (OT-04).",
    "built": "v3.39.0 (BH)",
    "files": [
      "src/database/components/TableSearch.vue",
      "src/database/tableSearch.ts"
    ]
  },
  "KD-D6": {
    "state": "Ada selisih",
    "note": "Isian sesuai; progres dan hasil belum dibandingkan (butuh server sungguhan).",
    "built": "v3.39.0 (BH)",
    "files": [
      "src/database/components/FindDataTab.vue",
      "src-tauri/src/db/find_data.rs"
    ]
  },
  "KD-Q1": {
    "state": "Sesuai",
    "note": "Toolbar satu baris, Ln/Col dan jumlah statement di status bar, ringkasan dan Export sebaris dengan tab hasil.",
    "built": "v3.37 (BC); Open in grid v3.39.13",
    "files": [
      "src/database/components/QueryTab.vue",
      "src-tauri/src/db/query_commands.rs"
    ]
  },
  "KD-Q2": {
    "state": "Sesuai",
    "note": "Waktu pendek, status berwarna.",
    "built": "v3.37 (BC)",
    "files": [
      "src/database/components/QuerySidebar.vue",
      "src-tauri/src/db/query_history.rs"
    ]
  },
  "KD-Q3": {
    "state": "Ada selisih",
    "note": "Terbuka: baris per node dengan kolom rows / est., cost, time dan batang porsi waktu; Copy plan; label mesin di header. Tidak tersedia untuk SQL Server.",
    "built": "v3.37 (BC)",
    "files": [
      "src/database/components/QueryPlanTree.vue",
      "src-tauri/src/db/query_explain.rs"
    ]
  },
  "KD-Q4": {
    "state": "Ada selisih",
    "note": "Layar preview belum dibandingkan (butuh server sungguhan).",
    "built": "v3.37 (BC)",
    "files": [
      "src/database/components/QueryTab.vue",
      "src-tauri/src/db/query_preview.rs"
    ]
  },
  "KD-Q5": {
    "state": "Ada selisih",
    "note": "Alur sesuai. Terbuka: info file, progres n of m, statement sukses digabung, statement dilewati, potongan SQL di sekitar baris gagal, ringkasan akhir.",
    "built": "v3.37 (BC)",
    "files": [
      "src/database/components/QueryFileRunner.vue",
      "src-tauri/src/db/query_file.rs"
    ]
  },
  "KD-S1": {
    "state": "Ada selisih",
    "note": "Satu toolbar, kolom Key, kartu Indexes dan Foreign keys. Terbuka: daftar \"Referenced by\". Tidak tersedia untuk SQL Server.",
    "built": "v3.38 (BD)",
    "files": [
      "src/database/components/StructureTab.vue",
      "src-tauri/src/db/structure_commands.rs"
    ]
  },
  "KD-S2": {
    "state": "Belum diaudit",
    "note": "",
    "built": "v3.38 (BD)",
    "files": [
      "src/database/components/DiagramTab.vue",
      "src/database/schemaDiagram.ts"
    ]
  },
  "KD-S3": {
    "state": "Belum diaudit",
    "note": "Tidak tersedia untuk SQL Server.",
    "built": "v3.38 (BD)",
    "files": [
      "src/database/components/SchemaDiffTab.vue",
      "src-tauri/src/db/schema_diff.rs"
    ]
  },
  "KD-S4": {
    "state": "Belum diaudit",
    "note": "Tidak tersedia untuk SQL Server.",
    "built": "v3.38 (BD)",
    "files": [
      "src/database/components/DataCompareTab.vue",
      "src/database/components/TransferTab.vue",
      "src-tauri/src/db/data_move.rs"
    ]
  },
  "KD-S5": {
    "state": "Belum diaudit",
    "note": "Export database tidak tersedia untuk SQL Server.",
    "built": "v3.38 (BD)",
    "files": [
      "src/database/components/TabularImportTab.vue",
      "src/database/components/DatabaseDumpTab.vue",
      "src-tauri/src/db/tabular.rs"
    ]
  },
  "KD-R1": {
    "state": "Sesuai",
    "note": "Sesuai.",
    "built": "v3.38 (BD); daftar DB v3.39.5; Browse keys dan Command console v3.39.7",
    "files": [
      "src/database/components/RedisTab.vue",
      "src/database/components/RedisKeyTree.vue",
      "src-tauri/src/db/redis_browser.rs"
    ]
  },
  "KD-R2": {
    "state": "Belum diaudit",
    "note": "",
    "built": "v3.38 (BD); JSON berwarna v3.39.7",
    "files": [
      "src/database/components/MongoTab.vue",
      "src/database/components/JsonView.vue",
      "src-tauri/src/db/mongo_browser.rs"
    ]
  },
  "KD-X1": {
    "state": "Ada selisih",
    "note": "Tag dan chip sesuai; banner \"Writes are locked\" belum terlihat karena data tiruan tidak mengunci.",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/LockChip.vue",
      "src/database/components/ProductionLockDialog.vue",
      "src-tauri/src/db/lock.rs"
    ]
  },
  "KD-X2": {
    "state": "Belum diaudit",
    "note": "v3.39.9: grup Tables yang gagal kini menampilkan Retry (OT-07).",
    "built": "v3.36 (BB)",
    "files": [
      "src/database/components/ErrorState.vue",
      "src-tauri/src/db/errors.rs"
    ]
  },
  "KD-X3": {
    "state": "Belum diaudit",
    "note": "",
    "built": "v3.38 (BD)",
    "files": [
      "src/database/components/DatabaseSettings.vue",
      "src/database/databaseShortcuts.ts"
    ]
  }
}
