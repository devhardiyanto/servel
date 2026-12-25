// Perintah Rust untuk alat antar database: schema diff, data compare,
// transfer, import CSV/Excel, dan export database.
import { Channel, invoke } from '@tauri-apps/api/core'
import type { CellValue, SchemaColumn, TableRef } from './api'

export interface DatabaseTarget { connectionId: string; database: string }
export interface DatabasePair { source: DatabaseTarget; target: DatabaseTarget }
export interface TablePair { source: TableRef; target: TableRef }
export type Difference = 'added' | 'removed' | 'changed' | 'same'
export interface ColumnDifference {
  name: string; source: SchemaColumn | null; target: SchemaColumn | null; mappedType: string | null; status: Difference
}
/** Index atau foreign key yang berbeda; `source` dan `target` ringkasan kolomnya. */
export interface KeyDifference { kind: 'index' | 'foreignKey'; name: string; source: string | null; target: string | null; status: Difference }
export interface SchemaDifference {
  id: string; object: TableRef; status: Difference; columns: ColumnDifference[]; details: string[]; keys: KeyDifference[]; blocked: string | null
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
export interface ImportIssue { row: number; message: string; column: number | null }
export interface ImportSample { row: number; values: string[] }
export interface ImportReview {
  headers: string[]; sheets: string[]; sheet: string | null; mapping: (string | null)[]; sample: ImportSample[]
  issues: ImportIssue[]; valid: number; invalid: number; fingerprint: string
}
export type DumpMode = 'structure' | 'data' | 'both'
export interface DumpResult { tables: number; rows: number; skipped: string[] }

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
