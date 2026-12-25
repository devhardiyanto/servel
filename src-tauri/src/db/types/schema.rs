use super::{CellValue, TableRef};
use serde::{Deserialize, Serialize};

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
    /// Nilainya dihitung server (computed, generated, rowversion), jadi tidak bisa diisi.
    #[serde(default)]
    pub generated: bool,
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

/// Foreign key tabel lain yang menunjuk ke tabel ini.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableReference {
    pub table: String,
    pub columns: Vec<String>,
    pub on_delete: String,
}

/// Keterangan di header editor struktur (KD-S1). `rows` perkiraan server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableInfo {
    pub engine: Option<String>,
    pub collation: Option<String>,
    pub rows: Option<i64>,
    pub referenced_by: Vec<TableReference>,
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
    /// Kolom baru -> kolom di depannya (hanya MySQL/MariaDB); lainnya di akhir tabel.
    #[serde(default)]
    pub after: std::collections::BTreeMap<String, String>,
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

/// Index atau foreign key yang berbeda. `source`/`target`: ringkasan kolomnya.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyDifference {
    /// `index` atau `foreignKey`.
    pub kind: String,
    pub name: String,
    pub source: Option<String>,
    pub target: Option<String>,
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
    pub keys: Vec<KeyDifference>,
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
pub struct ImportIssue {
    pub row: usize,
    pub message: String,
    /// Indeks kolom sumber yang salah; `None` bila masalahnya bukan satu sel.
    pub column: Option<usize>,
}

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
pub struct DumpResult {
    pub tables: usize,
    pub rows: u64,
    /// Objek yang tidak ikut ditulis, satu baris per alasan.
    pub skipped: Vec<String>,
}
