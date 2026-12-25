use super::{CellValue, Column, TableRef};
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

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
    /// Pesan server bila gagal; dibuang bersama SQL yang disamarkan.
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuerySnippet {
    pub prefix: String,
    #[serde(default)]
    pub name: String,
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
    /// `tabs`: buka lagi tab terakhir; `welcome`: mulai dari tab Welcome.
    pub on_start: String,
    /// Koneksi baru ke host lain dimulai sebagai production (terkunci).
    pub remote_read_only: bool,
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
    /// Syarat, kunci urut, atau index yang dipakai langkah ini.
    pub detail: Option<String>,
    /// Baris yang dibaca sebelum disaring, bila server melaporkannya.
    pub read_rows: Option<f64>,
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

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryFileInfo {
    pub bytes: u64,
    /// Kosong bila file terlalu besar untuk dihitung atau SQL-nya tidak bisa dipecah.
    pub lines: Option<usize>,
    pub statements: Option<usize>,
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
