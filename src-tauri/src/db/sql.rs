//! Penyusun SQL per dialek: quoting identifier, filter, sort, paging, dan
//! perubahan grid → statement. Nilai SELALU lewat parameter; `display` hanya
//! untuk ditampilkan (Copy SQL, preview), tidak pernah dijalankan.

use super::types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Mysql,
    Postgres,
    Sqlite,
    Mssql,
}

impl Dialect {
    pub fn of(kind: DbKind) -> Option<Dialect> {
        match kind {
            DbKind::Mysql | DbKind::Mariadb => Some(Dialect::Mysql),
            DbKind::Postgres => Some(Dialect::Postgres),
            DbKind::Sqlite => Some(Dialect::Sqlite),
            DbKind::Mssql => Some(Dialect::Mssql),
            _ => None,
        }
    }

    pub fn quote(self, ident: &str) -> String {
        match self {
            Dialect::Mysql => format!("`{}`", ident.replace('`', "``")),
            Dialect::Mssql => format!("[{}]", ident.replace(']', "]]")),
            _ => format!("\"{}\"", ident.replace('"', "\"\"")),
        }
    }

    /// Nama tabel lengkap: MySQL `db`.`t`, Postgres "schema"."t", SQLite "t".
    pub fn table(self, t: &TableRef) -> String {
        match self {
            Dialect::Mysql if !t.database.is_empty() => format!("{}.{}", self.quote(&t.database), self.quote(&t.name)),
            Dialect::Postgres => format!("{}.{}", self.quote(t.schema.as_deref().unwrap_or("public")), self.quote(&t.name)),
            Dialect::Mssql => {
                let tail = format!("{}.{}", self.quote(t.schema.as_deref().unwrap_or("dbo")), self.quote(&t.name));
                if t.database.is_empty() { tail } else { format!("{}.{}", self.quote(&t.database), tail) }
            }
            _ => self.quote(&t.name),
        }
    }
}

/// Cara nilai kolom dibaca dari hasil query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueClass {
    Int,
    UInt,
    Float,
    Bool,
    Text,
    Binary,
    /// Dipilih sebagai teks lewat CAST (tanggal, numeric, uuid, json, ...).
    CastText,
}

/// Metadata kolom dari katalog server.
#[derive(Debug, Clone)]
pub struct ColumnMeta {
    pub name: String,
    /// Tipe lengkap dari server, mis. `varchar(255)`.
    pub full_type: String,
    /// Tipe dasar huruf kecil, mis. `varchar`, `int4`, `timestamp`.
    pub base: String,
    pub nullable: bool,
    pub primary_key: bool,
    pub auto_increment: bool,
    pub default: Option<String>,
    pub class: ValueClass,
}

impl ColumnMeta {
    pub fn to_column(&self, editable_table: bool) -> Column {
        Column {
            name: self.name.clone(),
            r#type: self.full_type.clone(),
            nullable: self.nullable,
            primary_key: self.primary_key,
            auto_increment: self.auto_increment,
            default: self.default.clone(),
            editable: editable_table && self.class != ValueClass::Binary,
        }
    }
}

/// Kelas nilai dari tipe dasar (huruf kecil) per dialek.
pub fn classify_type(d: Dialect, base: &str, full: &str) -> ValueClass {
    let b = base.to_ascii_lowercase();
    let unsigned = full.to_ascii_lowercase().contains("unsigned");
    match d {
        Dialect::Mysql => match b.as_str() {
            "tinyint" | "smallint" | "mediumint" | "int" | "integer" | "bigint" | "year" => {
                if unsigned { ValueClass::UInt } else { ValueClass::Int }
            }
            "float" | "double" | "real" => ValueClass::Float,
            "char" | "varchar" | "tinytext" | "text" | "mediumtext" | "longtext" | "enum" | "set" | "json" | "decimal" | "numeric" => ValueClass::Text,
            "binary" | "varbinary" | "tinyblob" | "blob" | "mediumblob" | "longblob" | "geometry" | "point" | "linestring" | "polygon"
            | "multipoint" | "multilinestring" | "multipolygon" | "geometrycollection" => ValueClass::Binary,
            "bit" => ValueClass::UInt,
            _ => ValueClass::CastText,
        },
        Dialect::Postgres => match b.as_str() {
            "int2" | "int4" | "int8" | "smallint" | "integer" | "bigint" => ValueClass::Int,
            "float4" | "float8" | "real" | "double precision" => ValueClass::Float,
            "bool" | "boolean" => ValueClass::Bool,
            "text" | "varchar" | "bpchar" | "name" | "character varying" | "character" => ValueClass::Text,
            "bytea" => ValueClass::Binary,
            _ => ValueClass::CastText,
        },
        Dialect::Mssql => mssql::classify(&b),
        Dialect::Sqlite => {
            // Afinitas SQLite (aturan 3.1 di dokumentasi SQLite).
            if b.contains("int") {
                ValueClass::Int
            } else if b.contains("char") || b.contains("clob") || b.contains("text") {
                ValueClass::Text
            } else if b.contains("blob") || b.is_empty() {
                ValueClass::Binary
            } else if b.contains("real") || b.contains("floa") || b.contains("doub") {
                ValueClass::Float
            } else {
                ValueClass::Text
            }
        }
    }
}

