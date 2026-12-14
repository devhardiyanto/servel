//! Diff snapshots and target-dialect DDL. Readers only query selected catalogs.
use super::{
    query_script, schema,
    session::Session,
    sql::{Dialect, Stmt},
    types::*,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

mod snapshot;
pub use snapshot::{objects, Object};
use snapshot::snapshot;

fn mapped_schema(source: &TableRef, target: Dialect) -> Option<String> {
    (target == Dialect::Postgres).then(|| source.schema.clone().unwrap_or_else(|| "public".into()))
}

fn object_id(t: &TableRef, dialect: Dialect) -> String {
    serde_json::to_string(&(&t.kind, mapped_schema(t, dialect), &t.name)).unwrap_or_default()
}

mod ddl;
use ddl::{adapt_keys, change, columns, create, edits};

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
