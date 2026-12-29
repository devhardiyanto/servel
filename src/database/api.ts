// Perintah Rust untuk Kova Database (src-tauri/src/db). File ini adalah
// kontrak antara jendela Kova Database dan backend: nama perintah, bentuk
// argumen dan hasil harus sama dengan `src-tauri/src/db/types.rs`.
import { Channel, invoke } from '@tauri-apps/api/core'

export type DbKind = 'mysql' | 'mariadb' | 'postgres' | 'sqlite' | 'redis' | 'mongodb' | 'mssql'

export interface EnvSource { kind: 'file' | 'environment'; name: string }
export interface EnvProject { id: string; name: string; path: string }
export interface EnvLine { line: number; key: string; value: string; secret: boolean; comment: boolean; usedBy: string | null }
export type EnvField = 'host' | 'port' | 'database' | 'user' | 'password' | 'url'
export type EnvKeys = Partial<Record<EnvField, string | null>>
export interface EnvOverrides {
  host?: string | null
  port?: number | null
  database?: string | null
  user?: string | null
  password?: boolean
}
export interface EnvLink { overrides?: EnvOverrides; projectId: string; source: EnvSource; keys: EnvKeys; lines: [number, number]; picks?: number[] }
export interface EnvGuess { kind: DbKind; keys: EnvKeys; name: string; production: boolean }

export interface Connection {
  id: string
  name: string
  kind: DbKind
  host: string
  port: number | null
  user: string
  /** Nama database bawaan; untuk SQLite ini path file. */
  database: string
  /** Ada password di keyring OS (nilainya tidak pernah dikirim ke UI). */
  hasPassword: boolean
  production: boolean
  /** Warna penanda di sidebar, mis. `red` untuk production. */
  color: string | null
  group: string | null
  tunnel: Tunnel | null
  tls: 'off' | 'prefer' | 'require'
  advanced?: Advanced | null
  source: 'saved' | 'linked' | 'import'
  link?: EnvLink | null
  projectId: string | null
  projectName: string | null
  envFile: string | null
  /** Versi server terakhir yang terlihat (mis. `MySQL 8.4`). */
  serverVersion: string | null
  lastUsed: number | null
}

/** Opsi lanjutan (KD-C10). `null` = bawaan Kova. */
export interface Advanced {
  /** Detik per langkah sambungan, 1 sampai 300. */
  timeoutSecs: number | null
  charset: string | null
  /** Perintah SET atau PRAGMA di setiap koneksi baru. */
  initSql: string | null
  /** SQL Server dengan SSL Require: terima sertifikat tanpa memeriksanya. */
  trustCertificate?: boolean
  /** SQL Server di Windows: masuk dengan akun Windows. */
  windowsAuth?: boolean
}

export interface Tunnel {
  kind: 'ssh'
  host: string
  port: number
  user: string
  auth: 'password' | 'key' | 'agent'
  keyPath: string | null
  /** Ada password/passphrase SSH di keyring. */
  hasSecret: boolean
}

/** Isi form New/Edit connection. `id` null untuk koneksi baru. */
export interface ConnectionInput {
  id: string | null
  name: string
  kind: DbKind
  host: string
  port: number | null
  user: string
  database: string
  production: boolean
  color: string | null
  group: string | null
  tunnel: Tunnel | null
  tls: 'off' | 'prefer' | 'require'
  advanced?: Advanced | null
  /** Koneksi manual yang ditautkan ke project (tanpa env). */
  projectId?: string | null
}

/** Rahasia dari form. `null` = pakai yang sudah ada di keyring; `''` = hapus. */
export interface Secrets { password: string | null; tunnelSecret: string | null }

export type DbErrorKind =
  | 'auth' | 'network' | 'timeout' | 'tls' | 'notFound' | 'tunnel'
  | 'keyring' | 'locked' | 'sql' | 'unsupported' | 'other'

export interface SshHost { host: string; port: number; fingerprint: string }

/** Error terstruktur dari semua perintah `db_*` (Tauri mengirimnya sebagai objek). */
export interface DbError {
  sshHost?: SshHost
  kind: DbErrorKind
  /** Satu kalimat untuk manusia. */
  message: string
  /** Pesan asli driver/server, untuk Copy details. */
  detail: string | null
  /** Langkah yang gagal saat Test: `tunnel`, `connect`, `auth`, `query`. */
  step: string | null
}

