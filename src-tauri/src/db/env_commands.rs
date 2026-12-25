use super::{blocking, secret::{self, Which}, projects, query_commands::query_data, DbState};
use crate::commands::config::Project;
use crate::db::{env_link::{self, Block}, query, query_history, session, store, types::*};
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager, State};

pub(super) fn project<'a>(list: &'a [Project], id: &str) -> DbResult<&'a Project> {
    list.iter().find(|p| p.id == id && !p.path.trim().is_empty())
        .ok_or_else(|| DbError::new(DbErrorKind::NotFound, "This project no longer exists. Remove the linked connection."))
}

pub(super) fn linked(list: &[Project], conn: Connection) -> DbResult<env_link::Resolved> {
    let link = conn.link.as_ref().ok_or_else(super::not_found)?;
    env_link::resolve(project(list, &link.project_id)?, conn)
}

#[tauri::command]
pub fn db_env_projects(app: AppHandle) -> Vec<EnvProject> {
    projects(&app).into_iter().filter(|p| !p.path.trim().is_empty())
        .map(|p| EnvProject { id: p.id, name: p.name, path: p.path }).collect()
}

#[tauri::command]
pub fn db_env_sources(app: AppHandle, project_id: String) -> DbResult<Vec<EnvSource>> {
    env_link::sources(project(&projects(&app), &project_id)?)
}

#[tauri::command]
pub fn db_env_preview(app: AppHandle, project_id: String, source: EnvSource) -> DbResult<Vec<EnvLine>> {
    let block = Block::read(project(&projects(&app), &project_id)?, &source)?;
    Ok(block.preview(&project_id, &source, &super::saved(&app)?))
}

#[tauri::command]
pub fn db_env_guess(app: AppHandle, project_id: String, source: EnvSource, lines: [usize; 2], picks: Option<Vec<usize>>) -> DbResult<EnvGuess> {
    let list = projects(&app);
    let item = project(&list, &project_id)?;
    Block::read(item, &source)?.guess_picked(item, lines, &picks.unwrap_or_default())
}

fn form(app: &AppHandle, input: &ConnectionInput, link: EnvLink) -> DbResult<env_link::Resolved> {
    if link.lines[0] == 0 || link.lines[0] > link.lines[1] {
        return Err(DbError::new(DbErrorKind::Other, "Choose the lines for this connection."));
    }
    let mut conn = store::from_input(input, input.id.clone().unwrap_or_else(store::new_id), Source::Linked, None);
    if let Some(t) = &conn.tunnel {
        if t.host.trim().is_empty() || t.user.trim().is_empty() || t.port == 0 ||
            (t.auth == "key" && t.key_path.as_deref().is_none_or(|path| path.trim().is_empty())) {
            return Err(DbError::new(DbErrorKind::Tunnel, "Check the SSH host, port, user and authentication settings."));
        }
    }
    if let Some(id) = &input.id {
        let previous = super::saved(app)?.into_iter().find(|c| &c.id == id && c.source == Source::Linked &&
            c.project_id.as_ref() == Some(&link.project_id)).ok_or_else(super::not_found)?;
        if let Some(t) = &mut conn.tunnel {
            t.has_secret = previous.tunnel.is_some_and(|old| old.has_secret);
        }
    } else if let Some(t) = &mut conn.tunnel {
        t.has_secret = false;
    }
    conn.project_id = Some(link.project_id.clone());
    conn.env_file = Some(link.source.name.clone());
    conn.link = Some(link);
    linked(&projects(app), conn)
}

fn local_password(conn: &Connection) -> bool {
    conn.link.as_ref().is_some_and(|l| l.overrides.password)
}

fn required_password() -> DbError {
    DbError::new(DbErrorKind::Keyring, "Enter the password override or switch back to Environment.")
}

// Tab project punya ID sementara. Rahasia selalu milik koneksi asal.
pub(super) async fn credentials(app: &AppHandle, target: &mut session::Target, secrets: Secrets) -> DbResult<()> {
    let c = &target.conn;
    let id = if c.id.starts_with(crate::db::project::TAB_PREFIX) {
        app.state::<DbState>().project_tabs.lock().map_err(query::io)?
            .get(&c.id).ok_or_else(super::not_found)?.linked_id.clone()
    } else { crate::db::redis_databases::split(&c.id).0.to_string() };
    let local = local_password(c);
    let ssh = c.tunnel.as_ref().is_some_and(|t| t.has_secret);
    let (pw, tunnel) = blocking(move || {
        let read = |value: Option<String>, which, stored| match value {
            Some(v) => Ok((!v.is_empty()).then_some(v)),
            None if stored => secret::get(&id, which),
            None => Ok(None),
        };
        Ok((read(secrets.password, Which::Db, local)?, read(secrets.tunnel_secret, Which::Ssh, ssh)?))
    }).await?;
    if local { target.password = Some(pw.ok_or_else(required_password)?); }
    target.tunnel_secret = tunnel;
    Ok(())
}

