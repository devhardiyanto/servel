//! Impor koneksi dari DBeaver (`data-sources.json` + `credentials-config.json`)
//! dan Navicat (export `.ncx`). Password dibaca untuk dipindah ke keyring;
//! tidak pernah dikirim ke UI.

use super::store::{default_port, same_target};
use super::types::*;
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use serde_json::Value;
use std::path::{Path, PathBuf};

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

/// Kunci statis DBeaver untuk `credentials-config.json` (publik, sama di semua instalasi).
const DBEAVER_KEY: [u8; 16] = [0xba, 0xbb, 0x4a, 0x9f, 0x77, 0x4a, 0xb8, 0x53, 0xc9, 0x6c, 0x2d, 0x65, 0x3d, 0xfe, 0x54, 0x4a];
/// Kunci dan IV Navicat 12+ (AES-128-CBC) untuk password di `.ncx`.
const NAVICAT_KEY: &[u8; 16] = b"libcckeylibcckey";
const NAVICAT_IV: &[u8; 16] = b"libcciv libcciv ";

/// Rahasia satu kandidat (disimpan di state sampai `db_import_apply`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CandidateSecrets {
    pub password: Option<String>,
    pub tunnel_secret: Option<String>,
}

fn aes_cbc_decrypt(key: &[u8; 16], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    if iv.len() != 16 || data.is_empty() || !data.len().is_multiple_of(16) {
        return None;
    }
    let mut buf = data.to_vec();
    let dec = Aes128CbcDec::new(key.into(), iv.into());
    dec.decrypt_padded_mut::<Pkcs7>(&mut buf).ok().map(|p| p.to_vec())
}

/// Isi `credentials-config.json`: 16 byte IV lalu ciphertext.
pub fn decrypt_dbeaver_credentials(raw: &[u8]) -> Option<Value> {
    if raw.len() < 32 {
        return None;
    }
    let plain = aes_cbc_decrypt(&DBEAVER_KEY, &raw[..16], &raw[16..])?;
    serde_json::from_slice(&plain).ok()
}

/// Password Navicat 12+ (hex AES-128-CBC). Format lama (Blowfish, Navicat 11) → None.
pub fn decrypt_navicat(hex_text: &str) -> Option<String> {
    let bytes = hex::decode(hex_text.trim()).ok()?;
    let plain = aes_cbc_decrypt(NAVICAT_KEY, NAVICAT_IV, &bytes)?;
    String::from_utf8(plain).ok()
}

