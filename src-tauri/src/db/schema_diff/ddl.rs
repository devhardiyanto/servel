use crate::db::{schema, sql::Dialect, types::*};
use std::collections::{BTreeMap, BTreeSet};

/// Common portable types; an engine-only construct must be reviewed manually.
pub fn map_type(value: &str, from: Dialect, to: Dialect) -> DbResult<String> {
    if from == Dialect::Mssql && to == Dialect::Mssql {
        return Ok(value.into());
    }
    let canonical = schema::data_type(value)?;
    if from == to {
        return Ok(canonical);
    }
    let ty = canonical.trim_end_matches(" UNSIGNED");
    let prefix = ty.split(['(', ' ']).next().unwrap_or("");
    let unsigned = canonical.ends_with(" UNSIGNED");
    let mapped = match (to, prefix) {
        (
            Dialect::Sqlite,
            "TINYINT" | "SMALLINT" | "MEDIUMINT" | "INT" | "INTEGER" | "BIGINT" | "BOOL"
            | "BOOLEAN",
        ) => "INTEGER",
        (Dialect::Sqlite, "REAL" | "FLOAT" | "DOUBLE") => "REAL",
        (Dialect::Sqlite, "DECIMAL" | "NUMERIC") => ty,
        (
            Dialect::Sqlite,
            "BINARY" | "VARBINARY" | "BLOB" | "TINYBLOB" | "MEDIUMBLOB" | "LONGBLOB" | "BYTEA",
        ) => "BLOB",
        (Dialect::Sqlite, _) => "TEXT",
        (Dialect::Postgres, "TINYINT") if !unsigned => "SMALLINT",
        (Dialect::Postgres, "TINYINT" | "SMALLINT") if unsigned => "INTEGER",
        (Dialect::Postgres, "MEDIUMINT") => "INTEGER",
        (Dialect::Postgres, "INT" | "INTEGER") if unsigned => "BIGINT",
        (Dialect::Postgres, "BIGINT") if unsigned => "NUMERIC(20,0)",
        (Dialect::Postgres, "DOUBLE") => "DOUBLE PRECISION",
        (Dialect::Postgres, "DATETIME") => "TIMESTAMP",
        (
            Dialect::Postgres,
            "BINARY" | "VARBINARY" | "BLOB" | "TINYBLOB" | "MEDIUMBLOB" | "LONGBLOB",
        ) => "BYTEA",
        (Dialect::Postgres, "TINYTEXT" | "MEDIUMTEXT" | "LONGTEXT" | "ANY") => "TEXT",
        (Dialect::Mysql, "UUID") => "CHAR(36)",
        (Dialect::Mysql, "BYTEA") => "BLOB",
        (Dialect::Mysql, "JSONB") => "JSON",
        (Dialect::Mysql, "ANY") => "TEXT",
        (Dialect::Mysql, "TIMESTAMP" | "TIME") if ty.contains(" TIME ZONE") => {
            return Err(schema::unsupported(
                "Review the timezone semantics before mapping this column.",
            ))
        }
        _ => ty,
    };
    Ok(mapped.into())
}

fn to_column(column: &SchemaColumn, from: Dialect, to: Dialect) -> DbResult<SchemaColumn> {
    let mut column = column.clone();
    column.data_type = map_type(&column.data_type, from, to)?;
    if to == Dialect::Sqlite {
        if column.auto_increment && !(column.primary_key && column.data_type == "INTEGER") {
            return Err(schema::unsupported(
                "SQLite needs an INTEGER primary key for auto-increment.",
            ));
        }
        column.comment.clear();
    }
    if column.auto_increment
        && column
            .default
            .as_deref()
            .is_some_and(|v| v.starts_with("nextval("))
    {
        column.default = None;
    }
    Ok(column)
}

