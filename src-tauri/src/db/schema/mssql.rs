//! DDL edit struktur untuk SQL Server. Nama tabel selalu tiga bagian karena
//! koneksi bersama bisa sedang berada di database lain; sp_rename dan extended
//! property dipanggil lewat database tujuannya.

use super::{action, changes, default_value, identifier, invalid, literal, names, unsupported, DefaultValue};
use crate::db::{sql::Dialect, types::*};
use std::collections::HashMap;
use std::sync::LazyLock;

const D: Dialect = Dialect::Mssql;

/// Constraint default asli per kolom: (nama, definisi). SQL Server menolak
/// menghapus atau mengganti tipe kolom selama constraint ini masih ada.
pub type Defaults = HashMap<String, (String, String)>;

pub fn data_type(value: &str) -> DbResult<String> {
    static TYPE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(
        r"(?i)^(tinyint|smallint|int|bigint|bit|decimal|numeric|money|smallmoney|float|real|date|datetime|datetime2|smalldatetime|datetimeoffset|time|char|varchar|nchar|nvarchar|binary|varbinary|text|ntext|image|uniqueidentifier|xml|rowversion|sql_variant|hierarchyid|geography|geometry)(\((?:max|\d{1,4}(?:,\s*\d{1,2})?)\))?$"
    ).unwrap());
    let value = value.trim();
    let Some(m) = TYPE.captures(value) else {
        return Err(unsupported("This column type cannot be generated. Use a built-in SQL Server type, for example nvarchar(255) or datetime2(3)."));
    };
    // Tanpa panjang, SQL Server diam-diam memakai satu karakter.
    if m.get(2).is_none() && matches!(m[1].to_ascii_lowercase().as_str(), "char" | "varchar" | "nchar" | "nvarchar" | "binary" | "varbinary") {
        return Err(invalid(format!("Add a length to {value}, for example {value}(255).")));
    }
    Ok(value.to_ascii_uppercase())
}

/// Buang kurung luar yang ditambahkan server: `((0))` menjadi `0`, `(N'x')` menjadi `'x'`.
pub fn default_text(raw: &str) -> String {
    let mut s = raw.trim();
    while s.starts_with('(') {
        let (mut depth, mut quoted, mut end) = (0, false, None);
        for (i, c) in s.char_indices() {
            match c {
                '\'' => quoted = !quoted,
                '(' if !quoted => depth += 1,
                ')' if !quoted => {
                    depth -= 1;
                    if depth == 0 { end = Some(i); break; }
                }
                _ => {}
            }
        }
        if end != Some(s.len() - 1) { break; }
        s = s[1..s.len() - 1].trim();
    }
    if s.starts_with("N'") { s[1..].into() } else { s.into() }
}

fn default_sql(value: &str) -> DbResult<String> {
    let upper = value.trim().to_ascii_uppercase();
    if matches!(upper.as_str(), "GETDATE()" | "GETUTCDATE()" | "SYSDATETIME()" | "SYSUTCDATETIME()" | "SYSDATETIMEOFFSET()" | "NEWID()" | "NEWSEQUENTIALID()") {
        return Ok(upper);
    }
    let parsed = default_value(&default_text(value)).map_err(|_| unsupported(
        "Use NULL, a number, a single-quoted string, GETDATE(), SYSUTCDATETIME(), or NEWID() for the default."))?;
    Ok(match parsed {
        DefaultValue::Null => "NULL".into(),
        DefaultValue::Bool(v) => if v { "1".into() } else { "0".into() },
        DefaultValue::Number(n) => n,
        DefaultValue::Text(s) => format!("N{}", literal(D, &s)?),
        DefaultValue::CurrentTimestamp => "CURRENT_TIMESTAMP".into(),
    })
}

fn null_word(nullable: bool) -> &'static str { if nullable { "NULL" } else { "NOT NULL" } }

