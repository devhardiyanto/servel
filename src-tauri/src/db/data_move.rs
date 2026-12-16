//! Comparison, parameterized row synchronization and bounded transfer batches.
use super::{
    catalog,
    schema, schema_diff,
    session::{to_cell, Session},
    sql::{self, ColumnMeta, Dialect, Param, SqlBuf, Stmt},
    types::*,
};
use std::collections::{BTreeMap, BTreeSet};

type Row = Vec<Option<Param>>;
const COMPARE_CAP: u64 = 10_000;

pub fn check_table(t: &TableRef, db: &str) -> DbResult<()> {
    if t.kind != "table" || t.database != db || t.name.is_empty() {
        return Err(schema::unsupported(
            "Choose a table in the selected database.",
        ));
    }
    Ok(())
}

pub async fn columns(s: &Session, table: &TableRef) -> DbResult<Vec<ColumnMeta>> {
    let columns = catalog::columns(s, table).await?;
    if columns.is_empty() {
        return Err(DbError::new(
            DbErrorKind::NotFound,
            "This table has no visible columns.",
        ));
    }
    Ok(columns)
}

pub fn select(d: Dialect, t: &TableRef, cols: &[ColumnMeta]) -> Stmt {
    let names = cols
        .iter()
        .map(|c| sql::select_expr(d, c, "t."))
        .collect::<Vec<_>>()
        .join(", ");
    Stmt {
        sql: format!("SELECT {names} FROM {} AS t", d.table(t)),
        ..Default::default()
    }
}

fn checked_key(value: &Option<Param>) -> DbResult<String> {
    match value {
        None => Err(schema::unsupported(
            "The selected key contains NULL. Choose a unique non-null column.",
        )),
        Some(Param::Bytes(_)) => Err(schema::unsupported(
            "Binary columns cannot be used as comparison keys.",
        )),
        Some(Param::Float(n)) if n.is_finite() => Ok(format!("n:{n}")),
        Some(Param::Int(n)) => Ok(format!("n:{n}")),
        Some(Param::Bool(v)) => Ok(format!("n:{}", i32::from(*v))),
        Some(Param::Text(t)) => Ok(format!("s:{t}")),
        _ => Err(schema::unsupported(
            "The selected key contains an unsupported value.",
        )),
    }
}

fn index(cols: &[ColumnMeta], name: &str) -> DbResult<usize> {
    cols.iter()
        .position(|c| c.name == name)
        .ok_or_else(|| schema::unsupported(format!("Column {name} is no longer available.")))
}

async fn comparable(
    s: &Session,
    t: &TableRef,
    cols: &[ColumnMeta],
    key: usize,
) -> DbResult<BTreeMap<String, Row>> {
    let mut stmt = select(s.dialect()?, t, cols);
    stmt.sql.push_str(&format!(" LIMIT {}", COMPARE_CAP + 1));
    let classes = cols.iter().map(|c| c.class).collect::<Vec<_>>();
    let rows = s.query(&stmt, Some(&classes)).await?.rows;
    if rows.len() as u64 > COMPARE_CAP {
        return Err(schema::unsupported("Data compare supports up to 10,000 rows per table. Use Transfer data for larger tables."));
    }
    let mut values = BTreeMap::new();
    for row in rows {
        let id = checked_key(&row[key])?;
        if values.insert(id, row).is_some() {
            return Err(schema::unsupported(
                "The selected key contains duplicates. Choose a unique column.",
            ));
        }
    }
    Ok(values)
}

fn append_value(buf: &mut SqlBuf, d: Dialect, column: &ColumnMeta, value: &Option<Param>) {
    if let Some(value) = value {
        sql::value_param(buf, d, column, value.clone());
    } else {
        buf.raw("NULL");
    }
}

