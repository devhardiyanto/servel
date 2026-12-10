//! Export baris ke CSV (RFC 4180), JSON (array objek), atau INSERT. Ditulis
//! bertahap (streaming), satu baris per panggilan.

use super::sql::{render_literal, Dialect, Param};
use super::types::ExportFormat;
use base64::Engine;
use std::io::Write;

pub struct Exporter<W: Write> {
    out: W,
    format: ExportFormat,
    dialect: Dialect,
    table: String,
    columns: Vec<String>,
    rows: u64,
    bytes: u64,
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\r', '\n']) || s.starts_with(' ') || s.ends_with(' ') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

impl<W: Write> Exporter<W> {
    /// `table` = nama tabel ter-quote untuk INSERT.
    pub fn new(out: W, format: ExportFormat, dialect: Dialect, table: String, columns: Vec<String>) -> std::io::Result<Self> {
        let mut e = Exporter { out, format, dialect, table, columns, rows: 0, bytes: 0 };
        match format {
            ExportFormat::Csv => {
                let head = e.columns.iter().map(|c| csv_field(c)).collect::<Vec<_>>().join(",") + "\r\n";
                e.put(&head)?;
            }
            ExportFormat::Json => e.put("[")?,
            ExportFormat::Insert => {}
        }
        Ok(e)
    }

    fn put(&mut self, s: &str) -> std::io::Result<()> {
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
                        None | Some(Param::Null) => String::new(),
                        Some(Param::Int(n)) => n.to_string(),
                        Some(Param::Float(f)) => f.to_string(),
                        Some(Param::Bool(b)) => b.to_string(),
                        Some(Param::Text(s)) => csv_field(s),
                        Some(Param::Bytes(b)) => b64(b),
                    })
                    .collect();
                fields.join(",") + "\r\n"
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
        let mut buf = Vec::new();
        let mut e = Exporter::new(&mut buf, format, d, d.quote("items"), vec!["id".into(), "note".into(), "blob".into()]).unwrap();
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
    fn json_is_array_of_objects() {
        let (s, _, _) = run(ExportFormat::Json, Dialect::Sqlite);
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v[0]["id"], 1);
        assert_eq!(v[0]["blob"], serde_json::Value::Null);
        assert_eq!(v[1]["blob"], "AQID");
        let mut buf = Vec::new();
        let e = Exporter::new(&mut buf, ExportFormat::Json, Dialect::Sqlite, "x".into(), vec![]).unwrap();
        e.finish().unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&buf).unwrap(), serde_json::json!([]));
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
