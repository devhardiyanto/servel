//! View, function, procedure, dan trigger SQL Server beserta urutan
//! dependensinya, ditambah sequence dan objek yang tidak bisa diexport.

use super::script::{at, procedure, text};
use crate::db::{catalog, session::Session, sql::Dialect, types::*};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const D: Dialect = Dialect::Mssql;

#[derive(Clone, Debug)]
pub struct Module {
    /// kind: view, routine, atau trigger.
    pub object: TableRef,
    /// `None` = terenkripsi atau CLR, jadi definisinya tidak bisa dibaca.
    pub definition: Option<String>,
    pub quoted_identifier: bool,
    /// Trigger yang dimatikan: tabel tempatnya terpasang.
    pub disabled_on: Option<TableRef>,
}

/// Ganti kata kunci dan nama di kepala definisi. Setelah sp_rename, teks yang
/// disimpan server masih memakai nama lama.
fn head(sql: &str, verb: &str, t: &TableRef) -> Option<String> {
    static HEAD: LazyLock<regex::Regex> = LazyLock::new(|| {
        let part = r#"(?:\[(?:[^\]]|\]\])+\]|"(?:[^"]|"")+"|[\w@#$]+)"#;
        regex::Regex::new(&format!(r"(?is)^((?:\s|--[^\n]*\n|/\*.*?\*/)*)CREATE\s+(?:OR\s+ALTER\s+)?(VIEW|PROCEDURE|PROC|FUNCTION|TRIGGER)\s+{part}(?:\s*\.\s*{part})*")).unwrap()
    });
    let m = HEAD.captures(sql)?;
    let name = D.table(&TableRef { database: String::new(), ..t.clone() });
    Some(format!("{}{verb} {} {name}{}", &m[1], m[2].to_ascii_uppercase(), &sql[m.get(0)?.end()..]).trim().into())
}

pub fn create(sql: &str, t: &TableRef) -> Option<String> { head(sql, "CREATE", t) }
pub fn alter(sql: &str, t: &TableRef) -> Option<String> { head(sql, "ALTER", t) }

/// Modul harus sendirian di batch-nya dan tidak boleh menyebut database lain,
/// jadi dijalankan lewat sp_executesql milik database tujuan.
pub fn run_in(database: &str, sql: &str) -> String {
    format!("EXEC {} {}", procedure(database, "sp_executesql"), text(sql))
}

/// Urutan supaya yang dipakai dibuat lebih dulu; lingkaran dibiarkan menurut urutan asal.
fn order(ids: &[String], edges: &HashMap<String, Vec<String>>) -> Vec<usize> {
    fn visit(id: &str, at: &HashMap<&str, usize>, edges: &HashMap<String, Vec<String>>, seen: &mut HashSet<String>, out: &mut Vec<usize>) {
        let Some(&i) = at.get(id) else { return };
        if !seen.insert(id.into()) { return; }
        for next in edges.get(id).into_iter().flatten() { visit(next, at, edges, seen, out); }
        out.push(i);
    }
    let at: HashMap<&str, usize> = ids.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    for id in ids { visit(id, &at, edges, &mut seen, &mut out); }
    out
}

pub async fn list(s: &Session, database: &str) -> DbResult<Vec<Module>> {
    let sys = format!("{}.sys", D.quote(database));
    let rows = s.query_text(&catalog::stmt(D, &format!(
        "SELECT CAST(o.object_id AS varchar(20)), sc.name, o.name, CASE WHEN o.type = 'V' THEN 'view' WHEN o.type IN ('TR','TA') THEN 'trigger' ELSE 'routine' END, \
         m.definition, CASE WHEN m.uses_quoted_identifier = 0 THEN '1' END, CASE WHEN g.is_disabled = 1 THEN p.name END, ps.name \
         FROM {sys}.objects o JOIN {sys}.schemas sc ON sc.schema_id = o.schema_id LEFT JOIN {sys}.sql_modules m ON m.object_id = o.object_id \
         LEFT JOIN {sys}.triggers g ON g.object_id = o.object_id LEFT JOIN {sys}.objects p ON p.object_id = g.parent_id LEFT JOIN {sys}.schemas ps ON ps.schema_id = p.schema_id \
         WHERE o.type IN ('V','P','FN','IF','TF','TR','PC','FS','FT','AF','TA') AND o.is_ms_shipped = 0 ORDER BY sc.name, o.name"), vec![])).await?;
    let links = s.query_text(&catalog::stmt(D, &format!(
        "SELECT DISTINCT CAST(referencing_id AS varchar(20)), CAST(referenced_id AS varchar(20)) FROM {sys}.sql_expression_dependencies \
         WHERE referenced_id IS NOT NULL AND referenced_id <> referencing_id ORDER BY 1, 2"), vec![])).await?;
    let mut edges: HashMap<String, Vec<String>> = HashMap::new();
    for l in &links { edges.entry(at(l, 0).into()).or_default().push(at(l, 1).into()); }
    let ids: Vec<String> = rows.iter().map(|r| at(r, 0).to_string()).collect();
    let table = |schema: &str, name: &str, kind: &str| TableRef { database: database.into(), schema: Some(schema.into()), name: name.into(), kind: kind.into() };
    Ok(order(&ids, &edges).into_iter().map(|i| &rows[i]).map(|r| {
        let object = table(at(r, 1), at(r, 2), at(r, 3));
        Module {
            definition: r[4].as_deref().and_then(|sql| create(sql, &object)),
            quoted_identifier: at(r, 5).is_empty(),
            disabled_on: (!at(r, 6).is_empty()).then(|| table(at(r, 7), at(r, 6), "table")),
            object,
        }
    }).collect())
}