pub fn insert(
    d: Dialect,
    t: &TableRef,
    values: &[(&ColumnMeta, &Option<Param>)],
    mode: TransferMode,
    keys: &[&ColumnMeta],
) -> DbResult<Stmt> {
    if values.is_empty() {
        return Err(schema::unsupported("Map at least one destination column."));
    }
    let mut b = SqlBuf::new(d);
    let names = values
        .iter()
        .map(|(c, _)| d.quote(&c.name))
        .collect::<Vec<_>>()
        .join(", ");
    let table = d.table(t);
    let mysql_skip = d == Dialect::Mysql && mode == TransferMode::SkipExisting;
    let prefix = if mysql_skip { "SELECT " } else { "VALUES (" };
    b.raw(&format!("INSERT INTO {table} ({names}) {prefix}"));
    for (i, (column, value)) in values.iter().enumerate() {
        if i > 0 {
            b.raw(", ");
        }
        append_value(&mut b, d, column, value);
    }
    if mysql_skip {
        if keys.is_empty() {
            return Err(schema::unsupported(
                "Map every destination primary key column for this transfer mode.",
            ));
        }
        b.raw(&format!(" WHERE NOT EXISTS (SELECT 1 FROM {table} WHERE "));
        for (i, key) in keys.iter().enumerate() {
            if i > 0 {
                b.raw(" AND ");
            }
            let (_, value) = values
                .iter()
                .find(|(c, _)| c.name == key.name)
                .ok_or_else(|| {
                    schema::unsupported(
                        "Map every destination primary key column for this transfer mode.",
                    )
                })?;
            b.raw(&format!("{} = ", d.quote(&key.name)));
            append_value(&mut b, d, key, value);
        }
        b.raw(")");
        return Ok(b.finish());
    }
    b.raw(")");
    if matches!(mode, TransferMode::SkipExisting | TransferMode::UpdateByKey) {
        let ids = keys.iter().map(|c| d.quote(&c.name)).collect::<Vec<_>>();
        if ids.is_empty() {
            return Err(schema::unsupported(
                "Map every destination primary key column for this transfer mode.",
            ));
        }
        let non_keys: Vec<_> = values
            .iter()
            .map(|(c, _)| d.quote(&c.name))
            .filter(|c| !ids.contains(c))
            .collect();
        if d == Dialect::Mysql {
            return Err(schema::unsupported(
                "MySQL and MariaDB require Data compare to update by an explicit key.",
            ));
        }
        b.raw(&format!(" ON CONFLICT ({})", ids.join(", ")));
        if mode == TransferMode::SkipExisting || non_keys.is_empty() {
            b.raw(" DO NOTHING");
        } else {
            let items = non_keys
                .iter()
                .map(|c| format!("{c} = excluded.{c}"))
                .collect::<Vec<_>>();
            b.raw(&format!(" DO UPDATE SET {}", items.join(", ")));
        }
    }
    Ok(b.finish())
}

fn key_clause(b: &mut SqlBuf, d: Dialect, key: &ColumnMeta, value: &Option<Param>) {
    b.raw(&format!(" WHERE {} = ", d.quote(&key.name)));
    append_value(b, d, key, value);
}

fn sync_stmt(
    d: Dialect,
    t: &TableRef,
    key: (&ColumnMeta, &Option<Param>),
    values: &[(&ColumnMeta, &Option<Param>)],
) -> Stmt {
    let mut b = SqlBuf::new(d);
    if values.is_empty() {
        b.raw(&format!("DELETE FROM {}", d.table(t)));
    } else {
        b.raw(&format!("UPDATE {} SET ", d.table(t)));
        for (i, (column, value)) in values.iter().enumerate() {
            if i > 0 {
                b.raw(", ");
            }
            b.raw(&format!("{} = ", d.quote(&column.name)));
            append_value(&mut b, d, column, value);
        }
    }
    key_clause(&mut b, d, key.0, key.1);
    b.finish()
}

pub struct Compared {
    pub result: DataComparison,
    pub statements: Vec<(Stmt, bool)>,
}

