//! Project database environments and tab-scoped write permission.
use super::{store, types::*};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use std::{collections::BTreeMap, path::Path};

pub const TAB_PREFIX: &str = "project-tab:";
pub const ENV_PREFIX: &str = "project-env:";

#[derive(Clone)]
pub struct Tab {
    pub environment: Option<String>,
    pub linked_id: String,
    pub connection: Connection,
    pub guarded: bool,
    pub unlocked: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceValue {
    pub key: String,
    pub source: String,
    pub value: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDatabase {
    pub connection: Option<Connection>,
    pub environment: String,
    pub stores: Vec<String>,
    pub sources: Vec<SourceValue>,
    pub remote: bool,
    pub history_id: Option<String>,
    pub guarded: bool,
}

pub fn environment_id(project: &str, environment: Option<&str>, store: &str) -> String {
    let payload =
        serde_json::to_vec(&(project, environment, store)).expect("serializing three strings");
    format!("{ENV_PREFIX}{}", URL_SAFE_NO_PAD.encode(payload))
}

fn nonempty<'a>(values: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    values
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

/// Metadata for the first Mongo host is for display only. The Mongo driver
/// receives the full URI separately at connect time, including replica/SRV options.
pub fn mongo_host(uri: &str) -> Option<(String, Option<u16>, String)> {
    let (scheme, tail) = uri.split_once("://")?;
    if !matches!(scheme, "mongodb" | "mongodb+srv") {
        return None;
    }
    let (authority, path) = tail.split_once('/').unwrap_or((tail, ""));
    let hosts = authority
        .rsplit_once('@')
        .map_or(authority, |(_, hosts)| hosts);
    let host_list = hosts.split('?').next()?;
    let first = host_list.split(',').next()?;
    let host_url = tauri::Url::parse(&format!("http://{first}")).ok()?;
    let host = host_url.host_str()?.trim_matches(['[', ']']).to_owned();
    let database = path.split('?').next().unwrap_or("");
    Some((host, host_url.port(), database.into()))
}

fn loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

pub fn is_remote(input: &ConnectionInput, mongo_uri: Option<&str>) -> bool {
    if input.kind == DbKind::Sqlite {
        return false;
    }
    if input.kind == DbKind::Mongodb {
        if let Some(uri) = mongo_uri {
            let authority = uri
                .split_once("://")
                .map(|(_, rest)| rest.split('/').next().unwrap_or(""))
                .unwrap_or("");
            if uri.starts_with("mongodb+srv://")
                || authority
                    .rsplit('@')
                    .next()
                    .is_some_and(|hosts| hosts.contains(','))
            {
                return true;
            }
        }
    }
    !loopback(&input.host)
}

pub(super) fn azure_redis(host: &str) -> bool {
    host.trim().trim_end_matches('.').to_ascii_lowercase().ends_with(".redis.cache.windows.net")
}

pub(super) fn redis_transport(input: &mut ConnectionInput) {
    let azure = azure_redis(&input.host);
    let port = input.port.get_or_insert(if azure { 6380 } else { 6379 });
    if azure && *port == 6380 {
        input.tls = TlsMode::Require;
    }
}

pub fn input(
    values: &BTreeMap<String, String>,
    path: &Path,
    name: &str,
) -> Option<(ConnectionInput, String)> {
    if name == "sql" {
        return store::from_env(values, path);
    }
    let get = |key| nonempty(values, key);
    let production = get("APP_ENV").is_some_and(|value| value.eq_ignore_ascii_case("production"));
    let explicit =
        |driver: &str| get("DB_CONNECTION").is_some_and(|value| value.eq_ignore_ascii_case(driver));
    let mut input = ConnectionInput {
        project_id: None,
        id: None,
        name: String::new(),
        kind: DbKind::Redis,
        host: "127.0.0.1".into(),
        port: None,
        user: String::new(),
        database: String::new(),
        production,
        color: None,
        group: None,
        tunnel: None,
        tls: TlsMode::Off,
        advanced: None,
    };
    match name {
        "redis"
            if explicit("redis")
                || ["REDIS_HOST", "REDIS_PORT", "REDIS_DB", "REDIS_PASSWORD"]
                    .iter()
                    .any(|key| get(key).is_some()) =>
        {
            input.host = get("REDIS_HOST")
                .or_else(|| explicit("redis").then(|| get("DB_HOST")).flatten())
                .unwrap_or("127.0.0.1")
                .into();
            input.port = get("REDIS_PORT")
                .or_else(|| explicit("redis").then(|| get("DB_PORT")).flatten())
                .and_then(|port| port.parse().ok());
            redis_transport(&mut input);
            input.user = get("REDIS_USERNAME").unwrap_or("").into();
            input.database = get("REDIS_DB")
                .or_else(|| explicit("redis").then(|| get("DB_DATABASE")).flatten())
                .unwrap_or("0")
                .into();
            input.database.parse::<u32>().ok()?;
            if get("REDIS_SCHEME") == Some("tls") {
                input.tls = TlsMode::Require;
            }
            let password = values.get("REDIS_PASSWORD").or_else(|| {
                explicit("redis")
                    .then(|| values.get("DB_PASSWORD"))
                    .flatten()
            });
            Some((
                input,
                password
                    .filter(|value| value.as_str() != "null")
                    .cloned()
                    .unwrap_or_default(),
            ))
        }
        "mongodb" => {
            input.kind = DbKind::Mongodb;
            if let Some(uri) = get("MONGODB_URI") {
                let (host, port, database) = mongo_host(uri)?;
                input.host = host;
                input.port = port.or(Some(27017));
                input.database = database;
                return Some((input, String::new()));
            }
            if !explicit("mongodb") {
                return None;
            }
            input.host = get("DB_HOST").unwrap_or("127.0.0.1").into();
            input.port = get("DB_PORT")
                .and_then(|port| port.parse().ok())
                .or(Some(27017));
            input.database = get("DB_DATABASE").unwrap_or("").into();
            input.user = get("DB_USERNAME").unwrap_or("").into();
            Some((
                input,
                values.get("DB_PASSWORD").cloned().unwrap_or_default(),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_mongo_dan_redis_dibaca_dari_environment() {
        let values = store::parse_dotenv("MONGODB_URI=mongodb+srv://fixture:secret@cluster.example.test/analytics\nREDIS_HOST=127.0.0.1\nREDIS_DB=3\n");
        let (mongo, _) = input(&values, Path::new("."), "mongodb").unwrap();
        assert_eq!(
            (mongo.database.as_str(), mongo.host.as_str()),
            ("analytics", "cluster.example.test")
        );
        assert!(is_remote(&mongo, nonempty(&values, "MONGODB_URI")));
        let (redis, _) = input(&values, Path::new("."), "redis").unwrap();
        assert_eq!(redis.database, "3");
        assert!(!is_remote(&redis, None));
    }
}