/// CREATE SEQUENCE yang melanjutkan dari nilai terakhir.
pub async fn sequences(s: &Session, database: &str) -> DbResult<Vec<String>> {
    let sys = format!("{}.sys", D.quote(database));
    let n = |c: &str| format!("CAST(q.{c} AS nvarchar(40))");
    let rows = s.query_text(&catalog::stmt(D, &format!(
        "SELECT sc.name, q.name, ty.name, {}, {}, {}, {}, CASE WHEN q.is_cycling = 1 THEN ' CYCLE' ELSE '' END FROM {sys}.sequences q \
         JOIN {sys}.schemas sc ON sc.schema_id = q.schema_id JOIN {sys}.types ty ON ty.user_type_id = q.system_type_id ORDER BY 1, 2",
        n("current_value"), n("increment"), n("minimum_value"), n("maximum_value")), vec![])).await?;
    Ok(rows.iter().map(|r| {
        let name = D.table(&TableRef { database: String::new(), schema: Some(at(r, 0).into()), name: at(r, 1).into(), kind: "sequence".into() });
        // Nilai terakhir mungkin sudah dipakai, jadi langsung maju satu langkah.
        let start = format!("CREATE SEQUENCE {name} AS {} START WITH {} INCREMENT BY {} MINVALUE {} MAXVALUE {}{}", at(r, 2), at(r, 3), at(r, 4), at(r, 5), at(r, 6), at(r, 7));
        format!("{start};\nSELECT NEXT VALUE FOR {name}")
    }).collect())
}

/// Objek yang tidak ditulis export: synonym dan tipe buatan pengguna.
pub async fn unsupported(s: &Session, database: &str) -> DbResult<Vec<String>> {
    let sys = format!("{}.sys", D.quote(database));
    let rows = s.query_text(&catalog::stmt(D, &format!(
        "SELECT 'synonym', sc.name, y.name FROM {sys}.synonyms y JOIN {sys}.schemas sc ON sc.schema_id = y.schema_id \
         UNION ALL SELECT 'type', sc.name, ty.name FROM {sys}.types ty JOIN {sys}.schemas sc ON sc.schema_id = ty.schema_id WHERE ty.is_user_defined = 1 ORDER BY 1, 2, 3"), vec![])).await?;
    Ok(rows.iter().map(|r| format!("{} {}.{}", at(r, 0), at(r, 1), at(r, 2))).collect())
}

pub async fn schemas(s: &Session, database: &str) -> DbResult<Vec<String>> {
    let sys = format!("{}.sys", D.quote(database));
    Ok(s.query_text(&catalog::stmt(D, &format!("SELECT name FROM {sys}.schemas"), vec![])).await?.iter().map(|r| at(r, 0).to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_gets_the_current_name() {
        let t = TableRef { database: "acme".into(), schema: Some("sales".into()), name: "new".into(), kind: "view".into() };
        assert_eq!(create("-- create view x\n/* a */ create  or alter View [old one] (a) AS SELECT 1 a", &t).unwrap(), "-- create view x\n/* a */ CREATE VIEW [sales].[new] (a) AS SELECT 1 a");
        assert_eq!(alter("CREATE PROC \"dbo\" . old AS SELECT 'create view y'", &t).unwrap(), "ALTER PROC [sales].[new] AS SELECT 'create view y'");
        assert_eq!(create("SELECT 1", &t), None);
        assert_eq!(run_in("ac]me", "SELECT 'x'"), "EXEC [ac]]me].sys.sp_executesql N'SELECT ''x'''");
    }

    #[test]
    fn dependencies_come_first_and_cycles_end() {
        let ids: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        let edges = HashMap::from([("a".into(), vec!["c".into(), "table".into()]), ("c".into(), vec!["d".into()]), ("d".into(), vec!["c".into()])]);
        assert_eq!(order(&ids, &edges), [3, 2, 0, 1]);
    }
}
