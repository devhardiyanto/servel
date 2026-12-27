//! Perintah Tauri editor SQL, riwayat, preview, dan skrip.
use super::{blocking, check_write, open_target, resolve, session, all_connections, DbState};
use crate::db::{catalog, query, query_history, query_script, sql::{self, Dialect}, store, types::*};
use crate::db::{lock, query_explain, query_file, query_preview};
use crate::db::session::{Pool, Session};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, State};

fn dialect(kind: DbKind) -> DbResult<Dialect> {
    Dialect::of(kind).ok_or_else(|| DbError::new(DbErrorKind::Unsupported, "Choose a SQL connection."))
}

pub(in crate::db) async fn query_session(app: &AppHandle, state: &DbState, id: &str, database: &str) -> DbResult<Arc<Session>> {
    if database.is_empty() { return session(app, state, id).await; }
    let mut conn = resolve(app, id)?;
    if conn.kind == DbKind::Postgres && database != conn.database {
        conn.database = database.into();
        return Ok(Arc::new(open_target(app, conn, &mut vec![], None).await?));
    }
    session(app, state, id).await
}

#[tauri::command]
pub fn db_query_split(sql: String, kind: DbKind) -> DbResult<Vec<QueryStatement>> {
    query_script::split(sql.strip_prefix('\u{feff}').map(|rest| format!("   {rest}")).as_deref().unwrap_or(&sql), dialect(kind)?)
}

#[tauri::command]
pub async fn db_schema_completion(app: AppHandle, state: State<'_, DbState>, id: String, database: String) -> DbResult<Vec<CompletionTable>> {
    let s = query_session(&app, &state, &id, &database).await?;
    catalog::completion(&s, &database).await
}

pub(in crate::db) struct QueryJob<'a> {
    state: &'a DbState,
    key: &'a str,
    pub(in crate::db) stop: Arc<query::Stop>,
}

impl<'a> QueryJob<'a> {
    pub(in crate::db) fn start(state: &'a DbState, key: &'a str) -> DbResult<Self> {
        let mut jobs = state.query_jobs.lock().map_err(query::io)?;
        if jobs.contains_key(key) {
            return Err(DbError::new(DbErrorKind::Other, "This query is already running."));
        }
        let stop = Arc::new(query::Stop::default());
        jobs.insert(key.into(), stop.clone());
        Ok(Self { state, key, stop })
    }
}

impl Drop for QueryJob<'_> {
    fn drop(&mut self) {
        if let Ok(mut jobs) = self.state.query_jobs.lock() { jobs.remove(self.key); }
    }
}

#[tauri::command]
pub fn db_query_cancel(state: State<'_, DbState>, key: String) -> DbResult<()> {
    if let Some(job) = state.query_jobs.lock().map_err(query::io)?.get(&key) { job.request(); }
    Ok(())
}

fn validate_query(sql: &str, d: Dialect) -> DbResult<()> {
    // Routines sent via MySQL's prepared protocol may contain their own
    // statement separators. That protocol rejects stacked top-level SQL.
    if sql.is_empty() || sql.len() > query_script::MAX_STATEMENT ||
        d != Dialect::Mysql && query_script::split(sql, d)?.len() != 1 {
        return Err(DbError::new(DbErrorKind::Sql, "Provide one SQL statement up to 8 MB."));
    }
    if matches!(query::keyword(sql).as_str(), "BEGIN" | "COMMIT" | "END" | "ROLLBACK" | "SAVEPOINT" | "RELEASE" | "START") {
        return Err(DbError::new(DbErrorKind::Unsupported, "Explicit transaction control is unavailable in query tabs."));
    }
    Ok(())
}