export function asDbError(e: unknown): DbError {
  if (e && typeof e === 'object' && 'kind' in e && 'message' in e) return e as DbError
  return { kind: 'other', message: String(e), detail: null, step: null }
}

export interface TestStep { step: 'tunnel' | 'dns' | 'connect' | 'auth' | 'query'; ok: boolean; ms: number }
export interface TestResult { ok: boolean; serverVersion: string | null; steps: TestStep[]; error: DbError | null }

export interface ImportCandidate {
  source: 'dbeaver' | 'navicat'
  input: ConnectionInput
  /** Password ikut terbaca dari file sumber (akan dipindah ke keyring). */
  hasPassword: boolean
  /** Sudah ada koneksi dengan host/port/user/database yang sama. */
  duplicateOf: string | null
  /** Alasan tidak bisa diimpor (tipe tidak didukung, dsb.). */
  unsupported: string | null
}

export type NodeKind =
  | 'database' | 'schema' | 'group' | 'table' | 'collection' | 'view' | 'routine' | 'trigger' | 'column' | 'index'

/** Node pohon objek; anak dimuat lazy lewat `dbTree(id, node.path)`. */
export interface TreeNode {
  /** Path dari akar, mis. `['acme_shop', 'tables', 'orders']` (Postgres: database, schema, grup, objek). */
  path: string[]
  name: string
  kind: NodeKind
  /** Teks kecil di kanan: jumlah baris perkiraan, tipe kolom, jumlah anak grup. */
  detail: string | null
  hasChildren: boolean
}

/** Alamat tabel/view. `schema` null untuk MySQL/SQLite. */
export interface TableRef { database: string; schema: string | null; name: string; kind: 'table' | 'view' }

export interface ObjectHit { table: TableRef; path: string[]; kind: NodeKind; match: string }

export interface Column {
  name: string
  /** Tipe dari server, mis. `varchar(255)`, `jsonb`. */
  type: string
  nullable: boolean
  primaryKey: boolean
  autoIncrement: boolean
  default: string | null
  /** Kolom bisa diedit di grid (tabel punya PK dan tipe didukung). */
  editable: boolean
}

/** Infinity dan NaN tidak punya bentuk di JSON; tanpa ini keduanya tiba sebagai null. */
export type NonFinite = 'Infinity' | '-Infinity' | 'NaN'
/** Nilai sel. Biner dikirim sebagai `{ binary: n }` (jumlah byte); teks panjang dipotong di `truncated`. */
export type CellValue = null | string | number | boolean | { binary: number } | { truncated: string; length: number } | { float: NonFinite }

export type FilterOp = 'eq' | 'ne' | 'lt' | 'gt' | 'le' | 'ge' | 'contains' | 'notContains' | 'starts' | 'ends' | 'null' | 'notNull' | 'in'
export interface Filter { column: string; op: FilterOp; value: string | null; /** `value` adalah Infinity atau NaN sebagai angka. Di `in`: elemen `{ float }`. */ float?: boolean }
export interface Sort { column: string; desc: boolean }

export interface RowsQuery { offset: number; limit: number; sort: Sort[]; filters: Filter[]; search?: { text: string; columns: string[]; key?: string } }

export interface RowsPage {
  columns: Column[]
  rows: CellValue[][]
  /** Sidik jari isi lengkap tiap baris, untuk mengenalinya lagi saat Export. */
  marks: string[]
  /** Jumlah total baris dengan filter; null kalau terlalu mahal dihitung. */
  total: number | null
  /** Tabel tanpa primary key: grid hanya baca. */
  readOnlyReason: string | null
  ms: number
  /** SELECT yang dijalankan, untuk baris status dan Copy SQL. */
  sql: string
}

/** Perubahan dari grid. `key` = nilai primary key baris (kolom → nilai). */
export type Change =
  | { op: 'update'; key: Record<string, CellValue>; values: Record<string, CellValue> }
  | { op: 'insert'; values: Record<string, CellValue> }
  | { op: 'delete'; key: Record<string, CellValue> }

export interface ApplyResult { affected: number; ms: number; statements: number }

