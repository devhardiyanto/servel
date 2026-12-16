use super::{current_db, stmt, t, txt, Dialect, Session};
use crate::db::types::{Column, CompletionTable, DbResult, TableRef};

pub async fn completion(s: &Session, database: &str) -> DbResult<Vec<CompletionTable>> {
    let d = s.dialect()?;
    let db = if database.is_empty() { current_db(s).await? } else { database.to_owned() };
    let rows = match d {
        Dialect::Mysql => s.query_text(&stmt(d,
            "SELECT TABLE_NAME, COLUMN_NAME, COLUMN_TYPE, '' FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = ? ORDER BY TABLE_NAME, ORDINAL_POSITION",
            vec![t(&db)])).await?,
        Dialect::Postgres => s.query_text(&stmt(d,
            "SELECT c.relname::text, a.attname::text, format_type(a.atttypid,a.atttypmod), n.nspname::text
             FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid JOIN pg_namespace n ON n.oid=c.relnamespace
             WHERE a.attnum > 0 AND NOT a.attisdropped AND c.relkind IN ('r','p','v','m','f')
             AND n.nspname NOT IN ('pg_catalog','information_schema') AND has_schema_privilege(n.oid,'USAGE')
             AND has_column_privilege(c.oid,a.attnum,'SELECT') ORDER BY n.nspname,c.relname,a.attnum", vec![])).await?,
        Dialect::Mssql => {
            let q = d.quote(&db);
            s.query_text(&stmt(d, &format!(
                "SELECT o.name, c.name, ty.name, s.name FROM {q}.sys.columns c JOIN {q}.sys.objects o ON o.object_id = c.object_id AND o.type IN ('U','V') \
                 JOIN {q}.sys.schemas s ON s.schema_id = o.schema_id JOIN {q}.sys.types ty ON ty.user_type_id = c.user_type_id \
                 WHERE o.is_ms_shipped = 0 ORDER BY s.name, o.name, c.column_id"), vec![])).await?
        }
        Dialect::Sqlite => s.query_text(&stmt(d,
            "SELECT m.name, p.name, p.type, '' FROM sqlite_schema m JOIN pragma_table_xinfo(m.name) p
             WHERE m.type IN ('table','view') AND m.name NOT GLOB 'sqlite_*' ORDER BY m.name,p.cid", vec![])).await?,
    };
    let mut tables: Vec<CompletionTable> = Vec::new();
    for r in rows {
        let name = txt(&r[0]);
        let schema = r[3].clone().filter(|s| !s.is_empty());
        if tables.last().is_none_or(|entry| entry.table.name != name || entry.table.schema != schema) {
            tables.push(CompletionTable { table: TableRef { database: db.clone(), schema, name, kind: "table".into() }, columns: vec![] });
        }
        if let Some(entry) = tables.last_mut() {
            entry.columns.push(Column { name: txt(&r[1]), r#type: txt(&r[2]), nullable: true,
                primary_key: false, auto_increment: false, default: None, editable: false });
        }
    }
    Ok(tables)
}