#[tauri::command]
pub async fn db_query_execute(app: AppHandle, state: State<'_, DbState>, key: String, id: String, database: String, sql: String, approval: Option<String>) -> DbResult<QueryResult> {
    let job = QueryJob::start(&state, &key)?;
    let conn = resolve(&app, &id)?;
    let d = dialect(conn.kind)?;
    validate_query(&sql, d)?;
    let read_only = conn.production && query::read_candidate(d, &sql);
    if !read_only { check_write(&app, &state, &id)?; }
    let s = query_session(&app, &state, &id, &database).await?;
    if !read_only { check_write(&app, &state, &id)?; }
    let prefs = {
        let _lock = state.history_file.lock().map_err(query::io)?;
        query_history::preferences(&query_data(&app)?)?
    };
    let expected = if let Some(token) = approval {
        take_approval(&state, &token, &id, &database, &sql)?
    } else {
        if query_preview::confirm_write(d, &sql) && (prefs.confirm_writes || id.starts_with(super::super::project::TAB_PREFIX)) {
            return Err(DbError::new(DbErrorKind::Sql, "Preview and confirm this write before running it."));
        }
        None
    };
    let time = lock::now_ms();
    let started = Instant::now();
    let execution = s.execute_query(query::Run { database: &database, sql: &sql, read_only,
        transaction: expected.is_some(), expected, rollback: false, retain: true, page_size: prefs.page_size }, &job.stop).await;
    record_query(&app, &state, &id, &database, &sql, time, started, &execution);
    let out = execution?;
    let result = out.result.clone();
    state.query_results.lock().map_err(query::io)?.insert(key.clone(), Arc::new(out));
    Ok(result)
}

fn query_result(state: &DbState, key: &str) -> DbResult<Arc<query::StoredResult>> {
    state.query_results.lock().map_err(query::io)?.get(key).cloned()
        .ok_or_else(|| DbError::new(DbErrorKind::NotFound, "This result is no longer available."))
}

