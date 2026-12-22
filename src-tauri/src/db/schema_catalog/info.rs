//! Header editor struktur: engine, collation, perkiraan baris, dan tabel lain
//! yang menunjuk ke tabel ini.

use super::*;

pub async fn info(s: &Session, t: &TableRef) -> DbResult<TableInfo> {
    let (head, refs) = tokio::try_join!(
        metadata(s, t,
            "SELECT ENGINE, TABLE_COLLATION, CAST(TABLE_ROWS AS CHAR) FROM information_schema.TABLES WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?",
            "SELECT NULL::text, NULL::text, CASE WHEN c.reltuples < 0 THEN NULL ELSE c.reltuples::bigint::text END FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ? AND c.relname = ?",
            "SELECT NULL, NULL, NULL WHERE ? IS NOT NULL", mssql::info),
        metadata(s, t,
            "SELECT k.CONSTRAINT_NAME, CASE WHEN k.TABLE_SCHEMA = k.REFERENCED_TABLE_SCHEMA THEN k.TABLE_NAME ELSE CONCAT(k.TABLE_SCHEMA, '.', k.TABLE_NAME) END, k.COLUMN_NAME, r.DELETE_RULE FROM information_schema.KEY_COLUMN_USAGE k JOIN information_schema.REFERENTIAL_CONSTRAINTS r ON r.CONSTRAINT_SCHEMA = k.CONSTRAINT_SCHEMA AND r.CONSTRAINT_NAME = k.CONSTRAINT_NAME AND r.TABLE_NAME = k.TABLE_NAME WHERE k.REFERENCED_TABLE_SCHEMA = ? AND k.REFERENCED_TABLE_NAME = ? ORDER BY 2, k.CONSTRAINT_NAME, k.ORDINAL_POSITION",
            "SELECT fk.conname::text, CASE WHEN n.oid = tn.oid THEN c.relname::text ELSE n.nspname || '.' || c.relname END, a.attname::text, fk.confdeltype::text FROM pg_constraint fk JOIN pg_class c ON c.oid = fk.conrelid JOIN pg_namespace n ON n.oid = c.relnamespace JOIN pg_class tc ON tc.oid = fk.confrelid JOIN pg_namespace tn ON tn.oid = tc.relnamespace CROSS JOIN LATERAL unnest(fk.conkey) WITH ORDINALITY k(num, ord) JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.num WHERE fk.contype = 'f' AND n.nspname IS NOT NULL AND tn.nspname = ? AND tc.relname = ? ORDER BY 2, fk.conname, k.ord",
            "SELECT m.name || f.id, m.name, f.\"from\", f.on_delete FROM sqlite_master m JOIN pragma_foreign_key_list(m.name) f WHERE m.type = 'table' AND lower(f.\"table\") = lower(?) ORDER BY m.name, f.id, f.seq",
            mssql::references))?;
    let pg = s.dialect()? == Dialect::Postgres;
    let mut referenced_by: Vec<(String, TableReference)> = vec![];
    for r in &refs {
        let key = format!("{}.{}", value(r, 1), value(r, 0));
        if referenced_by.last().is_none_or(|(k, _)| *k != key) {
            let on_delete = if pg { pg_action(value(r, 3)) } else { value(r, 3) };
            referenced_by.push((key, TableReference { table: value(r, 1).into(), columns: vec![], on_delete: on_delete.into() }));
        }
        if let Some((_, last)) = referenced_by.last_mut() { last.columns.push(value(r, 2).into()); }
    }
    let head = head.first();
    let text = |i: usize| head.and_then(|r| r.get(i).cloned().flatten()).filter(|v| !v.is_empty());
    Ok(TableInfo { engine: text(0), collation: text(1), rows: text(2).and_then(|n| n.parse().ok()), referenced_by: referenced_by.into_iter().map(|(_, r)| r).collect() })
}
