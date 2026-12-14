//! CSV/XLSX staging and locale-aware conversion. Validation finishes before
//! target transactions begin. Values are bound via the grid's SQL binder.
use super::{
    data_move, query, schema, schema_diff,
    sql::{ColumnMeta, Dialect, Stmt},
    types::*,
};
use calamine::{open_workbook, Data, DataType, Reader, Xlsx};
use std::collections::BTreeSet;
use std::path::Path;

const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_XLSX_EXPANDED: u128 = 192 * 1024 * 1024;
const MAX_ROWS: usize = 50_000;
const MAX_COLUMNS: usize = 512;

struct Input {
    sheets: Vec<String>,
    sheet: Option<String>,
    rows: Vec<ImportSample>,
}

fn limit(rows: usize, columns: usize) -> DbResult<()> {
    if rows > MAX_ROWS + 1 || columns > MAX_COLUMNS {
        return Err(schema::unsupported(
            "Import supports up to 50,000 rows and 512 columns per file or sheet.",
        ));
    }
    Ok(())
}

fn csv(path: &Path) -> DbResult<Input> {
    let mut csv = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_path(path)
        .map_err(query::io)?;
    let mut rows = Vec::new();
    for record in csv.records() {
        let record = record.map_err(query::io)?;
        limit(rows.len() + 1, record.len())?;
        let row = record
            .position()
            .map(|p| p.line() as usize)
            .unwrap_or(rows.len() + 1);
        rows.push(ImportSample {
            row,
            values: record.iter().map(str::to_owned).collect(),
        });
    }
    Ok(Input {
        sheets: vec![],
        sheet: None,
        rows,
    })
}

fn excel_text(cell: &Data, opt: &ImportOptions) -> String {
    if let Some(dt) = cell
        .as_datetime()
        .filter(|_| matches!(cell, Data::DateTime(_)))
    {
        let iso = dt.date().to_string();
        let parts = iso.split('-').collect::<Vec<_>>();
        let date = match (opt.date_format.as_str(), parts.as_slice()) {
            ("dmy", [y, m, d]) => format!("{d}/{m}/{y}"),
            ("mdy", [y, m, d]) => format!("{m}/{d}/{y}"),
            _ => iso,
        };
        let clock = dt.time().to_string();
        let clock = clock.split('.').next().unwrap_or(&clock);
        if clock == "00:00:00" {
            return date;
        }
        return format!("{date} {clock}");
    }
    if let Data::Float(n) = cell {
        let text = n.to_string();
        return if opt.decimal_format == "comma" {
            text.replace('.', ",")
        } else {
            text
        };
    }
    cell.to_string()
}

fn xlsx(path: &Path, opt: &ImportOptions) -> DbResult<Input> {
    let file = std::fs::File::open(path).map_err(query::io)?;
    let archive = zip::ZipArchive::new(file).map_err(query::io)?;
    if archive.file_names().count() > 4096
        || archive
            .decompressed_size()
            .is_none_or(|n| n > MAX_XLSX_EXPANDED)
    {
        return Err(schema::unsupported(
            "This workbook exceeds the unpacked size limit.",
        ));
    }
    let mut book: Xlsx<_> = open_workbook(path).map_err(query::io)?;
    let sheets = book.sheet_names().to_vec();
    let sheet = opt.sheet.as_ref().or_else(|| sheets.first()).cloned();
    let mut rows = Vec::new();
    if let Some(name) = &sheet {
        let data = book.worksheet_range(name).map_err(query::io)?;
        limit(data.height(), data.width())?;
        let first = data.start().map(|(r, _)| r as usize + 1).unwrap_or(1);
        rows = data
            .rows()
            .enumerate()
            .map(|(i, row)| ImportSample {
                row: first + i,
                values: row.iter().map(|v| excel_text(v, opt)).collect(),
            })
            .collect();
    }
    Ok(Input {
        sheets,
        sheet,
        rows,
    })
}

mod conversion;
use conversion::convert;

pub struct Prepared {
    pub review: ImportReview,
    pub statements: Vec<(Stmt, bool)>,
    pub rejected: Vec<(ImportIssue, Vec<String>)>,
}

