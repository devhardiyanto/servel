//! Explain untuk query yang ditangkap dari aplikasi project: satu statement
//! dengan binding terpisah.

use super::*;
use crate::db::{session::Pool, sql::render_literal};

/// Binding PostgreSQL sebagai literal berkutip tanpa tipe, sama dengan yang dikirim PDO:
/// teks dengan jenis yang ditentukan server dari konteksnya. Tipe eksplisit membuat query
/// yang jalan di aplikasi gagal di sini, misalnya `left(note, 2::int8)` dan `json -> 1::int8`.
/// Literal juga mencegah sqlx memakai ulang statement berjenis lain (lihat `sql/pg.rs`).
/// Tanda kurung menjaga placeholder yang menempel pada kata di sebelahnya.
fn pg_literal(p: &Param) -> String {
    let text = match p {
        Param::Null => return "(NULL)".into(),
        // Laravel mengubah bool menjadi 1 atau 0 sebelum mengikatnya.
        Param::Bool(b) => i32::from(*b).to_string(),
        Param::Int(n) => n.to_string(),
        Param::Float(f) => f.to_string(),
        Param::Text(s) => s.clone(),
        Param::Bytes(b) => format!("\\x{}", hex::encode(b)),
    };
    // `E''` membaca garis miring dengan cara yang sama di semua pengaturan server.
    let prefix = if text.contains('\\') { "E" } else { "" };
    format!("({prefix}'{}')", text.replace('\\', r"\\").replace('\'', "''"))
}

pub(super) fn explain_statement(
    dialect: Dialect,
    sql: &str,
    values: Vec<serde_json::Value>,
) -> DbResult<Stmt> {
    let invalid = || {
        DbError::new(
            DbErrorKind::Sql,
            "Explain requires one SQL statement with matching scalar bindings.",
        )
    };
    if sql.len() > query_script::MAX_STATEMENT
        || query_script::split(sql, dialect)?.len() != 1
        || !matches!(
            crate::db::query::keyword(sql).as_str(),
            "SELECT" | "WITH" | "INSERT" | "UPDATE" | "DELETE"
        )
    {
        return Err(invalid());
    }
    use sqlparser::tokenizer::{Token, Tokenizer};
    let tokens = Tokenizer::new(query_preview::parser_dialect(dialect), sql)
        .tokenize_with_location()
        .map_err(|_| invalid())?;
    let numbered = tokens
        .iter()
        .any(|item| matches!(&item.token, Token::Placeholder(value) if value.starts_with('$')));
    let placeholders: Vec<_> = tokens
        .iter()
        .filter_map(|item| match &item.token {
            Token::Placeholder(value) => Some((value.as_str(), item.span.start)),
            Token::Question if dialect == Dialect::Postgres && !numbered && !values.is_empty() => {
                Some(("?", item.span.start))
            }
            _ => None,
        })
        .collect();
    let positional = placeholders.iter().all(|(value, _)| *value == "?");
    let params = values
        .into_iter()
        .map(|value| match value {
            serde_json::Value::Null => Ok(Param::Null),
            serde_json::Value::Bool(value) => Ok(Param::Bool(value)),
            serde_json::Value::String(value) => Ok(Param::Text(value)),
            serde_json::Value::Number(value) => value
                .as_i64()
                .map(Param::Int)
                .or_else(|| value.as_f64().map(Param::Float))
                .ok_or_else(invalid),
            _ => Err(invalid()),
        })
        .collect::<DbResult<Vec<_>>>()?;
    let mut statement = sql.to_owned();
    if matches!(dialect, Dialect::Postgres | Dialect::Mssql) {
        let lines = sql
            .split_inclusive('\n')
            .scan(0, |offset, line| {
                let start = *offset;
                *offset += line.len();
                Some((start, line))
            })
            .collect::<Vec<_>>();
        // Replace only the original placeholder spans. Quoted strings and
        // comments keep their exact original spelling.
        for (at, (value, location)) in placeholders.iter().enumerate().rev() {
            let (offset, line) = lines
                .get(location.line.saturating_sub(1) as usize)
                .ok_or_else(invalid)?;
            let column = line
                .char_indices()
                .nth(location.column.saturating_sub(1) as usize)
                .ok_or_else(invalid)?
                .0;
            let span = offset + column..offset + column + value.len();
            if sql.get(span.clone()) != Some(*value) {
                return Err(invalid());
            }
            let index = match value.strip_prefix('$') {
                Some(n) => n.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).ok_or_else(invalid)?,
                None => at,
            };
            // Statement ini hanya disusun rencananya, tidak pernah dijalankan.
            // Showplan SQL Server juga tidak menerima parameter.
            let param = params.get(index).ok_or_else(invalid)?;
            let bound = if dialect == Dialect::Mssql { render_literal(dialect, param) } else { pg_literal(param) };
            statement.replace_range(span, &bound);
        }
    }
    let expected = if dialect == Dialect::Postgres && !positional {
        let indexes = placeholders
            .iter()
            .map(|(value, _)| {
                value
                    .strip_prefix('$')
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|i| *i > 0)
            })
            .collect::<Option<std::collections::BTreeSet<_>>>()
            .ok_or_else(invalid)?;
        let max = indexes.last().copied().unwrap_or_default();
        if indexes.len() != max {
            return Err(invalid());
        }
        max
    } else {
        if !positional {
            return Err(invalid());
        }
        placeholders.len()
    };
    if expected != params.len() {
        return Err(invalid());
    }
    let prefix = match dialect {
        Dialect::Sqlite => "EXPLAIN QUERY PLAN",
        Dialect::Postgres => "EXPLAIN (VERBOSE, FORMAT JSON)",
        Dialect::Mysql => "EXPLAIN FORMAT=JSON",
        Dialect::Mssql => return Ok(Stmt { sql: statement, ..Default::default() }),
    };
    Ok(Stmt {
        sql: format!("{prefix} {statement}"),
        params: if dialect == Dialect::Postgres { vec![] } else { params },
        display: String::new(),
    })
}

pub(in crate::db) async fn explain(
    session: &Session,
    sql: &str,
    bindings: Vec<serde_json::Value>,
) -> DbResult<QueryPlan> {
    let dialect = session.dialect()?;
    let statement = explain_statement(dialect, sql, bindings)?;
    let time = Instant::now();
    if let Pool::Ms(pool) = &session.pool {
        let work = pool.showplan(&session.conn.database, &statement.sql, false);
        let plans = tokio::time::timeout(crate::db::session::STEP_TIMEOUT, work)
            .await
            .map_err(|_| DbError::new(DbErrorKind::Timeout, "The query plan timed out."))??;
        return query_explain::showplan::parse(&plans, time.elapsed().as_millis() as u64, false);
    }
    let rows = tokio::time::timeout(
        crate::db::session::STEP_TIMEOUT,
        session.query(&statement, None),
    )
    .await
    .map_err(|_| DbError::new(DbErrorKind::Timeout, "The query plan timed out."))??;
    let cells = rows
        .rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|value| crate::db::session::to_cell(value, false))
                .collect()
        })
        .collect::<Vec<_>>();
    query_explain::parse(dialect, &cells, time.elapsed().as_millis() as u64, false)
}
