// Perintah Rust untuk Kova Database (src-tauri/src/db). File ini adalah
// kontrak antara jendela Kova Database dan backend: nama perintah, bentuk
// argumen dan hasil harus sama dengan `src-tauri/src/db/types.rs`.
import { Channel, invoke } from '@tauri-apps/api/core'

export type DbKind = 'mysql' | 'mariadb' | 'postgres' | 'sqlite' | 'redis' | 'mongodb'

export interface EnvSource { kind: 'file' | 'environment'; name: string }
export interface EnvProject { id: string; name: string }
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
export interface EnvLink { overrides?: EnvOverrides; projectId: string; source: EnvSource; keys: EnvKeys; lines: [number, number] }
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
  source: 'saved' | 'linked' | 'import'
  link?: EnvLink | null
  projectId: string | null
  projectName: string | null
  envFile: string | null
  /** Versi server terakhir yang terlihat (mis. `MySQL 8.4`). */
  serverVersion: string | null
  lastUsed: number | null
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

/** Nilai sel. Biner dikirim sebagai `{ binary: n }` (jumlah byte); teks panjang dipotong di `truncated`. */
export type CellValue = null | string | number | boolean | { binary: number } | { truncated: string; length: number }

export type FilterOp = 'eq' | 'ne' | 'lt' | 'gt' | 'le' | 'ge' | 'contains' | 'notContains' | 'starts' | 'ends' | 'null' | 'notNull' | 'in'
export interface Filter { column: string; op: FilterOp; value: string | null }
export interface Sort { column: string; desc: boolean }

export interface RowsQuery { offset: number; limit: number; sort: Sort[]; filters: Filter[]; search?: { text: string; columns: string[]; key?: string } }

