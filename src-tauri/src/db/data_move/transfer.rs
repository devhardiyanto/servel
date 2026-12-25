use super::{check_table, columns, index, insert, select, Row};
use crate::db::{
    query::Stop, schema, session::Session,
    sql::{ColumnMeta, Dialect, Stmt},
    types::*,
};
use std::collections::BTreeSet;
use std::sync::Arc;

const BATCH: usize = 500;
const REPLACE_CAP: u64 = 10_000;

fn checked_mapping(
    source: &[ColumnMeta],
    target: &[ColumnMeta],
    mapping: &[ColumnMapping],
) -> DbResult<Vec<(usize, usize)>> {
    let mut used = BTreeSet::new();
    let mut source_used = BTreeSet::new();
    let mut pairs = Vec::new();
    for m in mapping {
        let i = index(source, &m.source)?;
        if !source_used.insert(i) {
            return Err(schema::unsupported("Map each source column only once."));
        }
        if let Some(name) = &m.target {
            let j = index(target, name)?;
            if !used.insert(j) {
                return Err(schema::unsupported(
                    "Map each destination column only once.",
                ));
            }
            pairs.push((i, j));
        }
    }
    if pairs.is_empty() {
        return Err(schema::unsupported("Map at least one destination column."));
    }
    Ok(pairs)
}

pub async fn transfer(
    source: &Session,
    target: &Session,
    pair: &DatabasePair,
    tables: &[TransferTable],
    stop: &Arc<Stop>,
    authorize: impl Fn() -> DbResult<()> + Send + Sync,
    progress: impl Fn(TransferProgress) -> DbResult<()> + Send + Sync,
) -> DbResult<TransferSummary> {
    let mut summary = TransferSummary::default();
    for transfer in tables {
        if stop.stopped() {
            break;
        }
        authorize()?;
        check_table(&transfer.tables.source, &pair.source.database)?;
        check_table(&transfer.tables.target, &pair.target.database)?;
        let (left, right) = tokio::try_join!(
            columns(source, &transfer.tables.source),
            columns(target, &transfer.tables.target)
        )?;
        let mapping = checked_mapping(&left, &right, &transfer.columns)?;
        let locked = super::generated(target, &transfer.tables.target).await?;
        if let Some((_, j)) = mapping.iter().find(|(_, j)| locked.contains(&right[*j].name)) {
            return Err(schema::unsupported(format!("The server fills {} itself. Skip that column in the mapping.", right[*j].name)));
        }
        let d = target.dialect()?;
        if d == Dialect::Mysql && transfer.mode == TransferMode::UpdateByKey {
            return Err(schema::unsupported(
                "MySQL and MariaDB require Data compare to update by an explicit key.",
            ));
        }
        let keys: Vec<_> = right
            .iter()
            .enumerate()
            .filter(|(_, c)| c.primary_key)
            .collect();
        if matches!(
            transfer.mode,
            TransferMode::SkipExisting | TransferMode::UpdateByKey
        ) && (keys.is_empty()
            || keys
                .iter()
                .any(|(j, _)| !mapping.iter().any(|(_, target)| target == j)))
        {
            return Err(schema::unsupported(
                "Map every destination primary key column for this transfer mode.",
            ));
        }
        let keys = keys.into_iter().map(|(_, c)| c).collect::<Vec<_>>();
        let table = &transfer.tables.target;
        let name = table.schema.as_ref().map_or_else(
            || table.name.clone(),
            |schema| format!("{schema}.{}", table.name),
        );
        let report = |n, state: &str| {
            progress(TransferProgress {
                table: name.clone(),
                processed: n,
                state: state.into(),
            })
        };
        report(0, "running")?;
        let stmt = select(source.dialect()?, &transfer.tables.source, &left);
        let classes = left.iter().map(|c| c.class).collect::<Vec<_>>();
        let write_row = |row: &Row| {
            let values = mapping
                .iter()
                .map(|&(i, j)| (&right[j], &row[i]))
                .collect::<Vec<_>>();
            insert(d, &transfer.tables.target, &values, transfer.mode, &keys).map(|s| (s, false))
        };
        let mut processed = 0;
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Row>(8);
        let read = source.scan(&stmt, &classes, move |row| {
            let tx = tx.clone();
            async move { tx.send(row).await.map_err(|_| crate::db::query::canceled()) }
        });
        let write = async {
            let mut batch = Vec::with_capacity(BATCH);
            if transfer.mode == TransferMode::Replace {
                let sql = format!("DELETE FROM {}", d.table(&transfer.tables.target));
                batch.push((
                    Stmt {
                        display: sql.clone(),
                        sql,
                        params: vec![],
                    },
                    false,
                ));
            }
            while let Some(row) = rx.recv().await {
                if stop.stopped() {
                    return Err(crate::db::query::canceled());
                }
                batch.push(write_row(&row)?);
                processed += 1;
                if transfer.mode == TransferMode::Replace {
                    if processed > REPLACE_CAP {
                        return Err(schema::unsupported("Replace in one transaction supports up to 10,000 rows. Use Append for larger tables."));
                    }
                } else if batch.len() >= BATCH {
                    authorize()?;
                    target.transaction(&batch).await?;
                    batch.clear();
                    report(processed, "running")?;
                }
            }
            if stop.stopped() {
                return Err(crate::db::query::canceled());
            }
            if !batch.is_empty() {
                authorize()?;
                target.transaction(&batch).await?;
            }
            Ok::<(), DbError>(())
        };
        match tokio::try_join!(write, read) {
            Ok(_) => {}
            Err(_) if stop.stopped() => break,
            Err(e) => return Err(e),
        }
        report(processed, "done")?;
        summary.rows += processed;
        summary.tables += 1;
    }
    summary.stopped = stop.stopped();
    Ok(summary)
}