/// Nilai parameter yang dikirim ke driver.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Param {
    Null,
    Int(i64),
    Float(#[serde(with = "float::json")] f64),
    Bool(bool),
    Text(String),
    Bytes(Vec<u8>),
}

/// Literal untuk tampilan (preview, Copy SQL) dan rencana SQL Server yang hanya
/// disusun. Tidak pernah dijalankan.
pub fn render_literal(d: Dialect, p: &Param) -> String {
    if let Param::Float(f) = p {
        if let Some(n) = NonFinite::of(*f) {
            return float::literal(d, n);
        }
    }
    match p {
        Param::Null => "NULL".into(),
        Param::Int(n) => n.to_string(),
        // Tanpa eksponen, SQL Server membacanya sebagai decimal (paling banyak 38 digit).
        Param::Float(f) if d == Dialect::Mssql && *f != 0.0 && !(1e-6..1e15).contains(&f.abs()) => format!("{:e}", f),
        Param::Float(f) => format!("{}", f),
        Param::Bool(b) => match d {
            Dialect::Sqlite | Dialect::Mssql => if *b { "1".into() } else { "0".into() },
            _ => if *b { "TRUE".into() } else { "FALSE".into() },
        },
        Param::Text(s) => {
            let mut s = s.replace('\'', "''");
            if d == Dialect::Mysql {
                s = s.replace('\\', "\\\\");
            }
            if d == Dialect::Mssql { format!("N'{}'", s) } else { format!("'{}'", s) }
        }
        Param::Bytes(b) => match d {
            Dialect::Postgres => format!("'\\x{}'::bytea", hex::encode(b)),
            Dialect::Mssql => format!("0x{}", hex::encode(b)),
            _ => format!("X'{}'", hex::encode(b)),
        },
    }
}

/// Statement dengan parameter terpisah dan versi tampilan.
#[derive(Debug, Clone, Default)]
pub struct Stmt {
    pub sql: String,
    pub display: String,
    pub params: Vec<Param>,
}

pub struct SqlBuf {
    d: Dialect,
    s: Stmt,
}

impl SqlBuf {
    pub fn new(d: Dialect) -> Self {
        Self { d, s: Stmt::default() }
    }
    pub fn raw(&mut self, sql: &str) -> &mut Self {
        self.s.sql.push_str(sql);
        self.s.display.push_str(sql);
        self
    }
    /// Parameter; Postgres memakai `CAST($n AS tipe)` bila tipe kolom bukan
    /// pasangan alami nilai (teks ke timestamp, uuid, dst.).
    pub fn param(&mut self, p: Param, pg_type: Option<&str>) -> &mut Self {
        let lit = render_literal(self.d, &p);
        self.s.params.push(p);
        let ph = match self.d {
            Dialect::Postgres => format!("${}", self.s.params.len()),
            Dialect::Mssql => format!("@P{}", self.s.params.len()),
            _ => "?".to_string(),
        };
        match (self.d, pg_type) {
            (Dialect::Postgres, Some(t)) => {
                self.s.sql.push_str(&format!("CAST({} AS {})", ph, t));
                self.s.display.push_str(&format!("CAST({} AS {})", lit, t));
            }
            _ => {
                self.s.sql.push_str(&ph);
                self.s.display.push_str(&lit);
            }
        }
        self
    }
    pub fn finish(self) -> Stmt {
        self.s
    }
}

/// Tipe untuk CAST parameter di Postgres; `None` bila nilai sudah cocok.
fn pg_cast<'a>(col: &'a ColumnMeta, p: &Param) -> Option<&'a str> {
    let fits = matches!(
        (col.class, p),
        (ValueClass::Text, Param::Text(_))
            | (ValueClass::Int, Param::Int(_))
            | (ValueClass::Float, Param::Float(_) | Param::Int(_))
            | (ValueClass::Bool, Param::Bool(_))
            | (ValueClass::Binary, Param::Bytes(_))
    );
    if fits { None } else { Some(col.full_type.as_str()) }
}

fn err_sql(msg: impl Into<String>) -> DbError {
    DbError::new(DbErrorKind::Sql, msg)
}

fn find<'a>(cols: &'a [ColumnMeta], name: &str) -> DbResult<&'a ColumnMeta> {
    cols.iter().find(|c| c.name == name).ok_or_else(|| err_sql(format!("Column {} does not exist in this table.", name)))
}

/// Escape pola LIKE dengan backslash.
pub fn like_escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for ch in v.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub mod float;
mod selection;
pub use selection::*;

pub mod mssql;

/// CellValue dari UI → parameter. Nilai terpotong/biner tidak bisa ditulis.
pub fn cell_param(v: &CellValue) -> DbResult<Option<Param>> {
    Ok(match v {
        CellValue::Null => None,
        CellValue::Bool(b) => Some(Param::Bool(*b)),
        CellValue::Int(n) => Some(Param::Int(*n)),
        CellValue::Float(f) => Some(Param::Float(*f)),
        CellValue::NonFinite { float } => Some(Param::Float(float.value())),
        CellValue::Text(s) => Some(Param::Text(s.clone())),
        CellValue::Binary { .. } => return Err(err_sql("Binary values cannot be edited in the grid.")),
        CellValue::Truncated { .. } => return Err(err_sql("A shortened value cannot be used; open the full value first.")),
    })
}