export type ExportFormat = 'csv' | 'json' | 'insert' | 'markdown' | 'xlsx'
/** `delimiter` tepat satu karakter. Hanya dipakai format `csv`. */
export interface CsvOptions { delimiter: string; header: boolean; nullAs: string }
/** `marks`: baris halaman yang diekspor, dari `RowsPage.marks` (scope `page`). `columns`: nama kolom, sesuai urutannya. */
export interface ExportOptions { format: ExportFormat; scope: 'page' | 'all'; query: RowsQuery; path: string; marks?: string[]; csv?: CsvOptions; columns?: string[] }
/** `stable` false: tabel tanpa primary key dibaca bertahap, baris bisa berulang atau terlewat. */
export interface ExportResult { rows: number; bytes: number; path: string; stable: boolean }

/** Kunci production (KD-X1): tulis ke koneksi production butuh izin berbatas waktu. */
export interface LockState { production: boolean; unlockedUntil: number | null }

// Koneksi tertaut (KD-C7–C9). Pemetaan hanya membawa nama key.
export const dbEnvProjects = () => invoke<EnvProject[]>('db_env_projects')
export const dbEnvSources = (projectId: string) => invoke<EnvSource[]>('db_env_sources', { projectId })
export const dbEnvPreview = (projectId: string, source: EnvSource) => invoke<EnvLine[]>('db_env_preview', { projectId, source })
export const dbEnvGuess = (projectId: string, source: EnvSource, lines: [number, number], picks: number[] = []) =>
  invoke<EnvGuess>('db_env_guess', { projectId, source, lines, picks: picks.length ? picks : null })
export const dbEnvTest = (input: ConnectionInput, link: EnvLink, secrets: Secrets, tunnelOnly = false, trust?: SshHost) => invoke<TestResult>('db_env_test', { input, link, secrets, tunnelOnly, trust })
export const dbEnvSave = (input: ConnectionInput, link: EnvLink, secrets: Secrets) => invoke<Connection>('db_env_save', { input, link, secrets })
export const dbEnvMigrate = () => invoke<number>('db_env_migrate')

// Koneksi (KD-C1–C6)
export const dbConnections = () => invoke<Connection[]>('db_connections')
export const dbSaveConnection = (input: ConnectionInput, secrets: Secrets) => invoke<Connection>('db_connection_save', { input, secrets })
export const dbDeleteConnection = (id: string) => invoke<void>('db_connection_delete', { id })
export const dbDuplicateConnection = (id: string) => invoke<Connection>('db_connection_duplicate', { id })
export const dbTestConnection = (input: ConnectionInput, secrets: Secrets, tunnelOnly = false, trust?: SshHost) => invoke<TestResult>('db_connection_test', { input, secrets, tunnelOnly, trust })
export const dbConnect = (id: string, trust?: SshHost) => invoke<{ serverVersion: string }>('db_connect', { id, trust })
export const dbDisconnect = (id: string) => invoke<void>('db_disconnect', { id })
/** Cari file konfigurasi DBeaver/Navicat di lokasi bawaan, atau baca `path`. */
export const dbImportScan = (source: 'dbeaver' | 'navicat', path: string | null) => invoke<ImportCandidate[]>('db_import_scan', { source, path })
export const dbImportApply = (candidates: ImportCandidate[]) => invoke<Connection[]>('db_import_apply', { candidates })

// Objek (KD-O1–O3)
export const dbTree = (id: string, path: string[]) => invoke<TreeNode[]>('db_tree', { id, path })
/** Ukuran (byte data + index) dan jumlah index per tabel untuk ringkasan database. */
export interface TableStat { name: string; bytes: number | null; indexes: number }
export const dbTableStats = (id: string, path: string[]) => invoke<TableStat[]>('db_table_stats', { id, path })
export const dbSearchObjects = (id: string, query: string) => invoke<ObjectHit[]>('db_search_objects', { id, query })
export const dbDdl = (id: string, table: TableRef) => invoke<string>('db_ddl', { id, table })
export const dbTruncate = (id: string, table: TableRef) => invoke<void>('db_truncate', { id, table })
export const dbDrop = (id: string, table: TableRef) => invoke<void>('db_drop', { id, table })

// Data (KD-D1–D4)
export const dbRows = (id: string, table: TableRef, query: RowsQuery) => invoke<RowsPage>('db_rows', { id, table, query })
/** Nilai lengkap satu sel (teks panjang, JSON, biner sebagai hex/base64). */
export const dbCell = (id: string, table: TableRef, key: Record<string, CellValue>, column: string) =>
  invoke<{ text: string | null; base64: string | null; length: number }>('db_cell', { id, table, key, column })
