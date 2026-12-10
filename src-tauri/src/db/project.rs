//! Project database environments and tab-scoped write permission.
use super::{store, types::*};
use crate::commands::config::Project;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use std::{collections::BTreeMap, path::Path};

pub const TAB_PREFIX: &str = "project-tab:";
pub const ENV_PREFIX: &str = "project-env:";

#[derive(Clone)]
pub struct Tab {
    pub project: String,
    pub environment: Option<String>,
    pub store: String,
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

pub fn environment_from_id(id: &str) -> Option<(String, Option<String>, String)> {
    let bytes = URL_SAFE_NO_PAD.decode(id.strip_prefix(ENV_PREFIX)?).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn vars(
    project: &Project,
    environment: Option<&str>,
) -> (BTreeMap<String, String>, Vec<SourceValue>) {
    let mut values = std::fs::read_to_string(Path::new(&project.path).join(".env"))
        .map(|text| store::parse_dotenv(&text))
        .unwrap_or_default();
    let mut origins = values
        .keys()
        .map(|key| (key.clone(), ".env".into()))
        .collect::<BTreeMap<_, String>>();
    let selected = environment.and_then(|name| project.envs.iter().find(|env| env.name == name));
    for (name, layer) in std::iter::once(("Default", &project.env))
        .chain(selected.map(|env| (env.name.as_str(), &env.vars)))
    {
        for (key, value) in layer {
            values.insert(key.clone(), value.clone());
            origins.insert(key.clone(), name.into());
        }
    }
    let sources = origins
        .into_iter()
        .filter(|(key, _)| {
            key.starts_with("DB_") || key.starts_with("REDIS_") || key == "MONGODB_URI"
        })
        .map(|(key, source)| {
            let value = matches!(
                key.as_str(),
                "DB_CONNECTION"
                    | "DB_HOST"
                    | "DB_PORT"
                    | "DB_DATABASE"
                    | "DB_USERNAME"
                    | "REDIS_HOST"
                    | "REDIS_PORT"
                    | "REDIS_DB"
                    | "REDIS_USERNAME"
            )
            .then(|| {
                values
                    .get(&key)
                    .filter(|value| !value.contains('@') && !value.contains("://"))
                    .cloned()
            })
            .flatten();
            SourceValue { key, source, value }
        })
        .collect();
    (values, sources)
}

pub fn default_store(values: &BTreeMap<String, String>) -> &'static str {
    match values
        .get("DB_CONNECTION")
        .map(|value| value.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("mongodb") => "mongodb",
        Some("redis") => "redis",
        _ if store::from_env(values, Path::new("")).is_some() => "sql",
        _ if values
            .get("MONGODB_URI")
            .is_some_and(|uri| !uri.trim().is_empty()) =>
        {
            "mongodb"
        }
        _ => "redis",
    }
}

pub fn available(values: &BTreeMap<String, String>, path: &Path) -> Vec<String> {
    ["sql", "redis", "mongodb"]
        .into_iter()
        .filter(|name| input(values, path, name).is_some())
        .map(str::to_owned)
        .collect()
}

fn nonempty<'a>(values: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    values
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

/// Metadata for the first Mongo host is for display only. The Mongo driver
/// receives the full URI separately at connect time, including replica/SRV options.
fn mongo_host(uri: &str) -> Option<(String, Option<u16>, String)> {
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

pub fn is_remote(input: &ConnectionInput, values: &BTreeMap<String, String>) -> bool {
    if input.kind == DbKind::Sqlite {
        return false;
    }
    if input.kind == DbKind::Mongodb {
        if let Some(uri) = nonempty(values, "MONGODB_URI") {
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
            input.port = Some(
                get("REDIS_PORT")
                    .or_else(|| explicit("redis").then(|| get("DB_PORT")).flatten())
                    .and_then(|port| port.parse().ok())
                    .unwrap_or(6379),
            );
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

pub fn connection(
    project: &Project,
    environment: Option<&str>,
    name: &str,
    id: String,
) -> Option<(Connection, String, bool, Option<String>)> {
    if project.path.trim().is_empty()
        || environment.is_some_and(|name| !project.envs.iter().any(|env| env.name == name))
    {
        return None;
    }
    let (values, _) = vars(project, environment);
    let (mut input, password) = input(&values, Path::new(&project.path), name)?;
    let remote = is_remote(&input, &values);
    input.production |= remote;
    let mut conn = store::from_input(&input, id, Source::Project, None);
    conn.name = if conn.id.starts_with(ENV_PREFIX) {
        format!(
            "{} · {} · {}",
            project.name,
            environment.unwrap_or("Default"),
            name
        )
    } else {
        project.name.clone()
    };
    conn.project_id = Some(project.id.clone());
    conn.project_name = Some(project.name.clone());
    conn.env_file = Some(environment.map_or_else(|| ".env".into(), |name| format!(".env.{name}")));
    let uri = (name == "mongodb")
        .then(|| nonempty(&values, "MONGODB_URI").map(str::to_owned))
        .flatten();
    conn.has_password = !password.is_empty()
        || uri.as_deref().is_some_and(|uri| {
            uri.split_once("://").is_some_and(|(_, tail)| {
                tail.split('/')
                    .next()
                    .is_some_and(|authority| authority.contains('@'))
            })
        });
    Some((conn, password, remote, uri))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::config::ProjectEnv;

    #[test]
    fn lapisan_environment_dan_sumber_nilai_tidak_mengirim_rahasia() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".env"), "DB_CONNECTION=pgsql\nDB_HOST=localhost\nDB_PASSWORD=fixture-secret\nDB_DATABASE=base\n").unwrap();
        let item = Project {
            id: "fixture".into(),
            name: "Analytics".into(),
            path: dir.path().to_string_lossy().into_owned(),
            env: BTreeMap::from([("DB_DATABASE".into(), "analytics".into())]),
            envs: vec![ProjectEnv {
                name: "staging".into(),
                vars: BTreeMap::from([("DB_HOST".into(), "db.example.test".into())]),
            }],
            ..Project::default()
        };
        let (values, sources) = vars(&item, Some("staging"));
        assert_eq!(values["DB_DATABASE"], "analytics");
        assert_eq!(values["DB_HOST"], "db.example.test");
        assert_eq!(
            sources
                .iter()
                .find(|origin| origin.key == "DB_DATABASE")
                .unwrap()
                .source,
            "Default"
        );
        assert_eq!(
            sources
                .iter()
                .find(|origin| origin.key == "DB_PASSWORD")
                .unwrap()
                .source,
            ".env"
        );
        assert_eq!(
            sources
                .iter()
                .find(|origin| origin.key == "DB_HOST")
                .unwrap()
                .source,
            "staging"
        );
        let id = environment_id(&item.id, Some("staging"), "sql");
        assert_eq!(
            environment_from_id(&id).unwrap(),
            ("fixture".into(), Some("staging".into()), "sql".into())
        );
        let (connection, _, remote, _) = connection(&item, Some("staging"), "sql", id).unwrap();
        assert!(remote && connection.production);
        assert!(!serde_json::to_string(&connection)
            .unwrap()
            .contains("fixture-secret"));
    }

    #[test]
    fn uri_mongo_dan_redis_dibaca_dari_environment() {
        let values = store::parse_dotenv("MONGODB_URI=mongodb+srv://fixture:secret@cluster.example.test/analytics\nREDIS_HOST=127.0.0.1\nREDIS_DB=3\n");
        assert_eq!(available(&values, Path::new(".")), ["redis", "mongodb"]);
        let (mongo, _) = input(&values, Path::new("."), "mongodb").unwrap();
        assert_eq!(
            (mongo.database.as_str(), mongo.host.as_str()),
            ("analytics", "cluster.example.test")
        );
        assert!(is_remote(&mongo, &values));
        let (redis, _) = input(&values, Path::new("."), "redis").unwrap();
        assert_eq!(redis.database, "3");
        assert!(!is_remote(&redis, &values));
    }
}
