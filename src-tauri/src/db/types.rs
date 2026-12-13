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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Database,
    Schema,
    Group,
    Table,
    Collection,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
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
    NotContains,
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
pub struct RowSearch {
    pub text: String,
    pub columns: Vec<String>,
    pub key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowsQuery {
    #[serde(default)]
    pub search: Option<RowSearch>,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryStatement {
    pub sql: String,
    pub from: usize,
    pub to: usize,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryResult {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<CellValue>>,
    pub affected: u64,
    pub count: u64,
    pub more: bool,
    pub ms: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionTable {
    pub table: TableRef,
    pub columns: Vec<Column>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryHistoryEntry {
    pub connection_id: String,
    pub database: String,
    pub sql: String,
    pub time: i64,
    pub ms: u64,
    pub ok: bool,
    pub rows: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuerySnippet {
    pub prefix: String,
    pub body: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct QueryPreferences {
    pub retention: usize,
    pub snippets: Vec<QuerySnippet>,
    pub confirm_writes: bool,
    pub page_size: usize,
    pub font_size: u8,
    pub tab_size: u8,
    pub unlock_minutes: u32,
    pub theme: String,
    pub metadata_completion: bool,
    pub shortcuts: BTreeMap<String,String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryPlan {
    pub nodes: Vec<PlanNode>,
    pub raw: String,
    pub ms: u64,
    pub analyzed: bool,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanNode {
    pub operation: String,
    pub relation: Option<String>,
    pub schema: Option<String>,
    pub actual_rows: Option<f64>,
    pub estimated_rows: Option<f64>,
    pub cost: Option<f64>,
    pub time: Option<f64>,
    pub time_share: Option<f64>,
    pub full_scan: bool,
    pub large_sort: bool,
    pub children: Vec<PlanNode>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryPreview {
    pub approval: String,
    pub reason: Option<String>,
    pub sql: Option<String>,
    pub table: Option<String>,
    pub updated: Vec<String>,
    pub deleted: bool,
    pub data: Option<QueryResult>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryFileProgress {
    pub index: usize,
    pub line: usize,
    pub sql: String,
    pub ok: bool,
    pub error: Option<String>,
    pub ms: u64,
    pub rows: Option<u64>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryFileResult {
    pub ran: usize,
    pub failed: usize,
    pub next: usize,
    pub stopped: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryFileText {
    pub text: String,
    pub first_line: usize,
    pub partial: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaColumn {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub default: Option<String>,
    pub auto_increment: bool,
    pub primary_key: bool,
    pub comment: String,
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaIndex {
    pub name: String,
    pub columns: Vec<String>,
    pub unique: bool,
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaForeignKey {
    pub name: String,
    pub columns: Vec<String>,
    pub target_schema: Option<String>,
    pub target_table: String,
    pub target_columns: Vec<String>,
    pub on_update: String,
    pub on_delete: String,
    pub editable: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableSchema {
    pub columns: Vec<SchemaColumn>,
    pub indexes: Vec<SchemaIndex>,
    pub foreign_keys: Vec<SchemaForeignKey>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaEdit<T> {
    pub original: Option<String>,
    pub value: Option<T>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaChanges {
    pub columns: Vec<SchemaEdit<SchemaColumn>>,
    pub indexes: Vec<SchemaEdit<SchemaIndex>>,
    pub foreign_keys: Vec<SchemaEdit<SchemaForeignKey>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramTable {
    pub table: TableRef,
    pub columns: Vec<SchemaColumn>,
    pub foreign_keys: Vec<SchemaForeignKey>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramPosition {
    pub table: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationProject {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseTarget {
    pub connection_id: String,
    pub database: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabasePair {
    pub source: DatabaseTarget,
    pub target: DatabaseTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Difference { Added, Removed, Changed, Same }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnDifference {
    pub name: String,
    pub source: Option<SchemaColumn>,
    pub target: Option<SchemaColumn>,
    pub mapped_type: Option<String>,
    pub status: Difference,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaDifference {
    pub id: String,
    pub object: TableRef,
    pub status: Difference,
    pub columns: Vec<ColumnDifference>,
    pub details: Vec<String>,
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlReview { pub statements: Vec<String>, pub fingerprint: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TablePair {
    pub source: TableRef,
    pub target: TableRef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataCompareInput {
    pub pair: DatabasePair,
    pub tables: TablePair,
    pub source_key: String,
    pub target_key: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataCellDifference {
    pub column: String,
    pub source: CellValue,
    pub target: CellValue,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataRowDifference {
    pub key: CellValue,
    pub status: Difference,
    pub cells: Vec<DataCellDifference>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataComparison {
    pub rows: Vec<DataRowDifference>,
    pub source_only: usize,
    pub target_only: usize,
    pub different: usize,
    pub same: usize,
    pub skipped_columns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnMapping { pub source: String, pub target: Option<String> }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransferMode { Append, SkipExisting, UpdateByKey, Replace }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferTable {
    pub tables: TablePair,
    pub columns: Vec<ColumnMapping>,
    pub mode: TransferMode,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress {
    pub table: String,
    pub processed: u64,
    pub state: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferSummary {
    pub tables: usize,
    pub rows: u64,
    pub stopped: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOptions {
    pub path: String,
    pub sheet: Option<String>,
    pub header: bool,
    pub date_format: String,
    pub decimal_format: String,
    pub mapping: Vec<Option<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportIssue { pub row: usize, pub message: String }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSample { pub row: usize, pub values: Vec<String> }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReview {
    pub headers: Vec<String>,
    pub sheets: Vec<String>,
    pub sheet: Option<String>,
    pub mapping: Vec<Option<String>>,
    pub sample: Vec<ImportSample>,
    pub issues: Vec<ImportIssue>,
    pub valid: usize,
    pub invalid: usize,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DumpMode { Structure, Data, Both }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DumpResult { pub tables: usize, pub rows: u64 }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisKey { pub token: String, pub name: String, pub kind: String }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisScan { pub cursor: String, pub keys: Vec<RedisKey> }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisKeyValue {
    pub kind: String,
    pub ttl: Option<u64>,
    pub length: u64,
    pub partial: bool,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoCollection { pub database: String, pub name: String }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoFind {
    pub filter: String,
    pub sort: String,
    pub projection: String,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoPage { pub documents: Vec<String>, pub has_more: bool }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoDiagnostic {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoValidation { pub validator: String, pub level: String, pub action: String }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoIndexInput { pub keys: String, pub name: String, pub unique: bool }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnvSourceKind { File, Environment }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnvSource {
    pub kind: EnvSourceKind,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EnvKeys {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Nilai lokal yang dipilih pengguna. Password hanya berupa penanda keyring.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EnvOverrides {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub database: Option<String>,
    pub user: Option<String>,
    pub password: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvLink {
    #[serde(default)]
    pub overrides: EnvOverrides,
    pub project_id: String,
    pub source: EnvSource,
    pub keys: EnvKeys,
    pub lines: [usize; 2],
}

#[derive(Serialize)]
pub struct EnvProject {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvLine {
    pub line: usize,
    pub key: String,
    pub value: String,
    pub secret: bool,
    pub comment: bool,
    pub used_by: Option<String>,
}

#[derive(Serialize)]
pub struct EnvGuess {
    pub kind: DbKind,
    pub keys: EnvKeys,
    pub name: String,
    pub production: bool,
}
