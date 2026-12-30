use super::*;

// Objek

#[tauri::command]
pub async fn db_tree(app: AppHandle, state: State<'_, DbState>, id: String, path: Vec<String>) -> DbResult<Vec<TreeNode>> {
    read(&app, &state, &id, |s| {
        let path = path.clone();
        async move {
            if s.conn.kind == DbKind::Mongodb { crate::db::mongo_browser::tree(&s, &path).await }
            else if s.conn.kind == DbKind::Redis { crate::db::redis_databases::tree(&s).await }
            else { catalog::tree(&s, &path).await }
        }
    })
    .await
}

/// Ukuran dan jumlah index tabel untuk ringkasan database (KD-O1).
#[tauri::command]
pub async fn db_table_stats(app: AppHandle, state: State<'_, DbState>, id: String, path: Vec<String>) -> DbResult<Vec<catalog::TableStat>> {
    read(&app, &state, &id, |s| {
        let path = path.clone();
        async move { catalog::table_stats(&s, &path).await }
    })
    .await
}

#[tauri::command]
pub async fn db_search_objects(app: AppHandle, state: State<'_, DbState>, id: String, query: String) -> DbResult<Vec<ObjectHit>> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    read(&app, &state, &id, |s| {
        let q = query.clone();
        async move { catalog::search(&s, &q).await }
    })
    .await
}

#[tauri::command]
pub async fn db_ddl(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef) -> DbResult<String> {
    read_in(&app, &state, &id, &table.database, |s| {
        let t = table.clone();
        async move { catalog::ddl(&s, &t).await }
    })
    .await
}

#[tauri::command]
pub async fn db_truncate(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef) -> DbResult<()> {
    write(&app, &state, &id, table.database.clone(), |s| async move {
        let d = s.dialect()?;
        if table.kind == "view" {
            return Err(DbError::new(DbErrorKind::Sql, "A view cannot be emptied."));
        }
        let sql = match d {
            Dialect::Sqlite => format!("DELETE FROM {}", d.table(&table)),
            _ => format!("TRUNCATE TABLE {}", d.table(&table)),
        };
        s.execute_raw(&sql).await
    })
    .await
}

#[tauri::command]
pub async fn db_drop(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef) -> DbResult<()> {
    write(&app, &state, &id, table.database.clone(), |s| async move {
        let d = s.dialect()?;
        let kw = if table.kind == "view" { "VIEW" } else { "TABLE" };
        s.execute_raw(&format!("DROP {} {}", kw, d.table(&table))).await
    })
    .await
}

// Data

#[tauri::command]
pub async fn db_rows(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, query: RowsQuery) -> DbResult<RowsPage> {
    if let Some(search) = &query.search {
        crate::db::search_filter::parse(&search.text)?;
        let job = search.key.as_deref().map(|key| query_commands::QueryJob::start(&state, key)).transpose()?;
        let stop = job.as_ref().map(|job| job.stop.clone()).unwrap_or_default();
        let s = query_commands::query_session(&app, &state, &id, &table.database).await?;
        return page_with_stop(&s, &table, &query, stop).await;
    }
    read_in(&app, &state, &id, &table.database, |s| {
        let (table, query) = (table.clone(), query.clone());
        async move { rows_page(&s, &table, &query).await }
    })
    .await
}

pub async fn rows_page(s: &Session, table: &TableRef, query: &RowsQuery) -> DbResult<RowsPage> {
    page_with_stop(s, table, query, Arc::default()).await
}

