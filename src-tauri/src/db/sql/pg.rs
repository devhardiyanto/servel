//! Tipe parameter PostgreSQL.
use super::{ColumnMeta, Param, ValueClass};

/// Jenis parameter ditulis di SQL-nya. sqlx memakai ulang prepared statement menurut teks
/// SQL saja: tanpa ini, 1.5 lalu 2 ke kolom float8 mengirim byte int8 ke parameter float8,
/// dan tersimpan sebagai 1e-323 tanpa galat.
pub(super) fn param_type(p: Option<&Param>) -> &'static str {
    match p {
        Some(Param::Int(_)) => "::int8",
        Some(Param::Float(_)) => "::float8",
        Some(Param::Bool(_)) => "::bool",
        Some(Param::Bytes(_)) => "::bytea",
        Some(Param::Text(_) | Param::Null) | None => "",
    }
}

/// Tipe untuk CAST parameter di Postgres; `None` bila nilai sudah cocok.
pub(super) fn pg_cast<'a>(col: &'a ColumnMeta, p: &Param) -> Option<&'a str> {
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
