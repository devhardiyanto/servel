//! Resolve project links from the current environment. Only the masked preview
//! and public connection fields cross IPC. Passwords stay in the session target.
use super::{project, session::Target, store, types::*};
use crate::commands::config::Project;
use std::{collections::BTreeMap, path::Path};

type Values = BTreeMap<String, String>;

fn invalid(message: &str) -> DbError {
    DbError::new(DbErrorKind::Unsupported, message)
}

fn missing(name: &str) -> DbError {
    DbError::new(DbErrorKind::NotFound, format!("{name} is missing. Edit the connection keys."))
}

fn env_file(name: &str) -> bool {
    (name == ".env" || (name.starts_with(".env.") && name.len() > 5))
        && !name.eq_ignore_ascii_case(".env.example")
        && !name.contains(['/', '\\', ':'])
}

pub fn sources(project: &Project) -> DbResult<Vec<EnvSource>> {
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&project.path) {
        for entry in entries {
            let entry = entry.map_err(super::query::io)?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
            if env_file(&name) && entry.file_type().is_ok_and(|ty| ty.is_file()) {
                files.push(EnvSource { kind: EnvSourceKind::File, name });
            }
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files.push(EnvSource { kind: EnvSourceKind::Environment, name: "Default".into() });
    files.extend(project.envs.iter().map(|e| EnvSource {
        kind: EnvSourceKind::Environment,
        name: e.name.clone(),
    }));
    Ok(files)
}

fn read_env(root: &Path, name: &str, optional: bool) -> DbResult<String> {
    if !env_file(name) { return Err(invalid("Select an env file from the project folder.")); }
    let path = root.join(name);
    match std::fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() => std::fs::read_to_string(path)
            .map_err(|_| invalid("Could not read this env file as UTF-8.")),
        Err(e) if optional && e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        _ => Err(missing(name)),
    }
}

// Preserve line numbers for files, including blank lines and comments.
#[derive(Default)]
pub struct Block {
    rows: Vec<(String, String)>,
}

impl Block {
    pub fn read(project: &Project, source: &EnvSource) -> DbResult<Self> {
        let root = Path::new(&project.path);
        let rows = match source.kind {
            EnvSourceKind::File => read_env(root, &source.name, false)?.lines().map(|line| {
                store::parse_dotenv(line).into_iter().next().unwrap_or_else(|| {
                    let comment = line.trim().strip_prefix('#').map(|s| format!("#{s}")).unwrap_or_default();
                    (String::new(), comment)
                })
            }).collect(),
            EnvSourceKind::Environment => {
                let env = if source.name == "Default" { None } else {
                    Some(project.envs.iter().find(|env| env.name == source.name)
                        .ok_or_else(|| missing(&source.name))?)
                };
                let mut values = store::parse_dotenv(&read_env(root, ".env", true)?);
                values.extend(project.env.clone());
                if let Some(env) = env { values.extend(env.vars.clone()); }
                values.into_iter().collect()
            }
        };
        Ok(Self { rows })
    }

    fn values(&self) -> Values {
        self.rows.iter().filter(|(key, _)| !key.is_empty()).cloned().collect()
    }

    pub fn preview(&self, project: &str, source: &EnvSource, list: &[Connection]) -> Vec<EnvLine> {
        self.rows.iter().enumerate().map(|(index, (key, value))| {
            let secret = is_secret(key, value) || (key.is_empty() && secret_name(value))
                || list.iter().filter_map(|c| c.link.as_ref()).any(|l| {
                    l.project_id == project && &l.source == source && l.keys.password.as_ref() == Some(key)
                });
            let used = list.iter().find(|c| c.link.as_ref().is_some_and(|l| {
                l.project_id == project && &l.source == source && l.keys.names().any(|name| name == key)
            }));
            EnvLine {
                line: index + 1,
                key: key.clone(),
                value: if secret { "••••••••".into() } else { value.clone() },
                secret,
                comment: key.is_empty() && !value.is_empty(),
                used_by: used.map(|c| c.name.clone()),
            }
        }).collect()
    }

