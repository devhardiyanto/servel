//! Perintah `db_*`. Stub sementara: diisi oleh implementasi driver (BB).
#![allow(unused_variables)]

use super::types::*;

fn todo<T>() -> DbResult<T> {
    Err(DbError::new(DbErrorKind::Unsupported, "Not implemented yet"))
}

#[tauri::command]
pub async fn db_connections() -> DbResult<Vec<Connection>> { Ok(vec![]) }
#[tauri::command]
pub async fn db_connection_save(input: ConnectionInput, secrets: Secrets) -> DbResult<Connection> { todo() }
#[tauri::command]
pub async fn db_connection_delete(id: String) -> DbResult<()> { todo() }
#[tauri::command]
pub async fn db_connection_duplicate(id: String) -> DbResult<Connection> { todo() }
#[tauri::command]
pub async fn db_connection_test(input: ConnectionInput, secrets: Secrets) -> DbResult<TestResult> { todo() }
#[tauri::command]
pub async fn db_connect(id: String) -> DbResult<ConnectInfo> { todo() }
#[tauri::command]
pub async fn db_disconnect(id: String) -> DbResult<()> { Ok(()) }
#[tauri::command]
pub async fn db_import_scan(source: String, path: Option<String>) -> DbResult<Vec<ImportCandidate>> { todo() }
#[tauri::command]
pub async fn db_import_apply(candidates: Vec<ImportCandidate>) -> DbResult<Vec<Connection>> { todo() }
#[tauri::command]
pub async fn db_tree(id: String, path: Vec<String>) -> DbResult<Vec<TreeNode>> { todo() }
#[tauri::command]
pub async fn db_search_objects(id: String, query: String) -> DbResult<Vec<ObjectHit>> { todo() }
#[tauri::command]
pub async fn db_ddl(id: String, table: TableRef) -> DbResult<String> { todo() }
#[tauri::command]
pub async fn db_truncate(id: String, table: TableRef) -> DbResult<()> { todo() }
#[tauri::command]
pub async fn db_drop(id: String, table: TableRef) -> DbResult<()> { todo() }
#[tauri::command]
pub async fn db_rows(id: String, table: TableRef, query: RowsQuery) -> DbResult<RowsPage> { todo() }
#[tauri::command]
pub async fn db_cell(id: String, table: TableRef, key: Key, column: String) -> DbResult<CellFull> { todo() }
#[tauri::command]
pub async fn db_preview_changes(id: String, table: TableRef, changes: Vec<Change>) -> DbResult<Vec<String>> { todo() }
#[tauri::command]
pub async fn db_apply_changes(id: String, table: TableRef, changes: Vec<Change>) -> DbResult<ApplyResult> { todo() }
#[tauri::command]
pub async fn db_export(id: String, table: TableRef, options: ExportOptions) -> DbResult<ExportResult> { todo() }
#[tauri::command]
pub async fn db_lock_state(id: String) -> DbResult<LockState> { todo() }
#[tauri::command]
pub async fn db_unlock(id: String, minutes: u32) -> DbResult<LockState> { todo() }
#[tauri::command]
pub async fn db_lock(id: String) -> DbResult<LockState> { todo() }