export interface RowsPage {
  columns: Column[]
  rows: CellValue[][]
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

export type ExportFormat = 'csv' | 'json' | 'insert'
export interface ExportOptions { format: ExportFormat; scope: 'page' | 'all'; query: RowsQuery; path: string }
export interface ExportResult { rows: number; bytes: number; path: string }

/** Kunci production (KD-X1): tulis ke koneksi production butuh izin berbatas waktu. */
export interface LockState { production: boolean; unlockedUntil: number | null }

// Koneksi tertaut (KD-C7–C9). Pemetaan hanya membawa nama key.
export const dbEnvProjects = () => invoke<EnvProject[]>('db_env_projects')
export const dbEnvSources = (projectId: string) => invoke<EnvSource[]>('db_env_sources', { projectId })
export const dbEnvPreview = (projectId: string, source: EnvSource) => invoke<EnvLine[]>('db_env_preview', { projectId, source })
export const dbEnvGuess = (projectId: string, source: EnvSource, lines: [number, number]) =>
  invoke<EnvGuess>('db_env_guess', { projectId, source, lines })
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
export const dbQueryExport = (key: string, path: string, format: ExportFormat, table: string) =>
  invoke<void>('db_query_export', { key, path, format, table })
export const dbQueryRelease = (keys: string[]) => invoke<void>('db_query_release', { keys })

export interface QueryHistoryEntry {
  connectionId: string; database: string; sql: string; time: number; ms: number; ok: boolean; rows: number | null
}
export interface QuerySnippet { prefix: string; body: string; enabled: boolean }
export interface QueryPreferences {
  retention: number; snippets: QuerySnippet[]; confirmWrites: boolean; pageSize: number
  fontSize: number; tabSize: number; unlockMinutes: number; theme: 'follow' | 'dark' | 'light'
  metadataCompletion: boolean; shortcuts: Record<string, string>
}

export const dbQueryHistory = (id: string | null) => invoke<QueryHistoryEntry[]>('db_query_history', { id })
export const dbQueryHistoryClear = (id: string | null) => invoke<void>('db_query_history_clear', { id })
export const dbQueryPreferences = () => invoke<QueryPreferences>('db_query_preferences')
export const dbQueryPreferencesSave = (preferences: QueryPreferences) => invoke<QueryPreferences>('db_query_preferences_save', { preferences })

export interface PlanNode {
  operation: string; relation: string | null; schema: string | null; actualRows: number | null; estimatedRows: number | null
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
export const dbQueryFileOpen = (path: string, line: number | null) => invoke<QueryFileText>('db_query_file_open', { path, line })
export const dbQueryFileSave = (path: string, text: string) => invoke<void>('db_query_file_save', { path, text })

export interface SchemaColumn {
  name: string; dataType: string; nullable: boolean; default: string | null
  autoIncrement: boolean; primaryKey: boolean; comment: string; editable: boolean
}
export interface SchemaIndex { name: string; columns: string[]; unique: boolean; editable: boolean }
export interface SchemaForeignKey {
  name: string; columns: string[]; targetSchema: string | null; targetTable: string; targetColumns: string[]
  onUpdate: string; onDelete: string; editable: boolean
}
export interface TableSchema { columns: SchemaColumn[]; indexes: SchemaIndex[]; foreignKeys: SchemaForeignKey[] }
export interface SchemaEdit<T> { original: string | null; value: T | null }
export interface SchemaChanges {
  columns: SchemaEdit<SchemaColumn>[]; indexes: SchemaEdit<SchemaIndex>[]; foreignKeys: SchemaEdit<SchemaForeignKey>[]
}
export interface MigrationProject { id: string; name: string }
export interface DiagramTable { table: TableRef; columns: SchemaColumn[]; foreignKeys: SchemaForeignKey[] }
export interface DiagramPosition { table: string; x: number; y: number }

export const dbStructure = (id: string, table: TableRef) => invoke<TableSchema>('db_structure', { id, table })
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

export interface DatabaseTarget { connectionId: string; database: string }
export interface DatabasePair { source: DatabaseTarget; target: DatabaseTarget }
export interface TablePair { source: TableRef; target: TableRef }
export type Difference = 'added' | 'removed' | 'changed' | 'same'
export interface ColumnDifference {
  name: string; source: SchemaColumn | null; target: SchemaColumn | null; mappedType: string | null; status: Difference
}
export interface SchemaDifference {
  id: string; object: TableRef; status: Difference; columns: ColumnDifference[]; details: string[]; blocked: string | null
}
export interface SqlReview { statements: string[]; fingerprint: string }
export interface DataCompareInput { pair: DatabasePair; tables: TablePair; sourceKey: string; targetKey: string }
export interface DataCellDifference { column: string; source: CellValue; target: CellValue }
export interface DataRowDifference { key: CellValue; status: Difference; cells: DataCellDifference[] }
export interface DataComparison { rows: DataRowDifference[]; sourceOnly: number; targetOnly: number; different: number; same: number; skippedColumns: string[] }
export interface ColumnMapping { source: string; target: string | null }
export type TransferMode = 'append' | 'skipExisting' | 'updateByKey' | 'replace'
export interface TransferTable { tables: TablePair; columns: ColumnMapping[]; mode: TransferMode }
export interface TransferProgress { table: string; processed: number; state: 'running' | 'done' }
export interface TransferSummary { tables: number; rows: number; stopped: boolean }
export interface ImportOptions {
  path: string; sheet: string | null; header: boolean; dateFormat: 'iso' | 'dmy' | 'mdy'; decimalFormat: 'dot' | 'comma'
  mapping: (string | null)[]
}
export interface ImportIssue { row: number; message: string }
export interface ImportSample { row: number; values: string[] }
export interface ImportReview {
  headers: string[]; sheets: string[]; sheet: string | null; mapping: (string | null)[]; sample: ImportSample[]
  issues: ImportIssue[]; valid: number; invalid: number; fingerprint: string
}
export type DumpMode = 'structure' | 'data' | 'both'
export interface DumpResult { tables: number; rows: number }

export const dbDatabaseTables = (target: DatabaseTarget, includeViews = false) => invoke<TableRef[]>('db_database_tables', { target, includeViews })
export const dbSchemaDiff = (input: DatabasePair) => invoke<SchemaDifference[]>('db_schema_diff', { input })
export const dbSchemaSyncPreview = (input: DatabasePair, selected: string[]) => invoke<SqlReview>('db_schema_sync_preview', { input, selected })
export const dbSchemaSyncApply = (input: DatabasePair, selected: string[], fingerprint: string) =>
  invoke<number>('db_schema_sync_apply', { input, selected, fingerprint })
export const dbDataCompare = (input: DataCompareInput) => invoke<DataComparison>('db_data_compare', { input })
export const dbDataSyncPreview = (input: DataCompareInput, remove: boolean) => invoke<SqlReview>('db_data_sync_preview', { input, delete: remove })
export const dbDataSyncApply = (input: DataCompareInput, remove: boolean, fingerprint: string) =>
  invoke<number>('db_data_sync_apply', { input, delete: remove, fingerprint })
export const dbTransfer = (key: string, input: DatabasePair, tables: TransferTable[], onProgress: (entry: TransferProgress) => void) =>
  invoke<TransferSummary>('db_transfer', { key, input, tables, progress: new Channel<TransferProgress>(onProgress) })
export const dbTabularPreview = (target: DatabaseTarget, table: TableRef, options: ImportOptions) =>
  invoke<ImportReview>('db_tabular_preview', { target, table, options })
export const dbTabularApply = (target: DatabaseTarget, table: TableRef, options: ImportOptions, fingerprint: string, skipInvalid: boolean) =>
  invoke<number>('db_tabular_apply', { target, table, options, fingerprint, skipInvalid })
export const dbTabularErrors = (target: DatabaseTarget, table: TableRef, options: ImportOptions, path: string) =>
  invoke<void>('db_tabular_errors', { target, table, options, path })
export const dbDatabaseDump = (target: DatabaseTarget, path: string, mode: DumpMode) =>
  invoke<DumpResult>('db_database_dump', { target, path, mode })

export interface RedisKey { token: string; name: string; kind: string }
export interface RedisScan { cursor: string; keys: RedisKey[] }
export interface RedisKeyValue { kind: string; ttl: number | null; length: number; partial: boolean; data: unknown }

export const dbRedisScan = (id: string, cursor: string, pattern: string) =>
  invoke<RedisScan>('db_redis_scan', { id, cursor, pattern })
export const dbRedisValue = (id: string, token: string) =>
  invoke<RedisKeyValue>('db_redis_value', { id, token })
export const dbRedisExpiry = (id: string, token: string, seconds: number | null) =>
  invoke<void>('db_redis_expiry', { id, token, seconds })
export const dbRedisDelete = (id: string, tokens: string[]) =>
  invoke<number>('db_redis_delete', { id, tokens })
export const dbRedisConsole = (id: string, input: string) =>
  invoke<unknown>('db_redis_console', { id, input })

export interface MongoCollection { database: string; name: string }
export interface MongoFind { filter: string; sort: string; projection: string; offset: number; limit: number }
export interface MongoPage { documents: string[]; hasMore: boolean }
export interface MongoDiagnostic { message: string; line: number; column: number }
export interface MongoValidation { validator: string; level: string; action: string }
export interface MongoIndexInput { keys: string; name: string; unique: boolean }

export const dbMongoFormat = (input: string) => invoke<string>('db_mongo_format', { input })
export const dbMongoValidate = (input: string) => invoke<MongoDiagnostic | null>('db_mongo_validate', { input })
export const dbMongoFind = (id: string, target: MongoCollection, request: MongoFind) =>
  invoke<MongoPage>('db_mongo_find', { id, target, request })
export const dbMongoGet = (id: string, target: MongoCollection, key: string) =>
  invoke<string>('db_mongo_get', { id, target, key })
export const dbMongoSave = (id: string, target: MongoCollection, original: string | null, input: string) =>
  invoke<void>('db_mongo_save', { id, target, original, input })
export const dbMongoDelete = (id: string, target: MongoCollection, key: string) =>
  invoke<void>('db_mongo_delete', { id, target, key })
export const dbMongoIndexes = (id: string, target: MongoCollection) =>
  invoke<string[]>('db_mongo_indexes', { id, target })
export const dbMongoCreateIndex = (id: string, target: MongoCollection, request: MongoIndexInput) =>
  invoke<void>('db_mongo_create_index', { id, target, request })
export const dbMongoDropIndex = (id: string, target: MongoCollection, name: string) =>
  invoke<void>('db_mongo_drop_index', { id, target, name })
export const dbMongoValidation = (id: string, target: MongoCollection) =>
  invoke<MongoValidation>('db_mongo_validation', { id, target })

export interface ProjectDatabase {
  connection: Connection | null
  environment: string
  stores: ('sql' | 'redis' | 'mongodb')[]
  sources: { key: string; source: string; value: string | null }[]
  remote: boolean
  historyId: string | null
  guarded: boolean
}
export const dbProjectDatabasePrepare = (projectId: string, connectionId: string | null) =>
  invoke<ProjectDatabase>('db_project_database_prepare', { projectId, connectionId })
export const dbProjectDatabaseUnlock = (id: string, confirmation: string) =>
  invoke<void>('db_project_database_unlock', { id, confirmation })
export const dbProjectDatabaseClose = (id: string) =>
  invoke<void>('db_project_database_close', { id })
export const dbProjectDatabaseWindow = (id: string) =>
  invoke<string>('db_project_database_window', { id })
export const dbProjectDatabaseModel = (projectId: string, table: string) =>
  invoke<string | null>('db_project_database_model', { projectId, table })
export const dbProjectDatabaseExplain = (id: string, database: string, sql: string, bindings: unknown[]) =>
  invoke<QueryPlan>('db_project_database_explain', { id, database, sql, bindings })

export const dbProjectQueryDraft = (projectId: string, connectionId: string, sql: string | null = null) =>
  invoke<string>('db_project_query_draft', { projectId, environment: null, connectionId, sql })
