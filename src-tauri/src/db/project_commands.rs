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

#[path = "project_commands/explain.rs"]
mod explain;
pub(in crate::db) use explain::explain;
#[cfg(test)]
use explain::explain_statement;

#[cfg(test)]
#[path = "project_commands/tests.rs"]
mod tests;
