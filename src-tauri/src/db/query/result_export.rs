//! Tulis hasil query tersimpan ke file export (KD-D4).
use super::*;
use crate::db::export::{picked, FileExporter};
use std::path::Path;

impl StoredResult {
    /// `rows`: indeks baris hasil yang diekspor (baris terpilih); `None` = semua.
    /// `columns`: posisi kolom, karena hasil JOIN bisa punya nama kembar; `None` = semua.
    pub fn export(&self, path: &Path, format: ExportFormat, table: &str, rows: &Option<Vec<u64>>, csv: &CsvOptions, columns: &Option<Vec<usize>>) -> DbResult<()> {
        let Some(file) = &self.file else {
            return Err(DbError::new(DbErrorKind::Unsupported, "This statement has no result to export."));
        };
        let mut file = file.lock().map_err(io)?;
        file.data.seek(SeekFrom::Start(0)).map_err(io)?;
        let all = &self.result.columns;
        let pick = columns.clone().unwrap_or_else(|| (0..all.len()).collect());
        if pick.is_empty() || pick.iter().any(|&i| i >= all.len()) {
            return Err(DbError::new(DbErrorKind::Unsupported, "Select at least one column of this result to export."));
        }
        let columns = pick.iter().map(|&i| all[i].name.clone()).collect();
        let mut export = FileExporter::create(&path.to_string_lossy(), format, self.dialect, self.dialect.quote(table), table, columns, csv).map_err(io)?;
        let keep = picked(rows);
        for (i, line) in BufReader::new(file.data.get_mut()).lines().enumerate() {
            let line = line.map_err(io)?;
            if !keep(i as u64) {
                continue;
            }
            let row: QueryRow = serde_json::from_str(&line).map_err(io)?;
            let row: Vec<_> = pick.iter().map(|&i| row.get(i).cloned().flatten()).collect();
            export.row(&row).map_err(io)?;
        }
        export.finish().map_err(io)?;
        Ok(())
    }
}