    pub fn guess(&self, project: &Project, [start, end]: [usize; 2]) -> DbResult<EnvGuess> {
        if start == 0 || end < start || end > self.rows.len() { return Err(invalid("Select a block of env lines.")); }
        let mut keys = EnvKeys::default();
        let mut kind = None;
        let mut prefix = String::new();
        for (key, value) in &self.rows[start-1..end] {
            let upper = key.to_ascii_uppercase();
            let Some((base, suffix)) = field_parts(&upper) else { continue };
            let slot = match suffix {
                "HOST" => &mut keys.host,
                "PORT" => &mut keys.port,
                "DATABASE" | "DB" | "NAME" => &mut keys.database,
                "USER" | "USERNAME" => &mut keys.user,
                "PASS" | "PASSWD" | "PASSWORD" => &mut keys.password,
                "URI" | "URL" | "DSN" => {
                    kind = value.split_once(':').and_then(|(scheme, _)| driver(scheme)).or(kind);
                    &mut keys.url
                }
                "CONNECTION" => {
                    kind = driver(value).or(kind);
                    continue;
                }
                _ => continue,
            };
            if prefix.is_empty() { prefix = base.trim_start_matches("DB_").to_ascii_lowercase(); }
            if upper.starts_with("REDIS_") { kind.get_or_insert(DbKind::Redis); }
            slot.get_or_insert_with(|| key.clone());
        }
        if prefix.is_empty() || prefix == "db" { prefix = "main".into(); }
        let name = format!("{} · {prefix}", project.name);
        let values = self.values();
        let host = keys.host.as_ref().and_then(|k| values.get(k)).map(String::as_str).unwrap_or("");
        let kind = kind.or_else(|| azure_driver(host)).unwrap_or(DbKind::Mysql);
        let production = assemble(kind, &keys, &values, Path::new(&project.path), "env")
            .map(|(input, _, uri)| project::is_remote(&input, uri.as_deref()))
            .unwrap_or(kind != DbKind::Sqlite);
        Ok(EnvGuess { kind, keys, name, production })
    }
}

// DB_LOG_HOST dan DB_HOST_LOG mengacu ke kelompok yang sama.
fn field_parts(key: &str) -> Option<(&str, &str)> {
    if let Some((field, group)) = key.strip_prefix("DB_").and_then(|rest| rest.split_once('_')) {
        if !group.is_empty() && matches!(field, "HOST" | "PORT" | "DATABASE" | "DB" | "NAME" |
            "USER" | "USERNAME" | "PASS" | "PASSWD" | "PASSWORD" | "URI" | "URL" | "DSN" | "CONNECTION") {
            return Some((group, field));
        }
    }
    key.rsplit_once('_')
}

fn azure_driver(host: &str) -> Option<DbKind> {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.ends_with(".postgres.database.azure.com") { Some(DbKind::Postgres) }
    else if host.ends_with(".mysql.database.azure.com") { Some(DbKind::Mysql) }
    else if project::azure_redis(&host) { Some(DbKind::Redis) }
    else { None }
}

impl EnvKeys {
    pub fn names(&self) -> impl Iterator<Item = &String> {
        [&self.host, &self.port, &self.database, &self.user, &self.password, &self.url]
            .into_iter().flatten()
    }
}

fn secret_name(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    ["PASSWORD", "PASSWD", "SECRET", "TOKEN", "KEY"].iter().any(|s| upper.contains(s))
        || upper.split('_').any(|part| part == "PASS")
}

fn is_secret(key: &str, value: &str) -> bool {
    secret_name(key) || value.contains("://") && (value.contains('@') || secret_name(value))
}

fn driver(name: &str) -> Option<DbKind> {
    match name.trim().to_ascii_lowercase().as_str() {
        "mysql" => Some(DbKind::Mysql),
        "mariadb" => Some(DbKind::Mariadb),
        "postgres" | "postgresql" | "pgsql" => Some(DbKind::Postgres),
        "sqlite" => Some(DbKind::Sqlite),
        "redis" | "rediss" => Some(DbKind::Redis),
        "mongodb" | "mongodb+srv" => Some(DbKind::Mongodb),
        _ => None,
    }
}

fn decode(s: &str) -> DbResult<String> {
    percent_encoding::percent_decode_str(s).decode_utf8()
        .map(|v| v.into_owned()).map_err(|_| invalid("Check the connection URL encoding."))
}

