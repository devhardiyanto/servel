use super::{find, float, like_escape, pg_cast, value_param, ColumnMeta, Dialect, Param, SqlBuf, Stmt, ValueClass};
use crate::db::types::*;

/// WHERE dari filter grid. `prefix` mis. `t.` untuk SELECT beralias.
pub fn push_where(b: &mut SqlBuf, d: Dialect, cols: &[ColumnMeta], filters: &[Filter], prefix: &str) -> DbResult<()> {
    let mut first = true;
    for f in filters {
        let col = find(cols, &f.column)?;
        b.raw(if first { " WHERE " } else { " AND " });
        first = false;
        let qc = format!("{}{}", prefix, d.quote(&col.name));
        let val = f.value.clone().unwrap_or_default();
        let text_param = |b: &mut SqlBuf, v: String, special: bool| -> DbResult<()> {
            if let Some(f) = float::filter_value(d, col, &v, special) {
                return value_param(b, d, col, Param::Float(f));
            }
            let p = Param::Text(v);
            let cast = if d == Dialect::Postgres { pg_cast(col, &p) } else { None };
            b.param(p, cast);
            Ok(())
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
                text_param(b, val, f.float)?;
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
                    Dialect::Sqlite | Dialect::Mssql => {
                        b.raw(&format!("{} {negation}LIKE ", qc));
                        b.param(Param::Text(pat), None);
                        b.raw(" ESCAPE '\\'");
                    }
                }
            }
            FilterOp::In => {
                // UI mengirim array JSON (`["1", {"float": "NaN"}]`); teks biasa dipisah koma.
                let items: Vec<(String, bool)> = match serde_json::from_str::<Vec<serde_json::Value>>(&val) {
                    Ok(arr) => arr
                        .into_iter()
                        .map(|v| match v {
                            serde_json::Value::String(s) => (s, false),
                            other => match other.get("float").and_then(|x| x.as_str()) {
                                Some(s) => (s.to_string(), true),
                                None => (other.to_string(), false),
                            },
                        })
                        .collect(),
                    Err(_) => val.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).map(|s| (s, f.float)).collect(),
                };
                if items.is_empty() {
                    b.raw("1 = 0");
                    continue;
                }
                b.raw(&format!("{} IN (", qc));
                for (i, (it, special)) in items.into_iter().enumerate() {
                    if i > 0 {
                        b.raw(", ");
                    }
                    text_param(b, it, special)?;
                }
                b.raw(")");
            }
        }
    }
    Ok(())
}

pub const MAX_LIMIT: u64 = 5000;

/// ORDER BY dari sort grid, diakhiri kolom PK yang belum dipakai: baris bernilai
/// kembar tetap punya satu urutan, jadi tidak berulang atau terlewat antar halaman.
/// Arahnya ikut sort terakhir supaya index `(kolom, PK)` tetap bisa dipakai.
/// Mengembalikan true bila ORDER BY ditulis (SQL Server butuh untuk paging).
pub fn push_order(b: &mut SqlBuf, d: Dialect, cols: &[ColumnMeta], sort: &[Sort], prefix: &str) -> DbResult<bool> {
    let mut parts = Vec::new();
    for s in sort {
        let c = find(cols, &s.column)?;
        parts.push(format!("{}{} {}", prefix, d.quote(&c.name), if s.desc { "DESC" } else { "ASC" }));
    }
    let tail = if sort.last().is_some_and(|s| s.desc) { "DESC" } else { "ASC" };
    for c in cols.iter().filter(|c| c.primary_key && !sort.iter().any(|s| s.column == c.name)) {
        parts.push(format!("{}{} {}", prefix, d.quote(&c.name), tail));
    }
    if !parts.is_empty() {
        b.raw(" ORDER BY ");
        b.raw(&parts.join(", "));
    }
    Ok(!parts.is_empty())
}

