//! Katalog objek: pohon lazy, metadata kolom, cari objek, DDL.

use super::session::Session;
use super::sql::{classify_type, ColumnMeta, Dialect, Param, Stmt};
use super::types::*;

pub(super) fn stmt(d: Dialect, sql: &str, params: Vec<Param>) -> Stmt {
    // Placeholder ditulis `?`; Postgres `$n`, SQL Server `@Pn` berurutan.
    let sql = if d == Dialect::Postgres || d == Dialect::Mssql {
        let mut out = String::new();
        let mut n = 0;
        for ch in sql.chars() {
            if ch == '?' {
                n += 1;
                out.push_str(&if d == Dialect::Mssql { format!("@P{}", n) } else { format!("${}", n) });
            } else {
                out.push(ch);
            }
        }
        out
    } else {
        sql.to_string()
    };
    Stmt { display: sql.clone(), sql, params }
}

fn t(s: &str) -> Param {
    Param::Text(s.to_string())
}

fn node(path: Vec<String>, name: &str, kind: NodeKind, detail: Option<String>, has_children: bool) -> TreeNode {
    TreeNode { path, name: name.to_string(), kind, detail, has_children }
}

fn txt(v: &Option<String>) -> String {
    v.clone().unwrap_or_default()
}

fn count_detail(n: u64) -> Option<String> {
    Some(n.to_string())
}

const MYSQL_SYSTEM: &str = "'mysql','information_schema','performance_schema','sys'";

/// Group bawaan per dialek (SQLite tidak punya routine).
fn groups(d: Dialect) -> &'static [&'static str] {
    match d {
        Dialect::Sqlite => &["tables", "views", "triggers"],
        _ => &["tables", "views", "routines", "triggers"],
    }
}

fn group_label(g: &str) -> &'static str {
    match g {
        "tables" => "Tables",
        "views" => "Views",
        "routines" => "Routines",
        _ => "Triggers",
    }
}

/// Nama database yang sedang terhubung (Postgres hanya bisa browse ini).
pub async fn current_db(s: &Session) -> DbResult<String> {
    let d = s.dialect()?;
    Ok(match d {
        Dialect::Sqlite => "main".into(),
        Dialect::Postgres => s.query_text(&stmt(d, "SELECT CAST(current_database() AS text)", vec![])).await?.first().and_then(|r| r[0].clone()).unwrap_or_default(),
        Dialect::Mysql => s.conn.database.clone(),
        Dialect::Mssql => s.query_text(&stmt(d, "SELECT DB_NAME()", vec![])).await?.first().and_then(|r| r[0].clone()).unwrap_or_default(),
    })
}

/// Hitungan objek per group: (tables, views, routines, triggers).
async fn group_counts(s: &Session, d: Dialect, db: &str, schema: &str) -> DbResult<[u64; 4]> {
    let q = match d {
        Dialect::Mysql => stmt(
            d,
            "SELECT (SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA = ? AND TABLE_TYPE = 'BASE TABLE'), \
             (SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA = ? AND TABLE_TYPE <> 'BASE TABLE'), \
             (SELECT COUNT(*) FROM information_schema.ROUTINES WHERE ROUTINE_SCHEMA = ?), \
             (SELECT COUNT(*) FROM information_schema.TRIGGERS WHERE TRIGGER_SCHEMA = ?)",
            vec![t(db), t(db), t(db), t(db)],
        ),
        Dialect::Postgres => stmt(
            d,
            "SELECT (SELECT COUNT(*) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ? AND c.relkind IN ('r','p')), \
             (SELECT COUNT(*) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ? AND c.relkind IN ('v','m')), \
             (SELECT COUNT(*) FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace WHERE n.nspname = ?), \
             (SELECT COUNT(*) FROM pg_trigger g JOIN pg_class c ON c.oid = g.tgrelid JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ? AND NOT g.tgisinternal)",
            vec![t(schema), t(schema), t(schema), t(schema)],
        ),
        Dialect::Sqlite => stmt(
            d,
            "SELECT (SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'), \
             (SELECT COUNT(*) FROM sqlite_master WHERE type = 'view'), 0, \
             (SELECT COUNT(*) FROM sqlite_master WHERE type = 'trigger')",
            vec![],
        ),
        Dialect::Mssql => mssql::counts_sql(db, schema),
    };
    let r = s.query_text(&q).await?;
    let row = r.into_iter().next().unwrap_or_default();
    let n = |i: usize| row.get(i).and_then(|v| v.as_deref()).and_then(|v| v.parse().ok()).unwrap_or(0);
    Ok([n(0), n(1), n(2), n(3)])
}

