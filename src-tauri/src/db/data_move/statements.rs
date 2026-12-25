//! INSERT, UPDATE, dan DELETE berparameter untuk sinkronisasi dan transfer.
use crate::db::{
    schema,
    sql::{self, ColumnMeta, Dialect, Param, SqlBuf, Stmt},
    types::*,
};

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

pub(super) fn sync_stmt(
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
