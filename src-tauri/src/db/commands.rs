//! Perintah `db_*` untuk jendela Kova Database.

#[path = "query_commands.rs"]
pub mod query_commands;
#[path = "structure_commands.rs"]
pub mod structure_commands;
#[path = "compare_commands.rs"]
pub mod compare_commands;
#[path = "nosql_commands.rs"]
pub mod nosql_commands;
#[path = "project_commands.rs"]
pub mod project_commands;
#[path = "env_commands.rs"]
pub mod env_commands;

use super::catalog;
use super::errors::is_dropped;
use super::export::{picked, FileExporter};
use super::import::{self, CandidateSecrets};
use super::lock::Locks;
use super::secret::{self, Which};
use super::session::{self, Session, Target};
use super::sql::{self, ColumnMeta, Dialect, ValueClass};
use super::store;
use super::types::*;
use base64::Engine;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Manager, State};

/// State bersama: sesi aktif, kunci production, rahasia hasil scan impor.
#[derive(Default)]
pub struct DbState {
    project_tabs: std::sync::Mutex<HashMap<String, super::project::Tab>>,
    sessions: tokio::sync::Mutex<HashMap<String, Arc<Session>>>,
    schema_write: tokio::sync::Mutex<()>,
    pub locks: Locks,
    imports: std::sync::Mutex<HashMap<String, CandidateSecrets>>,
    file: std::sync::Mutex<()>,
    history_file: std::sync::Mutex<()>,
    query_jobs: std::sync::Mutex<HashMap<String, Arc<super::query::Stop>>>,
    query_approvals: std::sync::Mutex<HashMap<String, query_commands::Approval>>,
    query_results: std::sync::Mutex<HashMap<String, Arc<super::query::StoredResult>>>,
}

impl DbState {
    async fn evict(&self, id: &str) {
        // Sesi database Redis turunan (`<id>#db<N>`) ikut ditutup.
        let derived = format!("{id}{}", super::redis_databases::SEP);
        let removed: Vec<_> = {
            let mut m = self.sessions.lock().await;
            let keys: Vec<String> = m.keys().filter(|k| *k == id || k.starts_with(&derived)).cloned().collect();
            keys.into_iter().filter_map(|k| m.remove(&k)).collect()
        };
        for s in removed {
            s.close().await;
        }
    }
}

fn other(msg: &str, detail: impl std::fmt::Display) -> DbError {
    DbError::new(DbErrorKind::Other, msg).with_detail(detail.to_string())
}

/// Jalankan fungsi keyring (blocking) di thread terpisah.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> DbResult<T> + Send + 'static) -> DbResult<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| other("A background task failed.", e))?
}

fn projects(app: &AppHandle) -> Vec<crate::commands::config::Project> {
    crate::commands::config::load_config(app).map(|c| c.projects).unwrap_or_default()
}

fn check_write(app: &AppHandle, state: &DbState, id: &str) -> DbResult<()> {
    let conn = resolve(app, id)?;
    if id.starts_with(super::project::TAB_PREFIX) {
        let tabs = state.project_tabs.lock().map_err(super::query::io)?;
        let tab = tabs.get(id).ok_or_else(not_found)?;
        if tab.guarded && !tab.unlocked {
            return Err(DbError::new(DbErrorKind::Locked, "Allow writes in this project database tab first."));
        }
        return Ok(());
    }
    // Database Redis turunan memakai kunci production koneksi asalnya.
    state.locks.check_write(super::redis_databases::split(id).0, conn.production)
}

async fn open_target(app: &AppHandle, conn: Connection, steps: &mut Vec<TestStep>, trust: Option<SshHost>) -> DbResult<Session> {
    if conn.source == Source::Linked {
        let mut linked = env_commands::linked(&projects(app), conn.clone())?;
        // A PostgreSQL query can explicitly select another database, and a
        // Redis tab can open another numbered database (`<id>#db<N>`).
        if conn.kind == DbKind::Postgres || super::redis_databases::split(&conn.id).1.is_some() {
            linked.target.conn.database = conn.database;
        }
        env_commands::credentials(app, &mut linked.target, Secrets::default()).await?;
        return session::open_with_uri(linked.target, linked.mongo_uri.as_deref(), steps, trust)
            .await.map_err(|mut e| { e.detail = None; e });
    }
    let target = target(app, conn).await?;
    session::open_with_uri(target, None, steps, trust).await
}

fn saved(app: &AppHandle) -> DbResult<Vec<Connection>> {
    store::load(&store::path(app)?)
}

fn all_connections(app: &AppHandle) -> DbResult<Vec<Connection>> {
    env_commands::migrate(app, false)?;
    let projects = projects(app);
    let mut list = saved(app)?;
    for c in list.iter_mut().filter(|c| c.source == Source::Linked) {
        if let Ok(resolved) = env_commands::linked(&projects, c.clone()) {
            *c = resolved.target.conn;
        }
    }
    Ok(list)
}