fn parse_url(input: &mut ConnectionInput, value: &str) -> DbResult<String> {
    let error = || invalid("Check the connection URL and database type.");
    let (scheme, tail) = value.split_once(':').ok_or_else(error)?;
    let kind = driver(scheme).ok_or_else(error)?;
    if kind != input.kind && !matches!((input.kind, kind), (DbKind::Mariadb, DbKind::Mysql) | (DbKind::Mysql, DbKind::Mariadb)) {
        return Err(error());
    }
    if kind == DbKind::Sqlite {
        if is_secret("", value) { return Err(error()); }
        input.database = decode(tail.strip_prefix("//").unwrap_or(tail).split('?').next().unwrap_or_default())?;
        return Ok(String::new());
    }
    // A Mongo replica set can contain several host:port pairs. Parse credentials
    // and options against one host, then pass the original URI to the driver.
    let first;
    let url = if kind == DbKind::Mongodb {
        let rest = tail.strip_prefix("//").ok_or_else(error)?;
        let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
        let authority = rest[..authority_end].split(',').next().ok_or_else(error)?;
        first = format!("{scheme}://{authority}{}", &rest[authority_end..]);
        &first
    } else { value };
    let url = tauri::Url::parse(url).map_err(|_| error())?;
    input.user = decode(url.username())?;
    if kind == DbKind::Mongodb {
        let (host, port, database) = project::mongo_host(value).ok_or_else(error)?;
        input.host = host;
        input.port = port;
        input.database = decode(&database)?;
    } else {
        input.host = url.host_str().ok_or_else(error)?.trim_matches(['[', ']']).into();
        input.port = url.port();
        input.database = decode(url.path().trim_start_matches('/'))?;
    }
    if scheme == "rediss" || scheme == "mongodb+srv" || url.query_pairs().any(|(k, v)| {
        matches!(k.as_ref(), "tls" | "ssl" | "sslmode") && matches!(v.as_ref(), "require" | "verify-full" | "verify-ca" | "true")
    }) {
        input.tls = TlsMode::Require;
    }
    decode(url.password().unwrap_or_default())
}

fn assemble(kind: DbKind, keys: &EnvKeys, values: &Values, root: &Path, source: &str)
    -> DbResult<(ConnectionInput, String, Option<String>)> {
    assemble_with(kind, keys, values, root, source, &EnvOverrides::default())
}

