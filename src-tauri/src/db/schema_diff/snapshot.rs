use crate::db::{catalog, schema_catalog, session::Session, sql::{Dialect, Param}, types::*};
use std::collections::BTreeSet;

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
        Dialect::Mssql => return Err(DbError::new(DbErrorKind::Unsupported, "Schema tools are not available for SQL Server yet.")),
    };
    let rows = s.query_text(&q).await?;
    if rows.is_empty()
        || rows
            .iter()
            .any(|row| row.last().is_none_or(Option::is_none))
    {
        return Ok(String::new());
    }
    serde_json::to_string(&rows).map_err(crate::db::query::io)
}

pub(super) async fn snapshot(s: &Session, database: &str) -> DbResult<Vec<Object>> {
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
