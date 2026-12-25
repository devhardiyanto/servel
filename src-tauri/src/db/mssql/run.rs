//! Query editor di SQL Server: satu statement pada koneksi sendiri. Stop
//! menutup koneksi; server membatalkan batch yang sedang berjalan.

use super::{error, value, MsClient, MsRow};
use crate::db::types::*;
use futures_util::TryStreamExt;
use tiberius::QueryItem;

pub struct Outcome {
    /// (nama, tipe) dari result set pertama.
    pub columns: Vec<(String, String)>,
    pub affected: u64,
}

pub struct Mode {
    pub read_only: bool,
    pub transaction: bool,
    pub rollback: bool,
}

/// Statement yang mengembalikan baris dibaca lewat stream; selain itu lewat
/// `execute` untuk jumlah baris yang berubah. `check` dipanggil sebelum
/// COMMIT dengan jumlah itu (preview UPDATE/DELETE).
pub async fn run(
    client: &mut MsClient, sql: &str, mode: Mode, mut row: impl FnMut(MsRow) -> DbResult<()>, check: impl Fn(u64) -> DbResult<()>,
) -> DbResult<Outcome> {
    let wrap = mode.read_only || mode.transaction;
    if wrap { simple(client, "BEGIN TRANSACTION").await?; }
    let result = body(client, sql, &mut row).await.and_then(|o| check(o.affected).map(|_| o));
    if wrap {
        let end = if result.is_err() || mode.read_only || mode.rollback { "IF @@TRANCOUNT > 0 ROLLBACK TRANSACTION" } else { "COMMIT TRANSACTION" };
        simple(client, end).await?;
    }
    result
}

async fn body(client: &mut MsClient, sql: &str, row: &mut impl FnMut(MsRow) -> DbResult<()>) -> DbResult<Outcome> {
    // `execute` memakai sp_executesql, yang mengembalikan SET dan USE saat selesai
    // dan menolak CREATE VIEW, PROCEDURE, FUNCTION, atau TRIGGER.
    if matches!(crate::db::query::keyword(sql).as_str(), "SET" | "USE" | "CREATE" | "ALTER") {
        simple(client, sql).await?;
        return Ok(Outcome { columns: vec![], affected: 0 });
    }
    let reads = matches!(crate::db::query::keyword(sql).as_str(), "SELECT" | "WITH" | "EXEC" | "EXECUTE" | "SP_HELP" | "DBCC" | "VALUES");
    if !reads {
        let done = client.execute(sql, &[]).await.map_err(error)?;
        return Ok(Outcome { columns: vec![], affected: done.total() });
    }
    let mut out = Outcome { columns: vec![], affected: 0 };
    let mut stream = client.simple_query(sql).await.map_err(error)?;
    let mut set = 0usize;
    while let Some(item) = stream.try_next().await.map_err(error)? {
        match item {
            QueryItem::Metadata(meta) => {
                set = meta.result_index();
                if set == 0 {
                    out.columns = meta.columns().iter().map(|c| (c.name().to_string(), format!("{:?}", c.column_type()).to_ascii_lowercase())).collect();
                }
            }
            QueryItem::Row(r) if set == 0 => row(r.cells().map(|(_, d)| value(d)).collect())?,
            QueryItem::Row(_) => {}
        }
    }
    Ok(out)
}

async fn simple(client: &mut MsClient, sql: &str) -> DbResult<()> {
    client.simple_query(sql).await.map_err(error)?.into_results().await.map_err(error)?;
    Ok(())
}
