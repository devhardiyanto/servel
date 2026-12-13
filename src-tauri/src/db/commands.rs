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
use super::export::Exporter;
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
        let s = self.sessions.lock().await.remove(id);
        if let Some(s) = s {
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
    state.locks.check_write(id, conn.production)
}

async fn open_target(app: &AppHandle, conn: Connection, steps: &mut Vec<TestStep>, trust: Option<SshHost>) -> DbResult<Session> {
    if conn.source == Source::Linked {
        let mut linked = env_commands::linked(&projects(app), conn.clone())?;
        // A PostgreSQL query can explicitly select another database.
        if conn.kind == DbKind::Postgres {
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
    let id = conn.id.clone();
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

// Koneksi

#[tauri::command]
pub async fn db_connections(app: AppHandle) -> DbResult<Vec<Connection>> {
    all_connections(&app)
}

#[tauri::command]
pub async fn db_connection_save(app: AppHandle, state: State<'_, DbState>, input: ConnectionInput, secrets: Secrets) -> DbResult<Connection> {
    if input.id.as_deref().is_some_and(|i| i.starts_with(store::PROJECT_PREFIX)) {
        return Err(DbError::new(DbErrorKind::Unsupported, "Project connections follow the project .env; duplicate it to save an editable copy."));
    }
    if input.name.trim().is_empty() {
        return Err(DbError::new(DbErrorKind::Other, "Give the connection a name."));
    }
    let path = store::path(&app)?;
    let list = store::load(&path)?;
    let prev = input.id.as_ref().and_then(|id| list.iter().find(|c| &c.id == id)).cloned();
    if prev.as_ref().is_some_and(|c| c.source == Source::Linked) {
        return Err(DbError::new(DbErrorKind::Unsupported, "Use Edit connection for linked settings."));
    }
    let id = prev.as_ref().map(|p| p.id.clone()).unwrap_or_else(store::new_id);
    let mut c = store::from_input(&input, id.clone(), Source::Saved, prev.as_ref());

    let had_pw = prev.as_ref().is_some_and(|p| p.has_password);
    let had_ssh = prev.as_ref().and_then(|p| p.tunnel.as_ref()).is_some_and(|t| t.has_secret);
    let (pw, ssh, tunnel_on) = (secrets.password.clone(), secrets.tunnel_secret.clone(), c.tunnel.is_some());
    let kid = id.clone();
    let (has_pw, has_ssh) = blocking(move || {
        let a = secret::apply(&kid, Which::Db, &pw, had_pw)?;
        let b = if tunnel_on {
            secret::apply(&kid, Which::Ssh, &ssh, had_ssh)?
        } else {
            if had_ssh {
                secret::delete(&kid, Which::Ssh)?;
            }
            false
        };
        Ok((a, b))
    })
    .await?;
    c.has_password = has_pw;
    if let Some(t) = c.tunnel.as_mut() {
        t.has_secret = has_ssh;
    }
    {
        let _g = state.file.lock().unwrap_or_else(|e| e.into_inner());
        let mut list = store::load(&path)?;
        match list.iter_mut().find(|x| x.id == id) {
            Some(x) => *x = c.clone(),
            None => list.push(c.clone()),
        }
        store::save(&path, &list)?;
    }
    state.evict(&id).await;
    Ok(c)
}

#[tauri::command]
pub async fn db_connection_delete(app: AppHandle, state: State<'_, DbState>, id: String) -> DbResult<()> {
    if id.starts_with(store::PROJECT_PREFIX) {
        return Err(DbError::new(DbErrorKind::Unsupported, "Project connections come from the project .env and cannot be deleted here."));
    }
    let path = store::path(&app)?;
    let linked;
    let has_local_secrets;
    {
        let _g = state.file.lock().unwrap_or_else(|e| e.into_inner());
        let mut list = store::load(&path)?;
        let previous = list.iter().find(|c| c.id == id).ok_or_else(not_found)?;
        linked = previous.source == Source::Linked;
        has_local_secrets = previous.link.as_ref().is_some_and(|l| l.overrides.password)
            || previous.tunnel.as_ref().is_some_and(|t| t.has_secret);
        list.retain(|c| c.id != id);
        store::save(&path, &list)?;
    }
    state.evict(&id).await;
    state.locks.lock(&id, false);
    if linked {
        use tauri::Emitter;
        let _ = app.emit("kova-db-links-changed", &id);
        if !has_local_secrets { return Ok(()); }
    }
    let kid = id.clone();
    blocking(move || {
        secret::delete(&kid, Which::Db)?;
        secret::delete(&kid, Which::Ssh)
    })
    .await
}

#[tauri::command]
pub async fn db_connection_duplicate(app: AppHandle, state: State<'_, DbState>, id: String) -> DbResult<Connection> {
    let src = resolve(&app, &id)?;
    let t = target(&app, src.clone()).await?;
    let new_id = store::new_id();
    let mut c = store::from_input(&store::to_input(&src), new_id.clone(), Source::Saved, None);
    c.name = format!("{} copy", src.name);
    c.source = Source::Saved;
    let (pw, ssh) = (t.password.clone(), t.tunnel_secret.clone());
    let kid = new_id.clone();
    blocking(move || {
        if let Some(p) = &pw {
            secret::set(&kid, Which::Db, p)?;
        }
        if let Some(p) = &ssh {
            secret::set(&kid, Which::Ssh, p)?;
        }
        Ok(())
    })
    .await?;
    c.has_password = t.password.is_some();
    if let Some(tt) = c.tunnel.as_mut() {
        tt.has_secret = t.tunnel_secret.is_some();
    }
    let path = store::path(&app)?;
    let _g = state.file.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = store::load(&path)?;
    list.push(c.clone());
    store::save(&path, &list)?;
    Ok(c)
}

#[tauri::command]
pub async fn db_connection_test(app: AppHandle, input: ConnectionInput, secrets: Secrets, trust: Option<SshHost>, tunnel_only: Option<bool>) -> DbResult<TestResult> {
    let id = input.id.clone().unwrap_or_else(|| "test".into());
    let existing = input.id.as_ref().map(|i| resolve(&app, i)).transpose()?;
    if let Some(link) = existing.as_ref().and_then(|c| c.link.clone()) {
        return env_commands::db_env_test(app, input, link, Some(secrets), trust, tunnel_only).await;
    }
    let mut conn = store::from_input(&input, id, Source::Saved, existing.as_ref());
    if let Some(e) = &existing {
        conn.source = e.source;
        if let (Some(t), Some(et)) = (conn.tunnel.as_mut(), e.tunnel.as_ref()) {
            t.has_secret = et.has_secret;
        }
    }
    // Rahasia dari form menang; kosong/None = pakai yang tersimpan.
    let stored = match &existing {
        Some(_) => target(&app, conn.clone()).await?,
        None => Target { conn: conn.clone(), password: None, tunnel_secret: None },
    };
    let pick = |form: Option<String>, stored: Option<String>| match form {
        Some(v) if !v.is_empty() => Some(v),
        Some(_) => None,
        None => stored,
    };
    let t = Target { conn, password: pick(secrets.password, stored.password), tunnel_secret: pick(secrets.tunnel_secret, stored.tunnel_secret) };
    test_target(t, None, tunnel_only, trust).await
}

async fn test_target(t: Target, uri: Option<&str>, tunnel_only: Option<bool>, trust: Option<SshHost>) -> DbResult<TestResult> {
    let mut steps = Vec::new();
    if tunnel_only == Some(true) {
        let ssh = t.conn.tunnel.as_ref().ok_or_else(|| DbError::new(DbErrorKind::Tunnel, "Enable the SSH tunnel first."))?;
        let start = Instant::now();
        let port = t.conn.port.or(store::default_port(t.conn.kind)).unwrap_or_default();
        let result = tokio::time::timeout(session::STEP_TIMEOUT, super::tunnel::open(ssh, t.tunnel_secret, &t.conn.host, port, trust))
            .await.map_err(|_| DbError::new(DbErrorKind::Tunnel, "The SSH server did not answer in time.").at_step("tunnel"))?;
        steps.push(TestStep { step: "tunnel".into(), ok: result.is_ok(), ms: start.elapsed().as_millis() as u64 });
        return Ok(TestResult { ok: result.is_ok(), server_version: None, steps, error: result.err() });
    }
    Ok(match session::open_with_uri(t, uri, &mut steps, trust).await {
        Ok(s) => {
            let v = s.version.clone();
            s.close().await;
            TestResult { ok: true, server_version: Some(v), steps, error: None }
        }
        Err(e) => TestResult { ok: false, server_version: None, steps, error: Some(e) },
    })
}

#[tauri::command]
pub async fn db_connect(app: AppHandle, state: State<'_, DbState>, id: String, trust: Option<SshHost>) -> DbResult<ConnectInfo> {
    state.evict(&id).await;
    let s = session_with_trust(&app, &state, &id, trust).await?;
    Ok(ConnectInfo { server_version: s.version.clone() })
}

#[tauri::command]
pub async fn db_disconnect(state: State<'_, DbState>, id: String) -> DbResult<()> {
    state.evict(&id).await;
    Ok(())
}

#[tauri::command]
pub async fn db_import_scan(app: AppHandle, state: State<'_, DbState>, source: String, path: Option<String>) -> DbResult<Vec<ImportCandidate>> {
    let found = blocking(move || match source.as_str() {
        "dbeaver" => import::scan_dbeaver(path.as_deref()),
        "navicat" => import::scan_navicat(path.as_deref()),
        _ => Err(DbError::new(DbErrorKind::Unsupported, "Import supports DBeaver and Navicat.")),
    })
    .await?;
    let existing = all_connections(&app)?;
    let mut cache = state.imports.lock().unwrap_or_else(|e| e.into_inner());
    cache.clear();
    let mut list: Vec<ImportCandidate> = found
        .into_iter()
        .map(|(c, s)| {
            cache.insert(import::candidate_key(&c), s);
            c
        })
        .collect();
    import::mark_duplicates(&mut list, &existing);
    Ok(list)
}

#[tauri::command]
pub async fn db_import_apply(app: AppHandle, state: State<'_, DbState>, candidates: Vec<ImportCandidate>) -> DbResult<Vec<Connection>> {
    let mut created = Vec::new();
    let mut secrets = Vec::new();
    {
        let cache = state.imports.lock().unwrap_or_else(|e| e.into_inner());
        for c in candidates.iter().filter(|c| c.unsupported.is_none()) {
            let sec = cache.get(&import::candidate_key(c)).cloned().unwrap_or_default();
            let mut conn = store::from_input(&c.input, store::new_id(), Source::Import, None);
            conn.has_password = sec.password.is_some();
            if let Some(t) = conn.tunnel.as_mut() {
                t.has_secret = sec.tunnel_secret.is_some();
            }
            secrets.push((conn.id.clone(), sec));
            created.push(conn);
        }
    }
    blocking(move || {
        for (id, s) in secrets {
            if let Some(p) = &s.password {
                secret::set(&id, Which::Db, p)?;
            }
            if let Some(p) = &s.tunnel_secret {
                secret::set(&id, Which::Ssh, p)?;
            }
        }
        Ok(())
    })
    .await?;
    let path = store::path(&app)?;
    {
        let _g = state.file.lock().unwrap_or_else(|e| e.into_inner());
        let mut list = store::load(&path)?;
        list.extend(created.iter().cloned());
        store::save(&path, &list)?;
    }
    state.imports.lock().unwrap_or_else(|e| e.into_inner()).clear();
    Ok(created)
}

// Objek

#[tauri::command]
pub async fn db_tree(app: AppHandle, state: State<'_, DbState>, id: String, path: Vec<String>) -> DbResult<Vec<TreeNode>> {
    read(&app, &state, &id, |s| {
        let path = path.clone();
        async move {
            if s.conn.kind == DbKind::Mongodb { super::mongo_browser::tree(&s, &path).await }
            else { catalog::tree(&s, &path).await }
        }
    })
    .await
}

#[tauri::command]
pub async fn db_search_objects(app: AppHandle, state: State<'_, DbState>, id: String, query: String) -> DbResult<Vec<ObjectHit>> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    read(&app, &state, &id, |s| {
        let q = query.clone();
        async move { catalog::search(&s, &q).await }
    })
    .await
}

#[tauri::command]
pub async fn db_ddl(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef) -> DbResult<String> {
    read_in(&app, &state, &id, &table.database, |s| {
        let t = table.clone();
        async move { catalog::ddl(&s, &t).await }
    })
    .await
}

#[tauri::command]
pub async fn db_truncate(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef) -> DbResult<()> {
    write(&app, &state, &id, table.database.clone(), |s| async move {
        let d = s.dialect()?;
        if table.kind == "view" {
            return Err(DbError::new(DbErrorKind::Sql, "A view cannot be emptied."));
        }
        let sql = match d {
            Dialect::Sqlite => format!("DELETE FROM {}", d.table(&table)),
            _ => format!("TRUNCATE TABLE {}", d.table(&table)),
        };
        s.execute_raw(&sql).await
    })
    .await
}

#[tauri::command]
pub async fn db_drop(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef) -> DbResult<()> {
    write(&app, &state, &id, table.database.clone(), |s| async move {
        let d = s.dialect()?;
        let kw = if table.kind == "view" { "VIEW" } else { "TABLE" };
        s.execute_raw(&format!("DROP {} {}", kw, d.table(&table))).await
    })
    .await
}

// Data

#[tauri::command]
pub async fn db_rows(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, query: RowsQuery) -> DbResult<RowsPage> {
    if let Some(search) = &query.search {
        super::search_filter::parse(&search.text)?;
        let job = search.key.as_deref().map(|key| query_commands::QueryJob::start(&state, key)).transpose()?;
        let stop = job.as_ref().map(|job| job.stop.clone()).unwrap_or_default();
        let s = query_commands::query_session(&app, &state, &id, &table.database).await?;
        return page_with_stop(&s, &table, &query, stop).await;
    }
    read_in(&app, &state, &id, &table.database, |s| {
        let (table, query) = (table.clone(), query.clone());
        async move { rows_page(&s, &table, &query).await }
    })
    .await
}

pub async fn rows_page(s: &Session, table: &TableRef, query: &RowsQuery) -> DbResult<RowsPage> {
    page_with_stop(s, table, query, Arc::default()).await
}

async fn page_with_stop(s: &Session, table: &TableRef, query: &RowsQuery, stop: Arc<super::query::Stop>) -> DbResult<RowsPage> {
    let t0 = Instant::now();
    let d = s.dialect()?;
    let cols = table_columns(s, table).await?;
    let limit = query.limit.clamp(1, sql::MAX_LIMIT);
    let (stmt, display) = sql::select_rows(d, table, &cols, query, limit, query.offset)?;
    let classes: Vec<ValueClass> = cols.iter().map(|c| c.class).collect();
    let count = sql::count_rows_capped(d, table, &cols, query)?;
    let (rows, count) = if query.search.is_some() {
        let rows = s.search_read(&stmt, &classes, stop.clone(), None).await?;
        (rows, s.search_read(&count, &[], stop, None).await?)
    } else {
        (s.query(&stmt, Some(&classes)).await?, s.query(&count, None).await?)
    };
    let total = count.rows.first().and_then(|r| match r.first()?.as_ref()? {
        sql::Param::Int(n) => u64::try_from(*n).ok(),
        sql::Param::Text(n) => n.parse().ok(),
        _ => None,
    }).filter(|n| *n <= sql::COUNT_CAP);
    let ro = read_only_reason(table, &cols);
    Ok(RowsPage {
        columns: cols.iter().map(|c| c.to_column(ro.is_none())).collect(),
        rows: rows.rows.into_iter().map(|r| r.into_iter().map(|v| session::to_cell(v, true)).collect()).collect(),
        total,
        read_only_reason: ro,
        ms: t0.elapsed().as_millis() as u64,
        sql: display,
    })
}

#[tauri::command]
pub async fn db_cell(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, key: Key, column: String) -> DbResult<CellFull> {
    read_in(&app, &state, &id, &table.database, |s| {
        let (table, key, column) = (table.clone(), key.clone(), column.clone());
        async move { cell_full(&s, &table, &key, &column).await }
    })
    .await
}

pub async fn cell_full(s: &Session, table: &TableRef, key: &Key, column: &str) -> DbResult<CellFull> {
    let d = s.dialect()?;
    let cols = table_columns(s, table).await?;
    let class = cols.iter().find(|c| c.name == column).map(|c| c.class);
    let stmt = sql::select_cell(d, table, &cols, key, column)?;
    let r = s.query(&stmt, class.map(|c| vec![c]).as_deref()).await?;
    if r.rows.len() != 1 {
        return Err(DbError::new(DbErrorKind::NotFound, "This row was changed or removed; reload the table."));
    }
    let v = r.rows.into_iter().next().and_then(|row| row.into_iter().next()).flatten();
    Ok(match v {
        None | Some(sql::Param::Null) => CellFull { text: None, base64: None, length: 0 },
        Some(sql::Param::Bytes(b)) => CellFull { length: b.len() as u64, base64: Some(base64::engine::general_purpose::STANDARD.encode(&b)), text: None },
        Some(sql::Param::Text(t)) => CellFull { length: t.chars().count() as u64, text: Some(t), base64: None },
        Some(sql::Param::Int(n)) => text_full(n.to_string()),
        Some(sql::Param::Float(f)) => text_full(f.to_string()),
        Some(sql::Param::Bool(b)) => text_full(b.to_string()),
    })
}

fn text_full(t: String) -> CellFull {
    CellFull { length: t.chars().count() as u64, text: Some(t), base64: None }
}

async fn change_stmts(s: &Session, table: &TableRef, changes: &[Change]) -> DbResult<Vec<sql::Stmt>> {
    let d = s.dialect()?;
    if table.kind == "view" {
        return Err(DbError::new(DbErrorKind::Sql, "Views are read-only."));
    }
    let cols = table_columns(s, table).await?;
    changes.iter().map(|c| sql::change_stmt(d, table, &cols, c)).collect()
}

#[tauri::command]
pub async fn db_preview_changes(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, changes: Vec<Change>) -> DbResult<Vec<String>> {
    read_in(&app, &state, &id, &table.database, |s| {
        let (table, changes) = (table.clone(), changes.clone());
        async move { Ok(change_stmts(&s, &table, &changes).await?.into_iter().map(|x| x.display + ";").collect()) }
    })
    .await
}

#[tauri::command]
pub async fn db_apply_changes(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, changes: Vec<Change>) -> DbResult<ApplyResult> {
    write(&app, &state, &id, table.database.clone(), |s| async move { apply_changes(&s, &table, &changes).await }).await
}

pub async fn apply_changes(s: &Session, table: &TableRef, changes: &[Change]) -> DbResult<ApplyResult> {
    let t0 = Instant::now();
    let stmts: Vec<(sql::Stmt, bool)> = change_stmts(s, table, changes).await?.into_iter().map(|x| (x, true)).collect();
    let n = stmts.len() as u64;
    let affected = s.transaction(&stmts).await?;
    Ok(ApplyResult { affected, ms: t0.elapsed().as_millis() as u64, statements: n })
}

#[tauri::command]
pub async fn db_export(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, options: ExportOptions) -> DbResult<ExportResult> {
    read_in(&app, &state, &id, &table.database, |s| {
        let (table, options) = (table.clone(), options.clone());
        async move { export(&s, &table, &options).await }
    })
    .await
}

pub const EXPORT_PAGE: u64 = 2000;

pub async fn export(s: &Session, table: &TableRef, o: &ExportOptions) -> DbResult<ExportResult> {
    let d = s.dialect()?;
    let cols = table_columns(s, table).await?;
    let classes: Vec<ValueClass> = cols.iter().map(|c| c.class).collect();
    let io = |e: std::io::Error| other("The export file could not be written.", e);
    let file = std::fs::File::create(&o.path).map_err(io)?;
    let mut ex = Exporter::new(std::io::BufWriter::new(file), o.format, d, d.table(table), cols.iter().map(|c| c.name.clone()).collect()).map_err(io)?;
    let (mut offset, page, all) = if o.scope == "all" {
        (0, EXPORT_PAGE, true)
    } else {
        (o.query.offset, o.query.limit.clamp(1, sql::MAX_LIMIT), false)
    };
    loop {
        let (stmt, _) = sql::select_rows(d, table, &cols, &o.query, page, offset)?;
        let r = s.query(&stmt, Some(&classes)).await?;
        let n = r.rows.len() as u64;
        for row in r.rows {
            ex.row(&row).map_err(io)?;
        }
        if !all || n < page {
            break;
        }
        offset += page;
    }
    let (rows, bytes) = ex.finish().map_err(io)?;
    Ok(ExportResult { rows, bytes, path: o.path.clone() })
}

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
