//! Koneksi tersimpan (`db-connections.json` di folder config app, tanpa
//! rahasia) dan koneksi tertaut dari `.env` project Kova.

use super::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "db-connections.json";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreFile {
    #[serde(default)]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy_projects: Option<Vec<String>>,
    #[serde(default)]
    pub linked_notice: usize,
    #[serde(default)]
    pub connections: Vec<Connection>,
}

pub fn path(app: &tauri::AppHandle) -> DbResult<PathBuf> {
    use tauri::Manager;
    app.path()
        .app_config_dir()
        .map(|d| d.join(FILE))
        .map_err(|e| DbError::new(DbErrorKind::Other, "Could not find the app config folder.").with_detail(e.to_string()))
}

pub fn read_file(path: &Path) -> DbResult<StoreFile> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|_| DbError::new(DbErrorKind::Other, "Could not read the connection list. Check db-connections.json.")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(StoreFile::default()),
        Err(e) => Err(super::query::io(e)),
    }
}

pub fn load(path: &Path) -> DbResult<Vec<Connection>> {
    Ok(read_file(path)?.connections)
}

pub fn save(path: &Path, list: &[Connection]) -> DbResult<()> {
    let mut file = read_file(path)?;
    file.connections = list.to_vec();
    write_file(path, file)
}

/// Tulis atomik, tanpa nilai env atau kredensial.
pub fn write_file(path: &Path, mut file: StoreFile) -> DbResult<()> {
    for c in &mut file.connections {
        if c.source == Source::Linked {
            c.host.clear();
            c.port = None;
            c.database.clear();
            c.user.clear();
            c.has_password = false;
        }
    }
    let io = |e: std::io::Error| DbError::new(DbErrorKind::Other, "Could not save the connection list.").with_detail(e.to_string());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let body = serde_json::to_string_pretty(&file).map_err(super::query::io)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, body).map_err(io)?;
    std::fs::rename(&tmp, path).map_err(io)?;
    Ok(())
}

pub fn new_id() -> String {
    let mut b = [0u8; 8];
    let _ = getrandom::getrandom(&mut b);
    hex::encode(b)
}

/// Connection baru/terbarui dari isi form. Rahasia diurus terpisah.
pub fn from_input(input: &ConnectionInput, id: String, source: Source, prev: Option<&Connection>) -> Connection {
    Connection {
        id,
        name: input.name.trim().to_string(),
        kind: input.kind,
        host: input.host.trim().to_string(),
        port: input.port,
        user: input.user.clone(),
        database: input.database.clone(),
        has_password: prev.map(|p| p.has_password).unwrap_or(false),
        production: input.production,
        color: input.color.clone(),
        group: input.group.clone().filter(|g| !g.trim().is_empty()),
        tunnel: input.tunnel.clone(),
        tls: input.tls,
        advanced: input.advanced.clone().filter(|a| *a != Advanced::default()),
        source: prev.map(|p| p.source).unwrap_or(source),
        link: None,
        project_id: input.project_id.clone().filter(|p| !p.trim().is_empty()),
        project_name: prev.and_then(|p| p.project_name.clone()),
        env_file: None,
        server_version: prev.and_then(|p| p.server_version.clone()),
        last_used: prev.and_then(|p| p.last_used),
    }
}

pub fn to_input(c: &Connection) -> ConnectionInput {
    ConnectionInput {
        project_id: c.project_id.clone(),
        id: Some(c.id.clone()),
        name: c.name.clone(),
        kind: c.kind,
        host: c.host.clone(),
        port: c.port,
        user: c.user.clone(),
        database: c.database.clone(),
        production: c.production,
        color: c.color.clone(),
        group: c.group.clone(),
        tunnel: c.tunnel.clone(),
        tls: c.tls,
        advanced: c.advanced.clone(),
    }
}

pub fn default_port(kind: DbKind) -> Option<u16> {
    match kind {
        DbKind::Mysql | DbKind::Mariadb => Some(3306),
        DbKind::Postgres => Some(5432),
        DbKind::Redis => Some(6379),
        DbKind::Mongodb => Some(27017),
        DbKind::Mssql => Some(1433),
        DbKind::Sqlite => None,
    }
}

