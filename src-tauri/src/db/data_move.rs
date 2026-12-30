//! Comparison, parameterized row synchronization and bounded transfer batches.
use super::{
    catalog,
    schema, schema_diff,
    session::{to_cell, Session},
    sql::{self, ColumnMeta, Dialect, Param, Stmt},
    types::*,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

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
    if s.dialect()? == Dialect::Mssql {
        stmt.sql.insert_str("SELECT ".len(), &format!("TOP ({}) ", COMPARE_CAP + 1));
    } else {
        stmt.sql.push_str(&format!(" LIMIT {}", COMPARE_CAP + 1));
    }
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

/// Kolom yang nilainya diisi server (computed, rowversion, generated).
pub async fn generated(s: &Session, t: &TableRef) -> DbResult<BTreeSet<String>> {
    Ok(super::schema_catalog::structure(s, t).await?.columns.into_iter().filter(|c| c.generated).map(|c| c.name).collect())
}

/// Seperti `==`, tetapi NaN sama dengan NaN: tanpa ini ia selalu tampil sebagai perbedaan
/// dan menghasilkan UPDATE yang tidak perlu.
fn equal(a: &Option<Param>, b: &Option<Param>) -> bool {
    matches!((a, b), (Some(Param::Float(x)), Some(Param::Float(y))) if x.is_nan() && y.is_nan()) || a == b
}

/// SQL Server menulis nilai yang sama dengan cara lain: `bit`, huruf besar
/// UUID, pemisah `T`, dan nol di belakang pecahan detik.
fn equivalent(a: &Option<Param>, b: &Option<Param>) -> bool {
    static STAMP: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(\d{4}-\d\d-\d\d[ T])?\d\d:\d\d:\d\d(\.\d+)?$").unwrap());
    static UUID: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$").unwrap());
    let plain = |v: &Option<Param>| match v {
        Some(Param::Bool(x)) => Some(Param::Int(i64::from(*x))),
        Some(Param::Text(s)) if STAMP.is_match(s) => {
            let s = s.replace('T', " ");
            Some(Param::Text(if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').into() } else { s }))
        }
        Some(Param::Text(s)) if UUID.is_match(s) => Some(Param::Text(s.to_ascii_lowercase())),
        v => v.clone(),
    };
    equal(&plain(a), &plain(b))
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
    let ms = |s: &Session| s.conn.kind == DbKind::Mssql;
    let same: fn(&Option<Param>, &Option<Param>) -> bool = if ms(source) != ms(target) { equivalent } else { equal };
    check_table(&input.tables.source, &input.pair.source.database)?;
    check_table(&input.tables.target, &input.pair.target.database)?;
    let (left_cols, right_cols) = tokio::try_join!(
        columns(source, &input.tables.source),
        columns(target, &input.tables.target)
    )?;
    let locked = generated(target, &input.tables.target).await?;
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
                // Kolom yang diisi server tidak bisa disamakan; IDENTITY hanya sebagai kunci.
                .filter(|&j| j != b && !locked.contains(&right_cols[j].name) && !(ms(target) && right_cols[j].auto_increment))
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
                let changed: Vec<_> = pairs.iter().filter(|&&(i, j)| !same(&l[i], &r[j])).collect();
                if changed.is_empty() {
                    result.same += 1;
                    (&l[a], Difference::Same, vec![])
                } else {
                    result.different += 1;
                    let values = changed
                        .iter()
                        .map(|&&(i, j)| (&right_cols[j], &l[i]))
                        .collect::<Vec<_>>();
                    statements.push((sync_stmt(d, table, (&right_cols[b], &r[b]), &values)?, true));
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
                    statements.push((sync_stmt(d, table, (&right_cols[b], &r[b]), &[])?, true));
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

mod statements;
pub use statements::insert;
use statements::sync_stmt;

mod transfer;
pub use transfer::transfer;

#[cfg(test)]
mod tests {
    use super::*;

    /// CR-147-01
    #[test]
    fn nan_equals_only_nan_for_every_pair_of_databases() {
        let f = |x: f64| Some(Param::Float(x));
        let nan_text = Some(Param::Text("NaN".into()));
        for same in [equal, equivalent] {
            assert!(same(&f(f64::NAN), &f(-f64::NAN)));
            assert!(same(&f(f64::INFINITY), &f(f64::INFINITY)));
            for other in [None, nan_text.clone(), f(1.5), f(f64::INFINITY)] {
                assert!(!same(&f(f64::NAN), &other) && !same(&other, &f(f64::NAN)), "{other:?}");
            }
            assert!(!same(&f(f64::INFINITY), &f(f64::NEG_INFINITY)));
        }
    }

    #[test]
    fn values_written_differently_by_mssql_are_equal() {
        let t = |s: &str| Some(Param::Text(s.into()));
        assert!(equivalent(&t("2026-12-01 10:00:00.0000000"), &t("2026-12-01 10:00:00")));
        assert!(equivalent(&t("2026-12-01T10:00:00.12"), &t("2026-12-01 10:00:00.120")));
        assert!(equivalent(&t("6F9619FF-8B86-D011-B42D-00C04FC964FF"), &t("6f9619ff-8b86-d011-b42d-00c04fc964ff")));
        assert!(equivalent(&Some(Param::Bool(true)), &Some(Param::Int(1))));
        assert!(!equivalent(&t("Open"), &t("open")));
        assert!(!equivalent(&t("10:00:00.1"), &t("10:00:01")));
    }
}