fn s(v: &Value) -> Option<String> {
    match v {
        Value::String(x) if !x.is_empty() => Some(x.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn blank_input(name: String, kind: DbKind) -> ConnectionInput {
    ConnectionInput {
        project_id: None,
        id: None,
        name,
        kind,
        host: String::new(),
        port: default_port(kind),
        user: String::new(),
        database: String::new(),
        production: false,
        color: None,
        group: None,
        tunnel: None,
        tls: TlsMode::Prefer,
        advanced: None,
    }
}

/// Tandai duplikat terhadap koneksi yang sudah ada.
pub fn mark_duplicates(list: &mut [ImportCandidate], existing: &[Connection]) {
    for c in list.iter_mut() {
        c.duplicate_of = existing.iter().find(|e| same_target(&c.input, e)).map(|e| e.id.clone());
    }
}

/// Parse `data-sources.json` (+ kredensial yang sudah didekripsi).
pub fn parse_dbeaver(data_sources: &str, creds: Option<&Value>) -> DbResult<Vec<(ImportCandidate, CandidateSecrets)>> {
    let root: Value = serde_json::from_str(data_sources)
        .map_err(|e| DbError::new(DbErrorKind::Other, "The DBeaver connection file could not be read.").with_detail(e.to_string()))?;
    let mut out = Vec::new();
    let Some(conns) = root.get("connections").and_then(|c| c.as_object()) else { return Ok(out) };
    for (id, c) in conns {
        let cfg = c.get("configuration").cloned().unwrap_or(Value::Null);
        let provider = c.get("provider").and_then(s).unwrap_or_default().to_ascii_lowercase();
        let driver = c.get("driver").and_then(s).unwrap_or_default().to_ascii_lowercase();
        let name = c.get("name").and_then(s).unwrap_or_else(|| id.clone());
        let url = cfg.get("url").and_then(s).unwrap_or_default();
        let kind = if driver.contains("mariadb") || provider == "mariadb" {
            Some(DbKind::Mariadb)
        } else if provider == "mysql" {
            Some(DbKind::Mysql)
        } else if provider == "postgresql" || provider == "postgres" {
            Some(DbKind::Postgres)
        } else if provider == "sqlserver" || provider == "mssql" || driver.contains("sqlserver") {
            Some(DbKind::Mssql)
        } else if provider == "sqlite" || driver.contains("sqlite") {
            Some(DbKind::Sqlite)
        } else if provider.contains("redis") {
            Some(DbKind::Redis)
        } else if provider.contains("mongo") {
            Some(DbKind::Mongodb)
        } else {
            None
        };
        let cred = creds.and_then(|v| v.get(id));
        let conn_cred = cred.and_then(|v| v.get("#connection"));
        let mut input = blank_input(name, kind.unwrap_or(DbKind::Mysql));
        input.group = c.get("folder").and_then(s);
        input.production = cfg.get("type").and_then(s).is_some_and(|t| t == "prod");
        input.host = cfg.get("host").and_then(s).unwrap_or_default();
        if let Some(p) = cfg.get("port").and_then(s).and_then(|p| p.parse().ok()) {
            input.port = Some(p);
        }
        input.database = cfg.get("database").and_then(s).unwrap_or_default();
        if input.kind == DbKind::Sqlite {
            input.port = None;
            input.tls = TlsMode::Off;
            if input.database.is_empty() {
                input.database = url.strip_prefix("jdbc:sqlite:").unwrap_or("").to_string();
            }
        }
        input.user = conn_cred.and_then(|v| v.get("user")).and_then(s).or_else(|| cfg.get("user").and_then(s)).unwrap_or_default();
        let password = conn_cred.and_then(|v| v.get("password")).and_then(s).or_else(|| cfg.get("password").and_then(s));

        let mut tunnel_secret = None;
        if let Some(t) = cfg.pointer("/handlers/ssh_tunnel").filter(|t| t.get("enabled").and_then(|e| e.as_bool()).unwrap_or(false)) {
            let p = t.get("properties").cloned().unwrap_or(Value::Null);
            let tc = cred.and_then(|v| v.get("network/ssh_tunnel"));
            let auth = match p.get("authType").and_then(s).unwrap_or_default().to_ascii_uppercase().as_str() {
                "PUBLIC_KEY" => "key",
                "AGENT" => "agent",
                _ => "password",
            };
            tunnel_secret = tc.and_then(|v| v.get("password")).and_then(s);
            input.tunnel = Some(Tunnel {
                kind: "ssh".into(),
                host: p.get("host").and_then(s).unwrap_or_default(),
                port: p.get("port").and_then(s).and_then(|x| x.parse().ok()).unwrap_or(22),
                user: tc.and_then(|v| v.get("user")).and_then(s).or_else(|| p.get("user").and_then(s)).unwrap_or_default(),
                auth: auth.into(),
                key_path: p.get("keyPath").and_then(s),
                has_secret: tunnel_secret.is_some(),
            });
        }
        let unsupported = match kind {
            None => Some(format!("The DBeaver driver {} is not supported.", if provider.is_empty() { "?" } else { &provider })),
            Some(_) => None,
        };
        out.push((
            ImportCandidate {
                source: "dbeaver".into(),
                has_password: password.is_some(),
                input,
                duplicate_of: None,
                unsupported,
                password: None,
            },
            CandidateSecrets { password, tunnel_secret },
        ));
    }
    Ok(out)
}

/// Parse export Navicat `.ncx`.
pub fn parse_navicat(xml: &str) -> DbResult<Vec<(ImportCandidate, CandidateSecrets)>> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut out = Vec::new();
    loop {
        let ev = reader
            .read_event()
            .map_err(|e| DbError::new(DbErrorKind::Other, "The Navicat export file could not be read.").with_detail(e.to_string()))?;
        match ev {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) if e.name().as_ref() == b"Connection" => {
                let mut a = std::collections::HashMap::new();
                for attr in e.attributes().flatten() {
                    let k = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let v = attr.unescape_value().map(|v| v.to_string()).unwrap_or_default();
                    a.insert(k, v);
                }
                out.push(navicat_candidate(&a));
            }
            _ => {}
        }
    }
    Ok(out)
}

fn navicat_candidate(a: &std::collections::HashMap<String, String>) -> (ImportCandidate, CandidateSecrets) {
    let get = |k: &str| a.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let t = get("ConnType").unwrap_or_default().to_ascii_uppercase();
    let kind = match t.as_str() {
        "MYSQL" => Some(DbKind::Mysql),
        "MARIADB" => Some(DbKind::Mariadb),
        "POSTGRESQL" | "POSTGRES" => Some(DbKind::Postgres),
        "SQLITE" => Some(DbKind::Sqlite),
        "MONGODB" => Some(DbKind::Mongodb),
        "REDIS" => Some(DbKind::Redis),
        _ => None,
    };
    let mut input = blank_input(get("ConnectionName").unwrap_or_else(|| "Navicat connection".into()), kind.unwrap_or(DbKind::Mysql));
    input.host = get("Host").unwrap_or_default();
    if let Some(p) = get("Port").and_then(|p| p.parse().ok()) {
        input.port = Some(p);
    }
    input.user = get("UserName").unwrap_or_default();
    input.database = get("Database").unwrap_or_default();
    if input.kind == DbKind::Sqlite {
        input.database = get("DatabaseFileName").unwrap_or_default();
        input.port = None;
        input.tls = TlsMode::Off;
    }
    if get("SSL").is_some_and(|v| v == "true") {
        input.tls = TlsMode::Require;
    }
    let password = get("Password").and_then(|p| decrypt_navicat(&p));
    let mut tunnel_secret = None;
    if get("SSH").is_some_and(|v| v == "true") {
        let key = get("SSH_AuthenMethod").is_some_and(|m| m.to_ascii_uppercase().contains("PUBLICKEY"));
        tunnel_secret = if key { get("SSH_Passphrase") } else { get("SSH_Password") }.and_then(|p| decrypt_navicat(&p));
        input.tunnel = Some(Tunnel {
            kind: "ssh".into(),
            host: get("SSH_Host").unwrap_or_default(),
            port: get("SSH_Port").and_then(|p| p.parse().ok()).unwrap_or(22),
            user: get("SSH_UserName").unwrap_or_default(),
            auth: if key { "key".into() } else { "password".into() },
            key_path: get("SSH_PrivateKey"),
            has_secret: tunnel_secret.is_some(),
        });
    }
    let unsupported = kind.is_none().then(|| format!("Navicat connection type {} is not supported.", if t.is_empty() { "?" } else { &t }));
    (
        ImportCandidate { source: "navicat".into(), has_password: password.is_some(), input, duplicate_of: None, unsupported, password: None },
        CandidateSecrets { password, tunnel_secret },
    )
}

/// Lokasi bawaan folder `.dbeaver` per OS (yang ada lebih dulu dipakai).
pub fn dbeaver_default_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let tail = Path::new("DBeaverData").join("workspace6").join("General").join(".dbeaver");
    if let Some(appdata) = std::env::var_os("APPDATA") {
        v.push(PathBuf::from(appdata).join(&tail));
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = PathBuf::from(home);
        v.push(home.join("Library").join(&tail));
        v.push(home.join(".local").join("share").join(&tail));
        v.push(home.join(".var/app/io.dbeaver.DBeaverCommunity/data").join(&tail));
    }
    v
}