fn not_found() -> DbError {
    DbError::new(DbErrorKind::NotFound, "This connection no longer exists.")
}

fn resolve(app: &AppHandle, id: &str) -> DbResult<Connection> {
    if id.starts_with(super::project::TAB_PREFIX) {
        let tab = app.state::<DbState>().project_tabs.lock().map_err(super::query::io)?
            .get(id).cloned().ok_or_else(not_found)?;
        let mut current = resolve(app, &tab.linked_id)?;
        current.id = id.into();
        current.production |= tab.guarded;
        if current.link != tab.connection.link || current.kind != tab.connection.kind ||
            current.host != tab.connection.host || current.port != tab.connection.port ||
            current.database != tab.connection.database || current.user != tab.connection.user ||
            current.production != tab.connection.production {
            return Err(DbError::new(DbErrorKind::NotFound, "The connection changed. Reopen this database tab."));
        }
        return Ok(current);
    }
    if let (base, Some(n)) = super::redis_databases::split(id) {
        let mut c = resolve(app, base)?;
        if c.kind != DbKind::Redis {
            return Err(not_found());
        }
        c.id = id.into();
        c.database = n.to_string();
        return Ok(c);
    }
    let c = saved(app)?.into_iter().find(|c| c.id == id).ok_or_else(not_found)?;
    if c.source == Source::Linked {
        return Ok(env_commands::linked(&projects(app), c)?.target.conn);
    }
    Ok(c)
}

/// Rahasia koneksi: project dari .env, tersimpan dari keyring.
async fn target(app: &AppHandle, conn: Connection) -> DbResult<Target> {
    if conn.source == Source::Linked {
        let mut target = env_commands::linked(&projects(app), conn)?.target;
        env_commands::credentials(app, &mut target, Secrets::default()).await?;
        return Ok(target);
    }
    // Tab Database project memakai id sementara; rahasia milik koneksi asal.
    let id = if conn.id.starts_with(super::project::TAB_PREFIX) {
        app.state::<DbState>().project_tabs.lock().map_err(super::query::io)?
            .get(&conn.id).map(|t| t.linked_id.clone()).ok_or_else(not_found)?
    } else {
        super::redis_databases::split(&conn.id).0.to_string()
    };
    let want_pw = conn.has_password;
    let want_ssh = conn.tunnel.as_ref().is_some_and(|t| t.has_secret);
    let (password, tunnel_secret) = blocking(move || {
        let pw = if want_pw { secret::get(&id, Which::Db)? } else { None };
        let ssh = if want_ssh { secret::get(&id, Which::Ssh)? } else { None };
        Ok((pw, ssh))
    })
    .await?;
    Ok(Target { conn, password, tunnel_secret })
}

fn touch(app: &AppHandle, state: &DbState, id: &str, version: &str) {
    let Ok(path) = store::path(app) else { return };
    let _g = state.file.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(mut list) = store::load(&path) else { return };
    if let Some(c) = list.iter_mut().find(|c| c.id == id) {
        c.server_version = Some(version.to_string());
        c.last_used = Some(super::lock::now_ms());
        let _ = store::save(&path, &list);
    }
}

async fn session(app: &AppHandle, state: &DbState, id: &str) -> DbResult<Arc<Session>> {
    session_with_trust(app, state, id, None).await
}

async fn session_with_trust(app: &AppHandle, state: &DbState, id: &str, trust: Option<SshHost>) -> DbResult<Arc<Session>> {
    {
        let mut m = state.sessions.lock().await;
        if let Some(s) = m.get(id) {
            if s.alive() {
                return Ok(s.clone());
            }
            m.remove(id);
        }
    }
    let conn = resolve(app, id)?;
    let mut steps = Vec::new();
    let s = Arc::new(open_target(app, conn, &mut steps, trust).await?);
    touch(app, state, id, &s.version);
    let mut m = state.sessions.lock().await;
    if id.starts_with(super::project::TAB_PREFIX) && !state.project_tabs.lock().map_err(super::query::io)?.contains_key(id) {
        drop(m);
        s.close().await;
        return Err(not_found());
    }
    if let Some(old) = m.insert(id.to_string(), s.clone()) {
        old.close().await;
    }
    Ok(s)
}

/// Operasi baca: koneksi putus → sambung ulang sekali, lalu ulangi.
async fn read<T, F, Fut>(app: &AppHandle, state: &DbState, id: &str, f: F) -> DbResult<T>
where
    F: Fn(Arc<Session>) -> Fut,
    Fut: std::future::Future<Output = DbResult<T>>,
{
    read_in(app, state, id, "", f).await
}