async fn group_nodes(s: &Session, d: Dialect, prefix: Vec<String>, db: &str, schema: &str) -> DbResult<Vec<TreeNode>> {
    let counts = group_counts(s, d, db, schema).await?;
    Ok(groups(d)
        .iter()
        .map(|g| {
            let idx = ["tables", "views", "routines", "triggers"].iter().position(|x| x == g).unwrap_or(0);
            let mut p = prefix.clone();
            p.push(g.to_string());
            node(p, group_label(g), NodeKind::Group, count_detail(counts[idx]), counts[idx] > 0)
        })
        .collect())
}

fn rows_detail(n: Option<&str>) -> Option<String> {
    let n: i64 = n?.parse().ok()?;
    if n < 0 {
        return None;
    }
    Some(format!("~{} rows", n))
}

/// Objek dalam satu group.
async fn group_objects(s: &Session, d: Dialect, prefix: Vec<String>, db: &str, schema: &str, group: &str) -> DbResult<Vec<TreeNode>> {
    let q = match (d, group) {
        (Dialect::Mysql, "tables") => stmt(d, "SELECT TABLE_NAME, CAST(TABLE_ROWS AS SIGNED) FROM information_schema.TABLES WHERE TABLE_SCHEMA = ? AND TABLE_TYPE = 'BASE TABLE' ORDER BY TABLE_NAME", vec![t(db)]),
        (Dialect::Mysql, "views") => stmt(d, "SELECT TABLE_NAME, NULL FROM information_schema.TABLES WHERE TABLE_SCHEMA = ? AND TABLE_TYPE <> 'BASE TABLE' ORDER BY TABLE_NAME", vec![t(db)]),
        (Dialect::Mysql, "routines") => stmt(d, "SELECT ROUTINE_NAME, LOWER(ROUTINE_TYPE) FROM information_schema.ROUTINES WHERE ROUTINE_SCHEMA = ? ORDER BY ROUTINE_NAME", vec![t(db)]),
        (Dialect::Mysql, "triggers") => stmt(d, "SELECT TRIGGER_NAME, EVENT_OBJECT_TABLE FROM information_schema.TRIGGERS WHERE TRIGGER_SCHEMA = ? ORDER BY TRIGGER_NAME", vec![t(db)]),
        (Dialect::Postgres, "tables") => stmt(d, "SELECT CAST(c.relname AS text), CAST(CAST(c.reltuples AS int8) AS text) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ? AND c.relkind IN ('r','p') ORDER BY 1", vec![t(schema)]),
        (Dialect::Postgres, "views") => stmt(d, "SELECT CAST(c.relname AS text), CASE c.relkind WHEN 'm' THEN 'materialized' ELSE NULL END FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ? AND c.relkind IN ('v','m') ORDER BY 1", vec![t(schema)]),
        (Dialect::Postgres, "routines") => stmt(d, "SELECT CAST(p.proname AS text), CASE p.prokind WHEN 'p' THEN 'procedure' WHEN 'a' THEN 'aggregate' ELSE 'function' END FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace WHERE n.nspname = ? ORDER BY 1", vec![t(schema)]),
        (Dialect::Postgres, "triggers") => stmt(d, "SELECT CAST(g.tgname AS text), CAST(c.relname AS text) FROM pg_trigger g JOIN pg_class c ON c.oid = g.tgrelid JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ? AND NOT g.tgisinternal ORDER BY 1", vec![t(schema)]),
        (Dialect::Sqlite, "tables") => stmt(d, "SELECT name, NULL FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name", vec![]),
        (Dialect::Sqlite, "views") => stmt(d, "SELECT name, NULL FROM sqlite_master WHERE type = 'view' ORDER BY name", vec![]),
        (Dialect::Mssql, _) => match mssql::objects_sql(db, schema, group) {
            Some(q) => q,
            None => return Ok(vec![]),
        },
        (Dialect::Sqlite, "triggers") => stmt(d, "SELECT name, tbl_name FROM sqlite_master WHERE type = 'trigger' ORDER BY name", vec![]),
        _ => return Ok(vec![]),
    };
    let rows = s.query_text(&q).await?;
    let (kind, children) = match group {
        "tables" => (NodeKind::Table, true),
        "views" => (NodeKind::View, true),
        "routines" => (NodeKind::Routine, false),
        _ => (NodeKind::Trigger, false),
    };
    Ok(rows
        .into_iter()
        .map(|r| {
            let name = txt(&r[0]);
            let detail = if group == "tables" { rows_detail(r.get(1).and_then(|v| v.as_deref())) } else { r.get(1).cloned().flatten() };
            let mut p = prefix.clone();
            p.push(group.to_string());
            p.push(name.clone());
            node(p, &name, kind, detail, children)
        })
        .collect())
}

