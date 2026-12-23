use super::{
    blocking,
    query_commands::{query_session, QueryJob},
 DbState,
};
use crate::db::{data_move, db_dump, schema, schema_diff, session::Session, tabular, types::*};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, State};

async fn session(
    app: &AppHandle,
    state: &DbState,
    target: &DatabaseTarget,
) -> DbResult<Arc<Session>> {
    query_session(app, state, &target.connection_id, &target.database).await
}

async fn pair(
    app: &AppHandle,
    state: &DbState,
    pair: &DatabasePair,
) -> DbResult<(Arc<Session>, Arc<Session>)> {
    if pair.source == pair.target {
        return Err(schema::unsupported(
            "Choose a different source and target database.",
        ));
    }
    // Avoid concurrent first opens of two databases on the same connection ID.
    let source = session(app, state, &pair.source).await?;
    let target = session(app, state, &pair.target).await?;
    if source.conn.kind == DbKind::Sqlite && target.conn.kind == DbKind::Sqlite {
        let a = std::fs::canonicalize(&source.conn.database).ok();
        let b = std::fs::canonicalize(&target.conn.database).ok();
        if a.is_some() && a == b {
            return Err(schema::unsupported(
                "Both connections point to the same SQLite file.",
            ));
        }
    }
    if source.dialect()? == target.dialect()?
        && source.conn.kind != DbKind::Sqlite
        && pair.source.database == pair.target.database
        && source.conn.host == target.conn.host
        && source.conn.port == target.conn.port
        && source.conn.tunnel == target.conn.tunnel
    {
        return Err(schema::unsupported(
            "Both connections point to the same database address.",
        ));
    }
    Ok((source, target))
}

fn authorize(app: &AppHandle, state: &DbState, target: &DatabaseTarget) -> DbResult<()> {
    let id = &target.connection_id;
    super::check_write(app, state, id)
}