async fn page_with_stop(s: &Session, table: &TableRef, query: &RowsQuery, stop: Arc<crate::db::query::Stop>) -> DbResult<RowsPage> {
    let t0 = Instant::now();
    let d = s.dialect()?;
    let cols = table_columns(s, table).await?;
    let limit = query.limit.clamp(1, sql::MAX_LIMIT);
    let (stmt, display) = sql::select_rows(d, table, &cols, query, limit, query.offset)?;
    let classes: Vec<ValueClass> = cols.iter().map(|c| c.class).collect();
    let count = sql::count_rows_capped(d, table, &cols, query)?;
    let (rows, count) = if query.search.is_some() {
        let rows = s.search_read(&stmt, &classes, stop.clone(), None).await?;
        (rows, s.search_read(&count, &[], stop, None).await?)
    } else {
        (s.query(&stmt, Some(&classes)).await?, s.query(&count, None).await?)
    };
    let total = count.rows.first().and_then(|r| match r.first()?.as_ref()? {
        sql::Param::Int(n) => u64::try_from(*n).ok(),
        sql::Param::Text(n) => n.parse().ok(),
        _ => None,
    }).filter(|n| *n <= sql::COUNT_CAP);
    let ro = read_only_reason(table, &cols);
    let marks = rows.rows.iter().map(|r| mark(r)).collect();
    Ok(RowsPage {
        marks,
        columns: cols.iter().map(|c| c.to_column(ro.is_none())).collect(),
        rows: rows.rows.into_iter().map(|r| r.into_iter().map(|v| session::to_cell(v, true)).collect()).collect(),
        total,
        read_only_reason: ro,
        ms: t0.elapsed().as_millis() as u64,
        sql: display,
    })
}

#[tauri::command]
pub async fn db_cell(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, key: Key, column: String) -> DbResult<CellFull> {
    read_in(&app, &state, &id, &table.database, |s| {
        let (table, key, column) = (table.clone(), key.clone(), column.clone());
        async move { cell_full(&s, &table, &key, &column).await }
    })
    .await
}

pub async fn cell_full(s: &Session, table: &TableRef, key: &Key, column: &str) -> DbResult<CellFull> {
    let d = s.dialect()?;
    let cols = table_columns(s, table).await?;
    let class = cols.iter().find(|c| c.name == column).map(|c| c.class);
    let stmt = sql::select_cell(d, table, &cols, key, column)?;
    let r = s.query(&stmt, class.map(|c| vec![c]).as_deref()).await?;
    if r.rows.len() != 1 {
        return Err(DbError::new(DbErrorKind::NotFound, "This row was changed or removed; reload the table."));
    }
    let v = r.rows.into_iter().next().and_then(|row| row.into_iter().next()).flatten();
    Ok(match v {
        None | Some(sql::Param::Null) => CellFull { text: None, base64: None, length: 0 },
        Some(sql::Param::Bytes(b)) => CellFull { length: b.len() as u64, base64: Some(base64::engine::general_purpose::STANDARD.encode(&b)), text: None },
        Some(sql::Param::Text(t)) => CellFull { length: t.chars().count() as u64, text: Some(t), base64: None },
        Some(sql::Param::Int(n)) => text_full(n.to_string()),
        Some(sql::Param::Float(f)) => text_full(sql::float::text(f)),
        Some(sql::Param::Bool(b)) => text_full(b.to_string()),
    })
}

fn text_full(t: String) -> CellFull {
    CellFull { length: t.chars().count() as u64, text: Some(t), base64: None }
}

async fn change_stmts(s: &Session, table: &TableRef, changes: &[Change]) -> DbResult<Vec<sql::Stmt>> {
    let d = s.dialect()?;
    if table.kind == "view" {
        return Err(DbError::new(DbErrorKind::Sql, "Views are read-only."));
    }
    let cols = table_columns(s, table).await?;
    changes.iter().map(|c| sql::change_stmt(d, table, &cols, c)).collect()
}

#[tauri::command]
pub async fn db_preview_changes(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, changes: Vec<Change>) -> DbResult<Vec<String>> {
    read_in(&app, &state, &id, &table.database, |s| {
        let (table, changes) = (table.clone(), changes.clone());
        async move { Ok(change_stmts(&s, &table, &changes).await?.into_iter().map(|x| x.display + ";").collect()) }
    })
    .await
}

