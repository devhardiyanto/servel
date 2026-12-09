//! Tipe kontrak Kova Database. Harus sama dengan `src/database/api.ts`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DbKind {
    Mysql,
    Mariadb,
    Postgres,
    Sqlite,
    Redis,
    Mongodb,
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
    Project,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    pub source: Source,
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
pub struct DbError {
    pub kind: DbErrorKind,
    pub message: String,
    pub detail: Option<String>,
    pub step: Option<String>,
}

impl DbError {
    pub fn new(kind: DbErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), detail: None, step: None }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Database,
    Schema,
    Group,
    Table,
    View,
    Routine,
    Trigger,
    Column,
    Index,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeNode {
    pub path: Vec<String>,
    pub name: String,
    pub kind: NodeKind,
    pub detail: Option<String>,
    pub has_children: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TableRef {
    pub database: String,
    pub schema: Option<String>,
    pub name: String,
    /// `table` atau `view`.
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectHit {
    pub table: TableRef,
    pub path: Vec<String>,
    pub kind: NodeKind,
    pub r#match: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub name: String,
    pub r#type: String,
    pub nullable: bool,
    pub primary_key: bool,
    pub auto_increment: bool,
    pub default: Option<String>,
    pub editable: bool,
}

/// Nilai sel: null, teks, angka, bool, `{ binary: n }`, `{ truncated, length }`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum CellValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Binary { binary: u64 },
    Truncated { truncated: String, length: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterOp {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Contains,
    Starts,
    Ends,
    Null,
    NotNull,
    In,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub column: String,
    pub op: FilterOp,
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sort {
    pub column: String,
    pub desc: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowsQuery {
    pub offset: u64,
    pub limit: u64,
    #[serde(default)]
    pub sort: Vec<Sort>,
    #[serde(default)]
    pub filters: Vec<Filter>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowsPage {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<CellValue>>,
    pub total: Option<u64>,
    pub read_only_reason: Option<String>,
    pub ms: u64,
    pub sql: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellFull {
    pub text: Option<String>,
    pub base64: Option<String>,
    pub length: u64,
}

pub type Key = BTreeMap<String, CellValue>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Change {
    Update { key: Key, values: Key },
    Insert { values: Key },
    Delete { key: Key },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub affected: u64,
    pub ms: u64,
    pub statements: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Csv,
    Json,
    Insert,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub format: ExportFormat,
    /// `page` atau `all`.
    pub scope: String,
    pub query: RowsQuery,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub rows: u64,
    pub bytes: u64,
    pub path: String,
}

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