fn reviewed(expected: &str, actual: &SqlReview) -> DbResult<()> {
    if actual.fingerprint != expected || actual.statements.is_empty() {
        return Err(DbError::new(
            DbErrorKind::Sql,
            "The SQL plan changed. Review the latest preview before running it.",
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn db_database_tables(
    app: AppHandle,
    state: State<'_, DbState>,
    target: DatabaseTarget,
    include_views: Option<bool>,
) -> DbResult<Vec<TableRef>> {
    let s = session(&app, &state, &target).await?;
    let groups: &[&str] = if include_views == Some(true) { &["tables", "views"] } else { &["tables"] };
    schema_diff::objects(&s, &target.database, groups).await
}

#[tauri::command]
pub async fn db_schema_diff(
    app: AppHandle,
    state: State<'_, DbState>,
    input: DatabasePair,
) -> DbResult<Vec<SchemaDifference>> {
    let (source, target) = pair(&app, &state, &input).await?;
    schema_diff::compare(&source, &target, &input).await
}

#[tauri::command]
pub async fn db_schema_sync_preview(
    app: AppHandle,
    state: State<'_, DbState>,
    input: DatabasePair,
    selected: Vec<String>,
) -> DbResult<SqlReview> {
    let (source, target) = pair(&app, &state, &input).await?;
    schema_diff::plan(&source, &target, &input, &selected).await
}

#[tauri::command]
pub async fn db_schema_sync_apply(
    app: AppHandle,
    state: State<'_, DbState>,
    input: DatabasePair,
    selected: Vec<String>,
    fingerprint: String,
) -> DbResult<u64> {
    let _guard = state.schema_write.lock().await;
    authorize(&app, &state, &input.target)?;
    let (source, target) = pair(&app, &state, &input).await?;
    let plan = schema_diff::plan(&source, &target, &input, &selected).await?;
    reviewed(&fingerprint, &plan)?;
    authorize(&app, &state, &input.target)?;
    schema_diff::apply(&target, plan).await
}

#[tauri::command]
pub async fn db_data_compare(
    app: AppHandle,
    state: State<'_, DbState>,
    input: DataCompareInput,
) -> DbResult<DataComparison> {
    let (source, target) = pair(&app, &state, &input.pair).await?;
    Ok(data_move::compare(&source, &target, &input, false)
        .await?
        .result)
}

#[tauri::command]
pub async fn db_data_sync_preview(
    app: AppHandle,
    state: State<'_, DbState>,
    input: DataCompareInput,
    delete: bool,
) -> DbResult<SqlReview> {
    let (source, target) = pair(&app, &state, &input.pair).await?;
    Ok(data_move::review(
        &data_move::compare(&source, &target, &input, delete)
            .await?
            .statements,
    ))
}

#[tauri::command]
pub async fn db_data_sync_apply(
    app: AppHandle,
    state: State<'_, DbState>,
    input: DataCompareInput,
    delete: bool,
    fingerprint: String,
) -> DbResult<u64> {
    authorize(&app, &state, &input.pair.target)?;
    let (source, target) = pair(&app, &state, &input.pair).await?;
    let plan = data_move::compare(&source, &target, &input, delete).await?;
    reviewed(&fingerprint, &data_move::review(&plan.statements))?;
    authorize(&app, &state, &input.pair.target)?;
    target.transaction(&plan.statements).await
}

#[tauri::command]
pub async fn db_transfer(
    app: AppHandle,
    state: State<'_, DbState>,
    key: String,
    input: DatabasePair,
    tables: Vec<TransferTable>,
    progress: tauri::ipc::Channel<TransferProgress>,
) -> DbResult<TransferSummary> {
    let job = QueryJob::start(&state, &key)?;
    authorize(&app, &state, &input.target)?;
    let (source, target) = pair(&app, &state, &input).await?;
    data_move::transfer(
        &source,
        &target,
        &input,
        &tables,
        &job.stop,
        || authorize(&app, &state, &input.target),
        |entry| progress.send(entry).map_err(crate::db::query::io),
    )
    .await
}

pub(in crate::db) async fn prepared(s: &Session, t: TableRef, opt: ImportOptions) -> DbResult<tabular::Prepared> {
    let mut cols = data_move::columns(s, &t).await?;
    let info = crate::db::schema_catalog::structure(s, &t).await?;
    // Generated columns are omitted from INSERT. Other backend-specific
    // clauses only restrict structural edits, and may be valid for data.
    if s.dialect()? == crate::db::sql::Dialect::Postgres {
        cols.retain(|c| {
            info.columns
                .iter()
                .find(|m| m.name == c.name)
                .is_none_or(|m| m.editable)
        });
    }
    let dialect = s.dialect()?;
    // SQL Server menolak nilai eksplisit untuk IDENTITY; server yang mengisinya.
    if dialect == crate::db::sql::Dialect::Mssql {
        cols.retain(|c| !c.auto_increment);
    }
    blocking(move || tabular::prepare(&t, &cols, dialect, &opt)).await
}

#[tauri::command]
pub async fn db_tabular_preview(
    app: AppHandle,
    state: State<'_, DbState>,
    target: DatabaseTarget,
    table: TableRef,
    options: ImportOptions,
) -> DbResult<ImportReview> {
    data_move::check_table(&table, &target.database)?;
    let s = session(&app, &state, &target).await?;
    Ok(prepared(&s, table, options).await?.review)
}

#[tauri::command]
pub async fn db_tabular_apply(
    app: AppHandle,
    state: State<'_, DbState>,
    target: DatabaseTarget,
    table: TableRef,
    options: ImportOptions,
    fingerprint: String,
    skip_invalid: bool,
) -> DbResult<u64> {
    data_move::check_table(&table, &target.database)?;
    authorize(&app, &state, &target)?;
    let s = session(&app, &state, &target).await?;
    let plan = prepared(&s, table, options).await?;
    if fingerprint != plan.review.fingerprint {
        return Err(schema::unsupported(
            "The input or destination changed. Validate the import again.",
        ));
    }
    if plan.review.valid == 0 || (plan.review.invalid > 0 && !skip_invalid) {
        return Err(schema::unsupported(
            "Resolve the failing rows or choose Skip those rows before importing.",
        ));
    }
    authorize(&app, &state, &target)?;
    s.transaction(&plan.statements).await
}

#[tauri::command]
pub async fn db_tabular_errors(
    app: AppHandle,
    state: State<'_, DbState>,
    target: DatabaseTarget,
    table: TableRef,
    options: ImportOptions,
    path: String,
) -> DbResult<()> {
    data_move::check_table(&table, &target.database)?;
    let s = session(&app, &state, &target).await?;
    let source_file = std::fs::canonicalize(&options.path).ok();
    if source_file.is_some() && source_file == std::fs::canonicalize(&path).ok() {
        return Err(schema::unsupported(
            "Choose a different path for the failing rows.",
        ));
    }
    let plan = prepared(&s, table, options).await?;
    blocking(move || tabular::rejected_csv(Path::new(&path), &plan)).await
}

#[tauri::command]
pub async fn db_database_dump(
    app: AppHandle,
    state: State<'_, DbState>,
    target: DatabaseTarget,
    path: String,
    mode: DumpMode,
) -> DbResult<DumpResult> {
    let s = session(&app, &state, &target).await?;
    db_dump::dump(&s, &target.database, Path::new(&path), mode).await
}
