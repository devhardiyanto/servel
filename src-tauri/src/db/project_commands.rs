use super::{not_found, projects, DbState};
use crate::db::{
    project, query_explain, query_preview, query_script,
    session::Session,
    sql::{Dialect, Param, Stmt},
    store,
    types::*,
};
use std::{path::Path, time::Instant};
use tauri::{AppHandle, State};

fn get_project(app: &AppHandle, id: &str) -> DbResult<crate::commands::config::Project> {
    projects(app)
        .into_iter()
        .find(|item| item.id == id && !item.path.trim().is_empty())
        .ok_or_else(not_found)
}

#[tauri::command]
pub fn db_project_database_prepare(
    app: AppHandle,
    state: State<'_, DbState>,
    project_id: String,
    connection_id: Option<String>,
) -> DbResult<project::ProjectDatabase> {
    let item = get_project(&app, &project_id)?;
    let selected = super::all_connections(&app)?.into_iter().find(|c| {
        matches!(c.source, Source::Linked | Source::Saved) && c.project_id.as_ref() == Some(&project_id)
            && connection_id.as_ref().is_none_or(|id| id == &c.id)
    });
    let Some(conn) = selected else {
        if connection_id.is_some() { return Err(not_found()); }
        return Ok(project::ProjectDatabase {
            connection: None, environment: "Default".into(), stores: vec![],
            sources: vec![], remote: false, history_id: None, guarded: false,
        });
    };
    if conn.source == Source::Saved {
        return manual_tab(&state, conn);
    }
    let resolved = crate::db::env_link::resolve(&item, conn)?;
    let mut connection = resolved.target.conn;
    let link = connection.link.as_ref().ok_or_else(not_found)?;
    let environment = link.source.name.clone();
    let mut sources: Vec<_> = crate::db::env_link::Block::read(&item, &link.source)?
        .preview(&project_id, &link.source, std::slice::from_ref(&connection))
        .into_iter()
        .filter(|line| link.keys.names().any(|k| k == &line.key))
        .map(|line| project::SourceValue {
            key: line.key, source: environment.clone(), value: (!line.secret).then_some(line.value),
        }).collect();
    let local = &link.overrides;
    for (field, key, active) in [
        ("Host", &link.keys.host, local.host.is_some()),
        ("Port", &link.keys.port, local.port.is_some()),
        ("Database", &link.keys.database, local.database.is_some()),
        ("User", &link.keys.user, local.user.is_some()),
        ("Password", &link.keys.password, local.password),
    ] {
        if !active { continue; }
        sources.retain(|s| Some(&s.key) != key.as_ref());
        sources.push(project::SourceValue {
            key: field.into(), source: "Local override".into(), value: None,
        });
    }
    let history_id = connection.id.clone();
    connection.id = format!("{}{}", project::TAB_PREFIX, store::new_id());
    connection.production |= resolved.remote;
    let guarded = connection.production;
    state.project_tabs.lock().map_err(super::super::query::io)?.insert(
        connection.id.clone(),
        project::Tab {
            environment: Some(environment.clone()), linked_id: history_id.clone(),
            connection: connection.clone(), guarded, unlocked: false,
        },
    );
    Ok(project::ProjectDatabase {
        connection: Some(connection), environment, stores: vec![], sources,
        remote: resolved.remote, history_id: Some(history_id), guarded,
    })
}

/// Koneksi manual yang ditautkan ke project: tanpa env, nilainya dari form
/// dan password dari keyring koneksi itu.
fn manual_tab(state: &State<'_, DbState>, conn: Connection) -> DbResult<project::ProjectDatabase> {
    let remote = project::is_remote(&store::to_input(&conn), None) || conn.tunnel.is_some();
    let history_id = conn.id.clone();
    let mut connection = conn;
    connection.id = format!("{}{}", project::TAB_PREFIX, store::new_id());
    connection.production |= remote;
    let guarded = connection.production;
    let environment = "Manual".to_string();
    state.project_tabs.lock().map_err(super::super::query::io)?.insert(
        connection.id.clone(),
        project::Tab { environment: Some(environment.clone()), linked_id: history_id.clone(), connection: connection.clone(), guarded, unlocked: false },
    );
    Ok(project::ProjectDatabase {
        connection: Some(connection), environment, stores: vec![], sources: vec![],
        remote, history_id: Some(history_id), guarded,
    })
}

