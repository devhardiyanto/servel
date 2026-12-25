//! Metadata edit struktur dari `sys.*`. Kolom hasil sama dengan dialek lain.

use super::*;
use crate::db::schema::mssql::Defaults;

fn db(t: &TableRef) -> String { format!("{}.sys", Dialect::Mssql.quote(&t.database)) }

/// Nama, komentar, dan penanda kolom yang ditolak editor: computed, rowguid,
/// sparse, kolom periode, dimask, atau collation yang akan hilang saat ALTER.
/// `computed` menandai kolom yang nilainya diisi server (189 = rowversion).
/// `d(...)` memberi nilai cadangan untuk kolom katalog yang belum ada sebelum 2016.
pub(super) fn columns(t: &TableRef) -> String {
    let s = db(t);
    let name = t.database.replace('\'', "''");
    format!(
        "SELECT x.name, x.comment, x.flag FROM (VALUES (0, 0)) d(generated_always_type, is_masked) CROSS APPLY (\
         SELECT c.name, CAST(p.value AS nvarchar(3750)) AS comment, c.column_id, \
         CASE WHEN c.is_computed = 1 OR generated_always_type <> 0 OR c.system_type_id = 189 THEN 'generated computed' WHEN c.is_rowguidcol = 1 OR c.is_sparse = 1 OR is_masked = 1 \
         OR c.collation_name <> CONVERT(sysname, DATABASEPROPERTYEX(N'{name}', 'Collation')) THEN 'generated' ELSE '' END AS flag \
         FROM {s}.columns c LEFT JOIN {s}.extended_properties p ON p.class = 1 AND p.major_id = c.object_id AND p.minor_id = c.column_id AND p.name = N'MS_Description' \
         WHERE c.object_id = OBJECT_ID(?)) x ORDER BY x.column_id")
}

/// Hanya index rowstore biasa yang bisa dibuat ulang tanpa kehilangan opsi.
pub(super) fn indexes(t: &TableRef) -> String {
    let s = db(t);
    format!(
        "SELECT i.name, c.name, CASE WHEN i.is_unique = 1 THEN '0' ELSE '1' END, \
         CASE WHEN i.type = 2 AND i.is_primary_key = 0 AND i.is_unique_constraint = 0 AND i.has_filter = 0 AND i.is_disabled = 0 AND i.ignore_dup_key = 0 \
         AND i.fill_factor = 0 AND ic.is_descending_key = 0 \
         AND NOT EXISTS (SELECT 1 FROM {s}.index_columns k WHERE k.object_id = i.object_id AND k.index_id = i.index_id AND k.is_included_column = 1) \
         AND NOT EXISTS (SELECT 1 FROM {s}.partitions p WHERE p.object_id = i.object_id AND p.index_id = i.index_id AND (p.data_compression <> 0 OR p.partition_number > 1)) \
         THEN '1' ELSE '0' END \
         FROM {s}.indexes i JOIN {s}.index_columns ic ON ic.object_id = i.object_id AND ic.index_id = i.index_id \
         JOIN {s}.columns c ON c.object_id = ic.object_id AND c.column_id = ic.column_id \
         WHERE i.object_id = OBJECT_ID(?) AND i.type > 0 AND i.is_hypothetical = 0 AND (ic.key_ordinal > 0 OR i.type IN (5, 6)) ORDER BY i.name, ic.key_ordinal, ic.index_column_id")
}

pub(super) fn foreign_keys(t: &TableRef) -> String {
    let s = db(t);
    format!(
        "SELECT f.name, a.name, ts.name, tt.name, b.name, REPLACE(f.update_referential_action_desc, '_', ' '), REPLACE(f.delete_referential_action_desc, '_', ' '), \
         CASE WHEN f.is_disabled = 0 AND f.is_not_trusted = 0 AND f.is_not_for_replication = 0 THEN '1' ELSE '0' END \
         FROM {s}.foreign_keys f JOIN {s}.foreign_key_columns k ON k.constraint_object_id = f.object_id \
         JOIN {s}.columns a ON a.object_id = k.parent_object_id AND a.column_id = k.parent_column_id \
         JOIN {s}.columns b ON b.object_id = k.referenced_object_id AND b.column_id = k.referenced_column_id \
         JOIN {s}.tables tt ON tt.object_id = f.referenced_object_id JOIN {s}.schemas ts ON ts.schema_id = tt.schema_id \
         WHERE f.parent_object_id = OBJECT_ID(?) ORDER BY f.name, k.constraint_column_id")
}

pub(super) fn info(t: &TableRef) -> String {
    let s = db(t);
    let name = t.database.replace('\'', "''");
    format!("SELECT NULL, CONVERT(sysname, DATABASEPROPERTYEX(N'{name}', 'Collation')), CAST((SELECT SUM(p.rows) FROM {s}.partitions p WHERE p.object_id = OBJECT_ID(?) AND p.index_id IN (0, 1)) AS bigint)")
}

pub(super) fn references(t: &TableRef) -> String {
    let s = db(t);
    format!(
        "SELECT f.name, CASE WHEN o.schema_id = r.schema_id THEN o.name ELSE sc.name + '.' + o.name END, a.name, REPLACE(f.delete_referential_action_desc, '_', ' ') \
         FROM {s}.foreign_keys f JOIN {s}.tables o ON o.object_id = f.parent_object_id JOIN {s}.schemas sc ON sc.schema_id = o.schema_id \
         JOIN {s}.tables r ON r.object_id = f.referenced_object_id JOIN {s}.foreign_key_columns k ON k.constraint_object_id = f.object_id \
         JOIN {s}.columns a ON a.object_id = k.parent_object_id AND a.column_id = k.parent_column_id \
         WHERE f.referenced_object_id = OBJECT_ID(?) ORDER BY 2, f.name, k.constraint_column_id")
}

pub async fn defaults(s: &Session, t: &TableRef) -> DbResult<Defaults> {
    let sys = db(t);
    let sql = format!("SELECT c.name, d.name, d.definition FROM {sys}.default_constraints d JOIN {sys}.columns c ON c.object_id = d.parent_object_id AND c.column_id = d.parent_column_id WHERE d.parent_object_id = OBJECT_ID(?)");
    let rows = s.query_text(&catalog::stmt(Dialect::Mssql, &sql, vec![Param::Text(Dialect::Mssql.table(t))])).await?;
    Ok(rows.iter().map(|r| (value(r, 0).into(), (value(r, 1).into(), value(r, 2).into()))).collect())
}