/// Parameter dengan konversi kecil per dialek (bool di MySQL/SQLite = 0/1).
pub(super) fn value_param(b: &mut SqlBuf, d: Dialect, col: &ColumnMeta, p: Param) -> DbResult<()> {
    if let Param::Float(f) = p {
        float::check(d, f).map_err(|e| err_sql(format!("{}: {}", col.name, e)))?;
    }
    let p = match (d, p) {
        (Dialect::Mysql | Dialect::Sqlite, Param::Bool(x)) => Param::Int(x as i64),
        (Dialect::Mssql, Param::Text(s)) => Param::Text(mssql::write_text(&col.base, s)),
        (_, p) => p,
    };
    let cast = if d == Dialect::Postgres { pg_cast(col, &p) } else { None };
    b.param(p, cast);
    Ok(())
}

fn push_key(b: &mut SqlBuf, d: Dialect, cols: &[ColumnMeta], key: &Key) -> DbResult<()> {
    if key.is_empty() {
        return Err(err_sql("This row has no key, so it cannot be changed safely."));
    }
    b.raw(" WHERE ");
    for (i, (k, v)) in key.iter().enumerate() {
        let col = find(cols, k)?;
        if i > 0 {
            b.raw(" AND ");
        }
        match cell_param(v)? {
            None => {
                b.raw(&format!("{} IS NULL", d.quote(&col.name)));
            }
            Some(p) => {
                b.raw(&format!("{} = ", d.quote(&col.name)));
                value_param(b, d, col, p)?;
            }
        }
    }
    Ok(())
}

/// Perubahan grid → statement. `expect_one` = harus mengenai tepat 1 baris.
pub fn change_stmt(d: Dialect, t: &TableRef, cols: &[ColumnMeta], ch: &Change) -> DbResult<Stmt> {
    let mut b = SqlBuf::new(d);
    match ch {
        Change::Update { key, values } => {
            if values.is_empty() {
                return Err(err_sql("An update has no changed values."));
            }
            b.raw(&format!("UPDATE {} SET ", d.table(t)));
            for (i, (k, v)) in values.iter().enumerate() {
                let col = find(cols, k)?;
                if i > 0 {
                    b.raw(", ");
                }
                b.raw(&format!("{} = ", d.quote(&col.name)));
                match cell_param(v)? {
                    None => {
                        b.raw("NULL");
                    }
                    Some(p) => value_param(&mut b, d, col, p)?,
                }
            }
            push_key(&mut b, d, cols, key)?;
        }
        Change::Insert { values } => {
            if values.is_empty() {
                match d {
                    Dialect::Mysql => b.raw(&format!("INSERT INTO {} () VALUES ()", d.table(t))),
                    _ => b.raw(&format!("INSERT INTO {} DEFAULT VALUES", d.table(t))),
                };
            } else {
                let mut names = Vec::new();
                for k in values.keys() {
                    names.push(d.quote(&find(cols, k)?.name));
                }
                b.raw(&format!("INSERT INTO {} ({}) VALUES (", d.table(t), names.join(", ")));
                for (i, (k, v)) in values.iter().enumerate() {
                    let col = find(cols, k)?;
                    if i > 0 {
                        b.raw(", ");
                    }
                    match cell_param(v)? {
                        None => {
                            b.raw("NULL");
                        }
                        Some(p) => value_param(&mut b, d, col, p)?,
                    }
                }
                b.raw(")");
            }
        }
        Change::Delete { key } => {
            b.raw(&format!("DELETE FROM {}", d.table(t)));
            push_key(&mut b, d, cols, key)?;
        }
    }
    Ok(b.finish())
}

/// SELECT satu sel (nilai lengkap) berdasarkan key.
pub fn select_cell(d: Dialect, t: &TableRef, cols: &[ColumnMeta], key: &Key, column: &str) -> DbResult<Stmt> {
    let col = find(cols, column)?;
    let mut b = SqlBuf::new(d);
    let expr = match (d, col.class) {
        (Dialect::Postgres, ValueClass::CastText) => format!("CAST({} AS text)", d.quote(&col.name)),
        (Dialect::Mysql, ValueClass::CastText) => format!("CAST({} AS CHAR)", d.quote(&col.name)),
        (Dialect::Mssql, ValueClass::CastText) => mssql::cast_text(&d.quote(&col.name), &col.base),
        _ => d.quote(&col.name),
    };
    let top = if d == Dialect::Mssql { "TOP 2 " } else { "" };
    b.raw(&format!("SELECT {}{} FROM {}", top, expr, d.table(t)));
    push_key(&mut b, d, cols, key)?;
    if d != Dialect::Mssql { b.raw(" LIMIT 2"); }
    Ok(b.finish())
}

#[cfg(test)]
pub mod tests;
