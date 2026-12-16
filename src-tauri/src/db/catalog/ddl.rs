use super::{columns, stmt, t, txt, Dialect, Session};
use crate::db::types::{DbResult, TableRef};

/// DDL tabel/view.
pub async fn ddl(s: &Session, table: &TableRef) -> DbResult<String> {
    let d = s.dialect()?;
    match d {
        Dialect::Mysql => {
            let kw = if table.kind == "view" { "VIEW" } else { "TABLE" };
            let r = s.query_text(&stmt(d, &format!("SHOW CREATE {} {}", kw, d.table(table)), vec![])).await?;
            Ok(r.first().and_then(|row| row.get(1).cloned().flatten()).unwrap_or_default() + ";")
        }
        Dialect::Mssql => {
            if table.kind == "view" {
                let r = s.query_text(&stmt(d, "SELECT OBJECT_DEFINITION(OBJECT_ID(?))", vec![t(&d.table(table))])).await?;
                return Ok(r.first().and_then(|row| row[0].clone()).unwrap_or_default().trim_end().to_string());
            }
            let cols = columns(s, table).await?;
            let mut lines: Vec<String> = cols
                .iter()
                .map(|c| {
                    let mut l = format!("  {} {}", d.quote(&c.name), c.full_type);
                    if c.auto_increment { l.push_str(" IDENTITY(1,1)"); }
                    l.push_str(if c.nullable { " NULL" } else { " NOT NULL" });
                    if let Some(df) = &c.default { l.push_str(&format!(" DEFAULT {}", df)); }
                    l
                })
                .collect();
            let pk: Vec<String> = cols.iter().filter(|c| c.primary_key).map(|c| d.quote(&c.name)).collect();
            if !pk.is_empty() { lines.push(format!("  PRIMARY KEY ({})", pk.join(", "))); }
            Ok(format!("CREATE TABLE {} (\n{}\n);", d.table(table), lines.join(",\n")))
        }
        Dialect::Sqlite => {
            let r = s
                .query_text(&stmt(d, "SELECT sql FROM sqlite_master WHERE (name = ? OR tbl_name = ?) AND sql IS NOT NULL ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'view' THEN 0 WHEN 'index' THEN 1 ELSE 2 END, name", vec![t(&table.name), t(&table.name)]))
                .await?;
            Ok(r.into_iter().filter_map(|row| row[0].clone()).map(|x| x + ";").collect::<Vec<_>>().join("\n\n"))
        }
        Dialect::Postgres => {
            let schema = table.schema.clone().unwrap_or_else(|| "public".into());
            let oid = "(SELECT c.oid FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ? AND c.relname = ?)";
            if table.kind == "view" {
                let r = s.query_text(&stmt(d, &format!("SELECT pg_get_viewdef({}, true)", oid), vec![t(&schema), t(&table.name)])).await?;
                let body = r.first().and_then(|row| row[0].clone()).unwrap_or_default();
                return Ok(format!("CREATE VIEW {} AS\n{}", d.table(table), body.trim_end()));
            }
            let cols = columns(s, table).await?;
            let mut lines: Vec<String> = cols
                .iter()
                .map(|c| {
                    let mut l = format!("  {} {}", d.quote(&c.name), c.full_type);
                    if let Some(df) = &c.default {
                        l.push_str(&format!(" DEFAULT {}", df));
                    }
                    if !c.nullable {
                        l.push_str(" NOT NULL");
                    }
                    l
                })
                .collect();
            let cons = s
                .query_text(&stmt(d, &format!("SELECT CAST(conname AS text), pg_get_constraintdef(oid, true) FROM pg_constraint WHERE conrelid = {} ORDER BY contype = 'p' DESC, conname", oid), vec![t(&schema), t(&table.name)]))
                .await?;
            for r in cons {
                lines.push(format!("  CONSTRAINT {} {}", d.quote(&txt(&r[0])), txt(&r[1])));
            }
            let mut out = format!("CREATE TABLE {} (\n{}\n);", d.table(table), lines.join(",\n"));
            let idx = s
                .query_text(&stmt(
                    d,
                    &format!("SELECT pg_get_indexdef(indexrelid) FROM pg_index WHERE indrelid = {} AND NOT EXISTS (SELECT 1 FROM pg_constraint k WHERE k.conindid = indexrelid) ORDER BY 1", oid),
                    vec![t(&schema), t(&table.name)],
                ))
                .await?;
            for r in idx {
                out.push_str(&format!("\n{};", txt(&r[0])));
            }
            Ok(out)
        }
    }
}
