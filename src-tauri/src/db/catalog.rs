//! Katalog objek: pohon lazy, metadata kolom, cari objek, DDL.

use super::session::Session;
use super::sql::{classify_type, ColumnMeta, Dialect, Param, Stmt};
use super::types::*;

pub(super) fn stmt(d: Dialect, sql: &str, params: Vec<Param>) -> Stmt {
    // Placeholder ditulis `?`; untuk Postgres diganti `$n` berurutan.
    let sql = if d == Dialect::Postgres {
        let mut out = String::new();
        let mut n = 0;
        for ch in sql.chars() {
            if ch == '?' {
                n += 1;
                out.push_str(&format!("${}", n));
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

pub const SEARCH_CAP: usize = 200;

/// Cari tabel/view/kolom yang namanya mengandung `query`.
pub async fn search(s: &Session, query: &str) -> DbResult<Vec<ObjectHit>> {
    let d = s.dialect()?;
    let pat = format!("%{}%", super::sql::like_escape(query.trim()));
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
                Dialect::Postgres => vec![db.clone(), schema.clone(), group.into(), name.clone()],
                _ => vec![db.clone(), group.into(), name.clone()],
            };
            if is_col {
                path.push(col.clone());
            }
            let _ = &cur;
            hits.push(ObjectHit {
                table: TableRef { database: db, schema: if d == Dialect::Postgres { Some(schema) } else { None }, name: name.clone(), kind: kind.clone() },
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

/// DDL tabel/view.
pub async fn ddl(s: &Session, table: &TableRef) -> DbResult<String> {
    let d = s.dialect()?;
    match d {
        Dialect::Mysql => {
            let kw = if table.kind == "view" { "VIEW" } else { "TABLE" };
            let r = s.query_text(&stmt(d, &format!("SHOW CREATE {} {}", kw, d.table(table)), vec![])).await?;
            Ok(r.first().and_then(|row| row.get(1).cloned().flatten()).unwrap_or_default() + ";")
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
