//! Export baris ke CSV (RFC 4180), JSON (array objek), INSERT, tabel
//! Markdown, atau XLSX. Ditulis bertahap (streaming), satu baris per panggilan.

use super::sql::{render_literal, Dialect, Param};
use super::types::{CsvOptions, ExportFormat};
use super::xlsx::XlsxWriter;
use base64::Engine;
use std::fs::File;
use std::io::{BufWriter, Write};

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

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

impl<W: Write> Exporter<W> {
    /// `table` = nama tabel ter-quote untuk INSERT.
    pub fn new(out: W, format: ExportFormat, dialect: Dialect, table: String, columns: Vec<String>, csv: &CsvOptions) -> std::io::Result<Self> {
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
                        Some(Param::Float(f)) => csv_field(&f.to_string(), &self.csv),
                        Some(Param::Bool(b)) => b.to_string(),
                        Some(Param::Text(s)) => csv_field(s, &self.csv),
                        Some(Param::Bytes(b)) => b64(b),
                    })
                    .collect();
                fields.join(&self.csv.delimiter.to_string()) + "\r\n"
            }
            ExportFormat::Json => {
                let mut obj = serde_json::Map::new();
                for (c, v) in self.columns.iter().zip(values) {
                    let j = match v {
                        None | Some(Param::Null) => serde_json::Value::Null,
                        Some(Param::Int(n)) => (*n).into(),
                        Some(Param::Float(f)) => serde_json::Number::from_f64(*f).map(serde_json::Value::Number).unwrap_or_else(|| f.to_string().into()),
                        Some(Param::Bool(b)) => (*b).into(),
                        Some(Param::Text(s)) => s.clone().into(),
                        Some(Param::Bytes(b)) => b64(b).into(),
                    };
                    obj.insert(c.clone(), j);
                }
                let sep = if self.rows == 0 { "\n  " } else { ",\n  " };
                format!("{}{}", sep, serde_json::Value::Object(obj))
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
                        Some(Param::Float(f)) => f.to_string(),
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

/// Export ke file: format teks lewat `Exporter`, XLSX lewat `XlsxWriter`.
pub enum FileExporter {
    Text(Exporter<BufWriter<File>>),
    Xlsx(Box<XlsxWriter<BufWriter<File>>>, String),
}

impl FileExporter {
    /// `table` = nama ter-quote untuk INSERT, `sheet` = nama polos untuk XLSX.
    pub fn create(path: &str, format: ExportFormat, dialect: Dialect, table: String, sheet: &str, columns: Vec<String>, csv: &CsvOptions) -> std::io::Result<Self> {
        let out = BufWriter::new(File::create(path)?);
        if format == ExportFormat::Xlsx {
            return Ok(FileExporter::Xlsx(Box::new(XlsxWriter::new(out, sheet, &columns)?), path.to_string()));
        }
        Ok(FileExporter::Text(Exporter::new(out, format, dialect, table, columns, csv)?))
    }

    pub fn row(&mut self, values: &[Option<Param>]) -> std::io::Result<()> {
        match self {
            FileExporter::Text(e) => e.row(values),
            FileExporter::Xlsx(w, _) => w.row(values),
        }
    }

    /// Hasil: (baris, byte).
    pub fn finish(self) -> std::io::Result<(u64, u64)> {
        match self {
            FileExporter::Text(e) => e.finish(),
            FileExporter::Xlsx(w, path) => {
                let rows = w.finish()?;
                Ok((rows, std::fs::metadata(path)?.len()))
            }
        }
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