#[tauri::command]
pub async fn db_env_test(app: AppHandle, input: ConnectionInput, link: EnvLink,
    secrets: Option<Secrets>, trust: Option<SshHost>, tunnel_only: Option<bool>) -> DbResult<TestResult> {
    let mut resolved = form(&app, &input, link)?;
    credentials(&app, &mut resolved.target, secrets.unwrap_or_default()).await?;
    let mut result = super::test_target(resolved.target, resolved.mongo_uri.as_deref(), tunnel_only, trust).await?;
    if let Some(error) = &mut result.error { error.detail = None; }
    Ok(result)
}

fn save_secrets(conn: &mut Connection, old: Option<&Connection>, secrets: Secrets) -> DbResult<()> {
    let id = &conn.id;
    let had_pw = old.is_some_and(local_password);
    if local_password(conn) {
        if secrets.password.as_deref() == Some("") || (!had_pw && secrets.password.is_none()) {
            return Err(required_password());
        }
        secret::apply(id, Which::Db, &secrets.password, had_pw)?;
    } else if had_pw {
        secret::delete(id, Which::Db)?;
    }
    let had_ssh = old.and_then(|c| c.tunnel.as_ref()).is_some_and(|t| t.has_secret);
    if let Some(t) = &mut conn.tunnel {
        t.has_secret = secret::apply(id, Which::Ssh, &secrets.tunnel_secret, had_ssh)?;
    } else if had_ssh {
        secret::delete(id, Which::Ssh)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn db_env_save(app: AppHandle, state: State<'_, DbState>, input: ConnectionInput, link: EnvLink,
    secrets: Option<Secrets>) -> DbResult<Connection> {
    if input.name.trim().is_empty() {
        return Err(DbError::new(DbErrorKind::Other, "Give the connection a name."));
    }
    migrate(&app, false)?;
    let mut conn = form(&app, &input, link)?.target.conn;
    crate::db::session::advanced::check(&conn)?;
    let previous = super::saved(&app)?.into_iter().find(|c| c.id == conn.id);
    conn = blocking(move || {
        save_secrets(&mut conn, previous.as_ref(), secrets.unwrap_or_default())?;
        Ok(conn)
    }).await?;
    let path = store::path(&app)?;
    {
        let _guard = state.file.lock().map_err(query::io)?;
        let mut list = store::load(&path)?;
        if let Some(id) = input.id {
            let old = list.iter_mut().find(|c| c.id == id && c.source == Source::Linked &&
                c.project_id == conn.project_id).ok_or_else(super::not_found)?;
            conn.last_used = old.last_used;
            *old = conn.clone();
        } else {
            list.push(conn.clone());
        }
        store::save(&path, &list)?;
    }
    state.locks.lock(&conn.id, true);
    state.evict(&conn.id).await;
    let tabs: Vec<_> = state.project_tabs.lock().map_err(query::io)?.iter()
        .filter(|(_, tab)| tab.linked_id == conn.id).map(|(id, _)| id.clone()).collect();
    for id in tabs {
        state.project_tabs.lock().map_err(query::io)?.remove(&id);
        state.evict(&id).await;
    }
    let _ = app.emit("kova-db-links-changed", &conn.id);
    Ok(conn)
}

// Snapshot eligibility once, before users can add projects on this version.
// Do not read .env files or migrate data until the database UI opens.
pub fn prepare_upgrade(app: &AppHandle) -> DbResult<()> {
    let path = store::path(app)?;
    let mut data = store::read_file(&path)?;
    if data.version < 2 && data.legacy_projects.is_none() {
        let projects = crate::commands::config::load_config(app).map_err(query::io)?.projects;
        if projects.is_empty() {
            data.version = 2;
        } else {
            data.legacy_projects = Some(projects.into_iter().map(|p| p.id).collect());
        }
        store::write_file(&path, data)?;
    }
    Ok(())
}

fn migrate_file(path: &Path, dir: &Path, projects: &[Project], consume: bool) -> DbResult<usize> {
    let mut data = store::read_file(path)?;
    if data.version < 2 {
        let eligible = data.legacy_projects.take();
        let mut old_ids = vec![];
        for item in projects.iter().filter(|p| !p.path.trim().is_empty()) {
            if eligible.as_ref().is_some_and(|ids| !ids.contains(&item.id)) { continue; }
            if let Some(conn) = env_link::legacy(item)? {
                query_history::move_project_data(dir, &item.id, &conn.id)?;
                old_ids.push(format!("{}{}", store::PROJECT_PREFIX, item.id));
                old_ids.push(crate::db::project::environment_id(&item.id, None, "sql"));
                data.connections.push(conn);
                data.linked_notice += 1;
            }
        }
        data.version = 2;
        store::write_file(path, data)?;
        // Do not remove the old history until the new list is durable.
        query_history::clear(dir, &old_ids)?;
        data = store::read_file(path)?;
    }
    let count = data.linked_notice;
    if consume && count > 0 {
        data.linked_notice = 0;
        store::write_file(path, data)?;
    }
    Ok(count)
}

pub(super) fn migrate(app: &AppHandle, consume: bool) -> DbResult<usize> {
    let state = app.state::<DbState>();
    let _file = state.file.lock().map_err(query::io)?;
    let _history = state.history_file.lock().map_err(query::io)?;
    // Jangan tandai migrasi selesai jika daftar project gagal dibaca.
    let items = crate::commands::config::load_config(app).map_err(query::io)?.projects;
    migrate_file(&store::path(app)?, &query_data(app)?, &items, consume)
}

#[tauri::command]
pub fn db_env_migrate(app: AppHandle) -> DbResult<usize> {
    migrate(&app, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rahasia_override_dan_tunnel_hanya_di_keyring() {
        let dir = tempfile::tempdir().unwrap();
        let item = Project { id: "shop".into(), name: "acme-shop".into(),
            path: dir.path().to_string_lossy().into_owned(), ..Project::default() };
        std::fs::write(dir.path().join(".env"), "DB_CONNECTION=mysql\nDB_HOST=localhost\nDB_DATABASE=analytics\n").unwrap();
        let mut c = env_link::legacy(&item).unwrap().unwrap();
        c.link.as_mut().unwrap().overrides.password = true;
        c.tunnel = Some(Tunnel { kind: "ssh".into(), host: "bastion.example.test".into(), port: 22,
            user: "reader".into(), auth: "password".into(), key_path: None, has_secret: false });
        assert!(save_secrets(&mut c, None, Secrets::default()).is_err());
        save_secrets(&mut c, None, Secrets {
            password: Some("fixture-db".into()), tunnel_secret: Some("fixture-ssh".into())
        }).unwrap();
        let path = dir.path().join(store::FILE);
        store::save(&path, &[c.clone()]).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("fixture-"));
        let old = store::load(&path).unwrap().remove(0);
        assert!(old.tunnel.as_ref().unwrap().has_secret && local_password(&old));
        assert_eq!(secret::get(&old.id, Which::Db).unwrap().as_deref(), Some("fixture-db"));
        c.link.as_mut().unwrap().overrides.password = false;
        c.tunnel = None;
        save_secrets(&mut c, Some(&old), Secrets::default()).unwrap();
        for which in [Which::Db, Which::Ssh] {
            assert!(secret::get(&c.id, which).unwrap().is_none());
        }
    }

    #[test]
    fn migrasi_sekali_memindahkan_riwayat_draf_dan_menyimpan_hanya_nama_key() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = root.join(store::FILE);
        let item = Project {
            id: "shop".into(), name: "acme-shop".into(),
            path: root.to_string_lossy().into_owned(), ..Project::default()
        };
        std::fs::write(root.join(".env"), "DB_CONNECTION=mysql\nDB_HOST=db.example.test\nDB_PORT=7777\nDB_USERNAME=sqlreader\nDB_DATABASE=analytics\nDB_PASSWORD=fixture-secret\n").unwrap();
        let new_project = Project { id: "new".into(), ..item.clone() };
        store::write_file(&path, store::StoreFile {
            version: 1, legacy_projects: Some(vec![item.id.clone()]), ..Default::default()
        }).unwrap();
        let old = "project:shop";
        query_history::append(root, QueryHistoryEntry {
            connection_id: old.into(), database: "analytics".into(), sql: "SELECT 1".into(),
            time: 1, ms: 2, ok: true, rows: Some(1), error: None,
        }).unwrap();
        query_history::draft(root, old, Some("SELECT 2".into())).unwrap();
        assert_eq!(migrate_file(&path, root, &[item.clone(), new_project], false).unwrap(), 1);
        assert_eq!(migrate_file(&path, root, std::slice::from_ref(&item), true).unwrap(), 1);
        assert_eq!(migrate_file(&path, root, &[item], true).unwrap(), 0);
        let connections = store::load(&path).unwrap();
        assert_eq!(connections.len(), 1);
        let id = &connections[0].id;
        assert_eq!(id, &env_link::migrated_id("shop"));
        let file = std::fs::read_to_string(&path).unwrap();
        for secret in ["db.example.test", "7777", "analytics", "sqlreader", "fixture-secret"] {
            assert!(!file.contains(secret));
        }
        assert!(file.contains("DB_PASSWORD"));
        let history = query_history::list(root, std::slice::from_ref(id)).unwrap();
        assert_eq!(history.len(), 1);
        assert!(query_history::list(root, &[old.into()]).unwrap().is_empty());
        assert_eq!(&history[0].connection_id, id);
        assert_eq!(history[0].sql, "SELECT 1");
        assert_eq!(query_history::draft(root, id, None).unwrap(), "SELECT 2");
        assert_eq!(linked(&[], connections[0].clone()).err().unwrap().kind, DbErrorKind::NotFound);
    }
}
