//! Pencarian lintas tabel. Saring kandidat dengan EXISTS sebelum mengambil isi baris.
use super::commands::{query_commands::{query_session, QueryJob}, DbState};
use super::query::{self, Stop};
use super::search_filter::{Op, Token};
use super::session::{Rows, Session};
use super::sql::{ColumnMeta, Dialect, Param, SqlBuf, Stmt, ValueClass};
use super::{catalog, schema_diff, types::*};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tauri::{ipc::Channel, AppHandle, State};

const PER_TABLE: Duration = Duration::from_secs(5);
const MAX_TABLES: usize = 20;
const MAX_CONDITIONS: usize = 500;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchMode { Contains, Exact, Starts }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindRequest {
    pub target: DatabaseTarget,
    pub text: String,
    pub mode: MatchMode,
    pub tables: Vec<TableRef>,
    pub limit: usize,
    pub confirmed: bool,
}

#[derive(Serialize)]
pub struct Field {
    pub column: String,
    pub value: String,
}

#[derive(Serialize)]
pub struct Hit {
    pub matches: Vec<Field>,
    pub context: Vec<Field>,
    pub key: Vec<Field>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub table: TableRef,
    pub rows: Vec<Hit>,
    pub timed_out: bool,
    pub error: Option<String>,
    pub more: bool,
}

struct Candidate {
    table: TableRef,
    columns: Vec<ColumnMeta>,
    searchable: Vec<usize>,
}

impl Candidate {
    fn new(table: TableRef, columns: Vec<ColumnMeta>, token: &Token) -> Self {
        let searchable = columns.iter().enumerate().filter(|(_, c)| token.accepts(c)).map(|(i, _)| i).collect();
        Self { table, columns, searchable }
    }

    fn predicate(&self, b: &mut SqlBuf, d: Dialect, token: &Token) {
        b.raw(" FROM ").raw(&d.table(&self.table)).raw(" WHERE ");
        if self.searchable.is_empty() { b.raw("1 = 0"); }
        for (pos, i) in self.searchable.iter().enumerate() {
            if pos > 0 { b.raw(" OR "); }
            token.condition(b, d, &self.columns[*i], "");
        }
    }

    fn context(&self) -> Vec<&ColumnMeta> {
        let mut cols: Vec<_> = self.columns.iter().filter(|c| c.primary_key && c.class != ValueClass::Binary).collect();
        cols.extend(self.columns.iter().filter(|c| !c.primary_key && c.class != ValueClass::Binary).take(3));
        cols
    }

    fn select(&self, d: Dialect, token: &Token, limit: usize) -> Stmt {
        let mut b = SqlBuf::new(d);
        let cast = |col: &ColumnMeta| {
            let ty = match d { Dialect::Mysql => "CHAR", Dialect::Mssql => "nvarchar(max)", _ => "TEXT" };
            format!("CAST({} AS {ty})", d.quote(&col.name))
        };
        b.raw("SELECT ");
        for col in self.context() { b.raw(&cast(col)).raw(", "); }
        // Gunakan perbandingan server juga untuk menentukan kolom yang cocok (collation).
        for (pos, i) in self.searchable.iter().enumerate() {
            if pos > 0 { b.raw(", "); }
            let col = &self.columns[*i];
            b.raw("CASE WHEN ");
            token.condition(&mut b, d, col, "");
            b.raw(" THEN ").raw(&cast(col)).raw(" END");
        }
        self.predicate(&mut b, d, token);
        b.raw(&format!(" LIMIT {}", limit + 1));
        b.finish()
    }

    fn hit(&self, row: Vec<Option<Param>>, term: &str) -> Hit {
        let mut values = row.into_iter().map(|v| match v { Some(Param::Text(s)) => Some(s), _ => None });
        let mut hit = Hit { context: Vec::new(), matches: Vec::new(), key: Vec::new() };
        for c in self.context() {
            if let Some(value) = values.next().flatten() {
                if c.primary_key { hit.key.push(Field { column: c.name.clone(), value: value.clone() }); }
                hit.context.push(Field { column: c.name.clone(), value: excerpt(&value, "") });
            }
        }
        if hit.key.len() != self.columns.iter().filter(|c| c.primary_key).count() { hit.key.clear(); }
        for (&i, value) in self.searchable.iter().zip(values) {
            if let Some(value) = value {
                hit.matches.push(Field { column: self.columns[i].name.clone(), value: excerpt(&value, term) });
            }
        }
        hit
    }
}

fn excerpt(value: &str, term: &str) -> String {
    let pos = value.to_ascii_lowercase().find(&term.to_ascii_lowercase()).unwrap_or(0);
    let start = value[..pos].chars().count().saturating_sub(60);
    let mut chars = value.chars().skip(start);
    let mut result: String = chars.by_ref().take(180 + term.chars().count()).collect();
    if start > 0 { result.insert(0, '…'); }
    if chars.next().is_some() { result.push('…'); }
    result
}

fn batch_len(tables: &[Candidate]) -> usize {
    let mut conditions = 0;
    for (i, t) in tables.iter().take(MAX_TABLES).enumerate() {
        conditions += t.searchable.len();
        if conditions > MAX_CONDITIONS { return i.max(1); }
    }
    tables.len().min(MAX_TABLES)
}

fn probe(d: Dialect, batch: &[Candidate], token: &Token) -> Stmt {
    let mut b = SqlBuf::new(d);
    for (i, table) in batch.iter().enumerate() {
        if i > 0 { b.raw(" UNION ALL "); }
        b.raw(&format!("SELECT {i} WHERE EXISTS (SELECT 1"));
        table.predicate(&mut b, d, token);
        b.raw(")");
    }
    b.finish()
}

