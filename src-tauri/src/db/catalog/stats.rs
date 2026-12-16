//! Ukuran dan jumlah index per tabel untuk ringkasan database (KD-O1).

use super::*;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableStat {
    pub name: String,
    /// Byte data + index; None bila server tidak menyediakan.
    pub bytes: Option<u64>,
    pub indexes: u64,
}

/// `path` sama dengan node ringkasan: MySQL `[db]`, Postgres `[db, schema]`, SQLite `[main]`.
pub fn stats_stmt(d: Dialect, path: &[String]) -> Option<Stmt> {
    let first = path.first()?;
    Some(match d {
        Dialect::Mysql => stmt(
            d,
            "SELECT t.TABLE_NAME, CAST(COALESCE(t.DATA_LENGTH, 0) + COALESCE(t.INDEX_LENGTH, 0) AS SIGNED), \
             (SELECT COUNT(DISTINCT s.INDEX_NAME) FROM information_schema.STATISTICS s WHERE s.TABLE_SCHEMA = t.TABLE_SCHEMA AND s.TABLE_NAME = t.TABLE_NAME) \
             FROM information_schema.TABLES t WHERE t.TABLE_SCHEMA = ? AND t.TABLE_TYPE = 'BASE TABLE' ORDER BY t.TABLE_NAME",
            vec![t(first)],
        ),
        Dialect::Postgres => stmt(
            d,
            "SELECT CAST(c.relname AS text), CAST(pg_total_relation_size(c.oid) AS text), \
             CAST((SELECT COUNT(*) FROM pg_index i WHERE i.indrelid = c.oid) AS text) \
             FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = ? AND c.relkind IN ('r','p') ORDER BY 1",
            vec![t(path.get(1)?)],
        ),
        Dialect::Sqlite => stmt(
            d,
            "SELECT m.name, NULL, (SELECT COUNT(*) FROM sqlite_master i WHERE i.type = 'index' AND i.tbl_name = m.name) \
             FROM sqlite_master m WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite_%' ORDER BY m.name",
            vec![],
        ),
        Dialect::Mssql => super::mssql::stats_sql(first, path.get(1)?),
    })
}

pub async fn table_stats(s: &Session, path: &[String]) -> DbResult<Vec<TableStat>> {
    let Some(q) = stats_stmt(s.dialect()?, path) else { return Ok(vec![]) };
    let rows = s.query_text(&q).await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let num = |i: usize| r.get(i).and_then(|v| v.as_deref()).and_then(|v| v.parse::<i64>().ok());
            TableStat { name: txt(&r[0]), bytes: num(1).filter(|n| *n >= 0).map(|n| n as u64), indexes: num(2).unwrap_or(0).max(0) as u64 }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_need_the_schema_on_postgres() {
        assert!(stats_stmt(Dialect::Postgres, &["acme".into()]).is_none());
        let q = stats_stmt(Dialect::Postgres, &["acme".into(), "public".into()]).unwrap();
        assert!(q.sql.contains("$1"));
        assert_eq!(q.params, vec![Param::Text("public".into())]);
        let q = stats_stmt(Dialect::Mysql, &["acme_shop".into()]).unwrap();
        assert_eq!(q.params, vec![Param::Text("acme_shop".into())]);
    }
}
