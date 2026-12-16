use super::{current_db, stmt, t, txt, Dialect, Session, MYSQL_SYSTEM};
use crate::db::types::{DbResult, NodeKind, ObjectHit, TableRef};

pub const SEARCH_CAP: usize = 200;

/// Cari tabel/view/kolom yang namanya mengandung `query`.
pub async fn search(s: &Session, query: &str) -> DbResult<Vec<ObjectHit>> {
    let d = s.dialect()?;
    let pat = format!("%{}%", crate::db::sql::like_escape(query.trim()));
    let cur = current_db(s).await?;
    let (objs, cols) = match d {
        Dialect::Mysql => {
            let scope = if s.conn.database.trim().is_empty() { format!("TABLE_SCHEMA NOT IN ({})", MYSQL_SYSTEM) } else { "TABLE_SCHEMA = ?".into() };
            let mut p1 = vec![t(&pat)];
            let mut p2 = vec![t(&pat)];
            if !s.conn.database.trim().is_empty() {
                p1.push(t(&s.conn.database));
                p2.push(t(&s.conn.database));
            }
            (
                stmt(d, &format!("SELECT TABLE_SCHEMA, '', TABLE_NAME, CASE WHEN TABLE_TYPE = 'BASE TABLE' THEN 'table' ELSE 'view' END, '' FROM information_schema.TABLES WHERE TABLE_NAME LIKE ? AND {} ORDER BY TABLE_NAME LIMIT 200", scope), p1),
                stmt(
                    d,
                    &format!(
                        "SELECT c.TABLE_SCHEMA, '', c.TABLE_NAME, CASE WHEN t.TABLE_TYPE = 'BASE TABLE' THEN 'table' ELSE 'view' END, c.COLUMN_NAME FROM information_schema.COLUMNS c \
                         JOIN information_schema.TABLES t ON t.TABLE_SCHEMA = c.TABLE_SCHEMA AND t.TABLE_NAME = c.TABLE_NAME WHERE c.COLUMN_NAME LIKE ? AND c.{} ORDER BY c.COLUMN_NAME LIMIT 200",
                        scope
                    ),
                    p2,
                ),
            )
        }
        Dialect::Postgres => (
            stmt(
                d,
                "SELECT CAST(current_database() AS text), CAST(n.nspname AS text), CAST(c.relname AS text), CASE WHEN c.relkind IN ('v','m') THEN 'view' ELSE 'table' END, '' \
                 FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE c.relkind IN ('r','p','v','m') AND c.relname ILIKE ? ESCAPE '\\' \
                 AND n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg_toast%' ORDER BY 3 LIMIT 200",
                vec![t(&pat)],
            ),
            stmt(
                d,
                "SELECT CAST(current_database() AS text), CAST(n.nspname AS text), CAST(c.relname AS text), CASE WHEN c.relkind IN ('v','m') THEN 'view' ELSE 'table' END, CAST(a.attname AS text) \
                 FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid JOIN pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.relkind IN ('r','p','v','m') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname ILIKE ? ESCAPE '\\' \
                 AND n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg_toast%' ORDER BY 5 LIMIT 200",
                vec![t(&pat)],
            ),
        ),
        Dialect::Mssql => (
            stmt(
                d,
                "SELECT TOP 200 DB_NAME(), s.name, o.name, CASE WHEN o.type = 'V' THEN 'view' ELSE 'table' END, '' FROM sys.objects o \
                 JOIN sys.schemas s ON s.schema_id = o.schema_id WHERE o.type IN ('U','V') AND o.is_ms_shipped = 0 AND o.name LIKE ? ESCAPE '\\' ORDER BY o.name",
                vec![t(&pat)],
            ),
            stmt(
                d,
                "SELECT TOP 200 DB_NAME(), s.name, o.name, CASE WHEN o.type = 'V' THEN 'view' ELSE 'table' END, c.name FROM sys.columns c \
                 JOIN sys.objects o ON o.object_id = c.object_id JOIN sys.schemas s ON s.schema_id = o.schema_id \
                 WHERE o.type IN ('U','V') AND o.is_ms_shipped = 0 AND c.name LIKE ? ESCAPE '\\' ORDER BY c.name",
                vec![t(&pat)],
            ),
        ),
        Dialect::Sqlite => (
            stmt(d, "SELECT 'main', '', name, type, '' FROM sqlite_master WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' AND name LIKE ? ESCAPE '\\' ORDER BY name LIMIT 200", vec![t(&pat)]),
            stmt(
                d,
                "SELECT 'main', '', m.name, m.type, p.name FROM sqlite_master m JOIN pragma_table_info(m.name) p \
                 WHERE m.type IN ('table','view') AND m.name NOT LIKE 'sqlite_%' AND p.name LIKE ? ESCAPE '\\' ORDER BY p.name LIMIT 200",
                vec![t(&pat)],
            ),
        ),
    };
    let mut hits = Vec::new();
    for (q, is_col) in [(objs, false), (cols, true)] {
        for r in s.query_text(&q).await? {
            let db = txt(&r[0]);
            let schema = txt(&r[1]);
            let name = txt(&r[2]);
            let kind = txt(&r[3]);
            let col = txt(&r[4]);
            let group = if kind == "view" { "views" } else { "tables" };
            let mut path = match d {
                Dialect::Postgres | Dialect::Mssql => vec![db.clone(), schema.clone(), group.into(), name.clone()],
                _ => vec![db.clone(), group.into(), name.clone()],
            };
            if is_col {
                path.push(col.clone());
            }
            let _ = &cur;
            hits.push(ObjectHit {
                table: TableRef { database: db, schema: if matches!(d, Dialect::Postgres | Dialect::Mssql) { Some(schema) } else { None }, name: name.clone(), kind: kind.clone() },
                path,
                kind: if is_col { NodeKind::Column } else if kind == "view" { NodeKind::View } else { NodeKind::Table },
                r#match: if is_col { col } else { name },
            });
            if hits.len() >= SEARCH_CAP {
                return Ok(hits);
            }
        }
    }
    Ok(hits)
}