/// Metadata kolom tabel/view (urut posisi).
pub async fn columns(s: &Session, table: &TableRef) -> DbResult<Vec<ColumnMeta>> {
    let d = s.dialect()?;
    let q = match d {
        Dialect::Mysql => stmt(
            d,
            "SELECT COLUMN_NAME, COLUMN_TYPE, DATA_TYPE, IS_NULLABLE, COLUMN_KEY, EXTRA, COLUMN_DEFAULT FROM information_schema.COLUMNS \
             WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? ORDER BY ORDINAL_POSITION",
            vec![t(&table.database), t(&table.name)],
        ),
        Dialect::Postgres => stmt(
            d,
            "SELECT CAST(a.attname AS text), format_type(a.atttypid, a.atttypmod), CAST(ty.typname AS text), \
             CASE WHEN a.attnotnull THEN 'NO' ELSE 'YES' END, \
             CASE WHEN EXISTS (SELECT 1 FROM pg_index i WHERE i.indrelid = c.oid AND i.indisprimary AND a.attnum = ANY(i.indkey)) THEN 'PRI' ELSE '' END, \
             CASE WHEN a.attidentity <> '' OR COALESCE(pg_get_expr(df.adbin, df.adrelid), '') LIKE 'nextval(%' THEN 'auto_increment' ELSE '' END, \
             pg_get_expr(df.adbin, df.adrelid) \
             FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid JOIN pg_namespace n ON n.oid = c.relnamespace \
             JOIN pg_type ty ON ty.oid = a.atttypid LEFT JOIN pg_attrdef df ON df.adrelid = a.attrelid AND df.adnum = a.attnum \
             WHERE n.nspname = ? AND c.relname = ? AND a.attnum > 0 AND NOT a.attisdropped ORDER BY a.attnum",
            vec![t(table.schema.as_deref().unwrap_or("public")), t(&table.name)],
        ),
        Dialect::Sqlite => stmt(
            d,
            "SELECT name, type, type, CASE WHEN \"notnull\" = 1 OR pk > 0 THEN 'NO' ELSE 'YES' END, CASE WHEN pk > 0 THEN 'PRI' ELSE '' END, pk, dflt_value \
             FROM pragma_table_info(?) ORDER BY cid",
            vec![t(&table.name)],
        ),
        Dialect::Mssql => mssql::columns_sql(table),
    };
    let rows = s.query_text(&q).await?;
    let pk_count = rows.iter().filter(|r| r.get(4).and_then(|v| v.as_deref()) == Some("PRI")).count();
    Ok(rows
        .into_iter()
        .map(|r| {
            let full = txt(&r[1]);
            let base = match d {
                Dialect::Sqlite => full.split('(').next().unwrap_or("").trim().to_string(),
                _ => txt(&r[2]),
            };
            let pk = r.get(4).and_then(|v| v.as_deref()) == Some("PRI");
            let extra = txt(&r[5]);
            let auto_increment = match d {
                // INTEGER PRIMARY KEY tunggal = alias rowid.
                Dialect::Sqlite => pk && pk_count == 1 && base.eq_ignore_ascii_case("integer"),
                _ => extra.to_ascii_lowercase().contains("auto_increment"),
            };
            ColumnMeta {
                name: txt(&r[0]),
                class: classify_type(d, &base, &full),
                full_type: if full.is_empty() && d == Dialect::Sqlite { "any".into() } else { full },
                base,
                nullable: r.get(3).and_then(|v| v.as_deref()) == Some("YES"),
                primary_key: pk,
                auto_increment,
                default: r.get(6).cloned().flatten(),
            }
        })
        .collect())
}