/// Baca DBeaver dari `path` (file data-sources.json atau foldernya) atau lokasi bawaan.
pub fn scan_dbeaver(path: Option<&str>) -> DbResult<Vec<(ImportCandidate, CandidateSecrets)>> {
    let file = match path {
        Some(p) => {
            let p = PathBuf::from(p);
            if p.is_dir() { p.join("data-sources.json") } else { p }
        }
        None => dbeaver_default_dirs()
            .into_iter()
            .map(|d| d.join("data-sources.json"))
            .find(|f| f.is_file())
            .ok_or_else(|| DbError::new(DbErrorKind::NotFound, "No DBeaver workspace was found; choose the data-sources.json file."))?,
    };
    let text = std::fs::read_to_string(&file)
        .map_err(|e| DbError::new(DbErrorKind::NotFound, "The DBeaver connection file could not be opened.").with_detail(e.to_string()))?;
    let creds = file.parent().map(|d| d.join("credentials-config.json")).and_then(|f| std::fs::read(f).ok()).and_then(|raw| decrypt_dbeaver_credentials(&raw));
    parse_dbeaver(&text, creds.as_ref())
}

pub fn scan_navicat(path: Option<&str>) -> DbResult<Vec<(ImportCandidate, CandidateSecrets)>> {
    let p = path.ok_or_else(|| DbError::new(DbErrorKind::NotFound, "Choose a Navicat export file (.ncx)."))?;
    let text = std::fs::read_to_string(p)
        .map_err(|e| DbError::new(DbErrorKind::NotFound, "The Navicat export file could not be opened.").with_detail(e.to_string()))?;
    parse_navicat(&text)
}