#[tauri::command]
pub async fn db_query_page(state: State<'_, DbState>, key: String, page: usize) -> DbResult<Vec<Vec<CellValue>>> {
    let result = query_result(&state, &key)?;
    blocking(move || result.page(page)).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn db_query_export(state: State<'_, DbState>, key: String, path: String, format: ExportFormat, table: String, rows: Option<Vec<u64>>, csv: Option<CsvOptions>, columns: Option<Vec<usize>>) -> DbResult<()> {
    let result = query_result(&state, &key)?;
    blocking(move || result.export(std::path::Path::new(&path), format, &table, &rows, &csv.unwrap_or_default(), &columns)).await
}

#[tauri::command]
pub fn db_query_release(state: State<'_, DbState>, keys: Vec<String>) -> DbResult<()> {
    let mut results = state.query_results.lock().map_err(query::io)?;
    for key in keys { results.remove(&key); }
    Ok(())
}

pub(super) fn query_data(app: &AppHandle) -> DbResult<std::path::PathBuf> {
    Ok(app.path().app_data_dir().map_err(query::io)?.join("database-query"))
}

#[allow(clippy::too_many_arguments)]
fn record_query(app: &AppHandle, state: &DbState, id: &str, database: &str, sql: &str, time: i64, started: Instant, result: &DbResult<query::StoredResult>) {
    let connection_id = if id.starts_with(super::super::project::TAB_PREFIX) {
        let Some(tab) = state.project_tabs.lock().ok().and_then(|tabs| tabs.get(id).cloned()) else { return };
        tab.linked_id
    } else { id.into() };
    let entry = QueryHistoryEntry {
        connection_id, database: database.into(), sql: sql.into(), time,
        ms: started.elapsed().as_millis() as u64, ok: result.is_ok(),
        rows: result.as_ref().ok().map(|out| if out.result.columns.is_empty() { out.result.affected } else { out.result.count }),
        error: result.as_ref().err().map(|e| e.detail.as_deref().unwrap_or(&e.message).chars().take(300).collect()),
    };
    let recorded = (|| {
        let _lock = state.history_file.lock().map_err(query::io)?;
        query_history::append(&query_data(app)?, entry)
    })();
    let _ = app.emit_to("kova-db", "kova-db-query-history-changed", recorded.err());
}

fn history_ids(app: &AppHandle, id: Option<String>) -> DbResult<Vec<String>> {
    match id {
        Some(id) => { resolve(app, &id)?; Ok(vec![id]) }
        None => Ok(all_connections(app)?.into_iter().map(|c| c.id).collect()),
    }
}

#[tauri::command]
pub async fn db_query_history(app: AppHandle, state: State<'_, DbState>, id: Option<String>) -> DbResult<Vec<QueryHistoryEntry>> {
    let ids = history_ids(&app, id)?;
    let _lock = state.history_file.lock().map_err(query::io)?;
    query_history::list(&query_data(&app)?, &ids)
}

#[tauri::command]
pub async fn db_query_history_clear(app: AppHandle, state: State<'_, DbState>, id: Option<String>) -> DbResult<()> {
    let ids = history_ids(&app, id)?;
    let _lock = state.history_file.lock().map_err(query::io)?;
    query_history::clear(&query_data(&app)?, &ids)
}

#[tauri::command]
pub fn db_query_preferences(app: AppHandle, state: State<'_, DbState>) -> DbResult<QueryPreferences> {
    let _lock = state.history_file.lock().map_err(query::io)?;
    query_history::preferences(&query_data(&app)?)
}

#[tauri::command]
pub fn db_query_preferences_save(app: AppHandle, state: State<'_, DbState>, preferences: QueryPreferences) -> DbResult<QueryPreferences> {
    let _lock = state.history_file.lock().map_err(query::io)?;
    query_history::set_preferences(&query_data(&app)?, preferences)
}

#[tauri::command]
pub async fn db_query_explain(app: AppHandle, state: State<'_, DbState>, key: String, id: String, database: String, sql: String, analyze: bool) -> DbResult<QueryPlan> {
    let job = QueryJob::start(&state, &key)?;
    let conn = resolve(&app, &id)?;
    let d = dialect(conn.kind)?;
    validate_query(&sql, d)?;
    let first = query::keyword(&sql);
    if !matches!(first.as_str(), "SELECT" | "WITH" | "INSERT" | "UPDATE" | "DELETE" | "REPLACE" | "MERGE") ||
        query_script::split(&sql, d)?.len() != 1 {
        return Err(DbError::new(DbErrorKind::Unsupported, "Explain supports one SELECT or data modification statement."));
    }
    let safe_select = query::read_candidate(d, &sql);
    let analyze = analyze && d != Dialect::Sqlite && (!conn.production || safe_select);
    let s = query_session(&app, &state, &id, &database).await?;
    let rollback = analyze && !safe_select;
    if rollback { check_write(&app, &state, &id)?; }
    // Rencana SQL Server datang lewat opsi sesi, bukan awalan EXPLAIN, jadi tidak masuk riwayat.
    if let Pool::Ms(pool) = &s.pool {
        let started = Instant::now();
        let plans = tokio::select! {
            biased;
            _ = job.stop.clone().wait() => return Err(query::canceled()),
            plans = pool.showplan(&database, &sql, analyze) => plans?,
        };
        return query_explain::showplan::parse(&plans, started.elapsed().as_millis() as u64, analyze);
    }
    let prefix = match (d, analyze, s.is_mariadb()) {
        (Dialect::Mssql, _, _) => unreachable!("dijawab lewat showplan"),
        (Dialect::Sqlite, _, _) => "EXPLAIN QUERY PLAN",
        (Dialect::Postgres, true, _) => "EXPLAIN (ANALYZE, BUFFERS, VERBOSE, FORMAT JSON)",
        (Dialect::Postgres, false, _) => "EXPLAIN (VERBOSE, FORMAT JSON)",
        (Dialect::Mysql, true, true) => "ANALYZE FORMAT=JSON",
        (Dialect::Mysql, true, _) => "EXPLAIN ANALYZE",
        (Dialect::Mysql, false, _) => "EXPLAIN FORMAT=JSON",
    };
    let statement = format!("{prefix} {sql}");
    let time = lock::now_ms();
    let started = Instant::now();
    let result = s.execute_query(query::Run { database: &database, sql: &statement, read_only: !rollback,
        transaction: rollback, expected: None, rollback, retain: false, page_size: query::PAGE }, &job.stop).await;
    record_query(&app, &state, &id, &database, &statement, time, started, &result);
    let out = result?;
    query_explain::parse(d, &out.result.rows, out.result.ms, analyze)
}

pub(super) struct Approval {
    id: String,
    database: String,
    sql: String,
    expected: Option<u64>,
    created: Instant,
}

fn take_approval(state: &DbState, token: &str, id: &str, database: &str, sql: &str) -> DbResult<Option<u64>> {
    let mut approvals = state.query_approvals.lock().map_err(query::io)?;
    let approval = approvals.remove(token).filter(|approval| approval.id == id && approval.database == database &&
        approval.sql == sql && approval.created.elapsed() < std::time::Duration::from_secs(900));
    approval.map(|a| a.expected).ok_or_else(|| DbError::new(DbErrorKind::Sql, "The preview expired or the statement changed. Preview this write again."))
}

#[tauri::command]
pub fn db_query_preview_release(state: State<'_, DbState>, approval: String) -> DbResult<()> {
    state.query_approvals.lock().map_err(query::io)?.remove(&approval);
    Ok(())
}

#[tauri::command]
pub async fn db_query_preview(app: AppHandle, state: State<'_, DbState>, key: String, id: String, database: String, sql: String) -> DbResult<Option<QueryPreview>> {
    let conn = resolve(&app, &id)?;
    let d = dialect(conn.kind)?;
    if !query_preview::confirm_write(d, &sql) { return Ok(None); }
    validate_query(&sql, d)?;
    let job = QueryJob::start(&state, &key)?;
    let approval = store::new_id();
    let mut preview = QueryPreview { approval: approval.clone(), reason: None, sql: None, table: None, updated: vec![], deleted: false, data: None };
    match query_preview::convert(d, &sql) {
        Ok(plan) => {
            let s = query_session(&app, &state, &id, &database).await?;
            let can_preview = if d == Dialect::Mysql {
                // A rollback cannot undo writes to nontransactional MySQL tables.
                let db = plan.schema.as_deref().filter(|s| !s.is_empty()).unwrap_or(if database.is_empty() { &s.conn.database } else { &database });
                let q = sql::Stmt {
                    sql: "SELECT ENGINE FROM information_schema.TABLES WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?".into(),
                    display: String::new(), params: vec![sql::Param::Text(db.into()), sql::Param::Text(plan.table.clone())],
                };
                s.query_text(&q).await?.first().and_then(|r| r.first()?.as_deref()).is_some_and(|s| s.eq_ignore_ascii_case("InnoDB"))
            } else { true };
            if can_preview {
                let result = s.execute_query(query::Run { database: &database, sql: &plan.sql, read_only: true,
                    transaction: false, expected: None, rollback: false, retain: false, page_size: query::PAGE }, &job.stop).await;
                match result {
                    Ok(result) => {
                        preview.sql = Some(plan.sql);
                        preview.table = Some(plan.table);
                        preview.updated = plan.updated;
                        preview.deleted = plan.deleted;
                        preview.data = Some(result.result);
                    }
                    Err(e) if job.stop.stopped() => return Err(e),
                    Err(e) => preview.reason = Some(format!("Preview failed. {}", e.detail.unwrap_or(e.message))),
                }
            } else {
                preview.reason = Some("Kova could not verify a transactional target table. Confirm to run without a preview.".into());
            }
        }
        Err(reason) => preview.reason = Some(reason.into()),
    }
    let mut approvals = state.query_approvals.lock().map_err(query::io)?;
    approvals.retain(|_, approval| approval.created.elapsed() < std::time::Duration::from_secs(900));
    if approvals.len() >= 64 {
        return Err(DbError::new(DbErrorKind::Other, "Close an open write preview before starting another."));
    }
    approvals.insert(approval, Approval { id, database, sql, expected: preview.data.as_ref().map(|data| data.count), created: Instant::now() });
    Ok(Some(preview))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn db_query_file_run(app: AppHandle, state: State<'_, DbState>, key: String, id: String, database: String,
    path: String, from: usize, stop_on_error: bool, progress: tauri::ipc::Channel<QueryFileProgress>) -> DbResult<QueryFileResult> {
    let job = QueryJob::start(&state, &key)?;
    let conn = resolve(&app, &id)?;
    let d = dialect(conn.kind)?;
    check_write(&app, &state, &id)?;
    let script = query_file::Script::open(std::path::Path::new(&path), d)?;
    let s = query_session(&app, &state, &id, &database).await?;
    let mut conn = s.query_connection(&database).await?;
    let run = query_file::run(script, &mut conn, &job.stop, from, stop_on_error,
        || check_write(&app, &state, &id),
        |status, sql, time, started, result| {
            if !sql.is_empty() { record_query(&app, &state, &id, &database, sql, time, started, result); }
            progress.send(status).map_err(query::io)
        }).await;
    conn.clean_up().await;
    run
}

#[tauri::command]
pub async fn db_query_file_info(app: AppHandle, id: String, path: String) -> DbResult<QueryFileInfo> {
    let d = dialect(resolve(&app, &id)?.kind)?;
    blocking(move || query_file::info(std::path::Path::new(&path), d)).await
}

#[tauri::command]
pub async fn db_query_file_open(path: String, line: Option<usize>) -> DbResult<QueryFileText> {
    blocking(move || query_file::read(std::path::Path::new(&path), line)).await
}

#[tauri::command]
pub async fn db_query_file_save(path: String, text: String) -> DbResult<()> {
    blocking(move || query_file::save(std::path::Path::new(&path), &text)).await
}