fn definition(c: &SchemaColumn) -> DbResult<String> {
    let mut sql = format!("{} {}", D.quote(identifier(&c.name)?), data_type(&c.data_type)?);
    if c.auto_increment {
        if c.default.is_some() { return Err(invalid("An auto-increment column cannot have a default.")); }
        sql.push_str(" IDENTITY(1,1)");
    }
    sql.push_str(&format!(" {}", null_word(c.nullable)));
    if let Some(v) = &c.default { sql.push_str(&format!(" DEFAULT {}", default_sql(v)?)); }
    Ok(sql)
}

struct Target<'a> { table: String, system: String, schema: &'a str, name: &'a str }

impl Target<'_> {
    fn alter(&self, step: &str) -> String { format!("ALTER TABLE {} {step}", self.table) }

    fn comment(&self, column: &str, before: &str, after: &str) -> DbResult<Option<String>> {
        let (call, value) = match (before.is_empty(), after.is_empty()) {
            _ if before == after => return Ok(None),
            (_, true) => ("sp_dropextendedproperty", String::new()),
            (true, _) => ("sp_addextendedproperty", format!(", @value = N{}", literal(D, after)?)),
            _ => ("sp_updateextendedproperty", format!(", @value = N{}", literal(D, after)?)),
        };
        Ok(Some(format!(
            "EXEC {}.{call} @name = N'MS_Description'{value}, @level0type = N'SCHEMA', @level0name = N{}, @level1type = N'TABLE', @level1name = N{}, @level2type = N'COLUMN', @level2name = N{}",
            self.system, literal(D, self.schema)?, literal(D, self.name)?, literal(D, column)?)))
    }

    /// Satu kolom yang diubah: default dilepas, tipe diganti, default dipasang, lalu nama.
    fn change(&self, a: &SchemaColumn, b: &SchemaColumn, default: Option<&(String, String)>) -> DbResult<Vec<String>> {
        if a.auto_increment != b.auto_increment {
            return Err(unsupported("SQL Server cannot add or remove auto increment on an existing column. Add a new column instead."));
        }
        let mut out = Vec::new();
        let column = D.quote(&a.name);
        let retype = a.data_type != b.data_type;
        let redefault = a.default != b.default;
        if let Some((name, _)) = default.filter(|_| retype || redefault) {
            out.push(self.alter(&format!("DROP CONSTRAINT {}", D.quote(name))));
        }
        if retype || a.nullable != b.nullable {
            out.push(self.alter(&format!("ALTER COLUMN {column} {} {}", data_type(&b.data_type)?, null_word(b.nullable))));
        }
        let value = if redefault { b.default.as_deref().map(default_sql).transpose()? }
            else if retype { default.map(|(_, raw)| raw.clone()) } else { None };
        if let Some(value) = value {
            let name = default.map(|(name, _)| format!("CONSTRAINT {} ", D.quote(name))).unwrap_or_default();
            out.push(self.alter(&format!("ADD {name}DEFAULT {value} FOR {column}")));
        }
        if a.name != b.name {
            let path = format!("{}.{}.{column}", D.quote(self.schema), D.quote(self.name));
            out.push(format!("EXEC {}.sp_rename N{}, N{}, N'COLUMN'", self.system, literal(D, &path)?, literal(D, identifier(&b.name)?)?));
        }
        out.extend(self.comment(&b.name, &a.comment, &b.comment)?);
        Ok(out)
    }
}

