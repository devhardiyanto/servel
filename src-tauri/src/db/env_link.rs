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

    #[cfg(test)]
    pub fn guess(&self, project: &Project, lines: [usize; 2]) -> DbResult<EnvGuess> {
        self.guess_picked(project, lines, &[])
    }

    /// `picks` (Ctrl+Klik) membatasi baris di dalam blok; kosong = seluruh blok.
    pub fn guess_picked(&self, project: &Project, [start, end]: [usize; 2], picks: &[usize]) -> DbResult<EnvGuess> {
        if start == 0 || end < start || end > self.rows.len() { return Err(invalid("Select a block of env lines.")); }
        let mut keys = EnvKeys::default();
        let mut kind = None;
        let mut prefix = String::new();
        let rows = self.rows[start-1..end].iter().enumerate().filter(|(i, _)| picks.is_empty() || picks.contains(&(start + i)));
        for (_, (key, value)) in rows {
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

mod mapping;
use mapping::{assemble, assemble_with, driver};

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
        DbKind::Mysql | DbKind::Mariadb | DbKind::Postgres | DbKind::Mssql if input.tls != TlsMode::Require => conn.tls,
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
    conn.link = Some(EnvLink { overrides: EnvOverrides::default(), project_id: project.id.clone(), source, keys, lines: [first, last], picks: vec![] });
    conn.project_id = Some(project.id.clone());
    conn.project_name = Some(project.name.clone());
    conn.env_file = Some(".env".into());
    Ok(Some(conn))
}

#[cfg(test)]
mod tests;