/// Ekspresi SELECT untuk satu kolom (CAST ke teks untuk tipe non-native).
pub fn select_expr(d: Dialect, c: &ColumnMeta, prefix: &str) -> String {
    let q = format!("{}{}", prefix, d.quote(&c.name));
    let base = c.base.to_ascii_lowercase();
    match (d, c.class) {
        (Dialect::Mysql, ValueClass::CastText) => format!("CAST({} AS CHAR) AS {}", q, d.quote(&c.name)),
        (Dialect::Mysql, ValueClass::UInt) if base == "bit" => format!("CAST({} AS UNSIGNED) AS {}", q, d.quote(&c.name)),
        (Dialect::Postgres, ValueClass::CastText) => format!("CAST({} AS text) AS {}", q, d.quote(&c.name)),
        (Dialect::Mssql, ValueClass::CastText) => format!("{} AS {}", super::mssql::cast_text(&q, &base), d.quote(&c.name)),
        // Driver tidak membaca tipe CLR; bentuk binernya bisa ditulis kembali apa adanya.
        (Dialect::Mssql, _) if matches!(base.as_str(), "geography" | "geometry" | "hierarchyid") => format!("CAST({} AS varbinary(max)) AS {}", q, d.quote(&c.name)),
        _ => q,
    }
}

/// SELECT halaman grid: `exec` dijalankan (CAST + alias), `display` untuk status bar.
pub fn select_rows(d: Dialect, t: &TableRef, cols: &[ColumnMeta], q: &RowsQuery, limit: u64, offset: u64) -> DbResult<(Stmt, String)> {
    select_columns(d, t, cols, cols, q, limit, offset)
}

/// Seperti `select_rows`, tetapi hanya membaca `pick`. Filter dan urutan tetap boleh memakai semua `cols`.
pub fn select_columns(d: Dialect, t: &TableRef, cols: &[ColumnMeta], pick: &[ColumnMeta], q: &RowsQuery, limit: u64, offset: u64) -> DbResult<(Stmt, String)> {
    let list: Vec<String> = pick.iter().map(|c| select_expr(d, c, "t.")).collect();
    let mut b = SqlBuf::new(d);
    b.raw(&format!("SELECT {} FROM {} AS t", list.join(", "), d.table(t)));
    push_where(&mut b, d, cols, &q.filters, "t.")?;
    crate::db::search_filter::push(&mut b, d, cols, q, "t.")?;
    let ordered = push_order(&mut b, d, cols, &q.sort, "t.")?;
    b.raw(&paging(d, ordered, limit, offset));

    let mut disp = SqlBuf::new(d);
    disp.raw(&format!("SELECT * FROM {}", d.table(t)));
    push_where(&mut disp, d, cols, &q.filters, "")?;
    crate::db::search_filter::push(&mut disp, d, cols, q, "")?;
    let ordered = push_order(&mut disp, d, cols, &q.sort, "")?;
    disp.raw(&paging(d, ordered, limit, offset));
    Ok((b.finish(), disp.finish().display))
}

fn paging(d: Dialect, ordered: bool, limit: u64, offset: u64) -> String {
    if d == Dialect::Mssql { super::mssql::page(ordered, limit, offset) } else { format!(" LIMIT {} OFFSET {}", limit, offset) }
}

/// Batas hitung total; lebih dari ini total = None (terlalu mahal).
pub const COUNT_CAP: u64 = 1_000_000;

/// COUNT(*) dengan batas, supaya tabel raksasa tidak dipindai penuh.
pub fn count_rows_capped(d: Dialect, t: &TableRef, cols: &[ColumnMeta], q: &RowsQuery) -> DbResult<Stmt> {
    let mut b = SqlBuf::new(d);
    // SQL Server: TOP sebagai batas, dan kolom tabel turunan wajib bernama.
    let one = if d == Dialect::Mssql { format!("TOP ({}) 1 AS x", COUNT_CAP + 1) } else { "1".into() };
    b.raw(&format!("SELECT COUNT(*) FROM (SELECT {} FROM {} AS t", one, d.table(t)));
    push_where(&mut b, d, cols, &q.filters, "t.")?;
    crate::db::search_filter::push(&mut b, d, cols, q, "t.")?;
    if d == Dialect::Mssql { b.raw(") AS c"); } else { b.raw(&format!(" LIMIT {}) AS c", COUNT_CAP + 1)); }
    Ok(b.finish())
}
