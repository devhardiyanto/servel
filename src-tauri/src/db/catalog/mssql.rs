//! Katalog SQL Server. Path pohon: database, schema, grup, objek. Nama
//! database masuk sebagai identifier ber-kurung siku (tidak bisa jadi
//! parameter); nilai lain lewat parameter.

use super::*;

const D: Dialect = Dialect::Mssql;

fn db(name: &str) -> String {
    D.quote(name)
}

pub fn roots_sql() -> Stmt {
    stmt(
        D,
        "SELECT name FROM sys.databases WHERE HAS_DBACCESS(name) = 1 AND state = 0 \
         ORDER BY CASE WHEN name = DB_NAME() THEN 0 WHEN database_id <= 4 THEN 2 ELSE 1 END, name",
        vec![],
    )
}

pub fn schemas_sql(database: &str) -> Stmt {
    let d = db(database);
    stmt(
        D,
        &format!(
            "SELECT s.name FROM {d}.sys.schemas s WHERE s.name NOT IN ('sys', 'INFORMATION_SCHEMA', 'guest') \
             AND (s.name = 'dbo' OR EXISTS (SELECT 1 FROM {d}.sys.objects o WHERE o.schema_id = s.schema_id AND o.is_ms_shipped = 0)) \
             ORDER BY CASE WHEN s.name = 'dbo' THEN 0 ELSE 1 END, s.name"
        ),
        vec![],
    )
}

pub fn counts_sql(database: &str, schema: &str) -> Stmt {
    let d = db(database);
    stmt(
        D,
        &format!(
            "SELECT (SELECT COUNT(*) FROM {d}.sys.tables t JOIN {d}.sys.schemas s ON s.schema_id = t.schema_id WHERE s.name = ? AND t.is_ms_shipped = 0), \
             (SELECT COUNT(*) FROM {d}.sys.views v JOIN {d}.sys.schemas s ON s.schema_id = v.schema_id WHERE s.name = ? AND v.is_ms_shipped = 0), \
             (SELECT COUNT(*) FROM {d}.sys.objects o JOIN {d}.sys.schemas s ON s.schema_id = o.schema_id WHERE s.name = ? AND o.type IN ('P','FN','IF','TF') AND o.is_ms_shipped = 0), \
             (SELECT COUNT(*) FROM {d}.sys.triggers g JOIN {d}.sys.objects p ON p.object_id = g.parent_id JOIN {d}.sys.schemas s ON s.schema_id = p.schema_id WHERE s.name = ?)"
        ),
        vec![t(schema), t(schema), t(schema), t(schema)],
    )
}

pub fn objects_sql(database: &str, schema: &str, group: &str) -> Option<Stmt> {
    let d = db(database);
    let sql = match group {
        "tables" => format!(
            "SELECT t.name, CAST((SELECT SUM(p.rows) FROM {d}.sys.partitions p WHERE p.object_id = t.object_id AND p.index_id IN (0, 1)) AS bigint) \
             FROM {d}.sys.tables t JOIN {d}.sys.schemas s ON s.schema_id = t.schema_id WHERE s.name = ? AND t.is_ms_shipped = 0 ORDER BY t.name"
        ),
        "views" => format!(
            "SELECT v.name, NULL FROM {d}.sys.views v JOIN {d}.sys.schemas s ON s.schema_id = v.schema_id WHERE s.name = ? AND v.is_ms_shipped = 0 ORDER BY v.name"
        ),
        "routines" => format!(
            "SELECT o.name, CASE WHEN o.type = 'P' THEN 'procedure' ELSE 'function' END FROM {d}.sys.objects o \
             JOIN {d}.sys.schemas s ON s.schema_id = o.schema_id WHERE s.name = ? AND o.type IN ('P','FN','IF','TF') AND o.is_ms_shipped = 0 ORDER BY o.name"
        ),
        "triggers" => format!(
            "SELECT g.name, p.name FROM {d}.sys.triggers g JOIN {d}.sys.objects p ON p.object_id = g.parent_id \
             JOIN {d}.sys.schemas s ON s.schema_id = p.schema_id WHERE s.name = ? ORDER BY g.name"
        ),
        _ => return None,
    };
    Some(stmt(D, &sql, vec![t(schema)]))
}

/// Tipe kolom `c` lengkap dengan panjang, presisi, atau skalanya; `ty` = ekspresi nama tipe.
pub fn type_name(ty: &str) -> String {
    format!(
        "CASE WHEN {ty} IN ('varchar','char','varbinary','binary') THEN {ty} + '(' + CASE WHEN c.max_length = -1 THEN 'max' ELSE CAST(c.max_length AS varchar(10)) END + ')' \
         WHEN {ty} IN ('nvarchar','nchar') THEN {ty} + '(' + CASE WHEN c.max_length = -1 THEN 'max' ELSE CAST(c.max_length / 2 AS varchar(10)) END + ')' \
         WHEN {ty} IN ('decimal','numeric') THEN {ty} + '(' + CAST(c.precision AS varchar(10)) + ',' + CAST(c.scale AS varchar(10)) + ')' \
         WHEN {ty} IN ('datetime2','time','datetimeoffset') THEN {ty} + '(' + CAST(c.scale AS varchar(10)) + ')' ELSE {ty} END"
    )
}

