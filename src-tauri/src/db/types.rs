//! Tipe kontrak Kova Database. Harus sama dengan `src/database/api.ts`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DbKind {
    Mysql,
    Mariadb,
    Postgres,
    Sqlite,
    Redis,
    Mongodb,
    Mssql,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TlsMode {
    Off,
    #[default]
    Prefer,
    Require,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Saved,
    Linked,
    Import,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tunnel {
    pub kind: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    /// `password`, `key` atau `agent`.
    pub auth: String,
    pub key_path: Option<String>,
    #[serde(default)]
    pub has_secret: bool,
}

/// Opsi lanjutan (KD-C3 Advanced). Kosong = bawaan Kova.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Advanced {
    /// Batas waktu tiap langkah sambungan, 1 sampai 300 detik.
    pub timeout_secs: Option<u32>,
    /// MySQL/MariaDB: `utf8mb4` (bawaan) atau `utf8`.
    pub charset: Option<String>,
    /// Statement SET/PRAGMA yang dijalankan di setiap koneksi baru.
    pub init_sql: Option<String>,
    /// SQL Server dengan TLS Require: terima sertifikat tanpa memeriksanya.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub trust_certificate: bool,
    /// SQL Server di Windows: masuk dengan akun Windows. User kosong = akun yang sedang login.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub windows_auth: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: String,
    pub name: String,
    pub kind: DbKind,
    pub host: String,
    pub port: Option<u16>,
    pub user: String,
    pub database: String,
    pub has_password: bool,
    pub production: bool,
    pub color: Option<String>,
    pub group: Option<String>,
    pub tunnel: Option<Tunnel>,
    pub tls: TlsMode,
    #[serde(default)]
    pub advanced: Option<Advanced>,
    pub source: Source,
    #[serde(default)]
    pub link: Option<EnvLink>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub env_file: Option<String>,
    pub server_version: Option<String>,
    pub last_used: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInput {
    pub id: Option<String>,
    pub name: String,
    pub kind: DbKind,
    pub host: String,
    pub port: Option<u16>,
    pub user: String,
    pub database: String,
    pub production: bool,
    pub color: Option<String>,
    pub group: Option<String>,
    pub tunnel: Option<Tunnel>,
    pub tls: TlsMode,
    #[serde(default)]
    pub advanced: Option<Advanced>,
    /// Koneksi manual yang ditautkan ke project (tanpa env). Koneksi dari env
    /// memakai `link.project_id`.
    #[serde(default)]
    pub project_id: Option<String>,
}

/// `None` = pakai yang ada di keyring; `Some("")` = hapus.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Secrets {
    pub password: Option<String>,
    pub tunnel_secret: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DbErrorKind {
    Auth,
    Network,
    Timeout,
    Tls,
    NotFound,
    Tunnel,
    Keyring,
    Locked,
    Sql,
    Unsupported,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshHost {
    pub host: String,
    pub port: u16,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbError {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ssh_host: Option<Box<SshHost>>,
    pub kind: DbErrorKind,
    pub message: String,
    pub detail: Option<String>,
    pub step: Option<String>,
}

impl DbError {
    pub fn new(kind: DbErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), detail: None, step: None, ssh_host: None }
    }
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn at_step(mut self, step: &str) -> Self {
        self.step = Some(step.to_string());
        self
    }
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub type DbResult<T> = Result<T, DbError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestStep {
    pub step: String,
    pub ok: bool,
    pub ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub ok: bool,
    pub server_version: Option<String>,
    pub steps: Vec<TestStep>,
    pub error: Option<DbError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCandidate {
    /// `dbeaver` atau `navicat`.
    pub source: String,
    pub input: ConnectionInput,
    pub has_password: bool,
    pub duplicate_of: Option<String>,
    pub unsupported: Option<String>,
    /// Password dari file sumber; tidak pernah dikirim ke UI.
    /// Backend menyimpan rahasia hasil scan di state (`DbState`), bukan di sini.
    #[serde(skip_serializing, default)]
    #[allow(dead_code)]
    pub password: Option<String>,
}

mod grid;
pub use grid::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockState {
    pub production: bool,
    pub unlocked_until: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectInfo {
    pub server_version: String,
}

mod query;
pub use query::*;

mod schema;
pub use schema::*;

mod nosql;
pub use nosql::*;

mod environment;
pub use environment::*;
