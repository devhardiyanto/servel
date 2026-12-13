//! Penyusun SQL per dialek: quoting identifier, filter, sort, paging, dan
//! perubahan grid → statement. Nilai SELALU lewat parameter; `display` hanya
//! untuk ditampilkan (Copy SQL, preview), tidak pernah dijalankan.

use super::types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Mysql,
    Postgres,
    Sqlite,
}

impl Dialect {
    pub fn of(kind: DbKind) -> Option<Dialect> {
        match kind {
            DbKind::Mysql | DbKind::Mariadb => Some(Dialect::Mysql),
            DbKind::Postgres => Some(Dialect::Postgres),
            DbKind::Sqlite => Some(Dialect::Sqlite),
            _ => None,
        }
    }

    pub fn quote(self, ident: &str) -> String {
        match self {
            Dialect::Mysql => format!("`{}`", ident.replace('`', "``")),
            _ => format!("\"{}\"", ident.replace('"', "\"\"")),
        }
    }

    /// Nama tabel lengkap: MySQL `db`.`t`, Postgres "schema"."t", SQLite "t".
    pub fn table(self, t: &TableRef) -> String {
        match self {
            Dialect::Mysql if !t.database.is_empty() => format!("{}.{}", self.quote(&t.database), self.quote(&t.name)),
            Dialect::Postgres => format!("{}.{}", self.quote(t.schema.as_deref().unwrap_or("public")), self.quote(&t.name)),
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
    Float(f64),
    Bool(bool),
    Text(String),
    Bytes(Vec<u8>),
}

/// Literal untuk tampilan saja (preview, Copy SQL). Tidak pernah dijalankan.
pub fn render_literal(d: Dialect, p: &Param) -> String {
    match p {
        Param::Null => "NULL".into(),
        Param::Int(n) => n.to_string(),
        Param::Float(f) if f.is_finite() => format!("{}", f),
        Param::Float(f) => format!("'{}'", f),
        Param::Bool(b) => match d {
            Dialect::Sqlite => if *b { "1".into() } else { "0".into() },
            _ => if *b { "TRUE".into() } else { "FALSE".into() },
        },
        Param::Text(s) => {
            let mut s = s.replace('\'', "''");
            if d == Dialect::Mysql {
                s = s.replace('\\', "\\\\");
            }
            format!("'{}'", s)
        }
        Param::Bytes(b) => match d {
            Dialect::Postgres => format!("'\\x{}'::bytea", hex::encode(b)),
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

/// WHERE dari filter grid. `prefix` mis. `t.` untuk SELECT beralias.
pub fn push_where(b: &mut SqlBuf, d: Dialect, cols: &[ColumnMeta], filters: &[Filter], prefix: &str) -> DbResult<()> {
    let mut first = true;
    for f in filters {
        let col = find(cols, &f.column)?;
        b.raw(if first { " WHERE " } else { " AND " });
        first = false;
        let qc = format!("{}{}", prefix, d.quote(&col.name));
        let val = f.value.clone().unwrap_or_default();
        let text_param = |b: &mut SqlBuf, v: String| {
            let p = Param::Text(v);
            let cast = if d == Dialect::Postgres { pg_cast(col, &p) } else { None };
            b.param(p, cast);
        };
        match f.op {
            FilterOp::Null => {
                b.raw(&format!("{} IS NULL", qc));
            }
            FilterOp::NotNull => {
                b.raw(&format!("{} IS NOT NULL", qc));
            }
            FilterOp::Eq | FilterOp::Ne | FilterOp::Lt | FilterOp::Gt | FilterOp::Le | FilterOp::Ge => {
                let op = match f.op {
                    FilterOp::Eq => "=",
                    FilterOp::Ne => "<>",
                    FilterOp::Lt => "<",
                    FilterOp::Gt => ">",
                    FilterOp::Le => "<=",
                    _ => ">=",
                };
                b.raw(&format!("{} {} ", qc, op));
                text_param(b, val);
            }
            FilterOp::Contains | FilterOp::NotContains | FilterOp::Starts | FilterOp::Ends => {
                let e = like_escape(&val);
                let pat = match f.op {
                    FilterOp::Contains | FilterOp::NotContains => format!("%{}%", e),
                    FilterOp::Starts => format!("{}%", e),
                    _ => format!("%{}", e),
                };
                let negation = if f.op == FilterOp::NotContains { "NOT " } else { "" };
                match d {
                    Dialect::Mysql => {
                        b.raw(&format!("{} {negation}LIKE ", qc));
                        b.param(Param::Text(pat), None);
                    }
                    Dialect::Postgres => {
                        b.raw(&format!("CAST({} AS text) {negation}ILIKE ", qc));
                        b.param(Param::Text(pat), None);
                        b.raw(" ESCAPE '\\'");
                    }
                    Dialect::Sqlite => {
                        b.raw(&format!("{} {negation}LIKE ", qc));
                        b.param(Param::Text(pat), None);
                        b.raw(" ESCAPE '\\'");
                    }
                }
            }
            FilterOp::In => {
                // UI mengirim array JSON string (`["1","b"]`); teks biasa dipisah koma.
                let items: Vec<String> = match serde_json::from_str::<Vec<serde_json::Value>>(&val) {
                    Ok(arr) => arr
                        .into_iter()
                        .map(|v| match v {
                            serde_json::Value::String(s) => s,
                            other => other.to_string(),
                        })
                        .collect(),
                    Err(_) => val.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
                };
                if items.is_empty() {
                    b.raw("1 = 0");
                    continue;
                }
                b.raw(&format!("{} IN (", qc));
                for (i, it) in items.into_iter().enumerate() {
                    if i > 0 {
                        b.raw(", ");
                    }
                    text_param(b, it);
                }
                b.raw(")");
            }
        }
    }
    Ok(())
}

pub const MAX_LIMIT: u64 = 5000;

/// ORDER BY dari sort grid; tanpa sort, urut PK supaya paging stabil.
pub fn push_order(b: &mut SqlBuf, d: Dialect, cols: &[ColumnMeta], sort: &[Sort], prefix: &str) -> DbResult<()> {
    let mut parts = Vec::new();
    for s in sort {
        let c = find(cols, &s.column)?;
        parts.push(format!("{}{} {}", prefix, d.quote(&c.name), if s.desc { "DESC" } else { "ASC" }));
    }
    if parts.is_empty() {
        for c in cols.iter().filter(|c| c.primary_key) {
            parts.push(format!("{}{} ASC", prefix, d.quote(&c.name)));
        }
    }
    if !parts.is_empty() {
        b.raw(" ORDER BY ");
        b.raw(&parts.join(", "));
    }
    Ok(())
}

/// Ekspresi SELECT untuk satu kolom (CAST ke teks untuk tipe non-native).
pub fn select_expr(d: Dialect, c: &ColumnMeta, prefix: &str) -> String {
    let q = format!("{}{}", prefix, d.quote(&c.name));
    let base = c.base.to_ascii_lowercase();
    match (d, c.class) {
        (Dialect::Mysql, ValueClass::CastText) => format!("CAST({} AS CHAR) AS {}", q, d.quote(&c.name)),
        (Dialect::Mysql, ValueClass::UInt) if base == "bit" => format!("CAST({} AS UNSIGNED) AS {}", q, d.quote(&c.name)),
        (Dialect::Postgres, ValueClass::CastText) => format!("CAST({} AS text) AS {}", q, d.quote(&c.name)),
        _ => q,
    }
}

/// SELECT halaman grid: `exec` dijalankan (CAST + alias), `display` untuk status bar.
pub fn select_rows(d: Dialect, t: &TableRef, cols: &[ColumnMeta], q: &RowsQuery, limit: u64, offset: u64) -> DbResult<(Stmt, String)> {
    let list: Vec<String> = cols.iter().map(|c| select_expr(d, c, "t.")).collect();
    let mut b = SqlBuf::new(d);
    b.raw(&format!("SELECT {} FROM {} AS t", list.join(", "), d.table(t)));
    push_where(&mut b, d, cols, &q.filters, "t.")?;
    super::search_filter::push(&mut b, d, cols, q, "t.")?;
    push_order(&mut b, d, cols, &q.sort, "t.")?;
    b.raw(&format!(" LIMIT {} OFFSET {}", limit, offset));

    let mut disp = SqlBuf::new(d);
    disp.raw(&format!("SELECT * FROM {}", d.table(t)));
    push_where(&mut disp, d, cols, &q.filters, "")?;
    super::search_filter::push(&mut disp, d, cols, q, "")?;
    push_order(&mut disp, d, cols, &q.sort, "")?;
    disp.raw(&format!(" LIMIT {} OFFSET {}", limit, offset));
    Ok((b.finish(), disp.finish().display))
}

/// Batas hitung total; lebih dari ini total = None (terlalu mahal).
pub const COUNT_CAP: u64 = 1_000_000;

/// COUNT(*) dengan batas, supaya tabel raksasa tidak dipindai penuh.
pub fn count_rows_capped(d: Dialect, t: &TableRef, cols: &[ColumnMeta], q: &RowsQuery) -> DbResult<Stmt> {
    let mut b = SqlBuf::new(d);
    b.raw(&format!("SELECT COUNT(*) FROM (SELECT 1 FROM {} AS t", d.table(t)));
    push_where(&mut b, d, cols, &q.filters, "t.")?;
    super::search_filter::push(&mut b, d, cols, q, "t.")?;
    b.raw(&format!(" LIMIT {}) AS c", COUNT_CAP + 1));
    Ok(b.finish())
}

/// CellValue dari UI → parameter. Nilai terpotong/biner tidak bisa ditulis.
pub fn cell_param(v: &CellValue) -> DbResult<Option<Param>> {
    Ok(match v {
        CellValue::Null => None,
        CellValue::Bool(b) => Some(Param::Bool(*b)),
        CellValue::Int(n) => Some(Param::Int(*n)),
        CellValue::Float(f) => Some(Param::Float(*f)),
        CellValue::Text(s) => Some(Param::Text(s.clone())),
        CellValue::Binary { .. } => return Err(err_sql("Binary values cannot be edited in the grid.")),
        CellValue::Truncated { .. } => return Err(err_sql("A shortened value cannot be used; open the full value first.")),
    })
}

/// Parameter dengan konversi kecil per dialek (bool di MySQL/SQLite = 0/1).
pub(super) fn value_param(b: &mut SqlBuf, d: Dialect, col: &ColumnMeta, p: Param) {
    let p = match (d, p) {
        (Dialect::Mysql | Dialect::Sqlite, Param::Bool(x)) => Param::Int(x as i64),
        (_, p) => p,
    };
    let cast = if d == Dialect::Postgres { pg_cast(col, &p) } else { None };
    b.param(p, cast);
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
                value_param(b, d, col, p);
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
                    Some(p) => value_param(&mut b, d, col, p),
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
                        Some(p) => value_param(&mut b, d, col, p),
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
        _ => d.quote(&col.name),
    };
    b.raw(&format!("SELECT {} FROM {}", expr, d.table(t)));
    push_key(&mut b, d, cols, key)?;
    b.raw(" LIMIT 2");
    Ok(b.finish())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn col(d: Dialect, name: &str, base: &str, pk: bool) -> ColumnMeta {
        ColumnMeta {
            name: name.into(),
            full_type: base.into(),
            base: base.into(),
            nullable: !pk,
            primary_key: pk,
            auto_increment: pk,
            default: None,
            class: classify_type(d, base, base),
        }
    }

    fn tref(db: &str, schema: Option<&str>, name: &str) -> TableRef {
        TableRef { database: db.into(), schema: schema.map(Into::into), name: name.into(), kind: "table".into() }
    }

    fn f(column: &str, op: FilterOp, value: Option<&str>) -> Filter {
        Filter { column: column.into(), op, value: value.map(Into::into) }
    }

    #[test]
    fn quoting_per_dialect() {
        assert_eq!(Dialect::Mysql.quote("we`ird"), "`we``ird`");
        assert_eq!(Dialect::Postgres.quote("we\"ird"), "\"we\"\"ird\"");
        assert_eq!(Dialect::Sqlite.quote("order"), "\"order\"");
        assert_eq!(Dialect::Mysql.table(&tref("acme_shop", None, "orders")), "`acme_shop`.`orders`");
        assert_eq!(Dialect::Postgres.table(&tref("acme", Some("billing"), "invoices")), "\"billing\".\"invoices\"");
        assert_eq!(Dialect::Postgres.table(&tref("acme", None, "invoices")), "\"public\".\"invoices\"");
        assert_eq!(Dialect::Sqlite.table(&tref("main", None, "users")), "\"users\"");
    }

    #[test]
    fn literals_are_escaped_for_display() {
        assert_eq!(render_literal(Dialect::Mysql, &Param::Text("it's a \\ test".into())), "'it''s a \\\\ test'");
        assert_eq!(render_literal(Dialect::Postgres, &Param::Text("it's".into())), "'it''s'");
        assert_eq!(render_literal(Dialect::Sqlite, &Param::Bool(true)), "1");
        assert_eq!(render_literal(Dialect::Postgres, &Param::Bool(false)), "FALSE");
        assert_eq!(render_literal(Dialect::Mysql, &Param::Bytes(vec![0xde, 0xad])), "X'dead'");
        assert_eq!(render_literal(Dialect::Postgres, &Param::Bytes(vec![1])), "'\\x01'::bytea");
    }

    #[test]
    fn rows_query_mysql() {
        let d = Dialect::Mysql;
        let cols = vec![col(d, "id", "int", true), col(d, "email", "varchar", false), col(d, "created_at", "datetime", false)];
        let q = RowsQuery {
            search: None,
            offset: 100,
            limit: 50,
            sort: vec![Sort { column: "created_at".into(), desc: true }, Sort { column: "id".into(), desc: false }],
            filters: vec![f("email", FilterOp::Contains, Some("50%_off")), f("id", FilterOp::Gt, Some("10"))],
        };
        let (s, disp) = select_rows(d, &tref("acme_shop", None, "users"), &cols, &q, 50, 100).unwrap();
        assert_eq!(
            s.sql,
            "SELECT t.`id`, t.`email`, CAST(t.`created_at` AS CHAR) AS `created_at` FROM `acme_shop`.`users` AS t WHERE t.`email` LIKE ? AND t.`id` > ? ORDER BY t.`created_at` DESC, t.`id` ASC LIMIT 50 OFFSET 100"
        );
        assert_eq!(s.params, vec![Param::Text("%50\\%\\_off%".into()), Param::Text("10".into())]);
        assert_eq!(disp, "SELECT * FROM `acme_shop`.`users` WHERE `email` LIKE '%50\\\\%\\\\_off%' AND `id` > '10' ORDER BY `created_at` DESC, `id` ASC LIMIT 50 OFFSET 100");
    }

    #[test]
    fn rows_query_postgres_casts_params() {
        let d = Dialect::Postgres;
        let mut created = col(d, "created_at", "timestamp", false);
        created.full_type = "timestamp without time zone".into();
        let cols = vec![col(d, "id", "int8", true), col(d, "name", "text", false), created];
        let q = RowsQuery {
            search: None,
            offset: 0,
            limit: 10,
            sort: vec![],
            filters: vec![
                f("created_at", FilterOp::Ge, Some("2026-01-01")),
                f("name", FilterOp::Starts, Some("ac")),
                f("id", FilterOp::In, Some("[\"1\",\"2\",\"3\"]")),
                f("name", FilterOp::NotNull, None),
            ],
        };
        let (s, _) = select_rows(d, &tref("acme", Some("public"), "users"), &cols, &q, 10, 0).unwrap();
        assert_eq!(
            s.sql,
            "SELECT t.\"id\", t.\"name\", CAST(t.\"created_at\" AS text) AS \"created_at\" FROM \"public\".\"users\" AS t WHERE t.\"created_at\" >= CAST($1 AS timestamp without time zone) AND CAST(t.\"name\" AS text) ILIKE $2 ESCAPE '\\' AND t.\"id\" IN (CAST($3 AS int8), CAST($4 AS int8), CAST($5 AS int8)) AND t.\"name\" IS NOT NULL ORDER BY t.\"id\" ASC LIMIT 10 OFFSET 0"
        );
        assert_eq!(s.params.len(), 5);
        assert_eq!(s.params[1], Param::Text("ac%".into()));
    }

    #[test]
    fn rows_query_sqlite_and_unknown_column() {
        let d = Dialect::Sqlite;
        let cols = vec![col(d, "id", "INTEGER", true), col(d, "note", "TEXT", false)];
        let q = RowsQuery { search: None, offset: 0, limit: 20, sort: vec![], filters: vec![f("note", FilterOp::Ends, Some("x")), f("note", FilterOp::Null, None)] };
        let (s, _) = select_rows(d, &tref("main", None, "notes"), &cols, &q, 20, 0).unwrap();
        assert_eq!(s.sql, "SELECT t.\"id\", t.\"note\" FROM \"notes\" AS t WHERE t.\"note\" LIKE ? ESCAPE '\\' AND t.\"note\" IS NULL ORDER BY t.\"id\" ASC LIMIT 20 OFFSET 0");
        let bad = RowsQuery { search: None, offset: 0, limit: 20, sort: vec![Sort { column: "id; DROP TABLE x".into(), desc: false }], filters: vec![] };
        assert!(select_rows(d, &tref("main", None, "notes"), &cols, &bad, 20, 0).is_err());
        let empty_in = RowsQuery { search: None, offset: 0, limit: 20, sort: vec![], filters: vec![f("id", FilterOp::In, Some("[]"))] };
        let commas = RowsQuery { search: None, offset: 0, limit: 20, sort: vec![], filters: vec![f("note", FilterOp::In, Some("a, b"))] };
        let (s, _) = select_rows(d, &tref("main", None, "notes"), &cols, &commas, 20, 0).unwrap();
        assert_eq!(s.params, vec![Param::Text("a".into()), Param::Text("b".into())]);
        let c = count_rows_capped(d, &tref("main", None, "notes"), &cols, &empty_in).unwrap();
        assert_eq!(c.sql, "SELECT COUNT(*) FROM (SELECT 1 FROM \"notes\" AS t WHERE 1 = 0 LIMIT 1000001) AS c");
    }

    #[test]
    fn changes_render_statements() {
        let d = Dialect::Mysql;
        let cols = vec![col(d, "id", "int", true), col(d, "email", "varchar", false), col(d, "active", "tinyint", false)];
        let t = tref("acme_shop", None, "users");
        let mut key = Key::new();
        key.insert("id".into(), CellValue::Int(7));
        let mut values = Key::new();
        values.insert("email".into(), CellValue::Text("o'neil@acme.test".into()));
        values.insert("active".into(), CellValue::Bool(true));
        let s = change_stmt(d, &t, &cols, &Change::Update { key: key.clone(), values: values.clone() }).unwrap();
        assert_eq!(s.sql, "UPDATE `acme_shop`.`users` SET `active` = ?, `email` = ? WHERE `id` = ?");
        assert_eq!(s.display, "UPDATE `acme_shop`.`users` SET `active` = 1, `email` = 'o''neil@acme.test' WHERE `id` = 7");
        let s = change_stmt(d, &t, &cols, &Change::Insert { values }).unwrap();
        assert_eq!(s.sql, "INSERT INTO `acme_shop`.`users` (`active`, `email`) VALUES (?, ?)");
        let s = change_stmt(d, &t, &cols, &Change::Delete { key }).unwrap();
        assert_eq!(s.display, "DELETE FROM `acme_shop`.`users` WHERE `id` = 7");
        assert!(change_stmt(d, &t, &cols, &Change::Delete { key: Key::new() }).is_err());
        let s = change_stmt(d, &t, &cols, &Change::Insert { values: Key::new() }).unwrap();
        assert_eq!(s.sql, "INSERT INTO `acme_shop`.`users` () VALUES ()");
    }

    #[test]
    fn changes_postgres_null_and_cast() {
        let d = Dialect::Postgres;
        let mut uid = col(d, "id", "uuid", true);
        uid.full_type = "uuid".into();
        let cols = vec![uid, col(d, "note", "text", false)];
        let t = tref("acme", Some("public"), "notes");
        let mut key = Key::new();
        key.insert("id".into(), CellValue::Text("0b4c".into()));
        let mut values = Key::new();
        values.insert("note".into(), CellValue::Null);
        let s = change_stmt(d, &t, &cols, &Change::Update { key, values }).unwrap();
        assert_eq!(s.sql, "UPDATE \"public\".\"notes\" SET \"note\" = NULL WHERE \"id\" = CAST($1 AS uuid)");
        assert_eq!(s.display, "UPDATE \"public\".\"notes\" SET \"note\" = NULL WHERE \"id\" = CAST('0b4c' AS uuid)");
        let mut bad = Key::new();
        bad.insert("note".into(), CellValue::Truncated { truncated: "x".into(), length: 9000 });
        assert!(change_stmt(d, &t, &cols, &Change::Delete { key: bad }).is_err());
    }

    #[test]
    fn classify_types() {
        assert_eq!(classify_type(Dialect::Mysql, "int", "int(10) unsigned"), ValueClass::UInt);
        assert_eq!(classify_type(Dialect::Mysql, "datetime", "datetime"), ValueClass::CastText);
        assert_eq!(classify_type(Dialect::Mysql, "decimal", "decimal(10,2)"), ValueClass::Text);
        assert_eq!(classify_type(Dialect::Postgres, "jsonb", "jsonb"), ValueClass::CastText);
        assert_eq!(classify_type(Dialect::Postgres, "bool", "boolean"), ValueClass::Bool);
        assert_eq!(classify_type(Dialect::Sqlite, "VARCHAR(20)", "VARCHAR(20)"), ValueClass::Text);
        assert_eq!(classify_type(Dialect::Sqlite, "BIGINT", "BIGINT"), ValueClass::Int);
        assert_eq!(classify_type(Dialect::Sqlite, "", ""), ValueClass::Binary);
    }
}