pub async fn compare(
    source: &Session,
    target: &Session,
    input: &DataCompareInput,
    delete: bool,
) -> DbResult<Compared> {
    if source.conn.kind == DbKind::Mssql || target.conn.kind == DbKind::Mssql {
        return Err(DbError::new(DbErrorKind::Unsupported, "Data compare is not available for SQL Server yet."));
    }
    check_table(&input.tables.source, &input.pair.source.database)?;
    check_table(&input.tables.target, &input.pair.target.database)?;
    let (left_cols, right_cols) = tokio::try_join!(
        columns(source, &input.tables.source),
        columns(target, &input.tables.target)
    )?;
    let a = index(&left_cols, &input.source_key)?;
    let b = index(&right_cols, &input.target_key)?;
    let pairs: Vec<_> = left_cols
        .iter()
        .enumerate()
        .filter_map(|(i, col)| {
            if i == a {
                return None;
            }
            right_cols
                .iter()
                .position(|c| c.name == col.name)
                .filter(|&j| j != b)
                .map(|j| (i, j))
        })
        .collect();
    let skipped_columns = left_cols
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != a && !pairs.iter().any(|(j, _)| i == j))
        .map(|(_, c)| c.name.clone())
        .collect();
    let (left, right) = tokio::try_join!(
        comparable(source, &input.tables.source, &left_cols, a),
        comparable(target, &input.tables.target, &right_cols, b)
    )?;
    let d = target.dialect()?;
    let table = &input.tables.target;
    let mut result = DataComparison {
        skipped_columns,
        ..Default::default()
    };
    let mut statements = Vec::new();
    for id in left.keys().chain(right.keys()).collect::<BTreeSet<_>>() {
        let l = left.get(id);
        let r = right.get(id);
        let (key, status, cells) = match (l, r) {
            (Some(l), Some(r)) => {
                let changed: Vec<_> = pairs.iter().filter(|&&(i, j)| l[i] != r[j]).collect();
                if changed.is_empty() {
                    result.same += 1;
                    (&l[a], Difference::Same, vec![])
                } else {
                    result.different += 1;
                    let values = changed
                        .iter()
                        .map(|&&(i, j)| (&right_cols[j], &l[i]))
                        .collect::<Vec<_>>();
                    statements.push((sync_stmt(d, table, (&right_cols[b], &r[b]), &values), true));
                    (
                        &l[a],
                        Difference::Changed,
                        changed
                            .iter()
                            .map(|&&(i, j)| DataCellDifference {
                                column: right_cols[j].name.clone(),
                                source: to_cell(l[i].clone(), true),
                                target: to_cell(r[j].clone(), true),
                            })
                            .collect(),
                    )
                }
            }
            (Some(l), None) => {
                result.source_only += 1;
                let mut values = vec![(&right_cols[b], &l[a])];
                values.extend(pairs.iter().map(|&(i, j)| (&right_cols[j], &l[i])));
                statements.push((insert(d, table, &values, TransferMode::Append, &[])?, true));
                (
                    &l[a],
                    Difference::Added,
                    values
                        .into_iter()
                        .map(|(c, v)| DataCellDifference {
                            column: c.name.clone(),
                            source: to_cell(v.clone(), true),
                            target: CellValue::Null,
                        })
                        .collect(),
                )
            }
            (None, Some(r)) => {
                result.target_only += 1;
                if delete {
                    statements.push((sync_stmt(d, table, (&right_cols[b], &r[b]), &[]), true));
                }
                (
                    &r[b],
                    Difference::Removed,
                    pairs
                        .iter()
                        .map(|&(_, j)| DataCellDifference {
                            column: right_cols[j].name.clone(),
                            source: CellValue::Null,
                            target: to_cell(r[j].clone(), true),
                        })
                        .collect(),
                )
            }
            _ => unreachable!(),
        };
        result.rows.push(DataRowDifference {
            key: to_cell(key.clone(), true),
            status,
            cells,
        });
    }
    Ok(Compared { result, statements })
}

pub fn review(stmts: &[(Stmt, bool)]) -> SqlReview {
    schema_diff::review(stmts.iter().map(|(s, _)| s.display.clone()).collect())
}

mod transfer;
pub use transfer::transfer;
