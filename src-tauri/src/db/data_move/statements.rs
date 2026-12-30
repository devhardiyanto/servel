//! INSERT, UPDATE, dan DELETE berparameter untuk sinkronisasi dan transfer.
use crate::db::{
    schema,
    sql::{self, ColumnMeta, Dialect, Param, SqlBuf, Stmt},
    types::*,
};

fn append_value(buf: &mut SqlBuf, d: Dialect, column: &ColumnMeta, value: &Option<Param>) -> DbResult<()> {
    if let Some(value) = value {
        sql::value_param(buf, d, column, value.clone())?;
    } else {
        buf.raw("NULL");
    }
    Ok(())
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
    // SQL Server menolak nilai IDENTITY tanpa ini. Satu batch dengan INSERT-nya:
    // pengaturannya kembali sendiri begitu sp_executesql selesai.
    let identity = d == Dialect::Mssql && values.iter().any(|(c, _)| c.auto_increment);
    if identity { b.raw(&format!("SET IDENTITY_INSERT {table} ON; ")); }
    if d == Dialect::Mssql && mode == TransferMode::UpdateByKey { mssql_update(&mut b, &table, values, keys)?; }
    let guarded = d == Dialect::Mysql && mode == TransferMode::SkipExisting
        || d == Dialect::Mssql && matches!(mode, TransferMode::SkipExisting | TransferMode::UpdateByKey);
    let prefix = if guarded { "SELECT " } else { "VALUES (" };
    b.raw(&format!("INSERT INTO {table} ({names}) {prefix}"));
    for (i, (column, value)) in values.iter().enumerate() {
        if i > 0 {
            b.raw(", ");
        }
        append_value(&mut b, d, column, value)?;
    }
    if guarded {
        if keys.is_empty() {
            return Err(schema::unsupported(
                "Map every destination primary key column for this transfer mode.",
            ));
        }
        b.raw(&format!(" WHERE NOT EXISTS (SELECT 1 FROM {table}{} WHERE ", if d == Dialect::Mssql { " WITH (UPDLOCK, HOLDLOCK)" } else { "" }));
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
            append_value(&mut b, d, key, value)?;
        }
        b.raw(")");
        if identity { b.raw(&format!("; SET IDENTITY_INSERT {table} OFF")); }
        return Ok(b.finish());
    }
    b.raw(")");
    if identity { b.raw(&format!("; SET IDENTITY_INSERT {table} OFF")); }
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

/// UPDATE menurut kunci; INSERT sesudahnya hanya berjalan bila barisnya belum ada.
fn mssql_update(b: &mut SqlBuf, table: &str, values: &[(&ColumnMeta, &Option<Param>)], keys: &[&ColumnMeta]) -> DbResult<()> {
    let d = Dialect::Mssql;
    // IDENTITY tidak bisa di-UPDATE; nilainya hanya dipakai untuk baris baru.
    let fields: Vec<_> = values.iter().filter(|(c, _)| !c.auto_increment && !keys.iter().any(|k| k.name == c.name)).collect();
    if fields.is_empty() || keys.is_empty() { return Ok(()); }
    b.raw(&format!("UPDATE {table} WITH (UPDLOCK, HOLDLOCK) SET "));
    for (i, (column, value)) in fields.iter().enumerate() {
        if i > 0 { b.raw(", "); }
        b.raw(&format!("{} = ", d.quote(&column.name)));
        append_value(b, d, column, value)?;
    }
    b.raw(" WHERE ");
    for (i, key) in keys.iter().enumerate() {
        if i > 0 { b.raw(" AND "); }
        let value = values.iter().find(|(c, _)| c.name == key.name).map(|(_, v)| *v).unwrap_or(&None);
        b.raw(&format!("{} = ", d.quote(&key.name)));
        append_value(b, d, key, value)?;
    }
    b.raw("; ");
    Ok(())
}

fn key_clause(b: &mut SqlBuf, d: Dialect, key: &ColumnMeta, value: &Option<Param>) -> DbResult<()> {
    b.raw(&format!(" WHERE {} = ", d.quote(&key.name)));
    append_value(b, d, key, value)
}

pub(super) fn sync_stmt(
    d: Dialect,
    t: &TableRef,
    key: (&ColumnMeta, &Option<Param>),
    values: &[(&ColumnMeta, &Option<Param>)],
) -> DbResult<Stmt> {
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
            append_value(&mut b, d, column, value)?;
        }
    }
    key_clause(&mut b, d, key.0, key.1)?;
    Ok(b.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::sql::ValueClass;

    fn col(name: &str, auto_increment: bool) -> ColumnMeta {
        ColumnMeta { name: name.into(), full_type: "int".into(), base: "int".into(), nullable: false, primary_key: auto_increment, auto_increment, default: None, class: ValueClass::Int }
    }

    #[test]
    fn mssql_modes_keep_identity_values() {
        let (id, qty) = (col("id", true), col("qty", false));
        let (a, b) = (Some(Param::Int(7)), Some(Param::Int(2)));
        let t = TableRef { database: "acme".into(), schema: Some("dbo".into()), name: "items".into(), kind: "table".into() };
        let sql = |mode| insert(Dialect::Mssql, &t, &[(&id, &a), (&qty, &b)], mode, &[&id]).unwrap();
        assert_eq!(sql(TransferMode::Append).sql, "SET IDENTITY_INSERT [acme].[dbo].[items] ON; INSERT INTO [acme].[dbo].[items] ([id], [qty]) VALUES (@P1, @P2); SET IDENTITY_INSERT [acme].[dbo].[items] OFF");
        assert!(sql(TransferMode::SkipExisting).display.contains("SELECT 7, 2 WHERE NOT EXISTS (SELECT 1 FROM [acme].[dbo].[items] WITH (UPDLOCK, HOLDLOCK) WHERE [id] = 7)"));
        let update = sql(TransferMode::UpdateByKey);
        assert!(update.display.contains("UPDATE [acme].[dbo].[items] WITH (UPDLOCK, HOLDLOCK) SET [qty] = 2 WHERE [id] = 7; INSERT INTO"));
        assert_eq!(update.params.len(), 5);
    }
}