#[tauri::command]
pub async fn db_apply_changes(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, changes: Vec<Change>) -> DbResult<ApplyResult> {
    write(&app, &state, &id, table.database.clone(), |s| async move { apply_changes(&s, &table, &changes).await }).await
}

pub async fn apply_changes(s: &Session, table: &TableRef, changes: &[Change]) -> DbResult<ApplyResult> {
    let t0 = Instant::now();
    let stmts: Vec<(sql::Stmt, bool)> = change_stmts(s, table, changes).await?.into_iter().map(|x| (x, true)).collect();
    let n = stmts.len() as u64;
    let affected = s.transaction(&stmts).await?;
    Ok(ApplyResult { affected, ms: t0.elapsed().as_millis() as u64, statements: n })
}

#[tauri::command]
pub async fn db_export(app: AppHandle, state: State<'_, DbState>, id: String, table: TableRef, options: ExportOptions) -> DbResult<ExportResult> {
    read_in(&app, &state, &id, &table.database, |s| {
        let (table, options) = (table.clone(), options.clone());
        async move { export(&s, &table, &options).await }
    })
    .await
}

pub const EXPORT_PAGE: u64 = 2000;
/// Tanpa primary key tidak ada urutan tetap antar halaman, jadi dibaca sekali sampai batas ini.
pub const EXPORT_UNKEYED: u64 = 20_000;

/// Sidik jari isi lengkap satu baris, sebelum teks panjang dan biner dipotong untuk grid.
/// Tiap nilai ditulis sebagai jenis, panjang, lalu byte aslinya. JSON tidak dipakai karena
/// Infinity, -Infinity, dan NaN menjadi null yang sama di sana.
fn mark(row: &[Option<sql::Param>]) -> String {
    use sha2::{Digest, Sha256};
    use sql::Param::*;
    let mut h = Sha256::new();
    let mut put = |kind: u8, bytes: &[u8]| {
        h.update([kind]);
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(bytes);
    };
    for v in row {
        match v {
            None => put(0, &[]),
            Some(Null) => put(1, &[]),
            Some(Int(n)) => put(2, &n.to_le_bytes()),
            Some(Float(f)) => put(3, &f.to_bits().to_le_bytes()),
            Some(Bool(b)) => put(4, &[*b as u8]),
            Some(Text(s)) => put(5, s.as_bytes()),
            Some(Bytes(b)) => put(6, b),
        }
    }
    h.finalize().iter().take(12).map(|b| format!("{b:02x}")).collect()
}

/// Baris halaman untuk Export. SELECT-nya sama dengan grid, termasuk kolomnya: tanpa
/// urutan tetap, SELECT dengan kolom lain bisa memakai index lain dan urutan lain.
/// Baris dikenali dari isinya, jadi yang bergeser tetap benar dan yang berubah ditolak.
async fn page_rows(s: &Session, table: &TableRef, cols: &[ColumnMeta], o: &ExportOptions) -> DbResult<Vec<Vec<Option<sql::Param>>>> {
    let limit = o.query.limit.clamp(1, sql::MAX_LIMIT);
    let (stmt, _) = sql::select_rows(s.dialect()?, table, cols, &o.query, limit, o.query.offset)?;
    let classes: Vec<ValueClass> = cols.iter().map(|c| c.class).collect();
    let rows = s.query(&stmt, Some(&classes)).await?.rows;
    let Some(marks) = &o.marks else { return Ok(rows) };
    let mut found: HashMap<String, Vec<Vec<Option<sql::Param>>>> = HashMap::new();
    for row in rows {
        found.entry(mark(&row)).or_default().push(row);
    }
    marks
        .iter()
        .map(|m| found.get_mut(m).and_then(Vec::pop).ok_or_else(|| DbError::new(DbErrorKind::NotFound, "Some of these rows changed after the grid was loaded. Refresh the grid and export again.")))
        .collect()
}

