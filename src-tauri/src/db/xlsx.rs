//! Export ke XLSX satu sheet (KD-D4). Ditulis bertahap: bagian kecil workbook
//! lebih dulu, lalu sheet dialirkan baris demi baris ke dalam zip.

use super::sql::Param;
use base64::Engine;
use std::io::{Seek, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DOC_RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// Batas isi satu sel di Excel.
const CELL_LIMIT: usize = 32_767;

pub struct XlsxWriter<W: Write + Seek> {
    zip: ZipWriter<W>,
    row: u64,
}

/// Escape XML dan buang karakter kontrol yang tidak sah di XML 1.0.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars().take(CELL_LIMIT) {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(ch),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

/// Kolom 0 = A, 25 = Z, 26 = AA.
fn column_name(mut index: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

/// Nama sheet: maksimal 31 karakter, tanpa `[]:*?/\`.
fn sheet_name(table: &str) -> String {
    let clean: String = table.chars().map(|c| if "[]:*?/\\".contains(c) { '_' } else { c }).take(31).collect();
    if clean.trim().is_empty() { "Sheet1".into() } else { clean }
}

fn text_cell(reference: &str, s: &str) -> String {
    format!(r#"<c r="{reference}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#, escape(s))
}

impl<W: Write + Seek> XlsxWriter<W> {
    pub fn new(out: W, table: &str, columns: &[String]) -> std::io::Result<Self> {
        let mut zip = ZipWriter::new(out);
        let small = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let parts = [
            (
                "[Content_Types].xml",
                    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#
                    .to_string(),
            ),
            (
                "_rels/.rels",
                format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{DOC_RELS}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#),
            ),
            (
                "xl/workbook.xml",
                format!(
                    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="{MAIN}" xmlns:r="{DOC_RELS}"><sheets><sheet name="{}" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
                    escape(&sheet_name(table))
                ),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{DOC_RELS}/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#),
            ),
        ];
        for (name, body) in parts {
            zip.start_file(name, small)?;
            zip.write_all(body.as_bytes())?;
        }
        zip.start_file("xl/worksheets/sheet1.xml", small.large_file(true))?;
        zip.write_all(format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="{MAIN}"><sheetData>"#).as_bytes())?;
        let mut writer = XlsxWriter { zip, row: 0 };
        let header: String = columns.iter().enumerate().map(|(i, c)| text_cell(&format!("{}1", column_name(i)), c)).collect();
        writer.put_row(&header)?;
        Ok(writer)
    }

    fn put_row(&mut self, cells: &str) -> std::io::Result<()> {
        self.row += 1;
        write!(self.zip, r#"<row r="{}">{}</row>"#, self.row, cells)
    }

    /// NULL menjadi sel kosong. Biner ditulis sebagai base64.
    pub fn row(&mut self, values: &[Option<Param>]) -> std::io::Result<()> {
        let line = self.row + 1;
        let mut cells = String::new();
        for (i, v) in values.iter().enumerate() {
            let reference = format!("{}{}", column_name(i), line);
            match v {
                None | Some(Param::Null) => {}
                Some(Param::Int(n)) => cells.push_str(&format!(r#"<c r="{reference}"><v>{n}</v></c>"#)),
                Some(Param::Float(f)) if f.is_finite() => cells.push_str(&format!(r#"<c r="{reference}"><v>{f}</v></c>"#)),
                Some(Param::Float(f)) => cells.push_str(&text_cell(&reference, &crate::db::sql::float::text(*f))),
                Some(Param::Bool(b)) => cells.push_str(&format!(r#"<c r="{reference}" t="b"><v>{}</v></c>"#, u8::from(*b))),
                Some(Param::Text(s)) => cells.push_str(&text_cell(&reference, s)),
                Some(Param::Bytes(b)) => cells.push_str(&text_cell(&reference, &base64::engine::general_purpose::STANDARD.encode(b))),
            }
        }
        self.put_row(&cells)
    }

    /// Jumlah baris data (tanpa header).
    pub fn finish(mut self) -> std::io::Result<u64> {
        self.zip.write_all(b"</sheetData></worksheet>")?;
        self.zip.finish()?.flush()?;
        Ok(self.row.saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use calamine::{Data, Reader, Xlsx};

    #[test]
    fn names_columns_and_sheets() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(701), "ZZ");
        assert_eq!(column_name(702), "AAA");
        assert_eq!(sheet_name("a/b:c"), "a_b_c");
        assert_eq!(sheet_name(""), "Sheet1");
        assert_eq!(sheet_name(&"x".repeat(40)).len(), 31);
        assert_eq!(escape("a<b & \u{1}c"), "a&lt;b &amp; c");
    }

    #[test]
    fn writes_a_workbook_that_reads_back() {
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut w = XlsxWriter::new(&mut buf, "invoices", &["id".into(), "note".into(), "paid".into(), "blob".into()]).unwrap();
        w.row(&[Some(Param::Int(1)), Some(Param::Text("a < b & \"c\"\nline".into())), Some(Param::Bool(true)), None]).unwrap();
        w.row(&[Some(Param::Float(12.5)), None, Some(Param::Bool(false)), Some(Param::Bytes(vec![1, 2, 3]))]).unwrap();
        assert_eq!(w.finish().unwrap(), 2);
        buf.set_position(0);
        let mut book: Xlsx<_> = Xlsx::new(buf).unwrap();
        assert_eq!(book.sheet_names(), vec!["invoices".to_string()]);
        let range = book.worksheet_range("invoices").unwrap();
        let rows: Vec<Vec<Data>> = range.rows().map(|r| r.to_vec()).collect();
        assert_eq!(rows[0][1], Data::String("note".into()));
        assert_eq!(rows[1][0], Data::Float(1.0));
        assert_eq!(rows[1][1], Data::String("a < b & \"c\"\nline".into()));
        assert_eq!(rows[1][2], Data::Bool(true));
        assert_eq!(rows[2][0], Data::Float(12.5));
        assert_eq!(rows[2][1], Data::Empty);
        assert_eq!(rows[2][3], Data::String("AQID".into()));
    }
}