pub(super) fn columns(
    left: Option<&TableSchema>,
    right: Option<&TableSchema>,
    from: Dialect,
    to: Dialect,
) -> Vec<ColumnDifference> {
    let a: BTreeMap<_, _> = left
        .iter()
        .flat_map(|s| s.columns.iter())
        .map(|c| (c.name.as_str(), c))
        .collect();
    let b: BTreeMap<_, _> = right
        .iter()
        .flat_map(|s| s.columns.iter())
        .map(|c| (c.name.as_str(), c))
        .collect();
    a.keys()
        .chain(b.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|name| {
            let source = a.get(name).copied();
            let target = b.get(name).copied();
            let status = match (source, target) {
                (Some(s), Some(t)) if equal_column(s, t, from, to) => Difference::Same,
                (Some(_), Some(_)) => Difference::Changed,
                (Some(_), None) => Difference::Added,
                _ => Difference::Removed,
            };
            ColumnDifference {
                name: name.into(),
                source: source.cloned(),
                target: target.cloned(),
                mapped_type: source.and_then(|c| map_type(&c.data_type, from, to).ok()),
                status,
            }
        })
        .collect()
}

fn equal_column(a: &SchemaColumn, b: &SchemaColumn, from: Dialect, to: Dialect) -> bool {
    let mapped = map_type(&a.data_type, from, to).unwrap_or_else(|_| a.data_type.clone());
    let ty = |s: &str| {
        s.to_ascii_uppercase()
            .replace("INTEGER", "INT")
            .replace("CHARACTER VARYING", "VARCHAR")
    };
    ty(&mapped) == ty(&b.data_type)
        && a.nullable == b.nullable
        && a.default == b.default
        && a.auto_increment == b.auto_increment
        && a.primary_key == b.primary_key
        && a.comment == b.comment
}

pub(super) fn edits<T: Clone + PartialEq>(a: &[T], b: &[T], name: fn(&T) -> &str) -> Vec<SchemaEdit<T>> {
    let before: BTreeMap<_, _> = b.iter().map(|v| (name(v), v)).collect();
    let after: BTreeMap<_, _> = a.iter().map(|v| (name(v), v)).collect();
    before
        .keys()
        .chain(after.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|key| {
            let old = before.get(key).copied();
            let new = after.get(key).copied();
            (old != new).then(|| SchemaEdit {
                original: old.map(|_| key.into()),
                value: new.cloned(),
            })
        })
        .collect()
}

pub(super) fn adapt_keys(
    keys: &[SchemaForeignKey],
    from: Dialect,
    to: Dialect,
    table: &TableRef,
) -> Vec<SchemaForeignKey> {
    keys.iter()
        .cloned()
        .map(|mut key| {
            key.target_schema = match (from, to) {
                (Dialect::Postgres, Dialect::Postgres) | (Dialect::Mssql, Dialect::Mssql) => key.target_schema,
                (_, Dialect::Postgres) => Some("public".into()),
                (_, Dialect::Mysql) => Some(table.database.clone()),
                _ => None,
            };
            key
        })
        .collect()
}

