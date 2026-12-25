use crate::db::{catalog, mssql::{modules, script::{self, TableScript}}, schema::mssql::Defaults, schema_catalog, session::Session, sql::{Dialect, Param}, types::*};
use std::collections::BTreeSet;

#[derive(Clone)]
pub struct Object {
    pub table: TableRef,
    pub schema: Option<TableSchema>,
    pub definition: String,
    /// SQL Server saja: definisi lengkap dan constraint default asli.
    pub script: Option<TableScript>,
    pub defaults: Defaults,
}

pub async fn objects(s: &Session, database: &str, groups: &[&str]) -> DbResult<Vec<TableRef>> {
    let d = s.dialect()?;
    let schemas = if matches!(d, Dialect::Postgres | Dialect::Mssql) {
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
        // Dibaca bersama view lewat `mssql::modules`.
        Dialect::Mssql => return Ok(String::new()),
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

/// `into`: database tempat DDL SQL Server akan dijalankan.
pub(super) async fn snapshot(s: &Session, database: &str, into: &str) -> DbResult<Vec<Object>> {
    let mut result = Vec::new();
    if s.dialect()? == Dialect::Mssql {
        for table in objects(s, database, &["tables"]).await? {
            result.push(Object {
                schema: Some(schema_catalog::structure(s, &table).await?),
                script: Some(script::table(s, &table, into).await?),
                defaults: schema_catalog::mssql::defaults(s, &table).await?,
                definition: String::new(),
                table,
            });
        }
        result.extend(modules::list(s, database).await?.into_iter().filter(|m| m.object.kind != "trigger").map(|m| Object {
            table: m.object, schema: None, definition: m.definition.unwrap_or_default(), script: None, defaults: Defaults::default(),
        }));
        return Ok(result);
    }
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
            script: None,
            defaults: Defaults::default(),
        });
    }
    Ok(result)
}
