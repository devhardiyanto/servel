//! CSV/XLSX staging and locale-aware conversion. Validation finishes before
//! target transactions begin. Values are bound via the grid's SQL binder.
use super::{
    data_move, query, schema, schema_diff,
    sql::{ColumnMeta, Dialect, Param, Stmt, ValueClass},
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

pub fn decimal(value: &str, format: &str) -> Result<String, &'static str> {
    let (decimal, group) = match format {
        "dot" => ('.', ','),
        "comma" => (',', '.'),
        _ => return Err("Choose a decimal format."),
    };
    let (sign, rest) = match value.as_bytes().first() {
        Some(b'-') => ("-", &value[1..]),
        Some(b'+') => ("", &value[1..]),
        _ => ("", value),
    };
    let (whole, fraction) = rest
        .split_once(decimal)
        .map(|(w, f)| (w, Some(f)))
        .unwrap_or((rest, None));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if whole.contains(group) {
        let mut parts = whole.split(group);
        if !parts.next().is_some_and(|p| p.len() <= 3 && digits(p))
            || !parts.all(|p| p.len() == 3 && digits(p))
        {
            return Err("Invalid thousands grouping for this decimal format.");
        }
    } else if !digits(whole) && !(whole.is_empty() && fraction.is_some()) {
        return Err("Expected a number in the selected decimal format.");
    }
    if fraction.is_some_and(|f| !digits(f)) {
        return Err("Expected digits after the decimal separator.");
    }
    let w = if whole.is_empty() {
        "0".into()
    } else {
        whole.replace(group, "")
    };
    Ok(match fraction {
        Some(f) => format!("{sign}{w}.{f}"),
        None => format!("{sign}{w}"),
    })
}

pub fn date(value: &str, format: &str) -> Result<String, &'static str> {
    let parts: Vec<_> = value
        .split(if format == "iso" { '-' } else { '/' })
        .collect();
    let [a, b, c] = parts.as_slice() else {
        return Err("Expected a date in the selected format.");
    };
    let (year, month, day) = match format {
        "iso" => (*a, *b, *c),
        "dmy" => (*c, *b, *a),
        "mdy" => (*c, *a, *b),
        _ => return Err("Choose a date format."),
    };
    if year.len() != 4 {
        return Err("Use a four-digit year.");
    }
    let year = year.parse::<i32>().map_err(|_| "Invalid year.")?;
    let month = month
        .parse::<u8>()
        .ok()
        .and_then(|m| time::Month::try_from(m).ok())
        .ok_or("Invalid month.")?;
    let day = day.parse::<u8>().map_err(|_| "Invalid day.")?;
    let parsed =
        time::Date::from_calendar_date(year, month, day).map_err(|_| "Invalid calendar date.")?;
    Ok(format!(
        "{:04}-{:02}-{:02}",
        parsed.year(),
        u8::from(parsed.month()),
        parsed.day()
    ))
}

fn normalized_time(s: &str) -> Result<&str, &'static str> {
    let parts = s.split(':').collect::<Vec<_>>();
    let [h, m, sec] = parts.as_slice() else {
        return Err("Expected a time in HH:MM:SS form.");
    };
    let valid =
        |value: &str, max: u8| value.len() == 2 && value.parse::<u8>().is_ok_and(|v| v <= max);
    if !valid(h, 23) || !valid(m, 59) || !valid(sec, 59) {
        return Err("Invalid time.");
    }
    Ok(s)
}

fn convert(
    c: &ColumnMeta,
    value: &str,
    opt: &ImportOptions,
) -> Result<Option<Param>, &'static str> {
    let s = value.trim();
    if s.is_empty() {
        return if c.nullable {
            Ok(None)
        } else {
            Err("This column does not allow an empty value.")
        };
    }
    let ty = c.base.to_ascii_lowercase();
    let value = match c.class {
        ValueClass::Int => Param::Int(
            decimal(s, &opt.decimal_format)?
                .parse()
                .map_err(|_| "Expected an integer in range.")?,
        ),
        ValueClass::UInt => {
            let n = decimal(s, &opt.decimal_format)?
                .parse::<u64>()
                .map_err(|_| "Expected an unsigned integer in range.")?;
            i64::try_from(n)
                .map(Param::Int)
                .unwrap_or_else(|_| Param::Text(n.to_string()))
        }
        ValueClass::Float => {
            let n = decimal(s, &opt.decimal_format)?
                .parse::<f64>()
                .map_err(|_| "Expected a decimal number.")?;
            if !n.is_finite() {
                return Err("Expected a finite decimal number.");
            }
            Param::Float(n)
        }
        ValueClass::Bool => Param::Bool(match s.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" | "yes" => true,
            "false" | "f" | "0" | "no" => false,
            _ => return Err("Expected a boolean value."),
        }),
        ValueClass::Binary => {
            let data = s
                .strip_prefix("0x")
                .ok_or("Use 0x followed by hexadecimal digits for binary values.")?;
            Param::Bytes(hex::decode(data).map_err(|_| "Invalid hexadecimal value.")?)
        }
        _ if matches!(ty.as_str(), "decimal" | "numeric" | "money") => {
            Param::Text(decimal(s, &opt.decimal_format)?)
        }
        _ if ty == "date" => Param::Text(date(s, &opt.date_format)?),
        _ if ty == "time" => Param::Text(normalized_time(s)?.into()),
        _ if matches!(ty.as_str(), "datetime" | "timestamp" | "timestamptz") => {
            let (day, clock) = s.split_once(['T', ' ']).unwrap_or((s, "00:00:00"));
            Param::Text(format!(
                "{} {}",
                date(day, &opt.date_format)?,
                normalized_time(clock)?
            ))
        }
        _ if matches!(ty.as_str(), "json" | "jsonb") => {
            serde_json::from_str::<serde_json::Value>(s).map_err(|_| "Expected valid JSON.")?;
            Param::Text(value.into())
        }
        _ if ty == "enum" => {
            use sqlparser::tokenizer::{Token, Tokenizer};
            let tokens = Tokenizer::new(&sqlparser::dialect::MySqlDialect {}, &c.full_type)
                .tokenize()
                .map_err(|_| "Invalid enum definition.")?;
            if !tokens
                .iter()
                .any(|token| matches!(token,Token::SingleQuotedString(item) if item==value))
            {
                return Err("This value is not in the enum.");
            }
            Param::Text(value.into())
        }
        _ => {
            if let Some(max) = c
                .full_type
                .split_once('(')
                .and_then(|(_, n)| n.trim_end_matches(')').parse::<usize>().ok())
            {
                if matches!(ty.as_str(), "varchar" | "char" | "bpchar")
                    && value.chars().count() > max
                {
                    return Err("This value exceeds the column length.");
                }
            }
            Param::Text(value.into())
        }
    };
    Ok(Some(value))
}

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