pub fn prepare(
    table: &TableRef,
    cols: &[ColumnMeta],
    dialect: Dialect,
    opt: &ImportOptions,
) -> DbResult<Prepared> {
    let path = Path::new(&opt.path);
    if std::fs::metadata(path).map_err(query::io)?.len() > MAX_FILE {
        return Err(schema::unsupported("Import supports files up to 64 MiB."));
    }
    let mut src = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("csv") => csv(path)?,
        Some("xlsx") => xlsx(path, opt)?,
        _ => return Err(schema::unsupported("Choose a CSV or XLSX file.")),
    };
    let width = src.rows.iter().map(|r| r.values.len()).max().unwrap_or(0);
    let mut headers = if opt.header && !src.rows.is_empty() {
        src.rows.remove(0).values
    } else {
        vec![]
    };
    headers.resize_with(width, String::new);
    for (i, label) in headers.iter_mut().enumerate() {
        if i == 0 {
            *label = label.trim_start_matches('\u{feff}').into();
        }
        if label.trim().is_empty() {
            *label = format!("Column {}", i + 1);
        }
    }
    if !opt.mapping.is_empty() && opt.mapping.len() != width {
        return Err(schema::unsupported(
            "The selected file or sheet columns changed. Review the mapping again.",
        ));
    }
    let mut used = BTreeSet::new();
    let mapping: Vec<Option<String>> = if opt.mapping.is_empty() {
        headers
            .iter()
            .map(|header| {
                cols.iter()
                    .find(|c| c.name.eq_ignore_ascii_case(header.trim()))
                    .filter(|c| used.insert(c.name.clone()))
                    .map(|c| c.name.clone())
            })
            .collect()
    } else {
        opt.mapping.clone()
    };
    let mut mapped = Vec::new();
    used.clear();
    for (i, c) in mapping.iter().enumerate() {
        if let Some(name) = c {
            if !used.insert(name.clone()) {
                return Err(schema::unsupported(
                    "Map each destination column only once.",
                ));
            }
            mapped.push((
                i,
                cols.iter().find(|c| &c.name == name).ok_or_else(|| {
                    schema::unsupported(format!("Unknown destination column {name}."))
                })?,
            ));
        }
    }
    let missing = cols.iter().find(|c| {
        !c.nullable && c.default.is_none() && !c.auto_increment && !used.contains(&c.name)
    });
    let mut sample = Vec::new();
    let mut issues = Vec::new();
    let mut statements = Vec::new();
    let mut rejected = Vec::new();
    for row in src.rows {
        if row.values.iter().all(|v| v.trim().is_empty()) {
            continue;
        }
        if sample.len() < 15 {
            sample.push(ImportSample {
                row: row.row,
                values: row.values.clone(),
            });
        }
        let mut fail = missing.map(|c| format!("Map the required column {}.", c.name));
        if mapped.is_empty() {
            fail = Some("Map at least one destination column.".into());
        }
        let mut values = Vec::new();
        if fail.is_none() {
            for &(i, col) in &mapped {
                match convert(
                    col,
                    row.values.get(i).map(String::as_str).unwrap_or(""),
                    opt,
                ) {
                    Ok(value) => values.push((col, value)),
                    Err(e) => {
                        fail = Some(format!("{}: {e}", col.name));
                        break;
                    }
                }
            }
        }
        if let Some(message) = fail {
            let issue = ImportIssue {
                row: row.row,
                message,
            };
            if issues.len() < 100 {
                issues.push(issue.clone());
            }
            rejected.push((issue, row.values));
        } else {
            let values = values.iter().map(|(c, v)| (*c, v)).collect::<Vec<_>>();
            statements.push((
                data_move::insert(dialect, table, &values, TransferMode::Append, &[])?,
                true,
            ));
        }
    }
    let mut check = statements
        .iter()
        .map(|(stmt, _)| stmt.display.clone())
        .collect::<Vec<_>>();
    for (issue, values) in &rejected {
        check.push(serde_json::to_string(&(issue.row, &issue.message, values)).map_err(query::io)?);
    }
    let fingerprint = schema_diff::review(check).fingerprint;
    Ok(Prepared {
        review: ImportReview {
            sheets: src.sheets,
            sheet: src.sheet,
            headers,
            mapping,
            sample,
            issues,
            valid: statements.len(),
            invalid: rejected.len(),
            fingerprint,
        },
        statements,
        rejected,
    })
}

pub fn rejected_csv(path: &Path, prepared: &Prepared) -> DbResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| query::io("Choose an export folder."))?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(query::io)?;
    {
        let mut writer = csv::WriterBuilder::new()
            .flexible(true)
            .from_writer(tmp.as_file_mut());
        let mut header = vec!["Row".to_owned(), "Error".into()];
        header.extend(prepared.review.headers.iter().cloned());
        writer.write_record(header).map_err(query::io)?;
        for (issue, row) in &prepared.rejected {
            let mut fields = vec![issue.row.to_string(), issue.message.clone()];
            fields.extend(row.iter().cloned());
            writer.write_record(fields).map_err(query::io)?;
        }
        writer.flush().map_err(query::io)?;
    }
    tmp.persist(path).map_err(query::io)?;
    Ok(())
}

#[cfg(test)]
mod tests {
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
}