fn empty(table: &TableRef) -> Group {
    Group { table: table.clone(), rows: vec![], timed_out: false, error: None, more: false }
}

fn failure(table: &TableRef, error: DbError) -> Group {
    Group { timed_out: error.kind == DbErrorKind::Timeout, error: Some(error.message), ..empty(table) }
}

pub async fn scan(
    s: &Session, request: &FindRequest, stop: Arc<Stop>, mut send: impl FnMut(Group) -> DbResult<()>,
) -> DbResult<()> {
    let d = s.dialect()?;
    if request.text.trim().is_empty() || request.text.chars().count() > 500 || request.tables.is_empty() {
        return Err(DbError::new(DbErrorKind::Sql, "Choose tables and enter 1 to 500 characters."));
    }
    if s.conn.production && !request.confirmed {
        return Err(DbError::new(DbErrorKind::Locked, "Confirm the production scan first."));
    }
    let limit = request.limit.clamp(1, 500);
    let token = Token::literal(match request.mode {
        MatchMode::Contains => Op::Contains, MatchMode::Exact => Op::Eq, MatchMode::Starts => Op::Starts,
    }, request.text.clone());
    let available = tokio::select! {
        _ = stop.clone().wait() => return Err(query::canceled()),
        result = schema_diff::objects(s, &request.target.database, &["tables", "views"]) => result?,
    };
    let names: std::collections::HashSet<_> = available.into_iter().collect();
    for tables in request.tables.chunks(MAX_TABLES) {
        let mut candidates = Vec::new();
        for table in tables {
            if stop.stopped() { return Err(query::canceled()); }
            if !names.contains(table) {
                send(failure(table, DbError::new(DbErrorKind::NotFound, "Table no longer available.")))?;
                continue;
            }
            let meta = tokio::select! {
                _ = stop.clone().wait() => return Err(query::canceled()),
                cols = tokio::time::timeout(PER_TABLE, catalog::columns(s, table)) => cols,
            };
            match meta {
                Ok(Ok(cols)) => candidates.push(Candidate::new(table.clone(), cols, &token)),
                Ok(Err(e)) => send(failure(table, e))?,
                Err(_) => send(failure(table, DbError::new(DbErrorKind::Timeout, "Catalog timed out.")))?,
            }
        }
        let mut remaining = candidates.as_slice();
        while !remaining.is_empty() {
            let batch;
            (batch, remaining) = remaining.split_at(batch_len(remaining));
            let stmt = probe(d, batch, &token);
            // Jika satu tabel lambat atau tidak bisa dibaca, periksa satu per satu.
            let found = s.search_read(&stmt, &[], stop.clone(), Some(PER_TABLE)).await;
            for (i, candidate) in batch.iter().enumerate() {
                if stop.stopped() { return Err(query::canceled()); }
                let mut group = empty(&candidate.table);
                let matched = found.as_ref().map_or(true, |result| result.rows.iter().any(|row| {
                    row.first() == Some(&Some(Param::Int(i as i64)))
                }));
                if batch.len() == 1 {
                    if let Err(error) = &found {
                        send(failure(&candidate.table, error.clone()))?;
                        continue;
                    }
                }
                if matched && !candidate.searchable.is_empty() {
                    let stmt = candidate.select(d, &token, limit);
                    match s.search_read(&stmt, &[], stop.clone(), Some(PER_TABLE)).await {
                        Ok(Rows { rows }) => {
                            group.more = rows.len() > limit;
                            group.rows = rows.into_iter().take(limit).map(|r| candidate.hit(r, &token.text)).collect();
                        }
                        Err(_) if stop.stopped() => return Err(query::canceled()),
                        Err(e) => group = failure(&candidate.table, e),
                    }
                }
                send(group)?;
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn db_find_data(
    app: AppHandle, state: State<'_, DbState>, key: String, request: FindRequest, progress: Channel<Group>,
) -> DbResult<()> {
    let job = QueryJob::start(&state, &key)?;
    let target = &request.target;
    let session = query_session(&app, &state, &target.connection_id, &target.database).await?;
    scan(&session, &request, job.stop.clone(), |group| progress.send(group).map_err(query::io)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::sql::tests::col;

    #[test]
    fn bounded_batch_and_parameterized_probe() {
        for d in [Dialect::Postgres, Dialect::Sqlite, Dialect::Mysql] {
            let token = Token::literal(Op::Starts, "x%'".into());
            let make = |n| Candidate::new(
                TableRef { database: "main".into(), schema: None, name: "order".into(), kind: "table".into() },
                (0..n).map(|i| col(d, &format!("field{i}"), "text", false)).collect(), &token);
            assert!(Token::literal(Op::Starts, "42".into()).accepts(&col(d, "id", "integer", true)));
            let many: Vec<_> = (0..21).map(|_| make(1)).collect();
            assert_eq!(batch_len(&many), 20);
            assert_eq!(batch_len(&[make(250), make(250), make(1)]), 2);
            let stmt = probe(d, &many[..2], &token);
            assert_eq!(stmt.sql.matches("WHERE EXISTS").count(), 2);
            assert!(stmt.sql.contains(" UNION ALL ") && stmt.sql.contains(&d.quote("order")));
            assert!(!stmt.sql.contains("x%"));
            assert_eq!(stmt.params.len(), 2);
        }
    }
}
