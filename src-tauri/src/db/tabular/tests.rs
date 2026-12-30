use super::*;
use super::conversion::{date, decimal};
#[test]
fn membaca_sheet_xlsx_yang_dipilih() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("impor.xlsx");
    let mut book = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    let entries = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#,
        ),
        (
            "xl/workbook.xml",
            r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Pertama" sheetId="1" r:id="rId1"/><sheet name="Kedua" sheetId="2" r:id="rId2"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#,
        ),
        (
            "xl/worksheets/sheet1.xml",
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#,
        ),
        (
            "xl/worksheets/sheet2.xml",
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="2"><c r="A2"><v>7.5</v></c></row></sheetData></worksheet>"#,
        ),
    ];
    for (name, xml) in entries {
        book.start_file(name, options).unwrap();
        book.write_all(xml.as_bytes()).unwrap();
    }
    book.finish().unwrap();
    let input = xlsx(
        &path,
        &ImportOptions {
            path: path.to_string_lossy().into(),
            sheet: Some("Kedua".into()),
            header: false,
            date_format: "iso".into(),
            decimal_format: "comma".into(),
            mapping: vec![],
        },
    )
    .unwrap();
    assert_eq!(input.sheets, vec!["Pertama", "Kedua"]);
    assert_eq!(input.rows[0].row, 2);
    assert_eq!(input.rows[0].values, vec!["7,5"]);
}

#[test]
fn validates_dates_and_decimal_grouping() {
    assert_eq!(date("29/02/2024", "dmy").unwrap(), "2024-02-29");
    assert_eq!(date("02/29/2024", "mdy").unwrap(), "2024-02-29");
    assert!(date("29/02/2025", "dmy").is_err());
    assert_eq!(decimal("1,200.50", "dot").unwrap(), "1200.50");
    assert_eq!(decimal("-1.200,50", "comma").unwrap(), "-1200.50");
    assert!(decimal("1.200,50", "dot").is_err());
    assert!(decimal("1.20,50", "comma").is_err());
}

/// CR-147-04: `enum` memuat "num", tetapi isinya teks.
#[test]
fn enum_mysql_menerima_nan_sebagai_teks() {
    use super::conversion::convert;
    use crate::db::sql::{Param, ValueClass};
    let col = |full: &str| ColumnMeta { name: "state".into(), full_type: full.into(), base: full.split('(').next().unwrap().into(), nullable: true, primary_key: false, auto_increment: false, default: None, class: ValueClass::Text };
    let opt = ImportOptions { path: String::new(), sheet: None, header: true, date_format: "iso".into(), decimal_format: "dot".into(), mapping: vec![] };
    let state = col("enum('NaN','Infinity')");
    assert_eq!(convert(Dialect::Mysql, &state, "NaN", &opt), Ok(Some(Param::Text("NaN".into()))));
    assert_eq!(convert(Dialect::Mysql, &state, "inf", &opt), Err("This value is not in the enum."));
    assert!(convert(Dialect::Mysql, &col("decimal(10,2)"), "NaN", &opt).unwrap_err().contains("do not support"));
}