export const dbPreviewChanges = (id: string, table: TableRef, changes: Change[]) => invoke<string[]>('db_preview_changes', { id, table, changes })
/** Semua perubahan dalam satu transaksi; gagal = rollback semua. */
export const dbApplyChanges = (id: string, table: TableRef, changes: Change[]) => invoke<ApplyResult>('db_apply_changes', { id, table, changes })
export const dbExport = (id: string, table: TableRef, options: ExportOptions) => invoke<ExportResult>('db_export', { id, table, options })

// Kunci production (KD-X1)
export const dbLockState = (id: string) => invoke<LockState>('db_lock_state', { id })
export const dbUnlock = (id: string, minutes: number) => invoke<LockState>('db_unlock', { id, minutes })
export const dbLock = (id: string) => invoke<LockState>('db_lock', { id })

// Jendela
export const dbOpenWindow = (connectionId: string | null = null) => invoke<string>('db_open_window', { connectionId })

export interface QueryStatement { sql: string; from: number; to: number; line: number }
export interface QueryResult { columns: Column[]; rows: CellValue[][]; affected: number; count: number; more: boolean; ms: number }
export interface CompletionTable { table: TableRef; columns: Column[] }

export const dbQuerySplit = (sql: string, kind: DbKind) => invoke<QueryStatement[]>('db_query_split', { sql, kind })
export const dbSchemaCompletion = (id: string, database: string) => invoke<CompletionTable[]>('db_schema_completion', { id, database })
export const dbQueryExecute = (key: string, id: string, database: string, sql: string, approval: string | null = null) =>
  invoke<QueryResult>('db_query_execute', { key, id, database, sql, approval })
export const dbQueryCancel = (key: string) => invoke<void>('db_query_cancel', { key })
export const dbQueryPage = (key: string, page: number) => invoke<CellValue[][]>('db_query_page', { key, page })
export const dbQueryExport = (key: string, path: string, format: ExportFormat, table: string, rows: number[] | null = null, csv?: CsvOptions, columns?: number[]) =>
  invoke<void>('db_query_export', { key, path, format, table, rows, csv, columns })
export const dbQueryRelease = (keys: string[]) => invoke<void>('db_query_release', { keys })

export interface QueryHistoryEntry {
  connectionId: string; database: string; sql: string; time: number; ms: number; ok: boolean; rows: number | null; error: string | null
}
export interface QuerySnippet { prefix: string; name: string; body: string; enabled: boolean }
export interface QueryPreferences {
  retention: number; snippets: QuerySnippet[]; confirmWrites: boolean; pageSize: number
  fontSize: number; tabSize: number; unlockMinutes: number; theme: 'follow' | 'dark' | 'light'
  metadataCompletion: boolean; onStart: 'tabs' | 'welcome'; remoteReadOnly: boolean; shortcuts: Record<string, string>
}

export const dbQueryHistory = (id: string | null) => invoke<QueryHistoryEntry[]>('db_query_history', { id })
export const dbQueryHistoryClear = (id: string | null) => invoke<void>('db_query_history_clear', { id })
export const dbQueryPreferences = () => invoke<QueryPreferences>('db_query_preferences')
export const dbQueryPreferencesSave = (preferences: QueryPreferences) => invoke<QueryPreferences>('db_query_preferences_save', { preferences })

export interface PlanNode {
  operation: string; relation: string | null; schema: string | null; detail: string | null; readRows: number | null; actualRows: number | null; estimatedRows: number | null
  cost: number | null; time: number | null; timeShare: number | null; fullScan: boolean; largeSort: boolean; children: PlanNode[]
}
export interface QueryPlan { nodes: PlanNode[]; raw: string; ms: number; analyzed: boolean }
export const dbQueryExplain = (key: string, id: string, database: string, sql: string, analyze: boolean) =>
  invoke<QueryPlan>('db_query_explain', { key, id, database, sql, analyze })

export interface QueryPreview {
  approval: string; reason: string | null; sql: string | null; table: string | null
  updated: string[]; deleted: boolean; data: QueryResult | null
}
export const dbQueryPreview = (key: string, id: string, database: string, sql: string) =>
  invoke<QueryPreview | null>('db_query_preview', { key, id, database, sql })