#[tauri::command]
pub async fn db_project_query_draft(
    app: AppHandle,
    state: State<'_, DbState>,
    project_id: String,
    environment: Option<String>,
    connection_id: Option<String>,
    sql: Option<String>,
) -> DbResult<String> {
    let item = get_project(&app, &project_id)?;
    if environment
        .as_ref()
        .is_some_and(|name| !item.envs.iter().any(|env| &env.name == name))
    {
        return Err(not_found());
    }
    let id = if let Some(id) = connection_id {
        if !super::saved(&app)?.iter().any(|c| c.id == id && matches!(c.source, Source::Linked | Source::Saved)
            && c.project_id.as_ref() == Some(&item.id)) {
            return Err(not_found());
        }
        id
    } else {
        project::environment_id(&item.id, environment.as_deref(), "sql")
    };
    let dir = super::query_commands::query_data(&app)?;
    let _guard = state.history_file.lock().map_err(crate::db::query::io)?;
    crate::db::query_history::draft(&dir, &id, sql)
}

#[tauri::command]
pub fn db_project_database_unlock(
    state: State<'_, DbState>,
    id: String,
    confirmation: String,
) -> DbResult<()> {
    let mut tabs = state.project_tabs.lock().map_err(super::super::query::io)?;
    let tab = tabs.get_mut(&id).ok_or_else(not_found)?;
    if confirmation != tab.environment.as_deref().unwrap_or("Default") {
        return Err(DbError::new(
            DbErrorKind::Locked,
            "Type the exact environment name to allow writes.",
        ));
    }
    tab.unlocked = true;
    Ok(())
}