pub(super) fn create(
    table: &TableRef,
    schema: &TableSchema,
    from: Dialect,
    to: Dialect,
) -> DbResult<(Vec<String>, Vec<String>)> {
    if schema.columns.iter().any(|c| !c.editable)
        || schema
            .foreign_keys
            .iter()
            .any(|f| !f.editable && from != Dialect::Sqlite)
    {
        return Err(schema::unsupported(
            "The source uses generated columns or constraints that need a manual migration.",
        ));
    }
    let name = to.table(table);
    let primary: Vec<_> = schema
        .columns
        .iter()
        .filter(|c| c.primary_key)
        .map(|c| c.name.clone())
        .collect();
    if primary.len() > 1 {
        return Err(schema::unsupported(
            "Review the composite primary key order in a manual migration.",
        ));
    }
    let mut definitions = Vec::new();
    let mut tail = Vec::new();
    for c in &schema.columns {
        let mut col = to_column(c, from, to)?;
        if to == Dialect::Sqlite {
            col.auto_increment = false;
        }
        definitions.push(schema::column_definition(to, &col)?);
        if to == Dialect::Postgres && !col.comment.is_empty() {
            // Reuse the single-column comment DDL renderer.
            let mut old = col.clone();
            old.comment.clear();
            let changed = SchemaChanges {
                columns: vec![SchemaEdit {
                    original: Some(col.name.clone()),
                    value: Some(col),
                }],
                ..Default::default()
            };
            tail.extend(schema::plan(
                to,
                table,
                &TableSchema {
                    columns: vec![old],
                    ..Default::default()
                },
                &changed,
            )?);
        }
    }
    if !primary.is_empty() {
        definitions.push(format!("PRIMARY KEY ({})", schema::names(to, &primary)?));
    }
    for key in adapt_keys(&schema.foreign_keys, from, to, table) {
        let ref_table = TableRef {
            name: key.target_table,
            database: key
                .target_schema
                .clone()
                .unwrap_or_else(|| table.database.clone()),
            schema: key.target_schema,
            kind: "table".into(),
        };
        let ddl = format!(
            "CONSTRAINT {} FOREIGN KEY ({}) REFERENCES {} ({}) ON UPDATE {} ON DELETE {}",
            to.quote(&key.name),
            schema::names(to, &key.columns)?,
            to.table(&ref_table),
            schema::names(to, &key.target_columns)?,
            schema::action(&key.on_update)?,
            schema::action(&key.on_delete)?
        );
        if to == Dialect::Sqlite {
            definitions.push(ddl);
        } else {
            tail.push(format!("ALTER TABLE {name} ADD {ddl}"));
        }
    }
    for idx in &schema.indexes {
        if idx.name == "PRIMARY" || (!idx.editable && idx.unique && idx.columns == primary) {
            continue;
        }
        if !idx.editable {
            return Err(schema::unsupported(
                "The source has an index or constraint that needs a manual migration.",
            ));
        }
        let unique = if idx.unique { "UNIQUE " } else { "" };
        tail.push(format!(
            "CREATE {unique}INDEX {} ON {name} ({})",
            to.quote(&idx.name),
            schema::names(to, &idx.columns)?
        ));
    }
    Ok((
        vec![format!(
            "CREATE TABLE {name} (\n  {}\n)",
            definitions.join(",\n  ")
        )],
        tail,
    ))
}

pub(super) fn change(
    source: &TableSchema,
    target: &TableSchema,
    t: &TableRef,
    from: Dialect,
    to: Dialect,
) -> DbResult<Vec<String>> {
    schema::plan(to, t, target, &edits_between(source, target, from, to, t)?)
}

pub(super) fn edits_between(
    source: &TableSchema,
    target: &TableSchema,
    from: Dialect,
    to: Dialect,
    t: &TableRef,
) -> DbResult<SchemaChanges> {
    let mut column_edits = Vec::new();
    for c in columns(Some(source), Some(target), from, to)
        .into_iter()
        .filter(|c| c.status != Difference::Same)
    {
        let value = c
            .source
            .as_ref()
            .map(|c| to_column(c, from, to))
            .transpose()?;
        column_edits.push(SchemaEdit {
            original: c.target.map(|c| c.name),
            value,
        });
    }
    Ok(SchemaChanges {
        columns: column_edits,
        indexes: edits(&source.indexes, &target.indexes, |i| &i.name),
        foreign_keys: edits(
            &adapt_keys(&source.foreign_keys, from, to, t),
            &target.foreign_keys,
            |f| &f.name,
        ),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_types_preserve_width_and_reject_timezone_loss() {
        assert_eq!(
            map_type("BIGINT UNSIGNED", Dialect::Mysql, Dialect::Postgres).unwrap(),
            "NUMERIC(20,0)"
        );
        assert_eq!(
            map_type("bytea", Dialect::Postgres, Dialect::Sqlite).unwrap(),
            "BLOB"
        );
        assert_eq!(
            map_type("varchar(60)", Dialect::Mysql, Dialect::Postgres).unwrap(),
            "VARCHAR(60)"
        );
        assert!(map_type(
            "timestamp with time zone",
            Dialect::Postgres,
            Dialect::Mysql
        )
        .is_err());
    }
}