export const dbQueryPreviewRelease = (approval: string) => invoke<void>('db_query_preview_release', { approval })

export interface QueryFileProgress { index: number; line: number; sql: string; ok: boolean; error: string | null; ms: number; rows: number | null }
export interface QueryFileResult { ran: number; failed: number; next: number; stopped: boolean }
export interface QueryFileText { text: string; firstLine: number; partial: boolean }

export function dbQueryFileRun(key: string, id: string, database: string, path: string, from: number, stopOnError: boolean,
  onProgress: (entry: QueryFileProgress) => void) {
  const progress = new Channel<QueryFileProgress>(onProgress)
  return invoke<QueryFileResult>('db_query_file_run', { key, id, database, path, from, stopOnError, progress })
}
export interface QueryFileInfo { bytes: number; lines: number | null; statements: number | null }
export const dbQueryFileInfo = (id: string, path: string) => invoke<QueryFileInfo>('db_query_file_info', { id, path })
export const dbQueryFileOpen = (path: string, line: number | null) => invoke<QueryFileText>('db_query_file_open', { path, line })
export const dbQueryFileSave = (path: string, text: string) => invoke<void>('db_query_file_save', { path, text })

export interface SchemaColumn {
  name: string; dataType: string; nullable: boolean; default: string | null
  autoIncrement: boolean; primaryKey: boolean; comment: string; editable: boolean
  /** Diisi server (computed, generated, rowversion), jadi tidak bisa ditulis. */
  generated?: boolean
}
export interface SchemaIndex { name: string; columns: string[]; unique: boolean; editable: boolean }
export interface SchemaForeignKey {
  name: string; columns: string[]; targetSchema: string | null; targetTable: string; targetColumns: string[]
  onUpdate: string; onDelete: string; editable: boolean
}
export interface TableSchema { columns: SchemaColumn[]; indexes: SchemaIndex[]; foreignKeys: SchemaForeignKey[] }
export interface SchemaEdit<T> { original: string | null; value: T | null }
export interface SchemaChanges {
  /** Kolom baru → kolom di depannya (MySQL dan MariaDB). */
  after?: Record<string, string>
  columns: SchemaEdit<SchemaColumn>[]; indexes: SchemaEdit<SchemaIndex>[]; foreignKeys: SchemaEdit<SchemaForeignKey>[]
}
export interface MigrationProject { id: string; name: string }
export interface DiagramTable { table: TableRef; columns: SchemaColumn[]; foreignKeys: SchemaForeignKey[] }
export interface DiagramPosition { table: string; x: number; y: number }

export const dbStructure = (id: string, table: TableRef) => invoke<TableSchema>('db_structure', { id, table })
export interface TableInfo { engine: string | null; collation: string | null; rows: number | null; referencedBy: { table: string; columns: string[]; onDelete: string }[] }
export const dbStructureInfo = (id: string, table: TableRef) => invoke<TableInfo>('db_structure_info', { id, table })
export const dbStructurePreview = (id: string, table: TableRef, expected: TableSchema, changes: SchemaChanges) =>
  invoke<string[]>('db_structure_preview', { id, table, expected, changes })
export const dbStructureApply = (id: string, table: TableRef, expected: TableSchema, changes: SchemaChanges, reviewed: string[]) =>
  invoke<void>('db_structure_apply', { id, table, expected, changes, reviewed })
export const dbMigrationProjects = (id: string) => invoke<MigrationProject[]>('db_migration_projects', { id })
export const dbStructureMigration = (id: string, table: TableRef, expected: TableSchema, changes: SchemaChanges, projectId: string) =>
  invoke<string>('db_structure_migration', { id, table, expected, changes, projectId })
export const dbSchemaDiagram = (id: string, database: string) => invoke<DiagramTable[]>('db_schema_diagram', { id, database })
export const dbDiagramPositions = (id: string, database: string) => invoke<DiagramPosition[]>('db_diagram_positions', { id, database })
export const dbSaveDiagramPositions = (id: string, database: string, positions: DiagramPosition[]) =>
  invoke<void>('db_diagram_positions_save', { id, database, positions })
export const dbDiagramPng = (path: string, png: string) => invoke<void>('db_diagram_png', { path, png })

export * from './toolsApi'
export * from './nosqlApi'
export * from './projectApi'
