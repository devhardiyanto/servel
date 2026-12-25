use super::{catalog, session::Session, sql::{Dialect, Param}, types::*};

mod info;
pub mod mssql;
pub use info::info;

async fn metadata(s: &Session, t: &TableRef, mysql: &str, pg: &str, sqlite: &str, ms: fn(&TableRef) -> String) -> DbResult<Vec<Vec<Option<String>>>> {
    let d = s.dialect()?;
    let sys;
    let (sql, params) = match d {
        Dialect::Mysql => (mysql, vec![t.database.clone(), t.name.clone()]),
        Dialect::Postgres => (pg, vec![t.schema.as_deref().unwrap_or("public").into(), t.name.clone()]),
        Dialect::Sqlite => (sqlite, vec![t.name.clone()]),
        Dialect::Mssql => { sys = ms(t); (sys.as_str(), vec![d.table(t)]) }
    };
    s.query_text(&catalog::stmt(d, sql, params.into_iter().map(Param::Text).collect())).await
}

fn value(row: &[Option<String>], i: usize) -> &str { row.get(i).and_then(Option::as_deref).unwrap_or("") }

async fn columns(s: &Session, t: &TableRef) -> DbResult<Vec<SchemaColumn>> {
    let d = s.dialect()?;
    let mariadb = s.is_mariadb();
    let extras = metadata(s, t,
        "SELECT COLUMN_NAME, COLUMN_COMMENT, EXTRA FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?",
        "SELECT a.attname::text, col_description(c.oid, a.attnum), CASE WHEN a.attgenerated <> '' THEN 'generated' WHEN a.attidentity <> '' THEN 'identity' ELSE '' END FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname=? AND c.relname=? AND a.attnum>0 AND NOT a.attisdropped",
        "SELECT name, '', CASE WHEN hidden <> 0 THEN 'generated' ELSE '' END FROM pragma_table_xinfo(?)", mssql::columns).await?;
    let cols = catalog::columns(s, t).await?;
    Ok(cols.into_iter().map(|c| {
        let row = extras.iter().find(|row| value(row,0) == c.name);
        let extra = row.map(|r| value(r,2)).unwrap_or("").to_ascii_lowercase();
        // MariaDB melaporkan default sebagai ekspresi: `NULL`, `'open'`, `current_timestamp()`.
        let default = c.default.filter(|raw| !(mariadb && raw.eq_ignore_ascii_case("null"))).map(|raw| {
            if d == Dialect::Mssql { return super::schema::mssql::default_text(&raw); }
            if d != Dialect::Mysql || raw.eq_ignore_ascii_case("current_timestamp()") ||
                raw.eq_ignore_ascii_case("current_timestamp") || raw.parse::<f64>().is_ok() && !matches!(c.class, super::sql::ValueClass::Text | super::sql::ValueClass::CastText) ||
                mariadb && raw.starts_with('\'') {
                raw
            } else { format!("'{}'", raw.replace('\'', "''")) }
        });
        let generated = match d {
            Dialect::Mysql => ["virtual generated", "stored generated", "persistent generated"].iter().any(|g| extra.contains(g)),
            Dialect::Mssql => extra.contains("computed"),
            _ => extra.contains("generated"),
        };
        SchemaColumn { name: c.name, data_type: c.full_type, nullable: c.nullable, default,
            auto_increment: c.auto_increment, primary_key: c.primary_key,
            comment: row.map(|r| value(r,1)).unwrap_or("").into(),
            editable: !extra.contains("generated") && (d != Dialect::Mysql || extra.is_empty() || extra == "auto_increment"), generated }
    }).collect())
}

async fn indexes(s: &Session, t: &TableRef) -> DbResult<Vec<SchemaIndex>> {
    let rows = metadata(s, t,
        "SELECT INDEX_NAME, COLUMN_NAME, NON_UNIQUE, CASE WHEN INDEX_NAME <> 'PRIMARY' AND INDEX_TYPE='BTREE' AND SUB_PART IS NULL AND COLLATION='A' AND COLUMN_NAME IS NOT NULL THEN '1' ELSE '0' END FROM information_schema.STATISTICS WHERE TABLE_SCHEMA=? AND TABLE_NAME=? ORDER BY INDEX_NAME, SEQ_IN_INDEX",
        "SELECT idx.relname::text, a.attname::text, CASE WHEN i.indisunique THEN '0' ELSE '1' END, CASE WHEN i.indpred IS NULL AND i.indexprs IS NULL AND i.indnkeyatts=i.indnatts AND am.amname='btree' AND COALESCE(i.indoption[k.ord::int-1],0)=0 AND NOT EXISTS(SELECT 1 FROM pg_constraint cc WHERE cc.conindid=i.indexrelid) THEN '1' ELSE '0' END FROM pg_index i JOIN pg_class c ON c.oid=i.indrelid JOIN pg_namespace n ON n.oid=c.relnamespace JOIN pg_class idx ON idx.oid=i.indexrelid JOIN pg_am am ON idx.relam=am.oid CROSS JOIN LATERAL unnest(i.indkey) WITH ORDINALITY k(num,ord) LEFT JOIN pg_attribute a ON a.attrelid=c.oid AND a.attnum=k.num WHERE n.nspname=? AND c.relname=? ORDER BY idx.relname,k.ord",
        "SELECT l.name, x.name, CASE WHEN l.\"unique\"=1 THEN '0' ELSE '1' END, CASE WHEN l.origin='c' AND l.partial=0 AND x.cid>=0 AND x.\"desc\"=0 AND x.coll='BINARY' THEN '1' ELSE '0' END FROM pragma_index_list(?) l JOIN pragma_index_xinfo(l.name) x WHERE x.key=1 ORDER BY l.name,x.seqno", mssql::indexes).await?;
    let mut groups: Vec<SchemaIndex> = vec![];
    for r in rows {
        if groups.last().is_none_or(|g| g.name != value(&r,0)) {
            groups.push(SchemaIndex { name: value(&r,0).into(), columns: vec![], unique: value(&r,2)=="0", editable: true });
        }
        if let Some(g) = groups.last_mut() {
            g.columns.push(value(&r,1).into());
            g.editable &= value(&r,3) == "1" && !value(&r,1).is_empty();
        }
    }
    Ok(groups)
}