fn assemble_with(kind: DbKind, keys: &EnvKeys, values: &Values, root: &Path, source: &str, local: &EnvOverrides)
    -> DbResult<(ConnectionInput, String, Option<String>)> {
    if kind == DbKind::Mongodb && keys.url.is_some() && local != &EnvOverrides::default() {
        return Err(invalid("Map individual MongoDB fields before setting overrides."));
    }
    if kind == DbKind::Sqlite && (local.host.is_some() || local.port.is_some() || local.user.is_some() || local.password) {
        return Err(invalid("SQLite only supports a database file override."));
    }
    let mut keys = keys.clone();
    if local.host.is_some() { keys.host = None; }
    if local.port.is_some() { keys.port = None; }
    if local.user.is_some() { keys.user = None; }
    if local.database.is_some() { keys.database = None; }
    if local.password { keys.password = None; }
    for value in [&local.host, &local.user, &local.database].into_iter().flatten() {
        if value.contains("://") { return Err(invalid("Map URLs using the URL field.")); }
    }
    if local.port == Some(0) { return Err(invalid("Enter a port from 1 to 65535.")); }
    for key in keys.names() {
        if !values.contains_key(key) {
            return Err(DbError::new(DbErrorKind::NotFound, format!("{key} is missing from {source}. Edit the connection keys.")));
        }
    }
    let get = |key: &Option<String>| key.as_ref().and_then(|key| values.get(key)).cloned();
    for name in [&keys.host, &keys.user, &keys.port, &keys.database].into_iter().flatten() {
        if is_secret(name, &values[name]) || Some(name) == keys.password.as_ref() || Some(name) == keys.url.as_ref() {
            return Err(invalid("Map secrets only to Password or URL."));
        }
    }
    let mut input = ConnectionInput {
        id: None, name: String::new(), kind, host: String::new(), port: None, user: String::new(),
        database: String::new(), production: false, color: None, group: None, tunnel: None,
        tls: if matches!(kind, DbKind::Mysql | DbKind::Mariadb | DbKind::Postgres) { TlsMode::Prefer } else { TlsMode::Off },
    };
    if keys.url.as_deref().is_some_and(secret_name) || keys.url.is_some() && keys.url == keys.password {
        return Err(invalid("A password key cannot be used as a connection URL."));
    }
    let url = get(&keys.url);
    if kind == DbKind::Mongodb && url.is_some() && keys.names().count() != 1 {
        return Err(invalid("For MongoDB, map either a URL or individual fields."));
    }
    let mut password = if let Some(value) = &url { parse_url(&mut input, value)? } else { String::new() };
    if let Some(value) = get(&keys.host) { input.host = value.trim().into(); }
    if let Some(value) = get(&keys.port).filter(|v| !v.trim().is_empty()) {
        input.port = Some(value.trim().parse::<u16>().ok().filter(|&p| p != 0)
            .ok_or_else(|| invalid("Enter a valid port in the env source."))?);
    }
    if let Some(value) = get(&keys.user) { input.user = value; }
    if let Some(value) = get(&keys.database) { input.database = value; }
    if let Some(value) = get(&keys.password) { password = value; }
    if let Some(host) = &local.host { input.host = host.trim().into(); }
    if let Some(port) = local.port { input.port = Some(port); }
    if let Some(user) = &local.user { input.user.clone_from(user); }
    if let Some(database) = &local.database { input.database.clone_from(database); }
    if local.password { password.clear(); }
    if kind == DbKind::Sqlite {
        if input.database.is_empty() { return Err(invalid("Select the SQLite database path key.")); }
        if input.database != ":memory:" {
            input.database = root.join(&input.database).to_string_lossy().into_owned();
        }
    } else {
        if input.host.is_empty() { return Err(invalid("Select a host or URL key.")); }
        if kind == DbKind::Redis {
            project::redis_transport(&mut input);
            if keys.host.as_deref() == Some("REDIS_HOST") && values.get("REDIS_SCHEME").is_some_and(|s| s.eq_ignore_ascii_case("tls")) {
                input.tls = TlsMode::Require;
            }
        } else {
            input.port = input.port.or(store::default_port(kind));
        }
    }
    if kind == DbKind::Redis {
        if password == "null" { password.clear(); }
        if input.database.is_empty() { input.database = "0".into(); }
        if input.database.parse::<u32>().is_err() { return Err(invalid("Choose a numeric Redis database.")); }
    }
    Ok((input, password, url.filter(|_| kind == DbKind::Mongodb)))
}

pub struct Resolved {
    pub target: Target,
    pub mongo_uri: Option<String>,
    pub remote: bool,
}

pub fn resolve(project: &Project, mut conn: Connection) -> DbResult<Resolved> {
    let link = conn.link.as_ref().ok_or_else(|| invalid("Edit the connection keys."))?;
    let mut values = Block::read(project, &link.source)?.values();
    let mut keys = link.keys.clone();
    // Older Laravel SQLite projects often only specify DB_CONNECTION=sqlite.
    // Preserve their implicit path, never a fallback for a missing mapped key.
    if conn.kind == DbKind::Sqlite && keys == EnvKeys::default() && conn.id == migrated_id(&project.id) {
        keys.database = Some("DB_DATABASE".into());
        values.entry("DB_DATABASE".into()).or_insert_with(|| "database/database.sqlite".into());
    }
    let (input, password, mongo_uri) = assemble_with(conn.kind, &keys, &values, Path::new(&project.path), &link.source.name, &link.overrides)?;
    if conn.tunnel.is_some() && (mongo_uri.is_some() || conn.kind == DbKind::Sqlite) {
        return Err(invalid("SSH requires a network database. For MongoDB, map individual fields instead of a URL."));
    }
    let remote = project::is_remote(&input, mongo_uri.as_deref()) || conn.tunnel.is_some();
    conn.host = input.host;
    conn.port = input.port;
    conn.user = input.user;
    conn.database = input.database;
    // Redis Auto mengikuti sumber. Jangan teruskan Prefer SQL sebagai TLS tanpa verifikasi.
    conn.tls = match conn.kind {
        DbKind::Redis | DbKind::Mongodb if conn.tls == TlsMode::Require => TlsMode::Require,
        DbKind::Mysql | DbKind::Mariadb | DbKind::Postgres if input.tls != TlsMode::Require => conn.tls,
        _ => input.tls,
    };
    conn.has_password = link.overrides.password || !password.is_empty();
    conn.project_name = Some(project.name.clone());
    Ok(Resolved {
        target: Target { conn, password: Some(password).filter(|pw| !pw.is_empty()), tunnel_secret: None },
        mongo_uri,
        remote,
    })
}

