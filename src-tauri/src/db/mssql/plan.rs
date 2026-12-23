//! Execution plan SQL Server sebagai Showplan XML.

use super::{error, simple, value, MsPool};
use crate::db::sql::Param;
use crate::db::types::*;
use futures_util::TryStreamExt;
use tiberius::QueryItem;

impl MsPool {
    /// `analyze = false`: server hanya menyusun rencana, statement tidak pernah
    /// dijalankan. `true`: statement dijalankan dalam transaksi yang selalu
    /// di-rollback. Koneksi dipakai sekali, jadi opsi SET tidak bocor.
    pub async fn showplan(&self, database: &str, sql: &str, analyze: bool) -> DbResult<Vec<String>> {
        let mut client = self.dedicated(database).await?;
        if analyze { simple(&mut client, "BEGIN TRANSACTION").await?; }
        // Harus berhasil sebelum statement dikirim: tanpa opsi ini SQL akan dijalankan.
        simple(&mut client, if analyze { "SET STATISTICS XML ON" } else { "SET SHOWPLAN_XML ON" }).await.map_err(|mut e| {
            if e.detail.as_deref().is_some_and(|d| d.contains("SHOWPLAN")) {
                e.message = "This login is not allowed to read execution plans. Ask for the SHOWPLAN permission on this database.".into();
            }
            e
        })?;
        let plans = async {
            let mut plans = Vec::new();
            let mut is_plan = false;
            let mut stream = client.simple_query(sql).await.map_err(error)?;
            while let Some(item) = stream.try_next().await.map_err(error)? {
                match item {
                    QueryItem::Metadata(meta) => is_plan = matches!(meta.columns(), [c] if c.name().ends_with("XML Showplan")),
                    QueryItem::Row(row) if is_plan => plans.extend(row.cells().filter_map(|(_, d)| match value(d) {
                        Some(Param::Text(xml)) => Some(xml),
                        _ => None,
                    })),
                    QueryItem::Row(_) => {}
                }
            }
            Ok(plans)
        }.await;
        if analyze { simple(&mut client, "IF @@TRANCOUNT > 0 ROLLBACK TRANSACTION").await?; }
        plans
    }
}