fn pg_action(code: &str) -> &'static str {
    match code { "a" => "NO ACTION", "r" => "RESTRICT", "c" => "CASCADE", "n" => "SET NULL", "d" => "SET DEFAULT", _ => "" }
}

async fn foreign_keys(s: &Session, t: &TableRef) -> DbResult<Vec<SchemaForeignKey>> {
    let d = s.dialect()?;
    let rows = metadata(s, t,
        "SELECT k.CONSTRAINT_NAME,k.COLUMN_NAME,k.REFERENCED_TABLE_SCHEMA,k.REFERENCED_TABLE_NAME,k.REFERENCED_COLUMN_NAME,r.UPDATE_RULE,r.DELETE_RULE,'1' FROM information_schema.KEY_COLUMN_USAGE k JOIN information_schema.REFERENTIAL_CONSTRAINTS r ON r.CONSTRAINT_SCHEMA=k.CONSTRAINT_SCHEMA AND r.CONSTRAINT_NAME=k.CONSTRAINT_NAME AND r.TABLE_NAME=k.TABLE_NAME WHERE k.TABLE_SCHEMA=? AND k.TABLE_NAME=? AND k.REFERENCED_TABLE_NAME IS NOT NULL ORDER BY k.CONSTRAINT_NAME,k.ORDINAL_POSITION",
        "SELECT fk.conname::text,a.attname::text,tn.nspname::text,tc.relname::text,ta.attname::text,fk.confupdtype::text,fk.confdeltype::text,CASE WHEN fk.condeferrable OR fk.confmatchtype<>'s' OR NOT fk.convalidated THEN '0' ELSE '1' END FROM pg_constraint fk JOIN pg_class c ON c.oid=fk.conrelid JOIN pg_namespace n ON n.oid=c.relnamespace JOIN pg_class tc ON tc.oid=fk.confrelid JOIN pg_namespace tn ON tn.oid=tc.relnamespace CROSS JOIN LATERAL unnest(fk.conkey,fk.confkey) WITH ORDINALITY k(src,dst,ord) JOIN pg_attribute a ON a.attrelid=c.oid AND a.attnum=k.src JOIN pg_attribute ta ON ta.attrelid=tc.oid AND ta.attnum=k.dst WHERE fk.contype='f' AND n.nspname=? AND c.relname=? ORDER BY fk.conname,k.ord",
        "SELECT 'fk_'||id,\"from\",NULL,\"table\",\"to\",on_update,on_delete,'0' FROM pragma_foreign_key_list(?) ORDER BY id,seq", mssql::foreign_keys).await?;
    let mut groups: Vec<SchemaForeignKey> = vec![];
    for r in rows {
        if groups.last().is_none_or(|g| g.name != value(&r,0)) {
            let action = |i| if d == Dialect::Postgres { pg_action(value(&r,i)).into() } else { value(&r,i).into() };
            groups.push(SchemaForeignKey { name: value(&r,0).into(), columns: vec![], target_schema: r[2].clone(),
                target_table: value(&r,3).into(), target_columns: vec![], on_update: action(5), on_delete: action(6), editable: value(&r,7)=="1" });
        }
        if let Some(g) = groups.last_mut() { g.columns.push(value(&r,1).into()); g.target_columns.push(value(&r,4).into()); }
    }
    Ok(groups)
}

pub async fn structure(s: &Session, t: &TableRef) -> DbResult<TableSchema> {
    let (columns, indexes, foreign_keys) = tokio::try_join!(columns(s,t), indexes(s,t), foreign_keys(s,t))?;
    if columns.is_empty() { return Err(DbError::new(DbErrorKind::NotFound, "This table has no visible columns.")); }
    Ok(TableSchema { columns, indexes, foreign_keys })
}

pub async fn diagram(s: &Session, database: &str) -> DbResult<Vec<DiagramTable>> {
    let schemas = if matches!(s.dialect()?, Dialect::Postgres | Dialect::Mssql) {
        catalog::tree(s, &[database.to_owned()]).await?.into_iter().map(|n| Some(n.name)).collect()
    } else { vec![None] };
    let mut tables = Vec::new();
    for schema in schemas {
        let mut path = vec![database.to_owned()];
        path.extend(schema.clone());
        path.push("tables".into());
        for node in catalog::tree(s, &path).await? {
            let table = TableRef { database: database.into(), schema: schema.clone(), name: node.name, kind: "table".into() };
            let (columns, foreign_keys) = tokio::try_join!(columns(s,&table), foreign_keys(s,&table))?;
            tables.push(DiagramTable { table, columns, foreign_keys });
        }
    }
    if s.dialect()? == Dialect::Sqlite {
        let pks: std::collections::HashMap<_,Vec<_>> = tables.iter().map(|t| (t.table.name.clone(),
            t.columns.iter().filter(|c| c.primary_key).map(|c| c.name.clone()).collect())).collect();
        for t in &mut tables {
            for fk in &mut t.foreign_keys {
                if fk.target_columns.iter().all(String::is_empty) {
                    if let Some(pk) = pks.get(&fk.target_table) { fk.target_columns.clone_from(pk); }
                }
            }
        }
    }
    Ok(tables)
}
