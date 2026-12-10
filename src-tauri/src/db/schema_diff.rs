//! Diff snapshots and target-dialect DDL. Readers only query selected catalogs.
use super::{
    catalog, query_script, schema, schema_catalog,
    session::Session,
    sql::{Dialect, Param, Stmt},
    types::*,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
pub struct Object {
    pub table: TableRef,
    pub schema: Option<TableSchema>,
    pub definition: String,
}

pub async fn objects(s: &Session, database: &str, groups: &[&str]) -> DbResult<Vec<TableRef>> {
    let d = s.dialect()?;
    let schemas = if d == Dialect::Postgres {
        catalog::tree(s, &[database.to_owned()])
            .await?
            .into_iter()
            .map(|n| Some(n.name))
            .collect()
    } else {
        vec![None]
    };
    let mut result = Vec::new();
    let mut routines = BTreeSet::new();
    for schema in schemas {
        for group in groups {
            let mut path = vec![database.to_owned()];
            path.extend(schema.clone());
            path.push((*group).into());
            for node in catalog::tree(s, &path).await? {
                let kind = match node.kind {
                    NodeKind::Table => "table",
                    NodeKind::View => "view",
                    NodeKind::Routine => "routine",
                    _ => continue,
                };
                if kind == "routine" && !routines.insert((schema.clone(), node.name.clone())) {
                    continue;
                }
                result.push(TableRef {
                    database: database.into(),
                    schema: schema.clone(),
                    name: node.name,
                    kind: kind.into(),
                });
            }
        }
    }
    Ok(result)
}

async fn routine_definition(s: &Session, t: &TableRef) -> DbResult<String> {
    let d = s.dialect()?;
    let name = Param::Text(t.name.clone());
    let q=match d {
        Dialect::Mysql => catalog::stmt(d,
            "SELECT ROUTINE_TYPE, DTD_IDENTIFIER, SQL_DATA_ACCESS, SECURITY_TYPE, ROUTINE_DEFINITION
             FROM information_schema.ROUTINES WHERE ROUTINE_SCHEMA = ? AND ROUTINE_NAME = ? ORDER BY ROUTINE_TYPE",
            vec![Param::Text(t.database.clone()),name]),
        Dialect::Postgres => catalog::stmt(d,
            "SELECT pg_get_function_identity_arguments(p.oid), CASE WHEN p.prokind = 'a' THEN NULL ELSE pg_get_functiondef(p.oid) END
             FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace WHERE n.nspname = ? AND p.proname = ? ORDER BY 1",
            vec![Param::Text(t.schema.clone().unwrap_or_else(|| "public".into())),name]),
        Dialect::Sqlite => return Ok(String::new()),
    };
    let rows = s.query_text(&q).await?;
    if rows.is_empty()
        || rows
            .iter()
            .any(|row| row.last().is_none_or(Option::is_none))
    {
        return Ok(String::new());
    }
    serde_json::to_string(&rows).map_err(super::query::io)
}

async fn snapshot(s: &Session, database: &str) -> DbResult<Vec<Object>> {
    let mut result = Vec::new();
    for table in objects(s, database, &["tables", "views", "routines"]).await? {
        let (schema, definition) = match table.kind.as_str() {
            "table" => (
                Some(schema_catalog::structure(s, &table).await?),
                catalog::ddl(s, &table).await?,
            ),
            "view" => (None, catalog::ddl(s, &table).await?),
            _ => (None, routine_definition(s, &table).await?),
        };
        result.push(Object {
            table,
            schema,
            definition,
        });
    }
    Ok(result)
}

fn mapped_schema(source: &TableRef, target: Dialect) -> Option<String> {
    (target == Dialect::Postgres).then(|| source.schema.clone().unwrap_or_else(|| "public".into()))
}

fn object_id(t: &TableRef, dialect: Dialect) -> String {
    serde_json::to_string(&(&t.kind, mapped_schema(t, dialect), &t.name)).unwrap_or_default()
}

/// Common portable types; an engine-only construct must be reviewed manually.
pub fn map_type(value: &str, from: Dialect, to: Dialect) -> DbResult<String> {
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

fn columns(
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

fn edits<T: Clone + PartialEq>(a: &[T], b: &[T], name: fn(&T) -> &str) -> Vec<SchemaEdit<T>> {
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

fn adapt_keys(
    keys: &[SchemaForeignKey],
    from: Dialect,
    to: Dialect,
    table: &TableRef,
) -> Vec<SchemaForeignKey> {
    keys.iter()
        .cloned()
        .map(|mut key| {
            key.target_schema = match (from, to) {
                (Dialect::Postgres, Dialect::Postgres) => key.target_schema,
                (_, Dialect::Postgres) => Some("public".into()),
                (_, Dialect::Mysql) => Some(table.database.clone()),
                _ => None,
            };
            key
        })
        .collect()
}

fn create(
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

fn change(
    source: &TableSchema,
    target: &TableSchema,
    t: &TableRef,
    from: Dialect,
    to: Dialect,
) -> DbResult<Vec<String>> {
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
    let input = SchemaChanges {
        columns: column_edits,
        indexes: edits(&source.indexes, &target.indexes, |i| &i.name),
        foreign_keys: edits(
            &adapt_keys(&source.foreign_keys, from, to, t),
            &target.foreign_keys,
            |f| &f.name,
        ),
    };
    schema::plan(to, t, target, &input)
}

struct Entry {
    diff: SchemaDifference,
    creates: Vec<String>,
    changes: Vec<String>,
    drops: Vec<String>,
}

fn view_sql(obj: &Object, t: &TableRef, from: Dialect, to: Dialect) -> DbResult<String> {
    if from != to {
        return Err(schema::unsupported(
            "Cross-dialect view definitions need manual review.",
        ));
    }
    use sqlparser::ast::Statement;
    let mut statements = sqlparser::parser::Parser::parse_sql(
        super::query_preview::parser_dialect(from),
        &obj.definition,
    )
    .map_err(|_| schema::unsupported("This view definition needs manual review."))?;
    if statements.len() != 1 {
        return Err(schema::unsupported(
            "This view definition needs manual review.",
        ));
    }
    let Some(Statement::CreateView(view)) = statements.pop() else {
        return Err(schema::unsupported(
            "This view definition needs manual review.",
        ));
    };
    let aliases = if view.columns.is_empty() {
        String::new()
    } else {
        format!(
            " ({})",
            view.columns
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    Ok(format!(
        "CREATE VIEW {}{aliases} AS {}",
        to.table(t),
        view.query
    ))
}

fn entry(
    id: String,
    a: Option<&Object>,
    b: Option<&Object>,
    from: Dialect,
    to: Dialect,
    db: &str,
) -> Entry {
    let sample = a.or(b).expect("one snapshot contains the object");
    let object = TableRef {
        database: db.into(),
        schema: mapped_schema(&sample.table, to),
        ..sample.table.clone()
    };
    let fields = columns(
        a.and_then(|v| v.schema.as_ref()),
        b.and_then(|v| v.schema.as_ref()),
        from,
        to,
    );
    let detail = |status, name: &str, kind| {
        format!(
            "{kind} {name}: {}",
            match status {
                Difference::Added => "add",
                Difference::Removed => "drop",
                Difference::Changed => "change",
                Difference::Same => "same",
            }
        )
    };
    let mut details = Vec::new();
    let mut creates = Vec::new();
    let mut changes = Vec::new();
    let mut drops = Vec::new();
    let (status, result) = match (a, b) {
        (Some(src), None) => (
            Difference::Added,
            match src.schema.as_ref() {
                Some(schema) if to == Dialect::Sqlite && from == to => {
                    query_script::split(&src.definition, to).map(|s| {
                        creates.extend(s.into_iter().map(|q| q.sql));
                        let _ = schema;
                    })
                }
                Some(schema) => create(&object, schema, from, to).map(|(start, end)| {
                    creates = start;
                    changes = end;
                }),
                None if object.kind == "view" => {
                    view_sql(src, &object, from, to).map(|sql| changes.push(sql))
                }
                _ => Err(schema::unsupported(
                    "Routine synchronization needs manual review.",
                )),
            },
        ),
        (None, Some(_)) => {
            let result = match object.kind.as_str() {
                "table" | "view" => {
                    drops.push(format!(
                        "DROP {} {}",
                        object.kind.to_ascii_uppercase(),
                        to.table(&object)
                    ));
                    Ok(())
                }
                _ => Err(schema::unsupported("Routine removal needs manual review.")),
            };
            (Difference::Removed, result)
        }
        (Some(src), Some(dst)) => match (&src.schema, &dst.schema) {
            (Some(a), Some(b)) => {
                for edit in edits(&a.indexes, &b.indexes, |i| &i.name) {
                    let name = edit
                        .original
                        .as_deref()
                        .or_else(|| edit.value.as_ref().map(|i| i.name.as_str()))
                        .unwrap_or("");
                    let status = if edit.original.is_none() {
                        Difference::Added
                    } else if edit.value.is_none() {
                        Difference::Removed
                    } else {
                        Difference::Changed
                    };
                    details.push(detail(status, name, "Index"));
                }
                for edit in edits(
                    &adapt_keys(&a.foreign_keys, from, to, &object),
                    &b.foreign_keys,
                    |f| &f.name,
                ) {
                    let name = edit
                        .original
                        .as_deref()
                        .or_else(|| edit.value.as_ref().map(|f| f.name.as_str()))
                        .unwrap_or("");
                    let status = if edit.original.is_none() {
                        Difference::Added
                    } else if edit.value.is_none() {
                        Difference::Removed
                    } else {
                        Difference::Changed
                    };
                    details.push(detail(status, name, "Foreign key"));
                }
                if fields.iter().all(|c| c.status == Difference::Same) && details.is_empty() {
                    (Difference::Same, Ok(()))
                } else {
                    (
                        Difference::Changed,
                        change(a, b, &object, from, to).map(|sql| changes = sql),
                    )
                }
            }
            _ if object.kind == "routine" => {
                let available =
                    from == to && !src.definition.is_empty() && !dst.definition.is_empty();
                let same = available && src.definition == dst.definition;
                if !same {
                    details.push(
                        if available {
                            "Routine definition changed."
                        } else {
                            "Routine definitions need manual comparison."
                        }
                        .into(),
                    );
                }
                (
                    if same {
                        Difference::Same
                    } else {
                        Difference::Changed
                    },
                    Err(schema::unsupported(
                        "Routine synchronization needs manual review.",
                    )),
                )
            }
            _ if src.definition == dst.definition => (Difference::Same, Ok(())),
            _ => {
                details.push("View definition changed.".into());
                (
                    Difference::Changed,
                    view_sql(src, &object, from, to).map(|sql| {
                        changes.push(format!("DROP VIEW {}", to.table(&object)));
                        changes.push(sql);
                    }),
                )
            }
        },
        _ => unreachable!(),
    };
    Entry {
        diff: SchemaDifference {
            id,
            object,
            status,
            columns: fields,
            details,
            blocked: result.err().map(|e| e.message),
        },
        creates,
        changes,
        drops,
    }
}

async fn entries(source: &Session, target: &Session, pair: &DatabasePair) -> DbResult<Vec<Entry>> {
    let from = source.dialect()?;
    let to = target.dialect()?;
    let (a, b) = tokio::try_join!(
        snapshot(source, &pair.source.database),
        snapshot(target, &pair.target.database)
    )?;
    let mut left = BTreeMap::new();
    let mut right = BTreeMap::new();
    for object in a {
        if left.insert(object_id(&object.table, to), object).is_some() {
            return Err(schema::unsupported("Two source objects map to the same target name. Compare them in separate databases."));
        }
    }
    for object in b {
        right.insert(object_id(&object.table, to), object);
    }
    Ok(left
        .keys()
        .chain(right.keys())
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|id| {
            entry(
                id.clone(),
                left.get(&id),
                right.get(&id),
                from,
                to,
                &pair.target.database,
            )
        })
        .collect())
}

pub async fn compare(
    source: &Session,
    target: &Session,
    pair: &DatabasePair,
) -> DbResult<Vec<SchemaDifference>> {
    Ok(entries(source, target, pair)
        .await?
        .into_iter()
        .map(|entry| entry.diff)
        .collect())
}

pub fn review(statements: Vec<String>) -> SqlReview {
    let mut sum = Sha256::new();
    for statement in &statements {
        sum.update(statement.len().to_le_bytes());
        sum.update(statement);
    }
    SqlReview {
        fingerprint: hex::encode(sum.finalize()),
        statements,
    }
}

pub async fn plan(
    source: &Session,
    target: &Session,
    pair: &DatabasePair,
    selected: &[String],
) -> DbResult<SqlReview> {
    let mut creates = Vec::new();
    let mut changes = Vec::new();
    let mut drops = Vec::new();
    let mut selected: BTreeSet<_> = selected.iter().map(String::as_str).collect();
    for entry in entries(source, target, pair).await? {
        if !selected.remove(entry.diff.id.as_str()) {
            continue;
        }
        if let Some(reason) = entry.diff.blocked {
            return Err(schema::unsupported(reason));
        }
        creates.extend(entry.creates);
        changes.extend(entry.changes);
        drops.extend(
            entry
                .drops
                .into_iter()
                .map(|sql| (entry.diff.object.kind == "table", sql)),
        );
    }
    if !selected.is_empty() {
        return Err(schema::unsupported(
            "The schema changed. Compare again before continuing.",
        ));
    }
    drops.sort_by_key(|(table, _)| *table);
    creates.extend(changes);
    creates.extend(drops.into_iter().map(|(_, sql)| sql));
    Ok(review(creates))
}

pub async fn apply(target: &Session, plan: SqlReview) -> DbResult<u64> {
    let count = plan.statements.len() as u64;
    if target.dialect()? == Dialect::Mysql {
        for (i, sql) in plan.statements.iter().enumerate() {
            target.execute_raw(sql).await.map_err(|e| {
                DbError::new(
                    e.kind,
                    format!(
                        "Statement {} failed. Earlier DDL may already be committed.",
                        i + 1
                    ),
                )
                .with_detail(e.detail.unwrap_or(e.message))
            })?;
        }
    } else {
        let statements = plan
            .statements
            .into_iter()
            .map(|sql| {
                (
                    Stmt {
                        display: sql.clone(),
                        sql,
                        params: vec![],
                    },
                    false,
                )
            })
            .collect::<Vec<_>>();
        target.transaction(&statements).await?;
    }
    Ok(count)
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