/// Index: (nama, kolom, unik).
async fn indexes(s: &Session, table: &TableRef) -> DbResult<Vec<(String, String, bool)>> {
    let d = s.dialect()?;
    let q = match d {
        Dialect::Mysql => stmt(
            d,
            "SELECT INDEX_NAME, GROUP_CONCAT(COLUMN_NAME ORDER BY SEQ_IN_INDEX SEPARATOR ', '), MIN(NON_UNIQUE) FROM information_schema.STATISTICS \
             WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? GROUP BY INDEX_NAME ORDER BY INDEX_NAME",
            vec![t(&table.database), t(&table.name)],
        ),
        Dialect::Postgres => stmt(
            d,
            "SELECT CAST(ic.relname AS text), \
             (SELECT string_agg(CAST(a.attname AS text), ', ' ORDER BY k.ord) FROM unnest(i.indkey) WITH ORDINALITY AS k(attnum, ord) JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = k.attnum), \
             CASE WHEN i.indisunique THEN '0' ELSE '1' END \
             FROM pg_index i JOIN pg_class ic ON ic.oid = i.indexrelid JOIN pg_class c ON c.oid = i.indrelid JOIN pg_namespace n ON n.oid = c.relnamespace \
             WHERE n.nspname = ? AND c.relname = ? ORDER BY 1",
            vec![t(table.schema.as_deref().unwrap_or("public")), t(&table.name)],
        ),
        Dialect::Sqlite => stmt(
            d,
            "SELECT l.name, (SELECT group_concat(name, ', ') FROM pragma_index_info(l.name)), CASE WHEN l.\"unique\" = 1 THEN '0' ELSE '1' END \
             FROM pragma_index_list(?) l ORDER BY l.name",
            vec![t(&table.name)],
        ),
        Dialect::Mssql => mssql::indexes_sql(table),
    };
    Ok(s.query_text(&q)
        .await?
        .into_iter()
        .map(|r| (txt(&r[0]), txt(&r[1]), r.get(2).and_then(|v| v.as_deref()) == Some("0")))
        .collect())
}