/// Tujuh kolom sama dengan dialek lain: nama, tipe lengkap, tipe dasar, YES/NO, PRI, auto_increment, default.
pub fn columns_sql(table: &TableRef) -> Stmt {
    let d = db(&table.database);
    stmt(
        D,
        &format!(
            "SELECT c.name, \
             {}, \
             ty.name, CASE WHEN c.is_nullable = 1 THEN 'YES' ELSE 'NO' END, \
             CASE WHEN EXISTS (SELECT 1 FROM {d}.sys.index_columns ic JOIN {d}.sys.indexes i ON i.object_id = ic.object_id AND i.index_id = ic.index_id \
               WHERE i.is_primary_key = 1 AND ic.object_id = c.object_id AND ic.column_id = c.column_id) THEN 'PRI' ELSE '' END, \
             CASE WHEN c.is_identity = 1 THEN 'auto_increment' ELSE '' END, dc.definition \
             FROM {d}.sys.columns c JOIN {d}.sys.types ty ON ty.user_type_id = c.user_type_id \
             LEFT JOIN {d}.sys.default_constraints dc ON dc.object_id = c.default_object_id \
             WHERE c.object_id = OBJECT_ID(?) ORDER BY c.column_id", type_name("ty.name")
        ),
        vec![t(&D.table(table))],
    )
}

pub fn indexes_sql(table: &TableRef) -> Stmt {
    let d = db(&table.database);
    stmt(
        D,
        &format!(
            "SELECT i.name, STUFF((SELECT ', ' + c.name FROM {d}.sys.index_columns ic JOIN {d}.sys.columns c ON c.object_id = ic.object_id AND c.column_id = ic.column_id \
               WHERE ic.object_id = i.object_id AND ic.index_id = i.index_id AND ic.is_included_column = 0 ORDER BY ic.key_ordinal FOR XML PATH('')), 1, 2, ''), \
             CASE WHEN i.is_unique = 1 THEN '0' ELSE '1' END \
             FROM {d}.sys.indexes i WHERE i.object_id = OBJECT_ID(?) AND i.type > 0 ORDER BY i.name"
        ),
        vec![t(&D.table(table))],
    )
}

pub fn stats_sql(database: &str, schema: &str) -> Stmt {
    let d = db(database);
    stmt(
        D,
        &format!(
            "SELECT t.name, CAST((SELECT SUM(a.total_pages) FROM {d}.sys.partitions p JOIN {d}.sys.allocation_units a ON a.container_id = p.partition_id \
               WHERE p.object_id = t.object_id) * 8192 AS bigint), \
             (SELECT COUNT(*) FROM {d}.sys.indexes i WHERE i.object_id = t.object_id AND i.type > 0) \
             FROM {d}.sys.tables t JOIN {d}.sys.schemas s ON s.schema_id = t.schema_id WHERE s.name = ? AND t.is_ms_shipped = 0 ORDER BY t.name"
        ),
        vec![t(schema)],
    )
}

/// Anak satu node SQL Server.
pub async fn tree(s: &Session, path: &[String]) -> DbResult<Vec<TreeNode>> {
    let names = |rows: Vec<Vec<Option<String>>>| rows.into_iter().map(|r| txt(&r[0])).collect::<Vec<_>>();
    match path.len() {
        0 => Ok(names(s.query_text(&roots_sql()).await?).into_iter().map(|n| node(vec![n.clone()], &n, NodeKind::Database, None, true)).collect()),
        1 => Ok(names(s.query_text(&schemas_sql(&path[0])).await?)
            .into_iter()
            .map(|n| node(vec![path[0].clone(), n.clone()], &n, NodeKind::Schema, None, true))
            .collect()),
        2 => group_nodes(s, D, path.to_vec(), &path[0], &path[1]).await,
        3 => group_objects(s, D, path[..2].to_vec(), &path[0], &path[1], &path[2]).await,
        4 => {
            let table = TableRef { database: path[0].clone(), schema: Some(path[1].clone()), name: path[3].clone(), kind: kind_of(&path[2]) };
            table_children(s, path, table).await
        }
        _ => Ok(vec![]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_names_are_bracketed_and_values_are_parameters() {
        let q = schemas_sql("acme]shop");
        assert!(q.sql.contains("[acme]]shop].sys.schemas"));
        let q = objects_sql("acme", "dbo", "tables").unwrap();
        assert!(q.sql.contains("s.name = @P1"));
        assert_eq!(q.params, vec![Param::Text("dbo".into())]);
        let table = TableRef { database: "acme".into(), schema: Some("sales".into()), name: "orders".into(), kind: "table".into() };
        assert_eq!(columns_sql(&table).params, vec![Param::Text("[acme].[sales].[orders]".into())]);
    }
}