/// Stable across retries, even if a migration was interrupted before the
/// store was committed. Also identifies layouts whose filenames hash the
/// old project ID with an arbitrary database name.
pub fn migrated_id(project_id: &str) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(format!("{}{}", store::PROJECT_PREFIX, project_id));
    format!("linked-{}", hex::encode(hash))
}

pub fn legacy(project: &Project) -> DbResult<Option<Connection>> {
    let source = EnvSource { kind: EnvSourceKind::File, name: ".env".into() };
    if !Path::new(&project.path).join(".env").is_file() { return Ok(None); }
    // An unreadable .env never produced an automatic connection. A stale
    // project must not prevent the migration of every other project.
    let Ok(block) = Block::read(project, &source) else { return Ok(None) };
    let values = block.values();
    let Some(kind) = values.get("DB_CONNECTION").and_then(|name| driver(name)) else { return Ok(None) };
    let Some((mut input, _)) = project::input(&values, Path::new(&project.path), match kind {
        DbKind::Redis => "redis",
        DbKind::Mongodb => "mongodb",
        _ => "sql",
    }) else { return Ok(None) };
    input.production |= project::is_remote(&input, values.get("MONGODB_URI").map(String::as_str));
    input.name = format!("{} · main", project.name);
    let mut conn = store::from_input(&input, migrated_id(&project.id), Source::Linked, None);
    let key = |name: &str| values.contains_key(name).then(|| name.to_owned());
    let keys = if kind == DbKind::Mongodb && values.contains_key("MONGODB_URI") {
        EnvKeys { url: key("MONGODB_URI"), ..Default::default() }
    } else if kind == DbKind::Redis && values.contains_key("REDIS_HOST") {
        EnvKeys { host: key("REDIS_HOST"), port: key("REDIS_PORT"), database: key("REDIS_DB"),
            user: key("REDIS_USERNAME"), password: key("REDIS_PASSWORD"), url: None }
    } else if kind == DbKind::Sqlite {
        EnvKeys { database: key("DB_DATABASE"), ..Default::default() }
    } else {
        EnvKeys { host: key("DB_HOST"), port: key("DB_PORT"), database: key("DB_DATABASE"),
            user: key("DB_USERNAME"), password: key("DB_PASSWORD"), url: None }
    };
    let mut lines = block.rows.iter().enumerate().filter(|(_, (k, _))| {
        k == "DB_CONNECTION" || keys.names().any(|v| v == k)
    }).map(|(i, _)| i + 1);
    let first = lines.next().unwrap_or(1);
    let last = lines.next_back().unwrap_or(first);
    conn.link = Some(EnvLink { overrides: EnvOverrides::default(), project_id: project.id.clone(), source, keys, lines: [first, last] });
    conn.project_id = Some(project.id.clone());
    conn.project_name = Some(project.name.clone());
    conn.env_file = Some(".env".into());
    Ok(Some(conn))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::config::ProjectEnv;
    use crate::db::session::{open, Pool};

    fn fixture(path: &Path, text: &str) -> Project {
        std::fs::write(path.join(".env"), text).unwrap();
        Project {
            id: "shop".into(), name: "acme-shop".into(), path: path.to_string_lossy().into_owned(),
            ..Project::default()
        }
    }

    #[test]
    fn akhiran_dan_jenis_koneksi_ditebak_dari_blok_terpilih() {
        let dir = tempfile::tempdir().unwrap();
        for (database, user, password) in [
            ("DATABASE", "USER", "PASSWORD"), ("NAME", "USERNAME", "PASS"), ("DB", "USER", "PASS"),
        ] {
            let project = fixture(dir.path(), &format!(
                "DB_CONNECTION=mysql\nDB_LOG_CONNECTION=pgsql\nDB_LOG_HOST=localhost\nDB_LOG_PORT=\nDB_LOG_{database}=logs\nDB_LOG_{user}=reader\nDB_LOG_{password}=hidden\n"
            ));
            let source = EnvSource { kind: EnvSourceKind::File, name: ".env".into() };
            let block = Block::read(&project, &source).unwrap();
            let guess = block.guess(&project, [2, 7]).unwrap();
            assert_eq!(guess.name, "acme-shop · log");
            assert_eq!(guess.kind, DbKind::Postgres);
            assert!(!guess.production);
            let (input, pw, _) = assemble(guess.kind, &guess.keys, &block.values(), dir.path(), ".env").unwrap();
            assert_eq!(input.port, Some(5432));
            assert_eq!(input.database, "logs");
            assert_eq!(input.user, "reader");
            assert_eq!(pw, "hidden");
            assert!(block.guess(&project, [0, 2]).is_err());
        }
        let values = store::parse_dotenv("REDIS_HOST=localhost\nREDIS_DB=3\nREDIS_PASSWORD=null");
        let block = Block { rows: values.clone().into_iter().collect() };
        let guess = block.guess(&Project::default(), [1, 3]).unwrap();
        assert_eq!(guess.kind, DbKind::Redis);
        let (input, pw, _) = assemble(guess.kind, &guess.keys, &values, dir.path(), ".env").unwrap();
        assert_eq!(input.database, "3");
        assert!(pw.is_empty());
    }

    #[test]
    fn override_lokal_tidak_mengganti_env_dan_bisa_dilepas() {
        let values = store::parse_dotenv("DB_HOST=localhost\nDB_PORT=5432\nDB_PASSWORD=fixture");
        let keys = EnvKeys { host: Some("DB_HOST".into()), port: Some("DB_PORT".into()),
            password: Some("DB_PASSWORD".into()), ..Default::default() };
        let local = EnvOverrides { host: Some("db.example.test".into()), port: Some(6432),
            database: Some("analytics".into()), user: Some("reader".into()), password: true };
        let (input, pw, _) = assemble_with(DbKind::Postgres, &keys, &values, Path::new("."), ".env", &local).unwrap();
        assert_eq!(input.host, "db.example.test");
        assert_eq!(input.port, Some(6432));
        assert_eq!(input.database, "analytics");
        assert_eq!(input.user, "reader");
        assert!(pw.is_empty());
        let (original, pw, _) = assemble(DbKind::Postgres, &keys, &values, Path::new("."), ".env").unwrap();
        assert_eq!(original.host, "localhost");
        assert_eq!(original.port, Some(5432));
        assert_eq!(pw, "fixture");
    }

    #[test]
    fn redis_azure_memakai_tls_dan_menyamarkan_passwd() {
        let dir = tempfile::tempdir().unwrap();
        let project = fixture(dir.path(), "REDIS_HOST=cache.redis.cache.windows.net\nREDIS_PORT=6380\nREDIS_PASSWD=fixture1\n# REDIS_PASSWD=fixture2\n");
        let source = EnvSource { kind: EnvSourceKind::File, name: ".env".into() };
        let block = Block::read(&project, &source).unwrap();
        let guess = block.guess(&project, [1, 3]).unwrap();
        assert_eq!(guess.keys.password.as_deref(), Some("REDIS_PASSWD"));
        let preview = block.preview(&project.id, &source, &[]);
        assert!(preview[2..].iter().all(|row| row.secret && !row.value.contains("fixture")));
        let (mut input, _, _) = assemble(guess.kind, &guess.keys, &block.values(), dir.path(), ".env").unwrap();
        assert_eq!(input.tls, TlsMode::Require);
        input.tls = TlsMode::Off;
        let mut conn = store::from_input(&input, "test".into(), Source::Linked, None);
        conn.link = Some(EnvLink { overrides: EnvOverrides::default(), project_id: project.id.clone(), source, keys: guess.keys, lines: [1, 3] });
        let target = resolve(&project, conn.clone()).unwrap().target;
        assert_eq!(target.conn.tls, TlsMode::Require);
        assert_eq!(target.conn.database, "0");
        assert!(target.conn.user.is_empty());
        assert_eq!(target.password.as_deref(), Some("fixture1"));
        std::fs::write(dir.path().join(".env"), "REDIS_HOST=localhost\nREDIS_PORT=6379\nREDIS_PASSWD=null\n").unwrap();
        conn.tls = TlsMode::Prefer;
        assert_eq!(resolve(&project, conn.clone()).unwrap().target.conn.tls, TlsMode::Off);
        conn.tls = TlsMode::Require;
        assert_eq!(resolve(&project, conn).unwrap().target.conn.tls, TlsMode::Require);
        assert!(!project::azure_redis("cache.redis.cache.windows.net.example.test"));
    }

    #[test]
    fn azure_postgres_with_group_after_field_and_explicit_tls() {
        let dir = tempfile::tempdir().unwrap();
        let project = fixture(dir.path(), "DB_HOST_REPORTING_APP=shop.postgres.database.azure.com\nDB_PORT_REPORTING_APP=6432\nDB_DATABASE_REPORTING_APP=analytics\nDB_USERNAME_REPORTING_APP=reader\nDB_PASS_REPORTING_APP=example\n");
        let source = EnvSource { kind: EnvSourceKind::File, name: ".env".into() };
        let block = Block::read(&project, &source).unwrap();
        let guess = block.guess(&project, [1, 5]).unwrap();
        assert_eq!(guess.kind, DbKind::Postgres);
        assert_eq!(guess.name, "acme-shop · reporting_app");
        assert!(guess.production);
        assert!(block.preview(&project.id, &source, &[])[4].secret);
        let (mut input, pw, _) = assemble(guess.kind, &guess.keys, &block.values(), dir.path(), ".env").unwrap();
        assert_eq!(input.port, Some(6432));
        assert_eq!(input.database, "analytics");
        assert_eq!(input.user, "reader");
        assert_eq!(pw, "example");
        input.tls = TlsMode::Require;
        let mut conn = store::from_input(&input, "test".into(), Source::Linked, None);
        conn.link = Some(EnvLink { overrides: EnvOverrides::default(), project_id: project.id.clone(), source, keys: guess.keys, lines: [1, 5] });
        assert_eq!(resolve(&project, conn).unwrap().target.conn.tls, TlsMode::Require);
        assert_eq!(azure_driver("SHOP.POSTGRES.DATABASE.AZURE.COM."), Some(DbKind::Postgres));
        assert_eq!(azure_driver("shop.postgres.database.azure.com.example.test"), None);
        assert_eq!(field_parts("DB_CONNECTION_REPORTING_APP"), Some(("REPORTING_APP", "CONNECTION")));
    }

    #[test]
    fn url_tanpa_dan_dengan_kredensial_termasuk_mongo_srv() {
        for (suffix, uri, kind, pw) in [
            ("URI", "mongodb+srv://user:secret@cluster.example.test/app", DbKind::Mongodb, "secret"),
            ("DSN", "mongodb://localhost/app", DbKind::Mongodb, ""),
            ("URI", "mongodb://db.example.test:27017,db2.example.test:27017/app", DbKind::Mongodb, ""),
            ("URL", "postgres://reader:p%40ss@db.example.test:5433/app", DbKind::Postgres, "p@ss"),
            ("DSN", "postgresql://localhost/app", DbKind::Postgres, ""),
            ("URL", "mysql://localhost/app", DbKind::Mysql, ""),
            ("URL", "mariadb://localhost/app", DbKind::Mariadb, ""),
            ("URL", "rediss://:secret@db.example.test/2", DbKind::Redis, "secret"),
            ("URI", "redis://localhost", DbKind::Redis, ""),
            ("URL", "sqlite:relative.sqlite", DbKind::Sqlite, ""),
        ] {
            let block = Block { rows: vec![(format!("DATABASE_{suffix}"), uri.into())] };
            let guess = block.guess(&Project::default(), [1, 1]).unwrap();
            assert_eq!(guess.kind, kind);
            let (input, password, mongo) = assemble(kind, &guess.keys, &block.values(), Path::new("demo"), "Default").unwrap();
            assert_eq!(password, pw);
            assert_eq!(mongo.as_deref(), (kind == DbKind::Mongodb).then_some(uri));
            assert_eq!(guess.production, uri.contains("example.test"));
            if kind == DbKind::Sqlite { assert_eq!(Path::new(&input.database), Path::new("demo").join("relative.sqlite")); }
            if uri.starts_with("postgres:") { assert_eq!(input.port, Some(5433)); }
            if uri.starts_with("rediss:") { assert_eq!(input.tls, TlsMode::Require); }
        }
    }

    #[test]
    fn sumber_berlapis_dan_pratinjau_menyamarkan_rahasia() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut project = fixture(root, "# database\nDB_CONNECTION=mysql\nDB_HOST=localhost\nDB_DATABASE=base\nDB_PASSWORD=hidden1\nAPI_SECRET=hidden2\nTOKEN=hidden3\nAPP_KEY=hidden4\nDATA_URL=mysql://user:hidden5@db.example.test/app\n");
        project.env.insert("DB_DATABASE".into(), "analytics".into());
        project.envs.push(ProjectEnv {
            name: "staging".into(),
            vars: Values::from([("DB_HOST".into(), "db.example.test".into())]),
        });
        std::fs::write(root.join(".env.local"), "").unwrap();
        std::fs::write(root.join(".env.example"), "").unwrap();
        let all = sources(&project).unwrap();
        assert_eq!(all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), [".env", ".env.local", "Default", "staging"]);
        assert!(read_env(root, ".env.local/../.env", false).is_err());
        let block = Block::read(&project, &all[0]).unwrap();
        let connection = legacy(&project).unwrap().unwrap();
        let preview = block.preview(&project.id, &all[0], std::slice::from_ref(&connection));
        assert!(preview[0].comment);
        assert_eq!(preview[2].line, 3);
        assert_eq!(preview[2].used_by.as_deref(), Some("acme-shop · main"));
        assert!(preview[4..].iter().all(|line| line.secret && line.value == "••••••••"));
        assert!(!serde_json::to_string(&preview).unwrap().contains("hidden"));
        let mut connection = connection;
        connection.link.as_mut().unwrap().source = all[3].clone();
        let resolved = resolve(&project, connection).unwrap();
        assert!(resolved.remote);
        assert_eq!(resolved.target.conn.database, "analytics");
        assert_eq!(resolved.target.conn.host, "db.example.test");
        assert!(!serde_json::to_string(&resolved.target.conn).unwrap().contains("hidden"));
        let keys = EnvKeys { host: Some("DB_PASSWORD".into()), ..Default::default() };
        assert!(assemble(DbKind::Mysql, &keys, &block.values(), root, ".env").is_err());
        let values = Values::from([("DATA_URL".into(), "sqlite://user:hidden@example.test/demo".into())]);
        let keys = EnvKeys { url: Some("DATA_URL".into()), ..Default::default() };
        assert!(assemble(DbKind::Sqlite, &keys, &values, root, ".env").is_err());
        let keys = EnvKeys { url: Some("DB_PASSWORD".into()), ..Default::default() };
        assert!(assemble(DbKind::Sqlite, &keys, &block.values(), root, ".env").is_err());
    }

    #[tokio::test]
    async fn sqlite_membaca_ulang_env_saat_terhubung_dan_menolak_key_hilang() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let implicit = fixture(root, "DB_CONNECTION=sqlite");
        let old = legacy(&implicit).unwrap().unwrap();
        assert_eq!(Path::new(&resolve(&implicit, old).unwrap().target.conn.database), root.join("database/database.sqlite"));
        let project = fixture(root, "DB_CONNECTION=sqlite\nDB_DATABASE=first.db");
        let conn = legacy(&project).unwrap().unwrap();
        for (i, name) in ["first.db", "second.db"].into_iter().enumerate() {
            std::fs::write(root.join(".env"), format!("DB_CONNECTION=sqlite\nDB_DATABASE={name}")).unwrap();
            std::fs::File::create(root.join(name)).unwrap();
            let target = resolve(&project, conn.clone()).unwrap().target;
            assert_eq!(Path::new(&target.conn.database), root.join(name));
            let session = open(target, &mut vec![]).await.unwrap();
            let Pool::Lite(pool) = &session.pool else { panic!("SQLite") };
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM sqlite_schema WHERE name = 'test_data'").fetch_one(pool).await.unwrap();
            assert_eq!(count, 0);
            if i == 0 { sqlx::query("CREATE TABLE test_data(id INTEGER PRIMARY KEY)").execute(pool).await.unwrap(); }
            session.close().await;
        }
        std::fs::write(root.join(".env"), "DB_CONNECTION=sqlite").unwrap();
        let err = resolve(&project, conn).err().unwrap();
        assert_eq!(err.kind, DbErrorKind::NotFound);
        assert!(err.message.contains("DB_DATABASE is missing from .env"));
    }
}
