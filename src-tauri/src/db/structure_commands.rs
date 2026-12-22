use super::{blocking, projects, resolve, DbState};
use crate::db::{migration, query, schema, schema_catalog, sql::Dialect, types::*};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

async fn current(app: &AppHandle, state: &DbState, id: &str, table: &TableRef)
    -> DbResult<(std::sync::Arc<crate::db::session::Session>, TableSchema)> {
    if table.kind != "table" { return Err(schema::unsupported("Choose a table to edit its structure.")); }
    let s = super::query_commands::query_session(app, state, id, &table.database).await?;
    let info = schema_catalog::structure(&s, table).await?;
    Ok((s, info))
}

async fn ddl(s: &crate::db::session::Session, table: &TableRef, base: &TableSchema, changes: &SchemaChanges) -> DbResult<Vec<String>> {
    if s.dialect()? == Dialect::Mssql {
        return schema::mssql::plan(table, base, changes, &schema_catalog::mssql::defaults(s, table).await?);
    }
    schema::plan(s.dialect()?, table, base, changes)
}

#[tauri::command]
pub async fn db_structure(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef) -> DbResult<TableSchema> {
    Ok(current(&app, &state, &id, &table).await?.1)
}

#[tauri::command]
pub async fn db_structure_info(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef) -> DbResult<TableInfo> {
    let s = super::query_commands::query_session(&app, &state, &id, &table.database).await?;
    schema_catalog::info(&s, &table).await
}

fn verify(expected: &TableSchema, actual: &TableSchema) -> DbResult<()> {
    if expected != actual {
        return Err(DbError::new(DbErrorKind::Sql, "The table changed since you opened it. Reload its structure before editing."));
    }
    Ok(())
}

#[tauri::command]
pub async fn db_structure_preview(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef,
    expected: TableSchema, changes: SchemaChanges) -> DbResult<Vec<String>> {
    let (s, base) = current(&app, &state, &id, &table).await?;
    verify(&expected, &base)?;
    ddl(&s, &table, &base, &changes).await
}

#[tauri::command]
pub async fn db_structure_apply(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef,
    expected: TableSchema, changes: SchemaChanges, reviewed: Vec<String>) -> DbResult<()> {
    let _edit = state.schema_write.lock().await;
    super::check_write(&app, &state, &id)?;
    let (s, base) = current(&app, &state, &id, &table).await?;
    verify(&expected, &base)?;
    let statements = ddl(&s, &table, &base, &changes).await?;
    if reviewed != statements || statements.is_empty() {
        return Err(DbError::new(DbErrorKind::Sql, "Review the current DDL before applying it."));
    }
    super::check_write(&app, &state, &id)?;
    schema::apply(&s, statements).await
}

#[tauri::command]
pub fn db_migration_projects(app: AppHandle, id: String) -> DbResult<Vec<MigrationProject>> {
    let conn = resolve(&app, &id)?;
    Ok(projects(&app).into_iter().filter(|p| conn.project_id.as_ref().is_none_or(|id| id==&p.id) &&
        crate::dumps::is_laravel(&p.path)).map(|p| MigrationProject { id:p.id, name:p.name }).collect())
}

#[tauri::command]
pub async fn db_structure_migration(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef,
    expected: TableSchema, changes: SchemaChanges, project_id: String) -> DbResult<String> {
    let conn = resolve(&app, &id)?;
    let project = projects(&app).into_iter().find(|p| p.id==project_id &&
        conn.project_id.as_ref().is_none_or(|id| id==&p.id) && crate::dumps::is_laravel(&p.path))
        .ok_or_else(|| schema::unsupported("Choose a registered Laravel project for this connection."))?;
    let (s, base) = current(&app, &state, &id, &table).await?;
    verify(&expected, &base)?;
    let body = migration::generate(s.dialect()?, &table, &base, &changes)?;
    let root = project.path.clone();
    let path = blocking(move || migration::write(Path::new(&root), &table.name, &body)).await?;
    let path = path.to_string_lossy().into_owned();
    crate::editor::editor_open(app, project.path, Some(path.clone()), Some(1), None, None).await
        .map_err(|e| DbError::new(DbErrorKind::Other, format!("Migration saved at {path}. The editor could not open it.")).with_detail(e))?;
    Ok(path)
}

