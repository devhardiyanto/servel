use super::{invalid, is_secret, secret_name, Values};
use crate::db::{project, store, types::*};
use std::path::Path;

pub(super) fn driver(name: &str) -> Option<DbKind> {
    match name.trim().to_ascii_lowercase().as_str() {
        "mysql" => Some(DbKind::Mysql),
        "mariadb" => Some(DbKind::Mariadb),
        "postgres" | "postgresql" | "pgsql" => Some(DbKind::Postgres),
        "sqlite" => Some(DbKind::Sqlite),
        "sqlsrv" | "mssql" | "sqlserver" => Some(DbKind::Mssql),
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

pub(super) fn assemble(kind: DbKind, keys: &EnvKeys, values: &Values, root: &Path, source: &str)
    -> DbResult<(ConnectionInput, String, Option<String>)> {
    assemble_with(kind, keys, values, root, source, &EnvOverrides::default())
}

pub(super) fn assemble_with(kind: DbKind, keys: &EnvKeys, values: &Values, root: &Path, source: &str, local: &EnvOverrides)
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
        project_id: None,
        id: None, name: String::new(), kind, host: String::new(), port: None, user: String::new(),
        database: String::new(), production: false, color: None, group: None, tunnel: None,
        tls: if matches!(kind, DbKind::Mysql | DbKind::Mariadb | DbKind::Postgres | DbKind::Mssql) { TlsMode::Prefer } else { TlsMode::Off },
        advanced: None,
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
