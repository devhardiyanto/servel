//! Explain untuk query yang ditangkap dari aplikasi project: satu statement
//! dengan binding terpisah.

use super::*;
use crate::db::{session::Pool, sql::render_literal};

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
    if matches!(dialect, Dialect::Postgres | Dialect::Mssql) && positional {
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
        for (index, (_, location)) in placeholders.iter().enumerate().rev() {
            let (offset, line) = lines
                .get(location.line.saturating_sub(1) as usize)
                .ok_or_else(invalid)?;
            let column = line
                .char_indices()
                .nth(location.column.saturating_sub(1) as usize)
                .ok_or_else(invalid)?
                .0;
            let byte = offset + column;
            if sql.as_bytes().get(byte) != Some(&b'?') {
                return Err(invalid());
            }
            // Showplan tidak menerima parameter. Statement ini hanya disusun
            // rencananya, tidak pernah dijalankan, jadi binding ditulis sebagai literal.
            let bound = if dialect == Dialect::Mssql {
                render_literal(dialect, params.get(index).ok_or_else(invalid)?)
            } else {
                format!("${}", index + 1)
            };
            statement.replace_range(byte..byte + 1, &bound);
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
        params,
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
