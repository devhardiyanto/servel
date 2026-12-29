use crate::db::{sql::{Param, ValueClass}, types::{CellValue, NonFinite}};
use sqlx::mysql::MySqlRow;
use sqlx::postgres::{PgRow, PgValueFormat};
use sqlx::sqlite::SqliteRow;
use sqlx::Row;
use sqlx::{Column as _, TypeInfo, ValueRef};

/// Batas teks di grid; sisanya lewat `db_cell`.
pub const TRUNCATE_AT: usize = 2000;

/// Param → nilai grid (teks panjang dipotong, biner jadi ukuran).
pub fn to_cell(v: Option<Param>, truncate: bool) -> CellValue {
    match v {
        None | Some(Param::Null) => CellValue::Null,
        Some(Param::Int(n)) => CellValue::Int(n),
        Some(Param::Float(f)) => NonFinite::of(f).map_or(CellValue::Float(f), |float| CellValue::NonFinite { float }),
        Some(Param::Bool(b)) => CellValue::Bool(b),
        Some(Param::Bytes(b)) => CellValue::Binary { binary: b.len() as u64 },
        Some(Param::Text(s)) => {
            let n = s.chars().count();
            if truncate && n > TRUNCATE_AT {
                CellValue::Truncated { truncated: s.chars().take(TRUNCATE_AT).collect(), length: n as u64 }
            } else {
                CellValue::Text(s)
            }
        }
    }
}

fn bytes_to_text(b: Vec<u8>, class: Option<ValueClass>) -> Param {
    if class == Some(ValueClass::Binary) {
        return Param::Bytes(b);
    }
    match String::from_utf8(b) {
        Ok(s) => Param::Text(s),
        Err(e) if class.is_some() => Param::Bytes(e.into_bytes()),
        Err(e) => Param::Text(String::from_utf8_lossy(e.as_bytes()).to_string()),
    }
}

pub(in crate::db) fn my_value(row: &MySqlRow, i: usize, class: Option<ValueClass>) -> Option<Param> {
    let raw = row.try_get_raw(i).ok()?;
    if raw.is_null() {
        return None;
    }
    let t = row.column(i).type_info().name().to_ascii_uppercase();
    if t.contains("INT") || t == "YEAR" || t == "BOOLEAN" {
        if t.contains("UNSIGNED") {
            let n: u64 = row.try_get_unchecked(i).ok()?;
            return Some(if n <= i64::MAX as u64 { Param::Int(n as i64) } else { Param::Text(n.to_string()) });
        }
        return row.try_get_unchecked::<i64, _>(i).ok().map(Param::Int);
    }
    if t == "FLOAT" || t == "DOUBLE" {
        return row.try_get_unchecked::<f64, _>(i).ok().map(Param::Float);
    }
    let b: Vec<u8> = row.try_get_unchecked(i).ok()?;
    if t == "BIT" {
        return Some(Param::Int(b.iter().fold(0i64, |acc, x| (acc << 8) | *x as i64)));
    }
    Some(bytes_to_text(b, class))
}

pub(in crate::db) fn pg_value(row: &PgRow, i: usize, class: Option<ValueClass>) -> Option<Param> {
    let raw = row.try_get_raw(i).ok()?;
    if raw.is_null() {
        return None;
    }
    let t = raw.type_info().name().to_ascii_uppercase();
    if raw.format() == PgValueFormat::Text {
        let s = raw.as_str().ok()?.to_string();
        return Some(match t.as_str() {
            "INT2" | "INT4" | "INT8" | "OID" => s.parse().map(Param::Int).unwrap_or(Param::Text(s)),
            "FLOAT4" | "FLOAT8" => s.parse().map(Param::Float).unwrap_or(Param::Text(s)),
            "BOOL" => Param::Bool(s == "t"),
            "BYTEA" => s.strip_prefix("\\x").and_then(|b| hex::decode(b).ok()).map(Param::Bytes).unwrap_or(Param::Text(s)),
            _ => Param::Text(s),
        });
    }
    let b = raw.as_bytes().ok()?;
    let be = |b: &[u8]| b.iter().fold(0i64, |acc, x| (acc << 8) | *x as i64);
    Some(match t.as_str() {
        "INT2" if b.len() == 2 => Param::Int(i16::from_be_bytes([b[0], b[1]]) as i64),
        "INT4" if b.len() == 4 => Param::Int(i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as i64),
        "INT8" if b.len() == 8 => Param::Int(be(b)),
        "OID" if b.len() == 4 => Param::Int(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as i64),
        "FLOAT4" if b.len() == 4 => Param::Float(f32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64),
        "FLOAT8" if b.len() == 8 => Param::Float(f64::from_be_bytes(b.try_into().ok()?)),
        "BOOL" => Param::Bool(b.first().copied().unwrap_or(0) != 0),
        "BYTEA" => Param::Bytes(b.to_vec()),
        "JSONB" if b.first() == Some(&1) => Param::Text(String::from_utf8_lossy(&b[1..]).to_string()),
        "UUID" if b.len() == 16 => {
            let h = hex::encode(b);
            Param::Text(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
        }
        _ => bytes_to_text(b.to_vec(), class),
    })
}

pub(in crate::db) fn lite_value(row: &SqliteRow, i: usize, class: Option<ValueClass>) -> Option<Param> {
    let raw = row.try_get_raw(i).ok()?;
    if raw.is_null() {
        return None;
    }
    let t = raw.type_info().name().to_ascii_uppercase();
    match t.as_str() {
        "INTEGER" => row.try_get_unchecked::<i64, _>(i).ok().map(Param::Int),
        "REAL" => row.try_get_unchecked::<f64, _>(i).ok().map(Param::Float),
        "BLOB" => row.try_get_unchecked::<Vec<u8>, _>(i).ok().map(|b| bytes_to_text(b, class.or(Some(ValueClass::Binary)))),
        _ => row.try_get_unchecked::<String, _>(i).ok().map(Param::Text),
    }
}