/// Anak satu node; `path` kosong = akar.
pub async fn tree(s: &Session, path: &[String]) -> DbResult<Vec<TreeNode>> {
    let d = s.dialect()?;
    let p = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    match d {
        Dialect::Mysql => match path.len() {
            0 => {
                let rows = s.query_text(&stmt(d, "SELECT SCHEMA_NAME FROM information_schema.SCHEMATA ORDER BY SCHEMA_NAME", vec![])).await?;
                let mut out: Vec<TreeNode> = rows.iter().map(|r| txt(&r[0])).map(|n| node(vec![n.clone()], &n, NodeKind::Database, None, true)).collect();
                // Database bawaan koneksi di atas, sistem di bawah.
                let sys = |n: &str| MYSQL_SYSTEM.contains(&format!("'{}'", n));
                out.sort_by_key(|n| (n.name != s.conn.database, sys(&n.name)));
                Ok(out)
            }
            1 => group_nodes(s, d, path.to_vec(), &path[0], "").await,
            2 => group_objects(s, d, p(&[&path[0]]), &path[0], "", &path[1]).await,
            3 => table_children(s, path, TableRef { database: path[0].clone(), schema: None, name: path[2].clone(), kind: kind_of(&path[1]) }).await,
            _ => Ok(vec![]),
        },
        Dialect::Postgres => {
            let cur = current_db(s).await?;
            match path.len() {
                0 => {
                    let rows = s.query_text(&stmt(d, "SELECT CAST(datname AS text) FROM pg_database WHERE NOT datistemplate AND datallowconn ORDER BY 1", vec![])).await?;
                    Ok(rows
                        .iter()
                        .map(|r| txt(&r[0]))
                        .map(|n| {
                            let here = n == cur;
                            node(vec![n.clone()], &n, NodeKind::Database, if here { None } else { Some("connect to browse".into()) }, here)
                        })
                        .collect())
                }
                1 if path[0] == cur => {
                    let rows = s
                        .query_text(&stmt(
                            d,
                            "SELECT CAST(nspname AS text) FROM pg_namespace WHERE nspname NOT IN ('pg_catalog','information_schema') \
                             AND nspname NOT LIKE 'pg_toast%' AND nspname NOT LIKE 'pg_temp%' ORDER BY nspname = 'public' DESC, 1",
                            vec![],
                        ))
                        .await?;
                    Ok(rows.iter().map(|r| txt(&r[0])).map(|n| node(vec![path[0].clone(), n.clone()], &n, NodeKind::Schema, None, true)).collect())
                }
                2 if path[0] == cur => group_nodes(s, d, path.to_vec(), &path[0], &path[1]).await,
                3 if path[0] == cur => group_objects(s, d, p(&[&path[0], &path[1]]), &path[0], &path[1], &path[2]).await,
                4 if path[0] == cur => {
                    table_children(s, path, TableRef { database: path[0].clone(), schema: Some(path[1].clone()), name: path[3].clone(), kind: kind_of(&path[2]) }).await
                }
                _ => Ok(vec![]),
            }
        }
        Dialect::Mssql => mssql::tree(s, path).await,
        Dialect::Sqlite => match path.len() {
            0 => Ok(vec![node(vec!["main".into()], "main", NodeKind::Database, None, true)]),
            1 => group_nodes(s, d, path.to_vec(), "main", "").await,
            2 => group_objects(s, d, p(&["main"]), "main", "", &path[1]).await,
            3 => table_children(s, path, TableRef { database: "main".into(), schema: None, name: path[2].clone(), kind: kind_of(&path[1]) }).await,
            _ => Ok(vec![]),
        },
    }
}

fn kind_of(group: &str) -> String {
    if group == "views" { "view".into() } else { "table".into() }
}

async fn table_children(s: &Session, path: &[String], table: TableRef) -> DbResult<Vec<TreeNode>> {
    let mut out = Vec::new();
    for c in columns(s, &table).await? {
        let mut p = path.to_vec();
        p.push(c.name.clone());
        let mut detail = c.full_type.clone();
        if c.primary_key {
            detail.push_str(" PK");
        }
        out.push(node(p, &c.name, NodeKind::Column, Some(detail), false));
    }
    if table.kind == "table" {
        for (name, cols, unique) in indexes(s, &table).await? {
            let mut p = path.to_vec();
            p.push(format!("index:{}", name));
            out.push(node(p, &name, NodeKind::Index, Some(format!("{}{}", if unique { "unique " } else { "" }, cols)), false));
        }
    }
    Ok(out)
}

mod search;
pub use search::search;

mod ddl;
pub use ddl::ddl;


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pg_placeholders_are_numbered() {
        let s = stmt(Dialect::Postgres, "SELECT ? , ?", vec![t("a"), t("b")]);
        assert_eq!(s.sql, "SELECT $1 , $2");
        let s = stmt(Dialect::Mysql, "SELECT ?", vec![t("a")]);
        assert_eq!(s.sql, "SELECT ?");
    }
}

mod completion;
pub use completion::completion;

pub(in crate::db) mod mssql;

mod stats;
pub use stats::{table_stats, TableStat};