#[tauri::command]
pub async fn db_project_database_close(state: State<'_, DbState>, id: String) -> DbResult<()> {
    let removed = state
        .project_tabs
        .lock()
        .map_err(super::super::query::io)?
        .remove(&id);
    if removed.is_some() {
        state.evict(&id).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn db_project_database_window(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
) -> DbResult<String> {
    let tab = state
        .project_tabs
        .lock()
        .map_err(super::super::query::io)?
        .get(&id)
        .cloned()
        .ok_or_else(not_found)?;
    let handoff = tab.linked_id;
    crate::db::window::db_open_window(app, Some(handoff))
        .await
        .map_err(|error| DbError::new(DbErrorKind::Other, error))
}

#[tauri::command]
pub fn db_project_database_model(
    app: AppHandle,
    project_id: String,
    table: String,
) -> DbResult<Option<String>> {
    let item = get_project(&app, &project_id)?;
    Ok(model(Path::new(&item.path), &table))
}

fn model(root: &Path, table: &str) -> Option<String> {
    if table.is_empty()
        || !table
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return None;
    }
    let singular = if let Some(stem) = table.strip_suffix("ies") {
        format!("{stem}y")
    } else if ["sses", "ches", "shes", "xes"]
        .iter()
        .any(|suffix| table.ends_with(suffix))
    {
        table[..table.len() - 2].to_owned()
    } else if !table.ends_with("ss") {
        table.strip_suffix('s').unwrap_or(table).to_owned()
    } else {
        table.to_owned()
    };
    let model = |name: &str| {
        name.split('_')
            .filter_map(|part| {
                let mut letters = part.chars();
                Some(letters.next()?.to_ascii_uppercase().to_string() + letters.as_str())
            })
            .collect::<String>()
    };
    let root = root.canonicalize().ok()?;
    for name in [model(&singular), model(table)] {
        let path = root.join("app").join("Models").join(format!("{name}.php"));
        if let Ok(path) = path.canonicalize() {
            if path.starts_with(&root) && path.is_file() {
                return Some(path.to_string_lossy().into_owned());
            }
        }
    }
    None
}

fn explain_statement(
    dialect: Dialect,
    sql: &str,
    values: Vec<serde_json::Value>,
) -> DbResult<Stmt> {
    let invalid = || {
        DbError::new(
            DbErrorKind::Sql,
            "Explain requires one SQL statement with matching scalar bindings.",
        )
    };
    if sql.len() > query_script::MAX_STATEMENT
        || query_script::split(sql, dialect)?.len() != 1
        || !matches!(
            super::super::query::keyword(sql).as_str(),
            "SELECT" | "WITH" | "INSERT" | "UPDATE" | "DELETE"
        )
    {
        return Err(invalid());
    }
    use sqlparser::tokenizer::{Token, Tokenizer};
    let tokens = Tokenizer::new(query_preview::parser_dialect(dialect), sql)
        .tokenize_with_location()
        .map_err(|_| invalid())?;
    let numbered = tokens
        .iter()
        .any(|item| matches!(&item.token, Token::Placeholder(value) if value.starts_with('$')));
    let placeholders: Vec<_> = tokens
        .iter()
        .filter_map(|item| match &item.token {
            Token::Placeholder(value) => Some((value.as_str(), item.span.start)),
            Token::Question if dialect == Dialect::Postgres && !numbered && !values.is_empty() => {
                Some(("?", item.span.start))
            }
            _ => None,
        })
        .collect();
    let positional = placeholders.iter().all(|(value, _)| *value == "?");
    let mut statement = sql.to_owned();
    if dialect == Dialect::Postgres && positional {
        let lines = sql
            .split_inclusive('\n')
            .scan(0, |offset, line| {
                let start = *offset;
                *offset += line.len();
                Some((start, line))
            })
            .collect::<Vec<_>>();
        // Replace only the original placeholder spans. Quoted strings and
        // comments keep their exact original spelling.
        for (index, (_, location)) in placeholders.iter().enumerate().rev() {
            let (offset, line) = lines
                .get(location.line.saturating_sub(1) as usize)
                .ok_or_else(invalid)?;
            let column = line
                .char_indices()
                .nth(location.column.saturating_sub(1) as usize)
                .ok_or_else(invalid)?
                .0;
            let byte = offset + column;
            if sql.as_bytes().get(byte) != Some(&b'?') {
                return Err(invalid());
            }
            statement.replace_range(byte..byte + 1, &format!("${}", index + 1));
        }
    }
    let expected = if dialect == Dialect::Postgres && !positional {
        let indexes = placeholders
            .iter()
            .map(|(value, _)| {
                value
                    .strip_prefix('$')
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|i| *i > 0)
            })
            .collect::<Option<std::collections::BTreeSet<_>>>()
            .ok_or_else(invalid)?;
        let max = indexes.last().copied().unwrap_or_default();
        if indexes.len() != max {
            return Err(invalid());
        }
        max
    } else {
        if !positional {
            return Err(invalid());
        }
        placeholders.len()
    };
    if expected != values.len() {
        return Err(invalid());
    }
    let params = values
        .into_iter()
        .map(|value| match value {
            serde_json::Value::Null => Ok(Param::Null),
            serde_json::Value::Bool(value) => Ok(Param::Bool(value)),
            serde_json::Value::String(value) => Ok(Param::Text(value)),
            serde_json::Value::Number(value) => value
                .as_i64()
                .map(Param::Int)
                .or_else(|| value.as_f64().map(Param::Float))
                .ok_or_else(invalid),
            _ => Err(invalid()),
        })
        .collect::<DbResult<Vec<_>>>()?;
    let prefix = match dialect {
        Dialect::Sqlite => "EXPLAIN QUERY PLAN",
        Dialect::Postgres => "EXPLAIN (VERBOSE, FORMAT JSON)",
        Dialect::Mysql => "EXPLAIN FORMAT=JSON",
        Dialect::Mssql => return Err(DbError::new(DbErrorKind::Unsupported, "Explain is not available for SQL Server yet.")),
    };
    Ok(Stmt {
        sql: format!("{prefix} {statement}"),
        params,
        display: String::new(),
    })
}

pub(in crate::db) async fn explain(
    session: &Session,
    sql: &str,
    bindings: Vec<serde_json::Value>,
) -> DbResult<QueryPlan> {
    let dialect = session.dialect()?;
    let statement = explain_statement(dialect, sql, bindings)?;
    let time = Instant::now();
    let rows = tokio::time::timeout(
        crate::db::session::STEP_TIMEOUT,
        session.query(&statement, None),
    )
    .await
    .map_err(|_| DbError::new(DbErrorKind::Timeout, "The query plan timed out."))??;
    let cells = rows
        .rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|value| crate::db::session::to_cell(value, false))
                .collect()
        })
        .collect::<Vec<_>>();
    query_explain::parse(dialect, &cells, time.elapsed().as_millis() as u64, false)
}

#[tauri::command]
pub async fn db_project_database_explain(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    database: String,
    sql: String,
    bindings: Vec<serde_json::Value>,
) -> DbResult<QueryPlan> {
    if !id.starts_with(project::TAB_PREFIX) {
        return Err(not_found());
    }
    let session = super::query_commands::query_session(&app, &state, &id, &database).await?;
    explain(&session, &sql, bindings).await
}

#[cfg(test)]
#[path = "project_commands/tests.rs"]
mod tests;