/// Posisi kolom yang diminta, sesuai urutannya. Nama yang tidak ada ditolak, bukan dilewati.
fn chosen(cols: &[ColumnMeta], names: &Option<Vec<String>>) -> DbResult<Vec<usize>> {
    let Some(names) = names else { return Ok((0..cols.len()).collect()) };
    if names.is_empty() {
        return Err(DbError::new(DbErrorKind::Unsupported, "Select at least one column to export."));
    }
    names
        .iter()
        .map(|n| cols.iter().position(|c| &c.name == n).ok_or_else(|| DbError::new(DbErrorKind::NotFound, format!("The column {n} is no longer in this table. Refresh it and export again."))))
        .collect()
}

pub async fn export(s: &Session, table: &TableRef, o: &ExportOptions) -> DbResult<ExportResult> {
    let d = s.dialect()?;
    let cols = table_columns(s, table).await?;
    let at = chosen(&cols, &o.columns)?;
    let pick: Vec<ColumnMeta> = at.iter().map(|&i| cols[i].clone()).collect();
    let classes: Vec<ValueClass> = pick.iter().map(|c| c.class).collect();
    let io = |e: std::io::Error| other("The export file could not be written.", e);
    let mut ex = FileExporter::create(&o.path, o.format, d, d.table(table), &table.name, pick.iter().map(|c| c.name.clone()).collect(), &o.csv).map_err(io)?;
    let keyed = cols.iter().any(|c| c.primary_key);
    let mut stable = true;
    if o.scope == "all" {
        let page = if keyed { EXPORT_PAGE } else { EXPORT_UNKEYED };
        let mut offset = 0;
        loop {
            let (stmt, _) = sql::select_columns(d, table, &cols, &pick, &o.query, page, offset)?;
            let r = s.query(&stmt, Some(&classes)).await?;
            stable &= keyed || offset == 0 || r.rows.is_empty();
            for row in &r.rows {
                ex.row(row).map_err(io)?;
            }
            if (r.rows.len() as u64) < page {
                break;
            }
            offset += page;
        }
    } else {
        for row in page_rows(s, table, &cols, o).await? {
            let row: Vec<_> = at.iter().map(|&i| row[i].clone()).collect();
            ex.row(&row).map_err(io)?;
        }
    }
    let (rows, bytes) = ex.finish().map_err(io)?;
    Ok(ExportResult { rows, bytes, path: o.path.clone(), stable })
}

#[cfg(test)]
mod tests {
    use super::mark;
    use crate::db::sql::Param;

    /// CR-146-10: JSON menulis Infinity, -Infinity, dan NaN sebagai null yang sama.
    #[test]
    fn marks_tell_every_value_apart() {
        let rows: Vec<Vec<Option<Param>>> = vec![
            vec![None],
            vec![Some(Param::Null)],
            vec![Some(Param::Float(f64::INFINITY))],
            vec![Some(Param::Float(f64::NEG_INFINITY))],
            vec![Some(Param::Float(f64::NAN))],
            vec![Some(Param::Float(1.0))],
            vec![Some(Param::Float(1.5))],
            vec![Some(Param::Int(1))],
            vec![Some(Param::Bool(true))],
            vec![Some(Param::Text("1".into()))],
            vec![Some(Param::Bytes(b"1".to_vec()))],
            // Batas antar kolom ikut dihitung.
            vec![Some(Param::Text("ab".into())), Some(Param::Text("c".into()))],
            vec![Some(Param::Text("a".into())), Some(Param::Text("bc".into()))],
        ];
        for (i, a) in rows.iter().enumerate() {
            assert_eq!(mark(a), mark(&a.clone()));
            for b in &rows[i + 1..] {
                assert_ne!(mark(a), mark(b), "{a:?} dan {b:?}");
            }
        }
    }
}