/// Kunci pencocokan kandidat dari UI ke rahasia hasil scan.
pub fn candidate_key(c: &ImportCandidate) -> String {
    let i = &c.input;
    format!("{}|{}|{:?}|{}|{:?}|{}|{}", c.source, i.name, i.kind, i.host, i.port, i.user, i.database)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/fixtures").join(name)
    }

    #[test]
    fn dbeaver_with_credentials() {
        let list = scan_dbeaver(Some(fixture("dbeaver").to_str().unwrap())).unwrap();
        assert_eq!(list.len(), 5);
        let find = |n: &str| list.iter().find(|(c, _)| c.input.name == n).unwrap().clone();

        let (c, sec) = find("acme-shop local");
        assert_eq!(c.input.kind, DbKind::Mysql);
        assert_eq!(c.input.host, "localhost");
        assert_eq!(c.input.port, Some(3306));
        assert_eq!(c.input.user, "root");
        assert_eq!(c.input.group.as_deref(), Some("Work"));
        assert!(c.has_password);
        assert_eq!(sec.password.as_deref(), Some("acme-local-pw"));
        // Password tidak ikut ke JSON untuk UI.
        assert!(!serde_json::to_string(&c).unwrap().contains("acme-local-pw"));

        let (c, sec) = find("analytics prod");
        assert_eq!(c.input.kind, DbKind::Postgres);
        assert!(c.input.production);
        let t = c.input.tunnel.clone().unwrap();
        assert_eq!((t.host.as_str(), t.port, t.user.as_str(), t.auth.as_str()), ("bastion.acme.test", 22, "dev", "key"));
        assert_eq!(t.key_path.as_deref(), Some("/home/dev/.ssh/id_ed25519"));
        assert_eq!(sec.tunnel_secret.as_deref(), Some("key-passphrase"));

        let (c, _) = find("billing-worker cache");
        assert_eq!(c.input.kind, DbKind::Sqlite);
        assert_eq!(c.input.database, "/home/dev/billing-worker/cache.db");

        let (c, sec) = find("acme-api maria");
        assert_eq!(c.input.kind, DbKind::Mariadb);
        assert_eq!(c.input.port, Some(3307));
        assert_eq!(c.input.user, "api");
        assert!(!c.has_password && sec.password.is_none());

        let (c, _) = find("legacy erp");
        assert!(c.unsupported.is_some());
    }

    #[test]
    fn dbeaver_without_credentials_file() {
        let text = std::fs::read_to_string(fixture("dbeaver/data-sources.json")).unwrap();
        let list = parse_dbeaver(&text, None).unwrap();
        assert!(list.iter().all(|(c, _)| !c.has_password));
        assert!(decrypt_dbeaver_credentials(b"short").is_none());
    }

    #[test]
    fn navicat_export() {
        let mut list: Vec<ImportCandidate> = scan_navicat(Some(fixture("navicat-export.ncx").to_str().unwrap()))
            .unwrap()
            .into_iter()
            .map(|(c, s)| {
                if c.input.name == "acme-shop local" {
                    assert_eq!(s.password.as_deref(), Some("acme-local-pw"));
                }
                if c.input.name == "billing-worker pg" {
                    assert_eq!(s.tunnel_secret.as_deref(), Some("ssh-pass"));
                }
                c
            })
            .collect();
        assert_eq!(list.len(), 5);
        assert!(list[0].has_password);
        assert_eq!(list[1].input.kind, DbKind::Postgres);
        assert_eq!(list[1].input.tls, TlsMode::Require);
        assert_eq!(list[1].input.tunnel.as_ref().unwrap().port, 2222);
        assert_eq!(list[2].input.kind, DbKind::Sqlite);
        assert_eq!(list[2].input.database, "C:\\Users\\dev\\analytics\\data.db");
        assert!(list[3].unsupported.is_some());
        // Format lama (Navicat 11) tidak didekripsi.
        assert!(!list[4].has_password);

        // Duplikat terhadap koneksi tersimpan.
        let existing = super::super::store::from_input(&list[0].input, "abc".into(), Source::Saved, None);
        mark_duplicates(&mut list, &[existing]);
        assert_eq!(list[0].duplicate_of.as_deref(), Some("abc"));
        assert_eq!(list[1].duplicate_of, None);
    }
}