#[tauri::command]
pub async fn db_schema_diagram(app: AppHandle, state: State<'_, DbState>, id: String, database: String) -> DbResult<Vec<DiagramTable>> {
    let s=super::query_commands::query_session(&app, &state, &id, &database).await?;
    schema_catalog::diagram(&s, &database).await
}

fn layout_path(app: &AppHandle, id: &str, database: &str) -> DbResult<PathBuf> {
    use sha2::{Digest, Sha256};
    let key = serde_json::to_vec(&(id, database)).map_err(query::io)?;
    let dir = app.path().app_data_dir().map_err(query::io)?.join("database-diagrams");
    Ok(dir.join(format!("{}.json", hex::encode(Sha256::digest(key)))))
}

#[tauri::command]
pub async fn db_diagram_positions(app: AppHandle, id: String, database: String) -> DbResult<Vec<DiagramPosition>> {
    let path=layout_path(&app, &id, &database)?;
    // The previous filenames hashed both the project and database. Migrate
    // each database lazily, when its name is first known.
    if id.starts_with("linked-") && !path.exists() {
        if let Some(project) = super::saved(&app)?.into_iter()
            .find(|c| c.id == id).and_then(|c| c.project_id)
            .filter(|p| crate::db::env_link::migrated_id(p) == id)
        {
            let old = layout_path(&app, &format!("project:{project}"), &database)?;
            if old.exists() {
                std::fs::rename(old, &path).or_else(|e| if path.exists() { Ok(()) } else { Err(e) })
                    .map_err(query::io)?;
            }
        }
    }
    blocking(move || match std::fs::File::open(path) {
        Ok(file) => serde_json::from_reader(std::io::BufReader::new(file)).map_err(query::io),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(query::io(e)),
    }).await
}

#[tauri::command]
pub async fn db_diagram_positions_save(app: AppHandle, id: String, database: String, positions: Vec<DiagramPosition>) -> DbResult<()> {
    if positions.len()>20_000 || positions.iter().any(|p| !p.x.is_finite() || !p.y.is_finite() || p.x.abs()>1e7 || p.y.abs()>1e7) {
        return Err(schema::unsupported("The diagram positions exceed the supported range."));
    }
    let path=layout_path(&app, &id, &database)?;
    blocking(move || {
        let dir=path.parent().ok_or_else(|| query::io("Missing diagram folder."))?;
        std::fs::create_dir_all(dir).map_err(query::io)?;
        let mut temp=tempfile::NamedTempFile::new_in(dir).map_err(query::io)?;
        serde_json::to_writer(temp.as_file_mut(), &positions).map_err(query::io)?;
        temp.persist(path).map_err(query::io)?;
        Ok(())
    }).await
}

#[tauri::command]
pub async fn db_diagram_png(path: String, png: String) -> DbResult<()> {
    use base64::Engine;
    if png.len() > 32 * 1024 * 1024 { return Err(schema::unsupported("The exported diagram is too large.")); }
    blocking(move || {
        let data = base64::engine::general_purpose::STANDARD.decode(png).map_err(query::io)?;
        if !data.starts_with(b"\x89PNG\r\n\x1a\n") { return Err(schema::unsupported("The diagram is not a PNG image.")); }
        let path = Path::new(&path);
        let parent = path.parent().ok_or_else(|| query::io("Choose an export folder."))?;
        let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(query::io)?;
        use std::io::Write;
        temp.write_all(&data).map_err(query::io)?;
        temp.persist(path).map_err(query::io)?;
        Ok(())
    }).await
}