// Find data bisa membuka tabel di database PostgreSQL selain bawaan koneksi.
async fn read_in<T, F, Fut>(app: &AppHandle, state: &DbState, id: &str, database: &str, f: F) -> DbResult<T>
where
    F: Fn(Arc<Session>) -> Fut,
    Fut: std::future::Future<Output = DbResult<T>>,
{
    let s = query_commands::query_session(app, state, id, database).await?;
    match f(s).await {
        Err(e) if is_dropped(&e) => {
            state.evict(id).await;
            let s = query_commands::query_session(app, state, id, database).await?;
            f(s).await
        }
        r => r,
    }
}

/// Operasi tulis: cek kunci production; koneksi putus → sesi dibuang supaya
/// perintah berikutnya menyambung ulang (tulis tidak diulang otomatis).
async fn write<T, F, Fut>(app: &AppHandle, state: &DbState, id: &str, database: String, f: F) -> DbResult<T>
where
    F: FnOnce(Arc<Session>) -> Fut,
    Fut: std::future::Future<Output = DbResult<T>>,
{
    check_write(app, state, id)?;
    let s = query_commands::query_session(app, state, id, &database).await?;
    check_write(app, state, id)?;
    let r = f(s).await;
    if let Err(e) = &r {
        if is_dropped(e) {
            state.evict(id).await;
        }
    }
    r
}

async fn table_columns(s: &Session, table: &TableRef) -> DbResult<Vec<ColumnMeta>> {
    let cols = catalog::columns(s, table).await?;
    if cols.is_empty() {
        return Err(DbError::new(DbErrorKind::NotFound, format!("The table {} was not found.", table.name)));
    }
    Ok(cols)
}

fn read_only_reason(table: &TableRef, cols: &[ColumnMeta]) -> Option<String> {
    if table.kind == "view" {
        Some("Views are read-only.".into())
    } else if !cols.iter().any(|c| c.primary_key) {
        Some("This table has no primary key, so rows cannot be edited safely.".into())
    } else {
        None
    }
}

mod connections;
pub use connections::*;
use connections::test_target;

mod grid;
pub use grid::*;

// Kunci production

#[tauri::command]
pub async fn db_lock_state(app: AppHandle, state: State<'_, DbState>, id: String) -> DbResult<LockState> {
    let c = resolve(&app, &id)?;
    if id.starts_with(super::project::TAB_PREFIX) {
        let tabs = state.project_tabs.lock().map_err(super::query::io)?;
        let tab = tabs.get(&id).ok_or_else(not_found)?;
        return Ok(LockState { production: tab.guarded, unlocked_until: tab.unlocked.then_some(253402300799000) });
    }
    Ok(state.locks.state_at(&id, c.production, super::lock::now_ms()))
}

#[tauri::command]
pub async fn db_unlock(app: AppHandle, state: State<'_, DbState>, id: String, minutes: u32) -> DbResult<LockState> {
    let c = resolve(&app, &id)?;
    if id.starts_with(super::project::TAB_PREFIX) {
        return Err(DbError::new(DbErrorKind::Locked, "Allow writes in this project database tab first."));
    }
    Ok(state.locks.unlock_at(&id, c.production, minutes, super::lock::now_ms()))
}

#[tauri::command]
pub async fn db_lock(app: AppHandle, state: State<'_, DbState>, id: String) -> DbResult<LockState> {
    let c = resolve(&app, &id)?;
    if id.starts_with(super::project::TAB_PREFIX) {
        let mut tabs = state.project_tabs.lock().map_err(super::query::io)?;
        tabs.get_mut(&id).ok_or_else(not_found)?.unlocked = false;
    }
    Ok(state.locks.lock(&id, c.production))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;

    /// Batas ukuran future perintah: Tauri menyalinnya beberapa kali di stack
    /// main thread, dan v3.39.16 mati di Windows saat ukurannya sekitar 300 KB.
    const LIMIT: usize = 100 * 1024;

    fn size4<A, B, C, D, F: Future>(_: impl Fn(A, B, C, D) -> F) -> usize {
        std::mem::size_of::<F>()
    }
    fn size5<A, B, C, D, E, F: Future>(_: impl Fn(A, B, C, D, E) -> F) -> usize {
        std::mem::size_of::<F>()
    }

    #[test]
    fn command_futures_stay_small() {
        let sizes = [
            ("db_connect", size4(|a, s: State<'static, DbState>, i, t| db_connect(a, s, i, t))),
            ("db_tree", size4(|a, s: State<'static, DbState>, i, p| db_tree(a, s, i, p))),
            ("db_connection_test", size5(db_connection_test)),
            ("db_rows", size5(|a, s: State<'static, DbState>, i, t, q| db_rows(a, s, i, t, q))),
        ];
        for (name, size) in sizes {
            assert!(size < LIMIT, "{name}: {size} bytes; box the large part (see session::open_with_uri)");
        }
    }
}
