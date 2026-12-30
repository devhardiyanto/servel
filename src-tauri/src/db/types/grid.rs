use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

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

/// Float yang tidak punya bentuk di JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NonFinite {
    Infinity,
    #[serde(rename = "-Infinity")]
    NegInfinity,
    NaN,
}

impl NonFinite {
    pub fn of(f: f64) -> Option<Self> {
        match f {
            f if f.is_nan() => Some(Self::NaN),
            f64::INFINITY => Some(Self::Infinity),
            f64::NEG_INFINITY => Some(Self::NegInfinity),
            _ => None,
        }
    }
    pub fn value(self) -> f64 {
        match self {
            Self::Infinity => f64::INFINITY,
            Self::NegInfinity => f64::NEG_INFINITY,
            Self::NaN => f64::NAN,
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Self::Infinity => "Infinity",
            Self::NegInfinity => "-Infinity",
            Self::NaN => "NaN",
        }
    }
    /// `inf`, `Infinity`, `-inf`, `NaN`, tanpa membedakan huruf besar. Sama dengan `nonFinite` di cells.ts.
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "inf" | "infinity" | "+inf" | "+infinity" => Some(Self::Infinity),
            "-inf" | "-infinity" => Some(Self::NegInfinity),
            "nan" => Some(Self::NaN),
            _ => None,
        }
    }
}

/// Nilai sel: null, teks, angka, bool, `{ binary: n }`, `{ truncated, length }`, `{ float: "NaN" }`.
/// `Float` selalu angka biasa; yang lain lewat `NonFinite`, lihat `to_cell`.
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
    NonFinite { float: NonFinite },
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
    /// `value` berarti Infinity atau NaN sebagai angka, bukan teks. Di `in`: elemen `{ "float": … }`.
    #[serde(default)]
    pub float: bool,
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
    /// Sidik jari isi lengkap tiap baris, untuk mengenalinya lagi saat Export.
    pub marks: Vec<String>,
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
    Markdown,
    Xlsx,
}

/// Opsi khusus CSV (KD-D4). Format lain mengabaikannya.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CsvOptions {
    /// Satu karakter: `,`, `;`, tab atau `|`.
    pub delimiter: char,
    pub header: bool,
    pub null_as: String,
}

impl Default for CsvOptions {
    fn default() -> Self {
        Self { delimiter: ',', header: true, null_as: String::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub format: ExportFormat,
    /// `page` atau `all`.
    pub scope: String,
    pub query: RowsQuery,
    pub path: String,
    /// Scope `page`: baris yang diekspor, menurut `RowsPage::marks`. Kosong berarti seluruh halaman.
    #[serde(default)]
    pub marks: Option<Vec<String>>,
    #[serde(default)]
    pub csv: CsvOptions,
    /// Nama kolom yang diekspor, sesuai urutannya. Kosong berarti semua kolom tabel.
    #[serde(default)]
    pub columns: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub rows: u64,
    pub bytes: u64,
    pub path: String,
    /// `false`: dibaca bertahap dari tabel tanpa primary key, jadi baris bisa berulang atau terlewat.
    pub stable: bool,
}