pub fn plan(t: &TableRef, base: &TableSchema, input: &SchemaChanges, defaults: &Defaults) -> DbResult<Vec<String>> {
    if t.kind != "table" { return Err(unsupported("Structure changes require a table.")); }
    identifier(&t.name)?;
    if !input.after.is_empty() {
        return Err(unsupported("This database adds new columns at the end of the table."));
    }
    let ch = changes(base, input)?;
    let schema = t.schema.as_deref().unwrap_or("dbo");
    let system = if t.database.is_empty() { "sys".into() } else { format!("{}.sys", D.quote(&t.database)) };
    let target = Target { table: D.table(t), system, schema, name: &t.name };
    let mut out = Vec::new();
    for fk in ch.foreign_keys.iter().filter_map(|c| c.before) { out.push(target.alter(&format!("DROP CONSTRAINT {}", D.quote(&fk.name)))); }
    for idx in ch.indexes.iter().filter_map(|c| c.before) { out.push(format!("DROP INDEX {} ON {}", D.quote(&idx.name), target.table)); }
    for c in &ch.columns {
        match (c.before, c.after) {
            (Some(a), None) => {
                if let Some((name, _)) = defaults.get(&a.name) { out.push(target.alter(&format!("DROP CONSTRAINT {}", D.quote(name)))); }
                out.push(target.alter(&format!("DROP COLUMN {}", D.quote(&a.name))));
            }
            (None, Some(b)) => {
                out.push(target.alter(&format!("ADD {}", definition(b)?)));
                out.extend(target.comment(&b.name, "", &b.comment)?);
            }
            (Some(a), Some(b)) => out.extend(target.change(a, b, defaults.get(&a.name))?),
            _ => {}
        }
    }
    for idx in ch.indexes.iter().filter_map(|c| c.after) {
        let unique = if idx.unique { "UNIQUE " } else { "" };
        out.push(format!("CREATE {unique}INDEX {} ON {} ({})", D.quote(&idx.name), target.table, names(D, &idx.columns)?));
    }
    for fk in ch.foreign_keys.iter().filter_map(|c| c.after) {
        if fk.columns.len() != fk.target_columns.len() { return Err(invalid("Local and referenced column counts must match.")); }
        identifier(&fk.target_table)?;
        for rule in [&fk.on_delete, &fk.on_update] {
            if action(rule)? == "RESTRICT" { return Err(unsupported("SQL Server has no RESTRICT action. Use NO ACTION.")); }
        }
        let other = TableRef { database: t.database.clone(), schema: fk.target_schema.clone().or_else(|| Some(schema.into())), name: fk.target_table.clone(), kind: "table".into() };
        out.push(target.alter(&format!("ADD CONSTRAINT {} FOREIGN KEY ({}) REFERENCES {} ({}) ON DELETE {} ON UPDATE {}",
            D.quote(&fk.name), names(D, &fk.columns)?, D.table(&other), names(D, &fk.target_columns)?, fk.on_delete, fk.on_update)));
    }
    Ok(out)
}

/// Kolom dengan tipe netral yang dikenal pembuat migration. Blueprint Laravel
/// memakai tipe `n...` di SQL Server, jadi varchar biasa tidak bisa diwakili.
pub fn laravel_column(c: &SchemaColumn) -> DbResult<SchemaColumn> {
    let full = data_type(&c.data_type)?;
    let (base, args) = full.split_once('(').map_or((full.as_str(), ""), |(a, b)| (a, b.trim_end_matches(')')));
    let with = |name: &str| if args.is_empty() { name.to_owned() } else { format!("{name}({args})") };
    let data_type = match (base, args) {
        ("TINYINT" | "SMALLINT" | "INT" | "BIGINT" | "DECIMAL" | "NUMERIC" | "FLOAT" | "DATE" | "DATETIME", _) => full.clone(),
        ("NVARCHAR" | "NTEXT", "MAX" | "") => "TEXT".into(),
        ("NVARCHAR", _) => with("VARCHAR"),
        ("NCHAR", _) => with("CHAR"),
        ("BIT", _) => "BOOLEAN".into(),
        ("DATETIME2", _) => with("DATETIME"),
        ("TIME", _) => with("TIME"),
        ("UNIQUEIDENTIFIER", _) => "UUID".into(),
        ("VARBINARY", "MAX") => "BLOB".into(),
        _ => return Err(unsupported(format!("Laravel Blueprint cannot represent the type {} on SQL Server. Apply this change with Review DDL instead.", c.data_type))),
    };
    let default = match c.default.as_deref().map(str::to_ascii_uppercase).as_deref() {
        Some("GETDATE()" | "SYSDATETIME()") => Some("CURRENT_TIMESTAMP".into()),
        Some(v) if v.ends_with("()") => return Err(unsupported("Laravel Blueprint cannot represent this default. Apply this change with Review DDL instead.")),
        _ => c.default.clone(),
    };
    Ok(SchemaColumn { data_type, default, ..c.clone() })
}

#[cfg(test)]
#[path = "mssql_tests.rs"]
mod tests;