/// Kunci duplikat: kind/host/port/user/database.
pub fn same_target(a: &ConnectionInput, b: &Connection) -> bool {
    let norm_host = |h: &str| match h.trim().to_ascii_lowercase().as_str() {
        "localhost" | "127.0.0.1" | "::1" => "localhost".to_string(),
        h => h.to_string(),
    };
    let fam = |k: DbKind| if k == DbKind::Mariadb { DbKind::Mysql } else { k };
    fam(a.kind) == fam(b.kind)
        && norm_host(&a.host) == norm_host(&b.host)
        && a.port.or(default_port(a.kind)) == b.port.or(default_port(b.kind))
        && a.user == b.user
        && a.database == b.database
}

// Koneksi dari .env project

pub const PROJECT_PREFIX: &str = "project:";

/// Isi .env (tanpa interpolasi) jadi map; baris terakhir menang.
pub fn parse_dotenv(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for l in text.lines() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let l = l.strip_prefix("export ").unwrap_or(l);
        let Some((k, _)) = l.split_once('=') else { continue };
        let k = k.trim();
        if let Some(v) = crate::laravel_tools::queue::dotenv_value(l, k) {
            out.insert(k.to_string(), v);
        }
    }
    out
}

/// Koneksi dari variabel DB_* Laravel. Hasil: (input, password).
pub fn from_env(vars: &BTreeMap<String, String>, project_dir: &Path) -> Option<(ConnectionInput, String)> {
    let get = |k: &str| vars.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let kind = match get("DB_CONNECTION")?.to_ascii_lowercase().as_str() {
        "mysql" => DbKind::Mysql,
        "mariadb" => DbKind::Mariadb,
        "pgsql" | "postgres" | "postgresql" => DbKind::Postgres,
        "sqlite" => DbKind::Sqlite,
        "sqlsrv" => DbKind::Mssql,
        _ => return None,
    };
    let production = get("APP_ENV").is_some_and(|e| e.eq_ignore_ascii_case("production"));
    if kind == DbKind::Sqlite {
        let db = get("DB_DATABASE").unwrap_or_else(|| "database/database.sqlite".into());
        let p = Path::new(&db);
        let full = if p.is_absolute() || db == ":memory:" { p.to_path_buf() } else { project_dir.join(p) };
        return Some((
            ConnectionInput {
                project_id: None,
                id: None,
                name: String::new(),
                kind,
                host: String::new(),
                port: None,
                user: String::new(),
                database: full.to_string_lossy().to_string(),
                production,
                color: None,
                group: None,
                tunnel: None,
                tls: TlsMode::Off,
                advanced: None,
            },
            String::new(),
        ));
    }
    let port = get("DB_PORT").and_then(|p| p.parse().ok()).or(default_port(kind));
    let user = get("DB_USERNAME").unwrap_or_else(|| if kind == DbKind::Postgres { "postgres".into() } else { "root".into() });
    Some((
        ConnectionInput {
            project_id: None,
            id: None,
            name: String::new(),
            kind,
            host: get("DB_HOST").unwrap_or_else(|| "127.0.0.1".into()),
            port,
            user,
            database: get("DB_DATABASE").unwrap_or_else(|| "laravel".into()),
            production,
            color: None,
            group: None,
            tunnel: None,
            tls: TlsMode::Prefer,
            advanced: None,
        },
        vars.get("DB_PASSWORD").cloned().unwrap_or_default(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(s: &str) -> BTreeMap<String, String> {
        parse_dotenv(s)
    }

    #[test]
    fn env_mysql() {
        let v = vars("APP_ENV=local\nDB_CONNECTION=mysql\nDB_HOST=127.0.0.1\nDB_PORT=3307\nDB_DATABASE=acme_shop\nDB_USERNAME=acme\nDB_PASSWORD=\"s3cr#t\"\n");
        let (i, pw) = from_env(&v, Path::new("/home/dev/acme-shop")).unwrap();
        assert_eq!(i.kind, DbKind::Mysql);
        assert_eq!(i.port, Some(3307));
        assert_eq!(i.database, "acme_shop");
        assert_eq!(i.user, "acme");
        assert_eq!(pw, "s3cr#t");
        assert!(!i.production);
    }

    #[test]
    fn env_pgsql_defaults_and_production() {
        let v = vars("APP_ENV=production\nDB_CONNECTION=pgsql\n# DB_HOST=10.0.0.1\n");
        let (i, pw) = from_env(&v, Path::new("/home/dev/acme-api")).unwrap();
        assert_eq!(i.kind, DbKind::Postgres);
        assert_eq!(i.host, "127.0.0.1");
        assert_eq!(i.port, Some(5432));
        assert_eq!(i.user, "postgres");
        assert_eq!(pw, "");
        assert!(i.production);
    }

    #[test]
    fn env_sqlite_relative_and_absolute() {
        let (i, _) = from_env(&vars("DB_CONNECTION=sqlite\n"), Path::new("/home/dev/analytics")).unwrap();
        assert_eq!(Path::new(&i.database), Path::new("/home/dev/analytics/database/database.sqlite"));
        let (i, _) = from_env(&vars("DB_CONNECTION=sqlite\nDB_DATABASE=/var/data/app.db\n"), Path::new("/home/dev/analytics")).unwrap();
        assert_eq!(i.database, "/var/data/app.db");
        assert_eq!(from_env(&vars("DB_CONNECTION=sqlsrv\nDB_HOST=db\n"), Path::new("/x")).unwrap().0.kind, DbKind::Mssql);
        assert!(from_env(&vars("DB_CONNECTION=oracle\n"), Path::new("/x")).is_none());
        assert!(from_env(&vars("APP_NAME=x\n"), Path::new("/x")).is_none());
    }

    #[test]
    fn koneksi_manual_menyimpan_project() {
        let mut input: ConnectionInput = serde_json::from_value(serde_json::json!({
            "id": null, "name": "acme-shop", "kind": "mysql", "host": "localhost", "port": 3306, "user": "root",
            "database": "acme_shop", "production": false, "color": null, "group": null, "tunnel": null, "tls": "prefer"
        }))
        .unwrap();
        assert_eq!(input.project_id, None, "input lama tanpa projectId tetap diterima");
        input.project_id = Some("p1".into());
        let c = from_input(&input, new_id(), Source::Saved, None);
        assert_eq!(c.project_id.as_deref(), Some("p1"));
        assert_eq!(to_input(&c).project_id.as_deref(), Some("p1"));
        input.project_id = Some(" ".into());
        assert_eq!(from_input(&input, new_id(), Source::Saved, None).project_id, None);
    }

    #[test]
    fn store_roundtrip_has_no_secrets() {
        let dir = std::env::temp_dir().join(format!("kova-db-store-{}", new_id()));
        let p = dir.join(FILE);
        let input = ConnectionInput {
            project_id: None,
            id: None,
            name: "acme-shop".into(),
            kind: DbKind::Mysql,
            host: "localhost".into(),
            port: Some(3306),
            user: "root".into(),
            database: "acme_shop".into(),
            production: false,
            color: None,
            group: Some(" ".into()),
            tunnel: None,
            tls: TlsMode::Prefer,
            advanced: None,
        };
        let mut c = from_input(&input, new_id(), Source::Saved, None);
        c.has_password = true;
        save(&p, &[c.clone()]).unwrap();
        let raw = std::fs::read_to_string(&p).unwrap();
        assert!(!raw.to_lowercase().contains("\"password\""));
        let back = load(&p).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].id, c.id);
        assert_eq!(back[0].group, None);
        assert!(same_target(&input, &back[0]));
        let mut other = input.clone();
        other.host = "127.0.0.1".into();
        other.port = None;
        assert!(same_target(&other, &back[0]));
        other.database = "billing".into();
        assert!(!same_target(&other, &back[0]));
        let _ = std::fs::remove_dir_all(dir);
    }
}
