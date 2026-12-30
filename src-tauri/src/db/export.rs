//! Export baris ke CSV (RFC 4180), JSON (array objek), INSERT, tabel
//! Markdown, atau XLSX. Ditulis bertahap (streaming), satu baris per panggilan.

use super::sql::{float, render_literal, Dialect, Param};
use super::types::{CsvOptions, ExportFormat};
use super::xlsx::XlsxWriter;
use base64::Engine;
use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub struct Exporter<W: Write> {
    out: W,
    format: ExportFormat,
    dialect: Dialect,
    table: String,
    columns: Vec<String>,
    csv: CsvOptions,
    rows: u64,
    bytes: u64,
}

/// Teks yang sama dengan penanda NULL diberi kutip supaya tetap terbaca sebagai teks.
fn csv_field(s: &str, o: &CsvOptions) -> String {
    if s.contains([o.delimiter, '"', '\r', '\n']) || s.starts_with(' ') || s.ends_with(' ') || (!s.is_empty() && s == o.null_as) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Sel tabel Markdown: `|` di-escape, baris baru menjadi `<br>`.
fn md_field(s: &str) -> String {
    s.replace('\\', "\\\\").replace('|', "\\|").replace("\r\n", "<br>").replace(['\n', '\r'], "<br>")
}

/// Nama kembar diberi akhiran: `id, id, id_2, id` menjadi `id, id_3, id_2, id_4`.
/// Nama yang sudah ada tidak pernah dipakai ulang. Sama dengan `uniqueNames` di `exportText.ts`.
pub fn unique_names(names: &[String]) -> Vec<String> {
    let mut used: HashSet<String> = names.iter().cloned().collect();
    let mut seen = HashSet::new();
    names.iter().map(|name| {
        if seen.insert(name) {
            return name.clone();
        }
        let next = (2..).map(|n| format!("{name}_{n}")).find(|c| !used.contains(c)).unwrap();
        used.insert(next.clone());
        next
    }).collect()
}

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

impl<W: Write> Exporter<W> {
    /// `table` = nama tabel ter-quote untuk INSERT.
    pub fn new(out: W, format: ExportFormat, dialect: Dialect, table: String, columns: Vec<String>, csv: &CsvOptions) -> std::io::Result<Self> {
        // Satu objek JSON atau satu INSERT tidak bisa memuat dua kolom bernama sama.
        let columns = if matches!(format, ExportFormat::Json | ExportFormat::Insert) { unique_names(&columns) } else { columns };
        let mut e = Exporter { out, format, dialect, table, columns, csv: csv.clone(), rows: 0, bytes: 0 };
        match format {
            ExportFormat::Csv if !csv.header => {}
            ExportFormat::Csv => {
                let head = e.columns.iter().map(|c| csv_field(c, csv)).collect::<Vec<_>>().join(&csv.delimiter.to_string()) + "\r\n";
                e.put(&head)?;
            }
            ExportFormat::Json => e.put("[")?,
            ExportFormat::Insert => {}
            ExportFormat::Markdown => {
                let names: Vec<String> = e.columns.iter().map(|c| md_field(c)).collect();
                let head = format!("| {} |\n|{}\n", names.join(" | "), " --- |".repeat(names.len()));
                e.put(&head)?;
            }
            ExportFormat::Xlsx => return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "XLSX is written by FileExporter.")),
        }
        Ok(e)
    }

    pub(super) fn put(&mut self, s: &str) -> std::io::Result<()> {
        self.out.write_all(s.as_bytes())?;
        self.bytes += s.len() as u64;
        Ok(())
    }

    pub fn row(&mut self, values: &[Option<Param>]) -> std::io::Result<()> {
        let line = match self.format {
            ExportFormat::Csv => {
                let fields: Vec<String> = values
                    .iter()
                    .map(|v| match v {
                        None | Some(Param::Null) => self.csv.null_as.clone(),
                        Some(Param::Int(n)) => csv_field(&n.to_string(), &self.csv),
                        Some(Param::Float(f)) => csv_field(&float::text(*f), &self.csv),
                        Some(Param::Bool(b)) => b.to_string(),
                        Some(Param::Text(s)) => csv_field(s, &self.csv),
                        Some(Param::Bytes(b)) => b64(b),
                    })
                    .collect();
                fields.join(&self.csv.delimiter.to_string()) + "\r\n"
            }
            ExportFormat::Json => {
                // Ditulis manual: `serde_json::Map` mengurutkan kunci menurut abjad.
                let fields: Vec<String> = self.columns.iter().zip(values).map(|(c, v)| {
                    let j: serde_json::Value = match v {
                        None | Some(Param::Null) => serde_json::Value::Null,
                        Some(Param::Int(n)) => (*n).into(),
                        Some(Param::Float(f)) => serde_json::Number::from_f64(*f).map(serde_json::Value::Number).unwrap_or_else(|| float::text(*f).into()),
                        Some(Param::Bool(b)) => (*b).into(),
                        Some(Param::Text(s)) => s.clone().into(),
                        Some(Param::Bytes(b)) => b64(b).into(),
                    };
                    format!("{}:{}", serde_json::Value::from(c.as_str()), j)
                }).collect();
                let sep = if self.rows == 0 { "\n  " } else { ",\n  " };
                format!("{}{{{}}}", sep, fields.join(","))
            }
            ExportFormat::Insert => {
                let cols = self.columns.iter().map(|c| self.dialect.quote(c)).collect::<Vec<_>>().join(", ");
                let vals = values
                    .iter()
                    .map(|v| match v {
                        None => "NULL".to_string(),
                        Some(p) => render_literal(self.dialect, p),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("INSERT INTO {} ({}) VALUES ({});\n", self.table, cols, vals)
            }
            ExportFormat::Markdown => {
                let fields: Vec<String> = values
                    .iter()
                    .map(|v| match v {
                        None | Some(Param::Null) => "NULL".to_string(),
                        Some(Param::Int(n)) => n.to_string(),
                        Some(Param::Float(f)) => float::text(*f),
                        Some(Param::Bool(b)) => b.to_string(),
                        Some(Param::Text(s)) => md_field(s),
                        Some(Param::Bytes(b)) => b64(b),
                    })
                    .collect();
                format!("| {} |\n", fields.join(" | "))
            }
            ExportFormat::Xlsx => String::new(),
        };
        self.put(&line)?;
        self.rows += 1;
        Ok(())
    }

    /// Tutup format (kurung JSON) dan flush. Hasil: (baris, byte).
    pub fn finish(mut self) -> std::io::Result<(u64, u64)> {
        if self.format == ExportFormat::Json {
            let end = if self.rows == 0 { "]\n" } else { "\n]\n" };
            self.put(end)?;
        }
        self.out.flush()?;
        Ok((self.rows, self.bytes))
    }
}

enum Target {
    Text(Exporter<BufWriter<File>>),
    Xlsx(Box<XlsxWriter<BufWriter<File>>>),
}

/// File sementara milik satu export. `create_new` menolak nama yang sudah ada, jadi dua
/// export ke tujuan yang sama, atau file milik orang lain, tidak pernah saling menimpa.
fn part_file(path: &str) -> std::io::Result<(File, PathBuf)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    loop {
        let part = PathBuf::from(format!("{path}.{:x}-{}.kova-part", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        match OpenOptions::new().write(true).create_new(true).open(&part) {
            Ok(file) => return Ok((file, part)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Export ke file: format teks lewat `Exporter`, XLSX lewat `XlsxWriter`. Ditulis ke
/// file sementara di folder yang sama; file tujuan baru diganti setelah semuanya selesai,
/// jadi export yang gagal tidak meninggalkan file setengah jadi.
pub struct FileExporter {
    target: Option<Target>,
    part: PathBuf,
    path: PathBuf,
}

impl FileExporter {
    /// `table` = nama ter-quote untuk INSERT, `sheet` = nama polos untuk XLSX.
    pub fn create(path: &str, format: ExportFormat, dialect: Dialect, table: String, sheet: &str, columns: Vec<String>, csv: &CsvOptions) -> std::io::Result<Self> {
        let (file, part) = part_file(path)?;
        let mut me = FileExporter { target: None, part, path: Path::new(path).to_path_buf() };
        let out = BufWriter::new(file);
        me.target = Some(if format == ExportFormat::Xlsx {
            Target::Xlsx(Box::new(XlsxWriter::new(out, sheet, &columns)?))
        } else {
            Target::Text(Exporter::new(out, format, dialect, table, columns, csv)?)
        });
        Ok(me)
    }

    pub fn row(&mut self, values: &[Option<Param>]) -> std::io::Result<()> {
        match self.target.as_mut() {
            Some(Target::Text(e)) => e.row(values),
            Some(Target::Xlsx(w)) => w.row(values),
            None => Ok(()),
        }
    }

    /// Hasil: (baris, byte).
    pub fn finish(mut self) -> std::io::Result<(u64, u64)> {
        let rows = match self.target.take() {
            Some(Target::Text(e)) => e.finish()?.0,
            Some(Target::Xlsx(w)) => w.finish()?,
            None => 0,
        };
        std::fs::rename(&self.part, &self.path)?;
        Ok((rows, std::fs::metadata(&self.path)?.len()))
    }
}

impl Drop for FileExporter {
    fn drop(&mut self) {
        // Windows menolak menghapus file yang masih terbuka.
        drop(self.target.take());
        let _ = std::fs::remove_file(&self.part);
    }
}

/// Indeks baris terpilih menjadi penyaring; `None` berarti semua baris.
pub fn picked(rows: &Option<Vec<u64>>) -> impl Fn(u64) -> bool + '_ {
    move |i| rows.as_ref().is_none_or(|list| list.contains(&i))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Vec<Option<Param>>> {
        vec![
            vec![Some(Param::Int(1)), Some(Param::Text("plain".into())), None],
            vec![Some(Param::Int(2)), Some(Param::Text("has, comma \"and\" quote\nnewline".into())), Some(Param::Bytes(vec![1, 2, 3]))],
        ]
    }

    fn run(format: ExportFormat, d: Dialect) -> (String, u64, u64) {
        run_with(format, d, &CsvOptions::default())
    }

    fn run_with(format: ExportFormat, d: Dialect, csv: &CsvOptions) -> (String, u64, u64) {
        let mut buf = Vec::new();
        let mut e = Exporter::new(&mut buf, format, d, d.quote("items"), vec!["id".into(), "note".into(), "blob".into()], csv).unwrap();
        for r in sample() {
            e.row(&r).unwrap();
        }
        let (rows, bytes) = e.finish().unwrap();
        (String::from_utf8(buf).unwrap(), rows, bytes)
    }

    #[test]
    fn csv_is_rfc4180() {
        let (s, rows, bytes) = run(ExportFormat::Csv, Dialect::Sqlite);
        assert_eq!(s, "id,note,blob\r\n1,plain,\r\n2,\"has, comma \"\"and\"\" quote\nnewline\",AQID\r\n");
        assert_eq!(rows, 2);
        assert_eq!(bytes, s.len() as u64);
    }

    #[test]
    fn csv_options_change_delimiter_header_and_null() {
        let o = CsvOptions { delimiter: ';', header: false, null_as: "plain".into() };
        let (s, rows, _) = run_with(ExportFormat::Csv, Dialect::Sqlite, &o);
        assert_eq!(s, "1;\"plain\";plain\r\n2;\"has, comma \"\"and\"\" quote\nnewline\";AQID\r\n");
        assert_eq!(rows, 2);
        let old: CsvOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(old, CsvOptions::default());
    }

    #[test]
    fn duplicate_names_get_a_free_suffix() {
        let u = |v: &[&str]| unique_names(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(u(&["id", "id", "id_2", "id"]), ["id", "id_3", "id_2", "id_4"]);
        assert_eq!(u(&["id", "name"]), ["id", "name"]);
        assert_eq!(u(&["", ""]), ["", "_2"]);
    }

    #[test]
    fn json_keeps_every_column_in_order() {
        let mut buf = Vec::new();
        let mut e = Exporter::new(&mut buf, ExportFormat::Json, Dialect::Sqlite, "x".into(), vec!["z".into(), "id".into(), "id".into()], &CsvOptions::default()).unwrap();
        e.row(&[Some(Param::Int(1)), Some(Param::Int(2)), Some(Param::Int(3))]).unwrap();
        e.finish().unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), "[\n  {\"z\":1,\"id\":2,\"id_2\":3}\n]\n");
    }

    #[test]
    fn a_failed_export_leaves_the_old_file_alone() {
        let dir = std::env::temp_dir().join(format!("kova-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.csv");
        std::fs::write(&path, "old").unwrap();
        let start = || FileExporter::create(&path.to_string_lossy(), ExportFormat::Csv, Dialect::Sqlite, "x".into(), "x", vec!["a".into()], &CsvOptions::default()).unwrap();
        let mut e = start();
        e.row(&[Some(Param::Int(1))]).unwrap();
        drop(e);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(start().finish().unwrap(), (0, 3));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a\r\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_exports_to_the_same_file_do_not_mix() {
        let dir = std::env::temp_dir().join(format!("kova-export-two-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.csv");
        // File orang lain dengan nama sementara versi lama tidak boleh tersentuh.
        let other = dir.join("out.csv.kova-part");
        std::fs::write(&other, "mine").unwrap();
        let csv = CsvOptions { header: false, ..Default::default() };
        let start = || FileExporter::create(&path.to_string_lossy(), ExportFormat::Csv, Dialect::Sqlite, "x".into(), "x", vec!["a".into()], &csv).unwrap();
        let (mut a, mut b) = (start(), start());
        a.row(&[Some(Param::Text("AAAAAAAA".into()))]).unwrap();
        b.row(&[Some(Param::Text("BBB".into()))]).unwrap();
        a.finish().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "AAAAAAAA\r\n");
        b.finish().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "BBB\r\n");
        drop(start());
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn json_is_array_of_objects() {
        let (s, _, _) = run(ExportFormat::Json, Dialect::Sqlite);
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v[0]["id"], 1);
        assert_eq!(v[0]["blob"], serde_json::Value::Null);
        assert_eq!(v[1]["blob"], "AQID");
        let mut buf = Vec::new();
        let e = Exporter::new(&mut buf, ExportFormat::Json, Dialect::Sqlite, "x".into(), vec![], &CsvOptions::default()).unwrap();
        e.finish().unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&buf).unwrap(), serde_json::json!([]));
    }

    #[test]
    fn markdown_table() {
        let (s, rows, _) = run(ExportFormat::Markdown, Dialect::Sqlite);
        assert_eq!(s, "| id | note | blob |\n| --- | --- | --- |\n| 1 | plain | NULL |\n| 2 | has, comma \"and\" quote<br>newline | AQID |\n");
        assert_eq!(rows, 2);
        assert_eq!(md_field("a|b\\c\r\nd"), "a\\|b\\\\c<br>d");
    }

    #[test]
    fn picked_rows_filter() {
        let all = None;
        assert!(picked(&all)(7));
        let some = Some(vec![0, 2]);
        let f = picked(&some);
        assert!(f(0) && !f(1) && f(2));
    }

    #[test]
    fn file_exporter_writes_xlsx() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.xlsx").to_string_lossy().to_string();
        let mut e = FileExporter::create(&path, ExportFormat::Xlsx, Dialect::Mysql, Dialect::Mysql.quote("items"), "items", vec!["id".into()], &CsvOptions::default()).unwrap();
        e.row(&[Some(Param::Int(1))]).unwrap();
        let (rows, bytes) = e.finish().unwrap();
        assert_eq!(rows, 1);
        assert_eq!(bytes, std::fs::metadata(&path).unwrap().len());
        let book: calamine::Xlsx<_> = calamine::open_workbook(&path).unwrap();
        assert_eq!(calamine::Reader::sheet_names(&book), vec!["items".to_string()]);
    }

    #[test]
    fn insert_statements() {
        let (s, _, _) = run(ExportFormat::Insert, Dialect::Mysql);
        assert_eq!(
            s,
            "INSERT INTO `items` (`id`, `note`, `blob`) VALUES (1, 'plain', NULL);\nINSERT INTO `items` (`id`, `note`, `blob`) VALUES (2, 'has, comma \"and\" quote\nnewline', X'010203');\n"
        );
    }
}
